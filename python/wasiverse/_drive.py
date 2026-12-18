"""The loop that steps a run of the front door, synchronously or on an event loop.

The front door runs the program with Python's lock released and answers what it can alone. It
hands this loop only what needs the caller's code: a raw request for the `host=` callback, a file
operation under a mount the caller serves, a tool call for the caller's gate and tool, and output
as it is written for `on_output`.
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import signal
import threading
import warnings
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from wasiverse import _mounts
from wasiverse._process import process, translate_native_error
from wasiverse._types import OutputChunk

if TYPE_CHECKING:
    from wasiverse._door_tools import DoorTools

_CANCEL_POLL_S = 0.01


class Answers:
    """The caller's code a run's events are answered with."""

    def __init__(
        self,
        *,
        dispatcher: _mounts._MountDispatcher,
        host: Callable[[bytes], bytes | bytearray | memoryview] | None,
        on_output: Callable[[OutputChunk], object] | None,
        tools: DoorTools | None = None,
    ) -> None:
        self.dispatcher = dispatcher
        self._host = host
        self._on_output = on_output
        self.tools = tools

    def close(self) -> None:
        """Stop the call's tools waiting. Never raises."""
        if self.tools is not None:
            self.tools.close()

    def raw(self, request: bytes) -> bytes | None:
        """The bytes the program reads back, or `None` when the callback fails or gives none."""
        if self._host is None:
            return None
        try:
            ans = self._host(request)
        except Exception:
            return None
        return bytes(ans) if isinstance(ans, (bytes, bytearray, memoryview)) else None

    def output(self, event: dict[str, Any]) -> None:
        """Deliver one piece of output; a callback that raises gets no more of it."""
        cb = self._on_output
        if cb is None:
            return
        chunk = OutputChunk(str(event["stream"]), bytes(event["data"]), cut=bool(event["cut"]))
        try:
            cb(chunk)
        except Exception as e:
            self._on_output = None
            warnings.warn(
                f"on_output raised {type(e).__name__}: {e}; remaining output will not be delivered",
                RuntimeWarning,
                stacklevel=2,
            )


def _start_cancel_bridge(
    cancel: threading.Event | None, run: Any
) -> tuple[threading.Event, threading.Thread | None]:
    """Cancel the run when the caller's event is set, from a watcher thread."""
    done = threading.Event()
    if cancel is None:
        return done, None
    if cancel.is_set():
        run.cancel()
        return done, None

    def _watch() -> None:
        while not done.is_set():
            if cancel.wait(_CANCEL_POLL_S):
                run.cancel()
                return

    t = threading.Thread(target=_watch, name="wasiverse-cancel-bridge", daemon=True)
    t.start()
    return done, t


def drive_sync(run: Any, answers: Answers, *, cancel: threading.Event | None) -> dict[str, Any]:
    """Step `run` to its end on this thread. Ctrl-C and the caller's `cancel` stop the program,
    and Ctrl-C is raised again once it has stopped."""
    done_ev, watcher = _start_cancel_bridge(cancel, run)
    interrupted = False
    prev_sigint: Any = None
    in_main = threading.current_thread() is threading.main_thread()
    if in_main:
        prev_sigint = signal.getsignal(signal.SIGINT)

        def _on_sigint(_signum: int, _frame: Any) -> None:
            nonlocal interrupted
            interrupted = True
            run.cancel()

        signal.signal(signal.SIGINT, _on_sigint)
    try:
        while True:
            try:
                event: dict[str, Any] = run.step()
            except BaseException as exc:
                raise translate_native_error(exc) from None
            kind = event["kind"]
            if kind == "done":
                if interrupted:
                    raise KeyboardInterrupt
                output: dict[str, Any] = event["output"]
                return output
            if kind == "output":
                answers.output(event)
            elif kind == "raw":
                run.answer_raw(answers.raw(bytes(event["request"])))
            elif kind == "fs":
                run.answer_file(answers.dispatcher.handle_sync(0, event["request"]))
            elif kind == "tool" and answers.tools is not None:
                answers.tools.answer_sync(run, event)
    finally:
        done_ev.set()
        if watcher is not None:
            watcher.join(timeout=1.0)
        if in_main and prev_sigint is not None:
            signal.signal(signal.SIGINT, prev_sigint)


async def drain(in_flight: asyncio.Future[Any], cancel: Callable[[], None] | None) -> None:
    """Wait until the work in flight on the executor ends, resisting repeated cancellation.

    With `cancel`, the program is asked to stop first; without it (a compile, which cannot be
    stopped) the wait alone keeps the work from outliving the cancelled call. An error the work
    raises meanwhile is dropped, since the caller raises the cancellation again.
    """
    if cancel is not None:
        cancel()
    while not in_flight.done():
        try:
            await asyncio.shield(in_flight)
        except asyncio.CancelledError:
            if cancel is not None:
                cancel()
        except BaseException:
            break


async def drive_async(
    run: Any, answers: Answers, *, executor: concurrent.futures.Executor | None
) -> dict[str, Any]:
    """Step `run` to its end, each step on the executor and each answer on the loop. A cancelled
    task stops the program and waits for the step in flight before it raises."""
    loop = asyncio.get_running_loop()
    pool = executor if executor is not None else process().get_executor()
    while True:
        in_flight: asyncio.Future[dict[str, Any]] = loop.run_in_executor(pool, run.step)
        try:
            event = await asyncio.shield(in_flight)
        except asyncio.CancelledError:
            await drain(in_flight, run.cancel)
            raise
        except BaseException as exc:
            raise translate_native_error(exc) from None
        kind = event["kind"]
        if kind == "done":
            output: dict[str, Any] = event["output"]
            return output
        if kind == "output":
            answers.output(event)
        elif kind == "raw":
            run.answer_raw(answers.raw(bytes(event["request"])))
        elif kind == "fs":
            try:
                reply = await answers.dispatcher.handle_async(0, event["request"])
            except asyncio.CancelledError:
                run.cancel()
                raise
            run.answer_file(reply)
        elif kind == "tool" and answers.tools is not None:
            try:
                await answers.tools.answer_async(run, event)
            except asyncio.CancelledError:
                run.cancel()
                raise
