# Adapted from src/wasi_python/_tool_host.py for wasiverse.
"""Tool execution loop and bounded worker-thread runner.

Holds the background/caller asyncio bridge (`_ToolLoop`) and the bounded worker-thread executor
(`_Bounded`) used by `_ToolHost`, along with the shared outcome records and fault formatting.
"""

from __future__ import annotations

import asyncio
import contextvars
import functools
import threading
import time
import typing
from collections.abc import Callable
from typing import TYPE_CHECKING, Any, NamedTuple

if TYPE_CHECKING:
    from wasiverse._tool_host import _Work

_FAULT_CHARS = 200  # a fault's type and first line, as a mount's FileFault
_MAX_ABANDONED = 4  # tool threads one call may leave running before its next call is refused
# Abandoned tool threads alive in the whole process before any call's next tool call is refused:
# sixteen calls' worth, so a burst passes and a host notices long before it degrades.
_MAX_ABANDONED_IN_PROCESS = 64
_TOOL_WAIT_CEILING = 3600.0  # the longest a tool call waits when nothing else bounds it
_DEADLINE_MARGIN_TICKS = 2  # a tool call ends this many ticks before the run's deadline
_LOOP_THREAD = "wasiverse-tool--loop"  # no tool name starts with "-": no tool thread has it
_LOOP_POLL_S = 0.01  # the work thread's wait, in slices: the runner's tick


def _described(e: BaseException) -> str:
    """An exception's type name and the first line of its text, as a mount's `_described`
    (so `fault` reads as a mount's `FileFault`), but total over `BaseException`: a `__str__` that
    raises `SystemExit` gives the name alone."""
    try:
        name = type.__dict__["__name__"].__get__(type(e))  # the type's own name
        if type(name) is not str:
            name = "an exception"
    except BaseException:
        name = "an exception"
    try:
        text = str(e)
        if type(text) is not str:
            return name
        lines = str.splitlines(str.strip(text))
    except BaseException:
        return name
    return f"{name}: {lines[0]}" if lines else name


def _fault(e: BaseException) -> str:
    return _described(e)[:_FAULT_CHARS]


class _Done(NamedTuple):
    """What the work gives: the answer's bytes and how it ended."""

    answer: bytes
    outcome: str  # "ok" or a kind
    message: str | None
    fault: str | None


class _Interrupted(NamedTuple):
    """What a bounded invoke gives when it did not wait for the work."""

    kind: str  # "timeout" or "cancelled"; "tool_error" when the bound itself failed
    abandoned: bool  # the work was left running
    message: str | None = None  # what the guest is told; by default "<name> timed out" and so on
    fault: str | None = None  # the bound's own exception, when it failed after the work started


class _NotStarted(Exception):
    """The call was answered before its awaitable started: it never runs."""


class _Post:
    """One awaitable posted to the tool loop: whether its wrapper started it, under the bound's
    lock, and how it ended. `ended` is set by the wrapper's `finally`, the task's real end;
    `returned` only once the awaitable returned, so nothing else reads as a value."""

    __slots__ = (
        "awaitable",
        "ended",
        "error",
        "loop",
        "returned",
        "skipped",
        "started",
        "task",
        "value",
    )

    def __init__(self, awaitable: Any) -> None:
        self.awaitable = awaitable
        self.ended = threading.Event()
        self.started = False  # set by the wrapper's first step, under the bound's lock
        self.skipped = False  # the first step found the call answered
        self.task: Any = None
        self.loop: Any = None
        self.value: Any = None
        self.returned = False  # the awaitable returned `value`
        self.error: BaseException | None = None


def _close_awaitable(awaitable: Any) -> None:
    """Close an awaitable that will never run, so no "never awaited" warning is printed."""
    try:
        close = getattr(awaitable, "close", None)
        if callable(close):
            close()
    except BaseException:
        pass


