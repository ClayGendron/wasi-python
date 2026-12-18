"""A `Session`: one program kept alive across turns at the front door.

The front door opens the session, runs each turn and ends it. Python keeps the session's phase,
its clocks for the idle and lifetime bounds, and the caller's mounts, host and tools, which
`_drive` answers turn by turn; `run_async` holds no worker thread across an await.
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import dataclasses
import enum
import os
import threading
import weakref
from collections.abc import Callable, Iterable, Mapping
from pathlib import Path
from typing import TYPE_CHECKING, Any, Literal

from wasiverse import _artifacts, _door_tools, _drive, _run, _validate
from wasiverse._process import process, translate_native_error
from wasiverse._types import (
    _UNSET,
    DEFAULT_SESSION_IDLE_S,
    DEFAULT_SESSION_LIFETIME_S,
    DEFAULT_SESSION_SHUTDOWN_S,
    Completed,
    DeterminismConfig,
    Grant,
    Mount,
    NotSupported,
    OutputChunk,
    OutputFeed,
    SessionEnded,
    _check_positive_float,
    _check_positive_int,
    _check_text,
)

if TYPE_CHECKING:
    from wasiverse._snapshot import Snapshot
    from wasiverse.tools import Tool, ToolCall


class _SessionPhase(enum.Enum):
    OPENING = "opening"
    OPEN = "open"
    TURN = "turn"
    STOPPING = "stopping"
    ENDED = "ended"


_TRANSITIONS: dict[_SessionPhase, frozenset[_SessionPhase]] = {
    _SessionPhase.OPENING: frozenset({_SessionPhase.OPEN, _SessionPhase.ENDED}),
    _SessionPhase.OPEN: frozenset(
        {_SessionPhase.TURN, _SessionPhase.STOPPING, _SessionPhase.ENDED}
    ),
    _SessionPhase.TURN: frozenset(
        {_SessionPhase.OPEN, _SessionPhase.STOPPING, _SessionPhase.ENDED}
    ),
    _SessionPhase.STOPPING: frozenset({_SessionPhase.ENDED}),
    _SessionPhase.ENDED: frozenset({_SessionPhase.ENDED}),
}


def _finalize_door_session(owner_pid: int, native: Any) -> None:
    """Close a session the caller dropped unclosed; a forked child lets its copy go unrun."""
    try:
        if os.getpid() != owner_pid:
            native.forget()
        else:
            native.close()
    except Exception:
        pass


@dataclasses.dataclass(frozen=True)
class _DoorRoot:
    """A session's private root that the front door made; it goes with the native session."""

    path: Path

    def cleanup(self) -> None:
        return None


def _noop() -> None:
    return None


class _TurnCancel(threading.Event):
    """Per-turn cancel event triggered by either `Session.close()` or the caller's `cancel`."""

    def __init__(self, user: threading.Event | None) -> None:
        super().__init__()
        self._user = user

    def is_set(self) -> bool:
        return super().is_set() or (self._user is not None and self._user.is_set())

    def wait(self, timeout: float | None = None) -> bool:
        if self.is_set():
            return True
        if self._user is None:
            return super().wait(timeout)
        if timeout is None:
            while not self.is_set():
                super().wait(0.01)
            return True
        return super().wait(timeout) or self._user.is_set()


def _session_bounds(p: Mapping[str, Any]) -> tuple[float | None, float | None, float]:
    """The session's idle, lifetime and shutdown bounds: each one given, checked, or its
    built-in value."""
    eff_idle = (
        DEFAULT_SESSION_IDLE_S
        if p["idle_s"] is _UNSET
        else _check_positive_float("idle_s", p["idle_s"])
    )
    eff_life = (
        DEFAULT_SESSION_LIFETIME_S
        if p["lifetime_s"] is _UNSET
        else _check_positive_float("lifetime_s", p["lifetime_s"])
    )
    eff_shut = (
        DEFAULT_SESSION_SHUTDOWN_S
        if p["shutdown_s"] is _UNSET
        else _check_positive_float("shutdown_s", p["shutdown_s"], allow_none=False, allow_zero=True)
    )
    assert eff_shut is not None
    return eff_idle, eff_life, eff_shut