def _cancel_post(post: _Post) -> None:
    """Ask a started task to cancel, on its loop's own thread. A closed loop is skipped, and
    nothing raises, logs or warns. The posted future is never cancelled:
    on a closed loop that logs a traceback."""
    try:
        loop, task = post.loop, post.task
        if loop is None or task is None or loop.is_closed():
            return
        loop.call_soon_threadsafe(task.cancel)
    except BaseException:
        pass


class _ToolLoop:
    """The loop a call's awaitables run on: `loop`, the event
    loop that awaits `run_async`, which the runner never runs, stops or closes; or, with none,
    a private loop of the call's own, started at its first awaitable on a daemon thread that
    owns the loop's whole life. `count` is told +1 and -1 as that thread starts and ends."""

    def __init__(
        self,
        loop: asyncio.AbstractEventLoop | None = None,
        *,
        count: Callable[[int], Any] = lambda delta: None,
        start: Callable[[threading.Thread], Any] = threading.Thread.start,
    ) -> None:
        self._given = loop
        self._loop = loop
        self._thread: threading.Thread | None = None
        self._lock = threading.Lock()
        self._tasks: set[asyncio.Task[Any]] = set()  # the runner's own tasks still running
        self._count, self._start = count, start

    def _get(self) -> asyncio.AbstractEventLoop:
        if self._given is not None:
            return self._given
        with self._lock:
            if self._loop is not None:
                thread = self._thread
                if self._loop.is_closed() or thread is None or not thread.is_alive():
                    raise RuntimeError("the call's tool loop has stopped")
                return self._loop
            loop = asyncio.new_event_loop()
            thread = threading.Thread(
                target=self._serve, args=(loop,), name=_LOOP_THREAD, daemon=True
            )
            self._count(1)
            try:
                self._start(thread)
            except BaseException:  # the operating system's thread limit: a fault of the call
                self._count(-1)
                loop.close()
                raise
            self._loop, self._thread = loop, thread
            return loop

    def _serve(self, loop: asyncio.AbstractEventLoop) -> None:
        """The private loop's thread: run the loop until it stops, however it stops, then cancel
        what is left, run it down, shut the async generators down and close the loop."""
        try:
            try:
                loop.run_forever()
            except BaseException:  # a task the tool spawned raised KeyboardInterrupt, say
                pass
            finally:
                try:
                    try:
                        tasks = asyncio.all_tasks(loop)
                        for task in tasks:
                            task.cancel()
                        if tasks:
                            gathered = asyncio.gather(*tasks, return_exceptions=True)
                            loop.run_until_complete(gathered)
                        loop.run_until_complete(loop.shutdown_asyncgens())
                    finally:
                        loop.close()
                except BaseException:
                    pass
        finally:
            self._count(-1)

    def run(self, awaitable: Any, ops: _Ops | None = None) -> Any:
        """Await `awaitable` on the loop, from the work thread, and give its result or raise
        what it raised. Raises `_NotStarted` when the call was answered before it started."""
        post = _Post(awaitable)
        try:
            if ops is not None and not ops.post(post):
                raise _NotStarted
            loop = self._get()
            post.loop = loop
            wrapper = self._wrapper(post, ops)
            try:
                future = asyncio.run_coroutine_threadsafe(wrapper, loop)
            except BaseException:
                wrapper.close()
                raise
        except BaseException:
            _close_awaitable(awaitable)
            raise
        thread = self._thread if self._given is None else None
        while not post.ended.wait(_LOOP_POLL_S):
            # `future.done()` first, then `ended`: the wrapper sets `ended` in its `finally`
            # before its task completes, so a done future with `ended` unset is a wrapper whose
            # body never ran. Read in this order, neither fact can go
            # stale (a `started` read before them could).
            if future.done() and not post.ended.is_set():
                _close_awaitable(awaitable)
                raise asyncio.CancelledError("cancelled before it started")
            if loop.is_closed() or (thread is not None and not thread.is_alive()):
                if post.ended.is_set():
                    break
                if not (post.started if ops is None else ops.started(post)):
                    _close_awaitable(awaitable)
                raise RuntimeError("the call's tool loop has stopped")
        if post.skipped:
            raise _NotStarted
        if post.error is not None:
            raise post.error
        if not post.returned:  # the wrapper ended with neither a return nor an error
            raise RuntimeError("the awaitable ended without a result")
        return post.value

    async def _wrapper(self, post: _Post, ops: _Ops | None) -> None:
        try:
            try:
                task = typing.cast("asyncio.Task[Any]", asyncio.current_task())  # run as a task
                if ops is None:
                    post.started, post.task = True, task
                    go = True
                else:
                    go = ops.start(task)  # one acquisition of the bound's lock
            except GeneratorExit:
                raise
            except BaseException as e:  # a fault of the runner's own: kept in the call
                post.error = e
                return
            if not go:
                post.skipped = True
                return
            with self._lock:
                self._tasks.add(task)
            try:
                post.value = await post.awaitable
                post.returned = True
            except GeneratorExit as e:  # kept, so the record names it;
                post.error = e  # re-raised, so the wrapper's own close path is unchanged
                raise
            except BaseException as e:  # KeyboardInterrupt and SystemExit stay in the call
                post.error = e
            finally:
                with self._lock:
                    self._tasks.discard(task)
        finally:
            if not post.started:
                _close_awaitable(post.awaitable)
            post.ended.set()

    def cancel_tasks(self) -> None:
        """At a session's turn's end: the runner's own tasks still pending
        are asked to cancel, on the loop's thread; the loop itself lives on for the next turn.
        Never waits, raises, logs or warns."""
        try:
            loop = self._loop
            if loop is None or loop.is_closed():
                return
            with self._lock:
                tasks = list(self._tasks)
            for task in tasks:
                loop.call_soon_threadsafe(task.cancel)
        except BaseException:
            pass

    def close(self) -> None:
        """At the call's end, never waiting: a private loop is asked to stop, and its thread
        runs it down and closes it; on the caller's loop only the runner's own tasks are asked
        to cancel. A closed loop is skipped; nothing raises, logs or warns."""
        try:
            loop = self._loop
            if loop is None or loop.is_closed():
                return
            if self._given is None:
                thread = self._thread
                if thread is not None and thread.is_alive():
                    loop.call_soon_threadsafe(loop.stop)
                return
            with self._lock:
                tasks = list(self._tasks)
            for task in tasks:
                loop.call_soon_threadsafe(task.cancel)
        except BaseException:
            pass


class _Ops:
    """What the work of one bounded call may ask its bound about its awaitables."""

    __slots__ = ("_bound", "_slot")

    def __init__(self, bound: _Bounded, slot: _Slot) -> None:
        self._bound, self._slot = bound, slot

    def post(self, post: _Post) -> bool:
        """Before posting: False if the call was answered (nothing is posted)."""
        with self._bound._lock:
            if self._slot.abandoned:
                return False
            self._slot.post = post
            return True

    def start(self, task: Any) -> bool:
        return self._bound._begin(self._slot, task)

    def started(self, post: _Post) -> bool:
        with self._bound._lock:
            return post.started

    def ending(self) -> str | None:
        return self._bound._ended()


class _Slot:
    """One tool call's result: filled by its own thread, read by its own call only, so a late
    result of an abandoned call is dropped, never delivered to a later one."""

    __slots__ = ("abandoned", "done", "fault", "filled", "finished", "post", "started")

    def __init__(self) -> None:
        self.filled = threading.Event()
        self.done: _Done | None = None
        self.fault: str | None = None  # the work raised past its own catch-all, or never started
        self.started = False  # its thread was started
        self.finished = False  # set under the bound's lock, as its thread ends
        self.abandoned = False  # set under the bound's lock, when the call was answered without it
        self.post: _Post | None = None  # the awaitable the work posted last