class Session:
    """A sandboxed program kept alive across turns, with no stack held between them.

    `program` names a catalogue program whose manifest entry says it has sessions."""

    def __init__(
        self,
        program: str,
        *,
        root: str | os.PathLike[str] | bool | None = False,
        grants: Iterable[Grant] = (),
        mounts: Iterable[Mount] = (),
        import_path: Iterable[str] = (),
        local_imports: bool = False,
        env: Mapping[str, str] | None = None,
        cwd: str | None = None,
        host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
        snapshot: Snapshot | None = None,
        fuel: int | None = None,
        deadline_s: float | None = _UNSET,
        memory_bytes: int | None = _UNSET,
        output_bytes: int | None = _UNSET,
        max_file_calls: int | None = _UNSET,
        tools: Iterable[Tool | Callable[..., Any]] | None = None,
        gate: Callable[[ToolCall], Any] | None = None,
        max_tool_calls: int | None = _UNSET,
        max_host_request_bytes: int | None = _UNSET,
        max_tool_request_bytes: int | None = _UNSET,
        max_open_files: int | None = _UNSET,
        idle_s: float | None = _UNSET,
        lifetime_s: float | None = _UNSET,
        shutdown_s: float = _UNSET,
        results: bool = False,
        figures: bool = False,
        determinism: DeterminismConfig | None = None,
    ) -> None:
        params = dict(locals())
        params.pop("self")
        self._init_from_params(_run.call_params(params))

    def _init_fields(self) -> None:
        """The session's state before it opens."""
        self._owner_pid = os.getpid()
        self._tools: tuple[Tool, ...] | None = None
        self._results_mode: str | None = None
        self._lock = threading.Lock()
        self._phase = _SessionPhase.OPENING
        self._turn_done = threading.Event()
        self._turn_done.set()
        self._closed_event = threading.Event()
        self._close_requested = False
        self._ended_reason: str | None = None
        self._shutdown_outcome: str | None = None
        self._native: Any = None
        self._private_root: _DoorRoot | None = None
        self._root_finalizer: weakref.finalize[Any, Any] | None = None
        self._tool_bounded: Any = None
        self._tool_loop: Any = None
        self._had_completed_turn: bool = False
        self._turn_thread_id: int | None = None
        self._active_turn_cancel: _TurnCancel | None = None

    def _init_from_params(self, p: Mapping[str, Any]) -> None:
        self._init_fields()
        self._argv0 = _validate._check_program(p["program"], entry="Session")
        entry = _artifacts.session_program(self._argv0)
        self._program = str(entry["name"])
        python = self._program == "python"
        self._local_imports = _validate._check_local_imports(
            p["local_imports"], python=python, argv=()
        )
        checked_root = _validate._check_root(p["root"])
        checked_grants = _validate._check_grants(p["grants"], reserve_stdlib=python)
        checked_mounts = _validate._check_mounts(
            p["mounts"], checked_grants, checked_root, reserve_stdlib=python
        )
        checked_import_path = _validate._check_import_path(
            p["import_path"], checked_grants, checked_mounts, root=checked_root
        )
        checked_env = _validate._check_env(p["env"])
        self._cwd = _validate._check_cwd(
            p["cwd"],
            checked_env,
            checked_grants,
            checked_mounts,
            checked_root,
            reserve_stdlib=python,
        )
        host = _validate._check_sync_host(p["host"])
        checked_tools, checked_gate = _validate._check_tools(p["tools"], p["gate"], host)
        results_mode = _validate._check_results(p["results"], p["figures"], host, ())
        if not python:
            _run.refuse_what_python_alone_has(
                self._argv0,
                entry="session",
                import_path=checked_import_path,
                results_mode=results_mode,
                snapshot=p["snapshot"],
            )
        cl = _validate._check_limits(p)
        eff_idle, eff_life, eff_shut = _session_bounds(p)
        self._tools, self._gate = checked_tools, checked_gate
        self._results_mode = results_mode
        self._open_at_front_door(
            _run.Layout(checked_root, checked_grants, checked_mounts),
            (eff_idle, eff_life, eff_shut),
            p,
            env=checked_env,
            host=host,
            import_path=checked_import_path,
            cl=cl,
        )

    def _open_at_front_door(
        self,
        layout: _run.Layout,
        bounds: tuple[float | None, float | None, float],
        p: Mapping[str, Any],
        *,
        env: dict[str, str],
        host: Callable[[bytes], bytes | bytearray | memoryview] | None,
        import_path: tuple[str, ...],
        cl: _validate._CheckedLimits,
    ) -> None:
        """Open the session at the front door, which finds the program's files, lays out its
        folders and starts it. Only the caller's mounts and callbacks stay in Python."""
        from wasiverse._snapshot import Snapshot

        snapshot = p["snapshot"]
        determinism = p["determinism"]

        if not isinstance(snapshot, (bool, Snapshot)):
            raise TypeError(f"snapshot must be bool or Snapshot, not {type(snapshot).__name__}")
        idle, life, shut = bounds
        opts = _run.options(
            layout=layout,
            env=env,
            cwd=self._cwd,
            stdin=b"",
            host=host is not None,
            on_output=None,
            output_keep="head",
            limits=cl,
            determinism=determinism,
            import_path=import_path,
            local_imports=self._local_imports,
            snapshot=snapshot._native if isinstance(snapshot, Snapshot) else None,
            tools=self._tools,
            results_mode=self._results_mode,
        )
        opts.update(idle_s=idle, lifetime_s=life, shutdown_s=shut)
        if self._tools is not None:
            from wasiverse import _tool_host

            self._tool_bounded = _door_tools.make_bounded(cancel=None, deadline_s=cl.deadline_s)
            self._tool_loop = _tool_host._ToolLoop(loop=None, count=process().adjust_tool_threads)
        dispatcher = _run.dispatcher(layout.mounts, cl)
        door = _run.front_door(p, determinism, None)

        def serve(req: dict[str, Any]) -> dict[str, Any]:
            return dispatcher.handle_sync(0, req)

        self._dispatcher = dispatcher
        self._raw_host = host
        self._default_fuel = cl.fuel
        self._default_deadline = cl.deadline_s
        self._default_output = cl.output_bytes
        self._idle_s = idle
        self._lifetime_s = life
        self._parent_sha = snapshot.origin.image_sha256 if isinstance(snapshot, Snapshot) else None
        try:
            self._native = _run.open_session(door, self._argv0, opts, serve)
        except BaseException:
            self._finish_ended_locked("open failed", "skipped")
            raise
        root = self._native.private_root()
        self._private_root = None if root is None else _DoorRoot(Path(root))
        self._opened_at = process().clock()
        self._last_activity = self._opened_at
        self._root_finalizer = weakref.finalize(
            self, _finalize_door_session, self._owner_pid, self._native
        )
        self._transition(_SessionPhase.OPEN)
        process().register_session(self)

    def _close_native(self, native: Any) -> None:
        """Close the native session, running the program's own shutdown."""
        native.close()

    def _transition(self, target: _SessionPhase) -> None:
        allowed = _TRANSITIONS[self._phase]
        if target not in allowed:
            raise SessionEnded(f"invalid session transition {self._phase.value} -> {target.value}")
        self._phase = target

    def _check_clock_bounds_locked(self, now: float) -> str | None:
        if self._ended_reason is not None:
            return self._ended_reason
        if self._lifetime_s is not None and (now - self._opened_at) >= self._lifetime_s:
            return "lifetime"
        if self._idle_s is not None and (now - self._last_activity) >= self._idle_s:
            return "idle"
        return None

    def _reap_if_expired(self, now: float) -> bool:
        with self._lock:
            if self._phase != _SessionPhase.OPEN:
                return False
            reason = self._check_clock_bounds_locked(now)
            if reason is None:
                return False
            self._transition(_SessionPhase.STOPPING)
            self._ended_reason = reason
            native = self._native
        if native is not None:
            try:
                self._close_native(native)
            except Exception:
                pass
        with self._lock:
            self._finish_ended_locked(reason, "skipped")
        return True

    def _finish_ended_locked(self, reason: str, outcome: str | None) -> None:
        if self._ended_reason is None:
            self._ended_reason = reason
        if self._shutdown_outcome is None and outcome is not None:
            self._shutdown_outcome = outcome
        self._phase = _SessionPhase.ENDED
        self._native = None
        if self._tool_loop is not None:
            self._tool_loop.close()
            self._tool_loop = None
        if self._root_finalizer is not None:
            self._root_finalizer.detach()
            self._root_finalizer = None
        if self._private_root is not None:
            self._private_root.cleanup()
            self._private_root = None
        self._closed_event.set()
        process().unregister_session(self)

    def _claim_turn_slot(
        self,
        *,
        require_completed_turn: bool = False,
        turn_cancel: _TurnCancel | None = None,
    ) -> Any:
        now = process().clock()
        with self._lock:
            if self._phase == _SessionPhase.TURN:
                raise RuntimeError("a turn is already running in this session")
            if self._phase != _SessionPhase.OPEN:
                raise SessionEnded(self._ended_reason or f"session is {self._phase.value}")
            expired = self._check_clock_bounds_locked(now)
            if expired is not None:
                native_exp = self._native
                self._transition(_SessionPhase.STOPPING)
            else:
                if require_completed_turn and not self._had_completed_turn:
                    raise RuntimeError("snapshot() requires a turn that returned")
                native = self._native
                self._transition(_SessionPhase.TURN)
                self._turn_done.clear()
                self._turn_thread_id = threading.get_ident()
                self._active_turn_cancel = turn_cancel
        if expired is not None:
            if native_exp is not None:
                self._close_native(native_exp)
            with self._lock:
                self._finish_ended_locked(expired, "skipped")
            raise SessionEnded(expired)
        return native

    def _release_turn_slot(self, native: Any, ended_now: str | None, shut_out: str | None) -> None:
        need_close = False
        with self._lock:
            self._turn_thread_id = None
            self._active_turn_cancel = None
            if self._phase == _SessionPhase.ENDED:
                return
            if ended_now is not None:
                reason = (
                    "closed" if self._close_requested and ended_now == "cancelled" else ended_now
                )
                self._finish_ended_locked(reason, shut_out)
                return
            if self._close_requested:
                self._transition(_SessionPhase.STOPPING)
                need_close = True
            else:
                self._last_activity = process().clock()
                self._transition(_SessionPhase.OPEN)
        if need_close:
            outcome: str | None = "skipped"
            try:
                self._close_native(native)
                outcome = native.shutdown_outcome() or "finished"
            except Exception:
                outcome = "skipped"
            with self._lock:
                self._finish_ended_locked("closed", outcome)

    @property
    def ended(self) -> str | None:
        with self._lock:
            if self._ended_reason is not None:
                return self._ended_reason
            if self._native is not None:
                val: str | None = self._native.ended()
                return val
            return None

    @property
    def shutdown_outcome(self) -> str | None:
        with self._lock:
            if self._shutdown_outcome is not None:
                return self._shutdown_outcome
            if self._native is not None:
                val: str | None = self._native.shutdown_outcome()
                return val
            return None

    def __enter__(self) -> Session:
        return self

    def __exit__(self, *exc: object) -> None:
        self.close()

    def snapshot(self) -> Snapshot:
        """Keep this live session's memory as a `Snapshot`, between turns."""
        from wasiverse._snapshot import Snapshot

        if not _artifacts.has_snapshots(self._argv0):
            raise NotSupported(
                f"{self._argv0!r} has no snapshots, so its session cannot be snapshotted; "
                "programs with snapshots: "
                f"{', '.join(_artifacts.programs_with('supports_snapshots'))}"
            )
        native = self._claim_turn_slot(require_completed_turn=True)
        try:
            return Snapshot(native.snapshot())
        except BaseException as exc:
            raise translate_native_error(exc) from None
        finally:
            self._release_turn_slot(native, native.ended(), native.shutdown_outcome())
            self._turn_done.set()

    def _resolve_turn_limits(
        self, fuel: int | None, deadline_s: float | None, output_bytes: int | None
    ) -> tuple[int | None, float | None, int | None]:
        eff_fuel = (
            self._default_fuel
            if fuel is _UNSET
            else _check_positive_int("fuel", fuel, allow_zero=True)
        )
        eff_deadline = (
            self._default_deadline
            if deadline_s is _UNSET
            else _check_positive_float("deadline_s", deadline_s)
        )
        eff_out = (
            self._default_output
            if output_bytes is _UNSET
            else _check_positive_int("output_bytes", output_bytes, allow_zero=True)
        )
        return eff_fuel, eff_deadline, eff_out

    def _validate_turn_args(
        self,
        *,
        code: str,
        fuel: int | None,
        deadline_s: float | None,
        output_bytes: int | None,
        stdin: bytes | bytearray | memoryview | None,
        on_output: Callable[[OutputChunk], object] | None,
        output_keep: Literal["head", "tail"],
        cancel: threading.Event | None,
        asynchronous: bool,
    ) -> tuple[
        bytes,
        bytes,
        Callable[[OutputChunk], object] | None,
        Literal["head", "tail"],
        int | None,
        float | None,
        int | None,
    ]:
        if cancel is not None and not isinstance(cancel, threading.Event):
            raise TypeError(f"cancel must be threading.Event or None, not {type(cancel).__name__}")
        checked_code = _check_text("code", code).encode("utf-8")
        checked_stdin = _validate._check_stdin(stdin)
        checked_on_output = _validate._check_on_output(on_output, asynchronous=asynchronous)
        checked_keep = _validate._check_output_keep(output_keep)
        eff_fuel, eff_deadline, eff_out = self._resolve_turn_limits(fuel, deadline_s, output_bytes)
        return (
            checked_code,
            checked_stdin,
            checked_on_output,
            checked_keep,
            eff_fuel,
            eff_deadline,
            eff_out,
        )

    def _abort_turn_state(self, native: Any, default_reason: str) -> None:
        with self._lock:
            self._turn_thread_id = None
            self._active_turn_cancel = None
            reason = "closed" if self._close_requested else default_reason
        try:
            native.close()
        except Exception:
            pass
        with self._lock:
            self._finish_ended_locked(reason, "skipped")

    def _door_turn(
        self,
        code: str,
        fuel: int | None,
        deadline_s: float | None,
        output_bytes: int | None,
        stdin: bytes | bytearray | memoryview | None,
        on_output: Callable[[OutputChunk], object] | None,
        output_keep: Literal["head", "tail"],
        cancel: threading.Event | None,
        asynchronous: bool,
    ) -> tuple[Any, _drive.Answers, _TurnCancel, OutputFeed | None]:
        """Check a turn's arguments, take the session's turn and begin it at the front door. The
        session's tools answer the turn's calls within the turn's bounds."""
        checked_code, checked_stdin, checked_on_output, keep, eff_fuel, eff_deadline, eff_out = (
            self._validate_turn_args(
                code=code,
                fuel=fuel,
                deadline_s=deadline_s,
                output_bytes=output_bytes,
                stdin=stdin,
                on_output=on_output,
                output_keep=output_keep,
                cancel=cancel,
                asynchronous=asynchronous,
            )
        )
        if self._lifetime_s is not None:
            rem_life = max(0.001, (self._opened_at + self._lifetime_s) - process().clock())
            eff_deadline = rem_life if eff_deadline is None else min(eff_deadline, rem_life)
        turn_cancel = _TurnCancel(cancel)
        native = self._claim_turn_slot(turn_cancel=turn_cancel)
        self._dispatcher.recorder.reset_turn()
        feed = checked_on_output if isinstance(checked_on_output, OutputFeed) else None
        opts = {
            "stdin": checked_stdin,
            "fuel": eff_fuel,
            "deadline_s": eff_deadline,
            "output_bytes": eff_out,
            "output_keep": keep,
            "stream": checked_on_output is not None,
        }
        try:
            if feed is not None:
                feed._claim()
            native.start(checked_code.decode("utf-8"), opts)
        except BaseException as exc:
            if feed is not None:
                feed._end()
            self._release_turn_slot(native, native.ended(), native.shutdown_outcome())
            self._turn_done.set()
            raise translate_native_error(exc) from None
        tools = None
        if self._tools is not None:
            tools = _door_tools.DoorTools(
                self._tools,
                self._gate,
                cancel=turn_cancel,
                deadline_s=eff_deadline,
                loop=asyncio.get_running_loop() if asynchronous else None,
                shared_bounded=self._tool_bounded,
                shared_tool_loop=self._tool_loop,
            )
        answers = _drive.Answers(
            dispatcher=self._dispatcher,
            host=self._raw_host,
            on_output=checked_on_output,
            tools=tools,
        )
        return native, answers, turn_cancel, feed

    def _door_abort(
        self, turn: tuple[Any, _drive.Answers, _TurnCancel, OutputFeed | None], reason: str
    ) -> None:
        native, answers, _, feed = turn
        answers.close()
        if feed is not None:
            feed._end()
        self._abort_turn_state(native, reason)
        self._turn_done.set()

    def _door_finish(
        self,
        turn: tuple[Any, _drive.Answers, _TurnCancel, OutputFeed | None],
        drive: Callable[[], dict[str, Any]],
    ) -> Completed:
        """Drive the turn to its end and give the session back for the next turn. A session the
        front door ended keeps the front door's reason, such as the line of a program that could
        not enter its working folder before the first turn ran."""
        native, answers, _, feed = turn
        try:
            out = drive()
        except BaseException as exc:
            self._door_abort(turn, exc.reason if isinstance(exc, SessionEnded) else "error")
            raise
        answers.close()
        if feed is not None:
            feed._end()
        ended_now = native.ended()
        if ended_now is None:
            self._had_completed_turn = True
        self._release_turn_slot(native, ended_now, native.shutdown_outcome())
        self._turn_done.set()
        return _run.completed(out, answers.dispatcher)

    def run(
        self,
        code: str,
        *,
        fuel: int | None = _UNSET,
        deadline_s: float | None = _UNSET,
        output_bytes: int | None = _UNSET,
        cancel: threading.Event | None = None,
        stdin: bytes | bytearray | memoryview | None = None,
        on_output: Callable[[OutputChunk], object] | None = None,
        output_keep: Literal["head", "tail"] = "head",
    ) -> Completed:
        """Execute one turn synchronously in this persistent session."""
        if cancel is not None and not isinstance(cancel, threading.Event):
            raise TypeError(f"cancel must be threading.Event or None, not {type(cancel).__name__}")
        if cancel is not None and cancel.is_set():
            self._validate_turn_args(
                code=code,
                fuel=fuel,
                deadline_s=deadline_s,
                output_bytes=output_bytes,
                stdin=stdin,
                on_output=on_output,
                output_keep=output_keep,
                cancel=cancel,
                asynchronous=False,
            )
            native = self._claim_turn_slot()
            self._release_turn_slot(native, native.ended(), native.shutdown_outcome())
            self._turn_done.set()
            return Completed(
                exit_code=None,
                stdout=b"",
                stderr=b"",
                trapped="cancelled",
                fuel_used=None,
                image_sha256=self._parent_sha,
            )
        turn = self._door_turn(
            code, fuel, deadline_s, output_bytes, stdin, on_output, output_keep, cancel, False
        )
        return self._door_finish(turn, lambda: _drive.drive_sync(*turn[:2], cancel=turn[2]))

    async def run_async(
        self,
        code: str,
        *,
        fuel: int | None = _UNSET,
        deadline_s: float | None = _UNSET,
        output_bytes: int | None = _UNSET,
        executor: concurrent.futures.Executor | None = None,
        stdin: bytes | bytearray | memoryview | None = None,
        on_output: Callable[[OutputChunk], object] | None = None,
        output_keep: Literal["head", "tail"] = "head",
    ) -> Completed:
        """Execute one session turn asynchronously without holding worker threads across awaits."""
        loop = asyncio.get_running_loop()
        self._validate_turn_args(
            code=code,
            fuel=fuel,
            deadline_s=deadline_s,
            output_bytes=output_bytes,
            stdin=stdin,
            on_output=on_output,
            output_keep=output_keep,
            cancel=None,
            asynchronous=True,
        )
        if executor is not None:
            await loop.run_in_executor(executor, _noop)
        turn = self._door_turn(
            code, fuel, deadline_s, output_bytes, stdin, on_output, output_keep, None, True
        )
        try:
            out = await _drive.drive_async(*turn[:2], executor=executor)
        except BaseException:
            self._door_abort(turn, "cancelled")
            raise
        return self._door_finish(turn, lambda: out)

    def close(self) -> None:
        """Close cleanly; if a turn is active, cancel it and wait before releasing grants/root."""
        if os.getpid() != self._owner_pid:
            if self._root_finalizer is not None:
                self._root_finalizer.detach()
                self._root_finalizer = None
            self._ended_reason = self._ended_reason or "closed"
            self._shutdown_outcome = self._shutdown_outcome or "skipped"
            self._phase = _SessionPhase.ENDED
            if self._native is not None:
                self._native.forget()
            self._native = None
            self._private_root = None
            self._closed_event.set()
            return
        while True:
            with self._lock:
                if self._phase == _SessionPhase.ENDED:
                    return
                if self._phase == _SessionPhase.STOPPING:
                    wait_closed = self._closed_event
                    wait_turn = None
                    cancel_h = None
                    active_cancel = None
                    same_thread = False
                    native = None
                elif self._phase == _SessionPhase.TURN:
                    self._close_requested = True
                    cancel_h = self._native
                    active_cancel = self._active_turn_cancel
                    same_thread = self._turn_thread_id == threading.get_ident()
                    wait_turn = self._turn_done
                    wait_closed = None
                    native = None
                else:
                    self._transition(_SessionPhase.STOPPING)
                    native = self._native
                    cancel_h = None
                    active_cancel = None
                    same_thread = False
                    wait_turn = None
                    wait_closed = None
            if wait_closed is not None:
                wait_closed.wait()
                return
            if wait_turn is not None:
                if active_cancel is not None:
                    active_cancel.set()
                if cancel_h is not None:
                    cancel_h.cancel()
                if same_thread:
                    return
                wait_turn.wait()
                continue
            outcome: str | None = "skipped"
            if native is not None:
                try:
                    self._close_native(native)
                    outcome = native.shutdown_outcome() or "finished"
                except Exception:
                    outcome = "skipped"
            with self._lock:
                self._finish_ended_locked("closed", outcome)
            return