class _Bounded:
    """The bounded invoke: the work of one tool call runs on a new daemon
    thread, in a copy of the door thread's context, while the door thread waits beside it in
    slices of one tick. The call ends at the first of: the work's answer; a pending Ctrl-C or
    the call's `cancel` (`cancelled`); the call's deadline less two ticks, read from the ticker
    as the poll's waits read it, or the tool's `timeout_s` (`timeout`). A call left running is
    abandoned: its thread runs to its end unseen, and its result is dropped. One call may hold
    `_MAX_ABANDONED` of them, and the process `_MAX_ABANDONED_IN_PROCESS`; while either is
    full, a call's next tool call is answered `timeout` at once. With neither a `timeout_s` nor
    a deadline, a call waits at most `wait_s`: a session's lifetime, else `_TOOL_WAIT_CEILING`.

    Everything it needs is injected, so the judge drives it with fakes: `ticks` (the epoch
    ticker's count), `ctrl_c` (whether a Ctrl-C is pending; read, never cleared), `count` (told
    +1 and -1 as tool threads start and end), `abandoned` (told +1 and -1 as threads are
    abandoned and end, and answering the process's count after the change; it may be called
    under the bound's own lock, so it takes only a leaf), `start` (starts a thread) and `clock`
    (for `timeout_s`). It never raises an `Exception`: a thread that cannot start, or a fault of its
    own, is a `tool_error` answer that keeps the call and its tool in the record."""

    def __init__(
        self,
        *,
        tick_s: float,
        stop_at: int | None = None,
        ticks: Callable[[], int] | None = None,
        cancel: threading.Event | None = None,
        ctrl_c: Callable[[], bool] | None = None,
        count: Callable[[int], Any] = lambda delta: None,
        abandoned: Callable[[int], int] = lambda delta: 0,
        start: Callable[[threading.Thread], Any] = threading.Thread.start,
        clock: Callable[[], float] = time.monotonic,
        context: Callable[[], contextvars.Context] = contextvars.copy_context,
        wait_s: float | None = None,
    ) -> None:
        self._tick, self._stop_at, self._ticks = tick_s, stop_at, ticks
        self._wait_s = _TOOL_WAIT_CEILING if wait_s is None else wait_s
        self._cancel, self._ctrl_c, self._count = cancel, ctrl_c, count
        self._in_process = abandoned
        self._start, self._clock = start, clock
        self._context = context  # where a call's context is copied: the home thread
        self._lock = threading.Lock()
        self._abandoned = 0  # this call's threads still running after their call was answered

    def rearm(
        self,
        stop_at: int | None,
        cancel: Any,
        context: Callable[[], contextvars.Context] | None = None,
        ticks: Callable[[], int] | None = None,
    ) -> None:
        """A session's next turn: its deadline and stop, and where its
        tool calls copy their context. The count of abandoned threads carries over, so
        it bounds the whole session, not each turn."""
        with self._lock:
            self._stop_at, self._cancel = stop_at, cancel
            if context is not None:
                self._context = context
            if ticks is not None:
                self._ticks = ticks

    def _ended(self) -> str | None:
        """'cancelled' or 'deadline' when the run is ending, else None."""
        if self._ctrl_c is not None and self._ctrl_c():
            return "cancelled"
        if self._cancel is not None and self._cancel.is_set():
            return "cancelled"
        if self._stop_at is not None and self._ticks is not None:
            if self._ticks() >= self._stop_at - _DEADLINE_MARGIN_TICKS:
                return "deadline"
        return None

    def __call__(self, work: _Work) -> _Done | _Interrupted:
        name = work.tool.name
        internal = f"{name} failed (internal error)"
        slot: _Slot | None = None
        try:
            ended = self._ended()
            if ended == "cancelled":
                return _Interrupted("cancelled", False, f"{name} was cancelled")
            if ended == "deadline":
                too_near = f"{name} timed out: the run's deadline is too near to start it"
                return _Interrupted("timeout", False, too_near)
            with self._lock:
                full = self._abandoned >= _MAX_ABANDONED
            if full:
                busy = f"{name} timed out: {_MAX_ABANDONED} earlier tool calls are still running"
                return _Interrupted("timeout", False, busy)
            if self._in_process(0) >= _MAX_ABANDONED_IN_PROCESS:
                busy = (
                    f"{name} timed out: {_MAX_ABANDONED_IN_PROCESS} abandoned tool calls are "
                    "still running in this process"
                )
                return _Interrupted("timeout", False, busy)
            slot = _Slot()
            if not self._started(work, slot):
                return work.failed("tool_error", internal, slot.fault)
            return self._wait(work, slot)
        except Exception as e:
            fault = _fault(e)
            if slot is None or not slot.started:
                return work.failed("tool_error", internal, fault)
            if not self._abandon(slot):  # the work had finished: its answer stands
                return self._delivered(work, slot)
            return _Interrupted("tool_error", True, internal, fault)

    def _started(self, work: _Work, slot: _Slot) -> bool:
        """Start the work's thread; False, with the fault in the slot, if it cannot start."""
        context = self._context()

        def target() -> None:
            try:
                try:
                    proceed = functools.partial(self._proceed, slot)
                    slot.done = context.run(work, proceed, _Ops(self, slot))
                except BaseException as e:  # _Work catches its own; this is a last resort
                    slot.fault = _fault(e)
                slot.filled.set()
            finally:
                with self._lock:
                    slot.finished = True
                    if slot.abandoned:
                        self._abandoned -= 1
                        self._in_process(-1)
                self._count(-1)

        self._count(1)
        try:
            thread = threading.Thread(
                target=target, name=f"wasiverse-tool-{work.tool.name}", daemon=True
            )
            self._start(thread)
        except Exception as e:  # the operating system's thread limit
            self._count(-1)
            slot.fault = _fault(e)
            return False
        slot.started = True
        return True

    def _proceed(self, slot: _Slot) -> bool:
        """Whether the tool may start: False once the call was answered without it. Taken under
        the lock `_abandon` takes, so a call is either answered before its tool starts (the tool
        never runs) or after (it runs on, abandoned)."""
        with self._lock:
            return not slot.abandoned

    def _abandon(self, slot: _Slot) -> bool:
        """Mark the call answered without its work; False if the work had already finished or
        filled its slot (its thread may not have reached its `finally` yet),
        so its answer stands and nothing is counted. An awaitable it had started is asked
        to cancel; one not yet started sees the answer at its first step."""
        with self._lock:
            if slot.finished or slot.filled.is_set():
                return False
            slot.abandoned = True
            self._abandoned += 1
            self._in_process(1)
            started = (post := slot.post) is not None and post.started
        if started and post is not None:
            _cancel_post(post)
        return True

    def _begin(self, slot: _Slot, task: Any) -> bool:
        """The wrapper's first step: in one acquisition of the lock, check that the call is
        unanswered (the admission predicate), mark its awaitable started and record its task.
        Never built on `_proceed`, which takes the lock itself."""
        with self._lock:
            post = slot.post
            if slot.abandoned or post is None:
                return False
            post.started, post.task = True, task
            return True

    def _wait(self, work: _Work, slot: _Slot) -> _Done | _Interrupted:
        name, timeout = work.tool.name, work.tool.timeout_s
        if timeout is None and self._stop_at is None:  # nothing else bounds the wait
            timeout = self._wait_s
        until = None if timeout is None else self._clock() + timeout
        while True:
            pause = self._tick
            if until is not None:
                pause = max(0.0, min(pause, until - self._clock()))
            if slot.filled.wait(pause):
                return self._delivered(work, slot)
            ended = self._ended()
            if ended is None and until is not None and self._clock() >= until:
                ended = "timeout"
            if ended is None:
                continue
            if not self._abandon(slot):  # it finished just now: its answer stands
                return self._delivered(work, slot)
            if ended == "cancelled":
                return _Interrupted("cancelled", True, f"{name} was cancelled")
            if ended == "deadline":
                return _Interrupted("timeout", True, f"{name} timed out at the run's deadline")
            return _Interrupted("timeout", True, f"{name} timed out after {timeout:g} s")

    @staticmethod
    def _delivered(work: _Work, slot: _Slot) -> _Done:
        if slot.done is not None:
            return slot.done
        return work.failed("tool_error", f"{work.tool.name} failed (internal error)", slot.fault)