def open_session(
    program: str,
    *,
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount] = (),
    import_path: Iterable[str] = (),
    local_imports: bool = False,
    env: Mapping[str, str] | None = None,
    cwd: str | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    snapshot: Snapshot | None = None,
    fuel: int | None = None,
    deadline_s: float | None = _UNSET,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    max_file_calls: int | None = _UNSET,
    tools: Iterable[Tool | Callable[..., Any]] | None = None,
    gate: Callable[[ToolCall], Any] | None = None,
    max_tool_calls: int | None = _UNSET,
    max_host_request_bytes: int | None = _UNSET,
    max_tool_request_bytes: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
    idle_s: float | None = _UNSET,
    lifetime_s: float | None = _UNSET,
    shutdown_s: float = _UNSET,
    results: bool = False,
    figures: bool = False,
    determinism: DeterminismConfig | None = None,
) -> Session:
    """Open a session of the catalogue program `program`: one interpreter kept alive across
    turns. It works with `with`, which closes it."""
    return Session(
        program,
        root=root,
        grants=grants,
        mounts=mounts,
        import_path=import_path,
        local_imports=local_imports,
        env=env,
        cwd=cwd,
        host=host,
        snapshot=snapshot,
        fuel=fuel,
        deadline_s=deadline_s,
        memory_bytes=memory_bytes,
        output_bytes=output_bytes,
        max_file_calls=max_file_calls,
        tools=tools,
        gate=gate,
        max_tool_calls=max_tool_calls,
        max_host_request_bytes=max_host_request_bytes,
        max_tool_request_bytes=max_tool_request_bytes,
        max_open_files=max_open_files,
        idle_s=idle_s,
        lifetime_s=lifetime_s,
        shutdown_s=shutdown_s,
        results=results,
        figures=figures,
        determinism=determinism,
    )
