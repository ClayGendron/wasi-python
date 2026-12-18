"""Core sync/async execution engine driving `wasiverse._native` step machines.

Implements `run`, `run_async`, `run_wasm`, `run_wasm_async` and `stats` with full argument
checking, host-door routing (`host=` / `tools=` / `results=` / `figures=`), streaming
`OutputChunk` / `OutputFeed` delivery, `cancel` / `Ctrl-C` / `asyncio.CancelledError` draining,
and virtual mount dispatch (`Mount` / `HandleMount`).
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import contextlib
import os
import secrets
import shutil
import signal
import tempfile
import threading
import time
import warnings
from collections.abc import Callable, Iterable, Iterator, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING, Any, Literal

from wasiverse import _artifacts, _mounts, _results
from wasiverse._process import process, translate_native_error
from wasiverse._types import (
    _UNSET,
    MAX_MEMORY_BYTES,
    Artifacts,
    ArtifactsMissing,
    Completed,
    DeterminismConfig,
    Display,
    FileRecord,
    Grant,
    HandleMount,
    Mount,
    OutputChunk,
    OutputFeed,
)
from wasiverse._validate import (
    ZIP_GUEST as ZIP_GUEST,
)
from wasiverse._validate import (
    _check_argv as _check_argv,
)
from wasiverse._validate import (
    _check_cwd as _check_cwd,
)
from wasiverse._validate import (
    _check_env as _check_env,
)
from wasiverse._validate import (
    _check_grants as _check_grants,
)
from wasiverse._validate import (
    _check_guest_path as _check_guest_path,
)
from wasiverse._validate import (
    _check_host_path as _check_host_path,
)
from wasiverse._validate import (
    _check_import_path as _check_import_path,
)
from wasiverse._validate import (
    _check_limits as _check_limits,
)
from wasiverse._validate import (
    _check_local_imports as _check_local_imports,
)
from wasiverse._validate import (
    _check_mounts as _check_mounts,
)
from wasiverse._validate import (
    _check_on_output as _check_on_output,
)
from wasiverse._validate import (
    _check_output_keep as _check_output_keep,
)
from wasiverse._validate import (
    _check_program as _check_program,
)
from wasiverse._validate import (
    _check_root as _check_root,
)
from wasiverse._validate import (
    _check_stdin as _check_stdin,
)
from wasiverse._validate import (
    _check_sync_host as _check_sync_host,
)
from wasiverse._validate import (
    _check_sync_providers as _check_sync_providers,
)
from wasiverse._validate import (
    _check_tools as _check_tools,
)
from wasiverse._validate import (
    _CheckedLimits as _CheckedLimits,
)
from wasiverse._validate import (
    _claim_output_feed as _claim_output_feed,
)
from wasiverse._validate import (
    _import_path_protected_dirs as _import_path_protected_dirs,
)
from wasiverse._validate import (
    _local_flag as _local_flag,
)

if TYPE_CHECKING:
    from wasiverse._snapshot import Snapshot
    from wasiverse._tool_host import _ToolHost
    from wasiverse.tools import Tool, ToolCall, ToolRecord

ARGV0 = "/usr/local/bin/python.wasm"
MPL_DATA_INNER = "matplotlib/mpl-data.zip"
MPL_DATA_GUEST_SUFFIX = "matplotlib/mpl-data"
BASE_ENV = {"TMPDIR": "/tmp", "PYTHONTZPATH": ""}
_CANCEL_POLL_S = 0.01


def stats() -> dict[str, int]:
    """Return a snapshot of the 7 process-wide observability counters."""
    native = process().load_native()
    return dict(native.native_stats())


def _import_prelude(entries: tuple[str, ...]) -> list[str]:
    if not entries:
        return []
    plain = [str.__str__(e) for e in entries]
    line = (
        "__import__('linecache')._interactive_cache.clear() or "
        f"__import__('sys').path.extend({plain!r}) or "
        "__import__('sys').exit(__import__('_reactor').run("
        f"[{ARGV0!r}, *__import__('sys').argv[1:]], dict(__import__('os').environ)))"
    )
    return ["-c", line]


class _OutputRelay:
    """Delivers `OutputFlush` chunks to `on_output`, setting `cut=True` at the output cap."""

    def __init__(
        self,
        on_output: Callable[[OutputChunk], object] | None,
        cap: int | None,
    ) -> None:
        self._cb = on_output
        self._cap = cap
        self._written: dict[str, int] = {"stdout": 0, "stderr": 0}
        self._marked: dict[str, bool] = {"stdout": False, "stderr": False}
        self._faulted = False

    def push(self, stream: str, data: bytes) -> None:
        if self._cb is None or self._faulted:
            return
        before = self._written.get(stream, 0)
        after = before + len(data)
        self._written[stream] = after
        cap = self._cap
        if cap is None:
            if data:
                self._emit(OutputChunk(stream, data, cut=False))
            return
        room = max(0, cap - before)
        cut = after > cap and not self._marked.get(stream, False)
        if room or cut:
            if cut:
                self._marked[stream] = True
            piece = data[:room] if room < len(data) else data
            self._emit(OutputChunk(stream, piece, cut=cut))

    def _emit(self, chunk: OutputChunk) -> None:
        assert self._cb is not None
        try:
            self._cb(chunk)
        except Exception as e:
            self._faulted = True
            warnings.warn(
                f"on_output raised {type(e).__name__}: {e}; remaining output will not be delivered",
                RuntimeWarning,
                stacklevel=2,
            )


class _SignalEvent(threading.Event):
    """Cancel event that fires when either itself or an optional parent event is set."""

    def __init__(self, parent: threading.Event | None = None) -> None:
        super().__init__()
        self._parent = parent

    def is_set(self) -> bool:
        return super().is_set() or (self._parent is not None and self._parent.is_set())


@dataclass
class _DoorRouter:
    """Routes Host Door calls (`ToolCall` and `ToolCallOversize`) across raw/tool/result hosts."""

    raw_host: Callable[[bytes], bytes | bytearray | memoryview] | None
    tool_host: _ToolHost | None
    result_host: _results._ResultHost | None
    yield_oversize: bool
    initial_cap: int | None
    owns_tool_loop: bool = True
    _tool_cancel: threading.Event | None = None

    def cancel_tools(self) -> None:
        if self._tool_cancel is not None:
            self._tool_cancel.set()

    def set_stream_offsets(self, stdout_at: int, stderr_at: int) -> None:
        if self.result_host is not None:
            self.result_host.set_stream_offsets(stdout_at, stderr_at)

    def handle_oversize(self, length: int) -> bytes | None:
        if self.result_host is not None:
            return self.result_host.admit(length)
        if self.tool_host is not None:
            return self.tool_host.admit(length)
        return None

    def handle_sync(self, frame: bytes) -> bytes | None:
        if self.result_host is not None:
            return self.result_host(frame)
        if self.tool_host is not None:
            return self.tool_host(frame)
        if self.raw_host is not None:
            try:
                ans = self.raw_host(frame)
                if isinstance(ans, (bytes, bytearray, memoryview)):
                    return bytes(ans)
                return None
            except Exception:
                return None
        return None

    async def handle_async(self, frame: bytes, *, deadline_at: float | None) -> bytes | None:
        if self.result_host is not None:
            return await self.result_host.call_async(frame, deadline_at=deadline_at)
        if self.tool_host is not None:
            return await self.tool_host.call_async(frame, deadline_at=deadline_at)
        if self.raw_host is not None:
            try:
                ans = self.raw_host(frame)
                if isinstance(ans, (bytes, bytearray, memoryview)):
                    return bytes(ans)
                return None
            except Exception:
                return None
        return None

    def close(self) -> None:
        self.cancel_tools()
        if self.tool_host is None:
            return
        if self.owns_tool_loop:
            self.tool_host.close()
        else:
            self.tool_host._loop.cancel_tasks()


def _make_tool_bounded(
    *,
    cancel: threading.Event | None,
    deadline_s: float | None,
) -> Any:
    from wasiverse import _tool_host

    p = process()
    clock = p.clock
    start_time = clock()

    def _ticks() -> int:
        return int((clock() - start_time) / 0.01)

    stop_ticks = None if deadline_s is None else max(1, int(deadline_s / 0.01))
    return _tool_host._Bounded(
        tick_s=0.01,
        stop_at=stop_ticks,
        ticks=_ticks,
        cancel=cancel,
        count=p.adjust_tool_threads,
        abandoned=p.adjust_abandoned_tool_threads,
        clock=clock,
    )


def _rearm_tool_bounded(
    bounded: Any,
    *,
    cancel: threading.Event | None,
    deadline_s: float | None,
) -> None:
    clock = process().clock
    start_time = clock()

    def _ticks() -> int:
        return int((clock() - start_time) / 0.01)

    stop_ticks = None if deadline_s is None else max(1, int(deadline_s / 0.01))
    bounded.rearm(stop_ticks, cancel, ticks=_ticks)


def _build_door_router(
    *,
    raw_host: Callable[[bytes], bytes | bytearray | memoryview] | None,
    tools: tuple[Tool, ...] | None,
    gate: Callable[[ToolCall], Any] | None,
    results_mode: str | None,
    max_tool_calls: int | None,
    max_tool_request_bytes: int | None,
    max_host_request_bytes: int | None,
    output_bytes: int | None,
    cancel: threading.Event | None,
    deadline_s: float | None,
    loop: asyncio.AbstractEventLoop | None,
    on_cap_change: Callable[[int | None], None] | None = None,
    shared_bounded: Any = None,
    shared_tool_loop: Any = None,
) -> _DoorRouter:
    tool_host: _ToolHost | None = None
    result_host: _results._ResultHost | None = None
    owns_loop = True
    tool_cancel: _SignalEvent | None = None
    if tools is not None:
        from wasiverse import _tool_host

        p = process()
        tool_cancel = _SignalEvent(cancel)
        if loop is not None:
            t_loop = _tool_host._ToolLoop(loop=loop, count=p.adjust_tool_threads)
            owns_loop = True
        elif shared_tool_loop is not None:
            t_loop = shared_tool_loop
            owns_loop = False
        else:
            t_loop = _tool_host._ToolLoop(loop=None, count=p.adjust_tool_threads)
            owns_loop = True
        if shared_bounded is not None:
            _rearm_tool_bounded(shared_bounded, cancel=tool_cancel, deadline_s=deadline_s)
            bounded = shared_bounded
        else:
            bounded = _make_tool_bounded(cancel=tool_cancel, deadline_s=deadline_s)
        tool_host = _tool_host._ToolHost(
            tools,
            gate=gate,
            max_calls=max_tool_calls,
            invoke=bounded,
            tool_loop=t_loop,
            max_bytes=max_tool_request_bytes,
            on_cap_change=on_cap_change if results_mode is None else None,
        )
    if results_mode is not None:
        result_host = _results._ResultHost(tool_host, output_bytes, on_cap_change=on_cap_change)
        init_cap = result_host.current_pre_copy_cap()
        return _DoorRouter(
            None,
            tool_host,
            result_host,
            True,
            init_cap,
            owns_tool_loop=owns_loop,
            _tool_cancel=tool_cancel,
        )
    if tool_host is not None:
        return _DoorRouter(
            None,
            tool_host,
            None,
            True,
            tool_host.current_pre_copy_cap(),
            owns_tool_loop=owns_loop,
            _tool_cancel=tool_cancel,
        )
    return _DoorRouter(raw_host, None, None, False, max_host_request_bytes)


class _PrivateRoot:
    """Private 0700 temporary host root directory cleaned up after a call or session finishes."""

    def __init__(self) -> None:
        self._owner_pid = os.getpid()
        self.path = Path(tempfile.mkdtemp(prefix="wasiverse-root-"))
        try:
            os.chmod(self.path, 0o700)
        except OSError:
            pass
        (self.path / "usr" / "local" / "lib").mkdir(parents=True, exist_ok=True)
        (self.path / "tmp").mkdir(parents=True, exist_ok=True)

    def cleanup(self) -> None:
        if os.getpid() != self._owner_pid:
            return
        shutil.rmtree(self.path, ignore_errors=True)


def _configure_root_and_home(
    *,
    root: str | bool | None,
    grants: tuple[Grant, ...],
    mounts: tuple[Mount | HandleMount, ...],
    memory_bytes: int | None,
    fixed_home: str | None,
    inject_home: bool = True,
) -> tuple[list[tuple[str, str, bool]], list[dict[str, Any]], str, _PrivateRoot | None]:
    """Configure `/` and `$HOME` without mutating caller host paths before grant judging.

    Where `/tmp` is writable via `root=` or a writable `/tmp` grant (and not covered by a
    mount or read-only `/tmp` grant), `$HOME` is writable; otherwise `$HOME` is an empty
    read-only `MemFs` so `~` never falls back to `/` or touches a caller mount.
    """
    native_grants: list[tuple[str, str, bool]] = []
    inline_mounts: list[dict[str, Any]] = []
    private_root: _PrivateRoot | None = None
    guest_home = fixed_home or f"/tmp/.home-{secrets.token_hex(8)}"
    has_tmp_mount = any(m.guest == "/tmp" for m in mounts)
    tmp_grant = next((g for g in grants if g.guest == "/tmp"), None)
    writable_tmp = not has_tmp_mount and (
        tmp_grant.writable if tmp_grant is not None else (root is None or isinstance(root, str))
    )
    if root is None:
        private_root = _PrivateRoot()
        native_grants.append((str(private_root.path), "/", True))
    elif isinstance(root, str):
        native_grants.append((str(Path(root)), "/", True))
    if inject_home:
        home_cap = min(memory_bytes or 64 * 1024 * 1024, 64 * 1024 * 1024) if writable_tmp else 0
        inline_mounts.append(
            {
                "kind": "mem",
                "guest": guest_home,
                "writable": writable_tmp,
                "max_bytes": home_cap,
                "count_calls": False,
            }
        )
    return native_grants, inline_mounts, guest_home, private_root


def _prepare_filesystem_layout(
    *,
    root: str | bool | None,
    grants: tuple[Grant, ...],
    mounts: tuple[Mount | HandleMount, ...],
    python_stdlib_zip: Path | None,
    python_version_tag: str | None,
    memory_bytes: int | None,
    fixed_home: str | None = None,
    perl_stdlib_zip: Path | None = None,
    inject_home: bool = True,
) -> tuple[
    list[tuple[str, str, bool]],
    list[dict[str, Any]],
    _mounts._MountDispatcher,
    str,
    _PrivateRoot | None,
]:
    """Assemble native grants list, inline mounts, host mount dispatcher, and guest HOME."""
    native_grants, inline_mounts, guest_home, private_root = _configure_root_and_home(
        root=root,
        grants=grants,
        mounts=mounts,
        memory_bytes=memory_bytes,
        fixed_home=fixed_home,
        inject_home=inject_home,
    )
    for g in grants:
        native_grants.append((str(g.host), g.guest, g.writable))
    if python_stdlib_zip is not None and python_version_tag is not None:
        zip_name = f"python{python_version_tag}.zip"
        inline_mounts.append(
            {
                "kind": "stdlib_lib",
                "guest": ZIP_GUEST,
                "zip_name": zip_name,
                "host_zip_path": str(python_stdlib_zip),
                "count_calls": False,
            }
        )
        inline_mounts.append(
            {
                "kind": "zip_inner",
                "guest": f"{ZIP_GUEST}/{zip_name}/{MPL_DATA_GUEST_SUFFIX}",
                "host_zip_path": str(python_stdlib_zip),
                "inner_member": MPL_DATA_INNER,
                "optional": True,
                "count_calls": False,
            }
        )
    if perl_stdlib_zip is not None:
        occupied = {g.guest for g in grants} | {m.guest for m in mounts}
        if "/usr/local" not in occupied:
            inline_mounts.append(
                {
                    "kind": "zip",
                    "guest": "/usr/local",
                    "host_zip_path": str(perl_stdlib_zip),
                    "count_calls": False,
                }
            )
        if "/dev" not in occupied:
            inline_mounts.append(
                {
                    "kind": "mem",
                    "guest": "/dev",
                    "writable": False,
                    "max_bytes": 1024,
                    "files": [("null", b"")],
                    "count_calls": False,
                }
            )
    staging_limit = (
        MAX_MEMORY_BYTES if memory_bytes is None else min(memory_bytes, MAX_MEMORY_BYTES)
    )
    dispatcher = _mounts._MountDispatcher(mounts, staging_limit=staging_limit)
    inline_mounts.extend(dispatcher.native_specs)
    return native_grants, inline_mounts, dispatcher, guest_home, private_root


def _build_completed(
    out: dict[str, Any],
    *,
    dispatcher: _mounts._MountDispatcher,
    router: _DoorRouter,
    image_sha256: str | None,
) -> Completed:
    trunc: list[str] = []
    if out.get("stdout_truncated"):
        trunc.append("stdout")
    if out.get("stderr_truncated"):
        trunc.append("stderr")
    if router.result_host is not None and router.result_host.cut:
        trunc.append("displays")
    files_rec: FileRecord | None = (
        dispatcher.recorder.snapshot(native_record=out.get("file_record"))
        if dispatcher.active
        else None
    )
    tools_rec: ToolRecord | None = router.tool_host.record if router.tool_host is not None else None
    value: Display | None = router.result_host.value if router.result_host is not None else None
    displays: tuple[Display, ...] = (
        tuple(router.result_host.displays) if router.result_host is not None else ()
    )
    return Completed(
        exit_code=out["exit_code"],
        stdout=bytes(out["stdout"]),
        stderr=bytes(out["stderr"]),
        trapped=out["trapped"],
        fuel_used=out["fuel_used"],
        truncated=tuple(trunc),
        files=files_rec,
        tools=tools_rec,
        image_sha256=image_sha256,
        value=value,
        displays=displays,
    )


def _start_cancel_bridge(
    cancel: threading.Event | None,
    cancel_handle: Any,
) -> tuple[threading.Event, threading.Thread | None]:
    done = threading.Event()
    if cancel is None:
        return done, None
    if cancel.is_set():
        cancel_handle.cancel()
        return done, None

    def _watch() -> None:
        while not done.is_set():
            if cancel.wait(_CANCEL_POLL_S):
                cancel_handle.cancel()
                return

    t = threading.Thread(target=_watch, name="wasiverse-cancel-bridge", daemon=True)
    t.start()
    return done, t


def _handle_sync_step_request(
    step: dict[str, Any],
    *,
    dispatcher: _mounts._MountDispatcher,
    router: _DoorRouter,
    relay: _OutputRelay,
    cancel_handle: Any,
    deadline_at: float | None = None,
) -> dict[str, Any]:
    seq = int(step["seq"])
    req = step["request"]
    rkind = req["kind"]
    if rkind == "output_flush":
        relay.push(str(req["stream"]), bytes(req["data"]))
        return {"seq": seq, "kind": "output_flushed", "broken_pipe": False}
    if rkind == "fs":
        return dispatcher.handle_sync(seq, req)
    if rkind == "tool_call":
        router.set_stream_offsets(
            int(step.get("stdout_bytes_written", 0)),
            int(step.get("stderr_bytes_written", 0)),
        )
        ans = router.handle_sync(bytes(req["frame"]))
        return {"seq": seq, "kind": "tool_call", "response": ans}
    if rkind == "tool_call_oversize":
        router.set_stream_offsets(
            int(step.get("stdout_bytes_written", 0)),
            int(step.get("stderr_bytes_written", 0)),
        )
        ans = router.handle_oversize(int(req["length"]))
        return {"seq": seq, "kind": "tool_call", "response": ans}
    if rkind == "sleep":
        dur_s = int(req["duration_ns"]) / 1e9
        end = time.monotonic() + dur_s
        if deadline_at is not None:
            cap = deadline_at + 0.002
            if cap < end:
                end = cap
        while time.monotonic() < end and not cancel_handle.is_cancelled():
            time.sleep(min(_CANCEL_POLL_S, max(0.0, end - time.monotonic())))
        return {"seq": seq, "kind": "slept"}
    if rkind == "clock_time_get":
        ns = time.time_ns() if int(req["clock_id"]) == 0 else time.monotonic_ns()
        return {"seq": seq, "kind": "clock_time", "ns": ns}
    if rkind == "random_get":
        return {"seq": seq, "kind": "random_bytes", "data": os.urandom(int(req["length"]))}
    raise RuntimeError(f"unexpected host request kind {rkind!r}")


def _drive_step_machine_sync(
    machine: Any,
    *,
    dispatcher: _mounts._MountDispatcher,
    router: _DoorRouter,
    relay: _OutputRelay,
    cancel: threading.Event | None,
    deadline_s: float | None = None,
) -> dict[str, Any]:
    """Drive a `NativeStepMachine` or `NativeTurnStepMachine` synchronously with Ctrl-C & cancel."""
    cancel_handle = machine.cancel_handle()
    deadline_at = None if deadline_s is None else time.monotonic() + deadline_s
    done_ev, watcher = _start_cancel_bridge(cancel, cancel_handle)
    interrupted = False
    prev_sigint: Any = None
    in_main = threading.current_thread() is threading.main_thread()
    if in_main:
        prev_sigint = signal.getsignal(signal.SIGINT)

        def _on_sigint(_signum: int, _frame: Any) -> None:
            nonlocal interrupted
            interrupted = True
            cancel_handle.cancel()
            router.cancel_tools()

        signal.signal(signal.SIGINT, _on_sigint)
    try:
        reply: dict[str, Any] | None = None
        while True:
            if interrupted:
                cancel_handle.cancel()
            try:
                step: dict[str, Any] = machine.step(reply)
            except BaseException as exc:
                raise translate_native_error(exc) from None
            reply = None
            kind = step["kind"]
            if kind == "yielded":
                continue
            if kind == "done":
                if interrupted:
                    raise KeyboardInterrupt
                return step
            reply = _handle_sync_step_request(
                step,
                dispatcher=dispatcher,
                router=router,
                relay=relay,
                cancel_handle=cancel_handle,
                deadline_at=deadline_at,
            )
    finally:
        done_ev.set()
        if watcher is not None:
            watcher.join(timeout=1.0)
        if in_main and prev_sigint is not None:
            signal.signal(signal.SIGINT, prev_sigint)


async def _drain_in_flight(in_flight: asyncio.Future[Any], cancel_handle: Any | None) -> None:
    """Wait until the active executor work exits, resisting repeated `CancelledError`.

    With a machine's cancel handle, the guest is asked to stop first; without one (a compile, which
    cannot be stopped) the wait alone keeps the work from outliving the cancelled call. An error
    the work raises meanwhile is dropped, since the caller re-raises the cancel.
    """
    if cancel_handle is not None:
        cancel_handle.cancel()
    while not in_flight.done():
        try:
            await asyncio.shield(in_flight)
        except asyncio.CancelledError:
            if cancel_handle is not None:
                cancel_handle.cancel()
        except BaseException:
            break


async def _handle_async_step_request(
    step: dict[str, Any],
    *,
    dispatcher: _mounts._MountDispatcher,
    router: _DoorRouter,
    relay: _OutputRelay,
    deadline_at: float | None,
) -> dict[str, Any]:
    seq = int(step["seq"])
    req = step["request"]
    rkind = req["kind"]
    if rkind == "output_flush":
        relay.push(str(req["stream"]), bytes(req["data"]))
        return {"seq": seq, "kind": "output_flushed", "broken_pipe": False}
    if rkind == "fs":
        return await dispatcher.handle_async(seq, req)
    if rkind == "tool_call":
        router.set_stream_offsets(
            int(step.get("stdout_bytes_written", 0)),
            int(step.get("stderr_bytes_written", 0)),
        )
        ans = await router.handle_async(bytes(req["frame"]), deadline_at=deadline_at)
        return {"seq": seq, "kind": "tool_call", "response": ans}
    if rkind == "tool_call_oversize":
        router.set_stream_offsets(
            int(step.get("stdout_bytes_written", 0)),
            int(step.get("stderr_bytes_written", 0)),
        )
        ans = router.handle_oversize(int(req["length"]))
        return {"seq": seq, "kind": "tool_call", "response": ans}
    if rkind == "sleep":
        dur_s = int(req["duration_ns"]) / 1e9
        end = time.monotonic() + dur_s
        if deadline_at is not None:
            cap = deadline_at + 0.002
            if cap < end:
                end = cap
        while (rem := end - time.monotonic()) > 0.0:
            await asyncio.sleep(rem)
        return {"seq": seq, "kind": "slept"}
    if rkind == "clock_time_get":
        ns = time.time_ns() if int(req["clock_id"]) == 0 else time.monotonic_ns()
        return {"seq": seq, "kind": "clock_time", "ns": ns}
    if rkind == "random_get":
        return {"seq": seq, "kind": "random_bytes", "data": os.urandom(int(req["length"]))}
    raise RuntimeError(f"unexpected host request kind {rkind!r}")


async def _drive_step_machine_async(
    machine: Any,
    *,
    dispatcher: _mounts._MountDispatcher,
    router: _DoorRouter,
    relay: _OutputRelay,
    executor: concurrent.futures.Executor | None,
    deadline_s: float | None,
) -> dict[str, Any]:
    """Drive a `NativeStepMachine` or `NativeTurnStepMachine` asynchronously on the loop."""
    loop = asyncio.get_running_loop()
    pool = executor if executor is not None else process().get_executor()
    cancel_handle = machine.cancel_handle()
    deadline_at = None if deadline_s is None else time.monotonic() + deadline_s
    reply: dict[str, Any] | None = None
    in_flight: asyncio.Future[dict[str, Any]] | None = None
    try:
        while True:
            in_flight = loop.run_in_executor(pool, machine.step, reply)
            reply = None
            try:
                step = await asyncio.shield(in_flight)
            except asyncio.CancelledError:
                router.cancel_tools()
                await _drain_in_flight(in_flight, cancel_handle)
                raise
            except BaseException as exc:
                raise translate_native_error(exc) from None
            finally:
                in_flight = None
            kind = step["kind"]
            if kind == "yielded":
                await asyncio.sleep(0)
                continue
            if kind == "done":
                return step
            reply = await _handle_async_step_request(
                step,
                dispatcher=dispatcher,
                router=router,
                relay=relay,
                deadline_at=deadline_at,
            )
    except asyncio.CancelledError:
        router.cancel_tools()
        if in_flight is not None:
            await _drain_in_flight(in_flight, cancel_handle)
        else:
            cancel_handle.cancel()
        machine.close()
        raise


@dataclass(frozen=True)
class _RunTarget:
    engine: Any
    pre: Any
    guest_args: list[str]
    entrypoint: str
    stdlib_zip: Path | None
    ver_tag: str | None
    native_snap: Any
    image_sha: str | None
    artifact_dirs: list[str]
    inject_python_env: bool = True
    perl_stdlib_zip: Path | None = None


def _resolve_python_target(
    *,
    engine: Any,
    argv: tuple[str, ...],
    snapshot: bool | Snapshot,
    artifacts: Artifacts | None,
    tools: tuple[Tool, ...] | None,
    results_mode: str | None,
    import_path: tuple[str, ...],
    local_imports: bool,
    memory_bytes: int | None,
) -> _RunTarget:
    from wasiverse._snapshot import Snapshot

    if not isinstance(snapshot, (bool, Snapshot)):
        raise TypeError(f"snapshot must be bool or Snapshot, not {type(snapshot).__name__}")
    use_snap_bin = True if isinstance(snapshot, Snapshot) else bool(snapshot)
    if artifacts is not None:
        if not isinstance(artifacts, Artifacts):
            raise TypeError(f"artifacts must be Artifacts or None, not {type(artifacts).__name__}")
        found, checked_bin, checked_zip = artifacts, None, None
    else:
        found, checked = _artifacts._found_and_checked(use_snap_bin)
        checked_bin, checked_zip = checked.binary, checked.zip
    native_snap = None
    image_sha: str | None = None
    if isinstance(snapshot, Snapshot):
        bin_sha = checked_bin or _artifacts._digest(found.snapshot)
        zip_sha = checked_zip or _artifacts._digest(found.stdlib_zip)
        try:
            snapshot._native.check("python", bin_sha, zip_sha, memory_bytes)
        except BaseException as exc:
            raise translate_native_error(exc) from None
        native_snap = snapshot._native
        image_sha = snapshot.origin.image_sha256
    if tools is not None and not _artifacts._has_guest_package(found.manifest):
        raise ArtifactsMissing(
            f"{found.manifest} has no guest tools package; tools= requires a set built with it"
        )
    if local_imports:
        _artifacts._require_local_imports(found.manifest)
    wasm_file = found.snapshot if use_snap_bin else found.plain
    pre = process().load_pre_module(
        engine, str(wasm_file), expected_sha256=checked_bin, allow_host_door=True
    )
    ver_tag = _artifacts._version_tag(found.manifest)
    # The host's flags follow the import-path prelude, so the run that parses the caller's
    # program takes them, after the prelude has put the import path in place.
    flags = [*_results._flag(results_mode), *_local_flag(local_imports)]
    guest_args = [ARGV0, *_import_prelude(import_path), *flags, *argv]
    return _RunTarget(
        engine=engine,
        pre=pre,
        guest_args=guest_args,
        entrypoint="reactor",
        stdlib_zip=found.stdlib_zip,
        ver_tag=ver_tag,
        native_snap=native_snap,
        image_sha=image_sha,
        artifact_dirs=[str(found.manifest.parent)],
    )


def _resolve_run_target(
    *,
    program: str,
    argv: tuple[str, ...],
    snapshot: bool | Snapshot,
    artifacts: Artifacts | None,
    tools: tuple[Tool, ...] | None,
    results_mode: str | None,
    import_path: tuple[str, ...],
    local_imports: bool,
    memory_bytes: int | None,
    cache_dir: str | os.PathLike[str] | None | bool,
    determinism: DeterminismConfig | None,
) -> _RunTarget:
    canonical = _artifacts.canonical_program_name(program)
    if canonical != "python":
        _refuse_what_python_alone_has(
            program,
            entry="run",
            import_path=import_path,
            results_mode=results_mode,
            artifacts=artifacts,
            snapshot=snapshot,
        )
    cache_path, disable_cache = _artifacts.resolve_cache_dir(cache_dir)
    canon_nans = determinism.canonicalize_nans if determinism is not None else False
    engine = process().run_engine(
        cache_dir=cache_path,
        disable_cache=disable_cache,
        canonicalize_nans=canon_nans,
        memory_bytes=memory_bytes,
    )
    if canonical == "python":
        return _resolve_python_target(
            engine=engine,
            argv=argv,
            snapshot=snapshot,
            artifacts=artifacts,
            tools=tools,
            results_mode=results_mode,
            import_path=import_path,
            local_imports=local_imports,
            memory_bytes=memory_bytes,
        )
    return _resolve_other_target(engine, program, canonical, argv, snapshot, memory_bytes)


def _resolve_other_target(
    engine: Any,
    program: str,
    canonical: str,
    argv: tuple[str, ...],
    snapshot: bool | Snapshot,
    memory_bytes: int | None,
) -> _RunTarget:
    """A run of a program other than Python: its run file, or, from a starting image, the
    session file the image was taken from, entered at its `run` export."""
    from wasiverse._snapshot import Snapshot

    native_snap = None
    image_sha = None
    if isinstance(snapshot, Snapshot):
        spec = _artifacts._resolve_session_file(program)
        native_snap = _check_start_image(snapshot, canonical, memory_bytes)
        image_sha = snapshot.origin.image_sha256
    else:
        spec = _artifacts._resolve_non_python_program(program)
    pre = process().load_pre_module(
        engine,
        str(spec.wasm_path),
        expected_sha256=spec.expected_sha256,
        allow_host_door=spec.allow_host_door,
    )
    raw_dirs = [str(spec.wasm_path.parent)]
    if spec.stdlib_path is not None:
        raw_dirs.append(str(spec.stdlib_path.parent))
    art_dirs = list(dict.fromkeys([*raw_dirs, *_artifacts.best_effort_artifact_dirs()]))
    return _RunTarget(
        engine=engine,
        pre=pre,
        guest_args=[spec.guest_argv0, *argv],
        entrypoint=spec.entrypoint,
        stdlib_zip=None,
        ver_tag=None,
        native_snap=native_snap,
        image_sha=image_sha,
        artifact_dirs=art_dirs,
        inject_python_env=False,
        perl_stdlib_zip=spec.stdlib_path if spec.name == "perl" else None,
    )


def _refuse_what_python_alone_has(
    program: str,
    *,
    entry: Literal["run", "session"],
    import_path: tuple[str, ...],
    results_mode: str | None,
    artifacts: Artifacts | None,
    snapshot: object,
) -> None:
    """Refuse, before any work, an option only the Python program can honour, for another
    program: the import path, results and figures, a Python set, its plain binary, and a
    starting image for a program whose catalogue entry has no snapshots."""
    from wasiverse._snapshot import Snapshot

    if import_path:
        raise ValueError(f"import_path= is for the Python program alone, not {program!r}")
    if results_mode is not None:
        raise ValueError(f"results= is for the Python program alone, not {program!r}")
    if artifacts is not None:
        raise ValueError(f"artifacts= names a Python set: it is for 'python', not {program!r}")
    if snapshot is False:
        raise ValueError(f"snapshot=False is for the Python program alone, not {program!r}")
    if isinstance(snapshot, Snapshot) and not _artifacts.has_snapshots(program):
        raise ValueError(
            f"{program!r} has no snapshots, so a {entry} of it cannot start from one; "
            f"programs with snapshots: {', '.join(_artifacts.programs_with('supports_snapshots'))}"
        )


def _check_start_image(snapshot: Snapshot, program: str, memory_bytes: int | None) -> Any:
    """Check a starting image against the installed session file of `program`, another program
    than Python, and its library: the engine refuses another program's image by name, then any
    file that differs. Returns the native image to start from."""
    spec = _artifacts._resolve_session_file(program)
    library = _artifacts._digest(spec.stdlib_path) if spec.stdlib_path is not None else ""
    canonical = _artifacts.canonical_program_name(program)
    try:
        snapshot._native.check(canonical, spec.expected_sha256, library, memory_bytes)
    except BaseException as exc:
        raise translate_native_error(exc) from None
    return snapshot._native


@contextlib.contextmanager
def _ending_feed_on_failure(feed: OutputFeed | None) -> Iterator[None]:
    """End a feed this call claimed when the call fails before its run starts, so `follow` ends."""
    try:
        yield
    except BaseException:
        if feed is not None:
            feed._end()
        raise


def _validate_and_prepare_run(
    p: Mapping[str, Any],
    *,
    asynchronous: bool,
    loop: asyncio.AbstractEventLoop | None,
) -> dict[str, Any]:
    program = _check_program(p["program"], entry="run_async" if asynchronous else "run")
    checked_argv = _check_argv(p["argv"])
    is_python = program in ("python", "python3")
    local = _check_local_imports(p["local_imports"], python=is_python, argv=checked_argv)
    checked_root = _check_root(p["root"])
    checked_grants = _check_grants(p["grants"], reserve_stdlib=is_python)
    checked_mounts = _check_mounts(
        p["mounts"], checked_grants, checked_root, reserve_stdlib=is_python
    )
    if not asynchronous:
        _check_sync_providers(checked_mounts, async_entry="run_async")
    checked_import_path = _check_import_path(
        p["import_path"], checked_grants, checked_mounts, root=checked_root
    )
    checked_env = _check_env(p["env"])
    served_by = (checked_grants, checked_mounts, checked_root)
    checked_cwd = _check_cwd(p["cwd"], checked_env, *served_by, reserve_stdlib=is_python)
    checked_stdin = _check_stdin(p["stdin"])
    host = _check_sync_host(p["host"])
    checked_tools, checked_gate = _check_tools(p["tools"], p["gate"], host)
    results_mode = _results._check_results(p["results"], p["figures"], host, checked_argv)
    checked_on_output = _check_on_output(p["on_output"], asynchronous=asynchronous)
    checked_keep = _check_output_keep(p["output_keep"])
    cl = _check_limits(p)
    det: DeterminismConfig | None = p["determinism"]
    with _ending_feed_on_failure(_claim_output_feed(checked_on_output)):
        target = _resolve_run_target(
            program=program,
            argv=checked_argv,
            snapshot=p["snapshot"],
            artifacts=p["artifacts"],
            tools=checked_tools,
            results_mode=results_mode,
            import_path=checked_import_path,
            local_imports=local,
            memory_bytes=cl.memory_bytes,
            cache_dir=p["cache_dir"],
            determinism=det,
        )
        from wasiverse._snapshot import Snapshot

        fixed_home = p["snapshot"].origin.home if isinstance(p["snapshot"], Snapshot) else None
        fs_layout = _prepare_filesystem_layout(
            root=checked_root,
            grants=checked_grants,
            mounts=checked_mounts,
            python_stdlib_zip=target.stdlib_zip,
            python_version_tag=target.ver_tag,
            memory_bytes=cl.memory_bytes,
            fixed_home=fixed_home,
            perl_stdlib_zip=target.perl_stdlib_zip,
        )
        return _start_prepared_run(
            target=target,
            fs_layout=fs_layout,
            checked_env=checked_env,
            checked_cwd=checked_cwd,
            checked_stdin=checked_stdin,
            checked_on_output=checked_on_output,
            checked_keep=checked_keep,
            host=host,
            tools=checked_tools,
            gate=checked_gate,
            results_mode=results_mode,
            limits=cl,
            determinism=det,
            cancel=p.get("cancel"),
            loop=loop,
            extra_protected_dirs=_import_path_protected_dirs(checked_import_path, checked_grants),
        )


def _build_run_config(
    *,
    target: _RunTarget,
    inline_mounts: list[dict[str, Any]],
    guest_home: str,
    checked_env: dict[str, str],
    checked_cwd: str | None,
    checked_stdin: bytes,
    stream_output: bool,
    checked_keep: Literal["head", "tail"],
    door_enabled: bool,
    router: _DoorRouter,
    limits: _CheckedLimits,
    determinism: DeterminismConfig | None,
) -> dict[str, Any]:
    env_map = (
        {**BASE_ENV, "HOME": guest_home, **checked_env}
        if target.inject_python_env
        else dict(checked_env)
    )
    return {
        "entrypoint": target.entrypoint,
        "args": target.guest_args,
        "env": env_map,
        "cwd": checked_cwd,
        "stdin": checked_stdin,
        "mounts": inline_mounts,
        "memory_bytes": limits.memory_bytes,
        "fuel_limit": limits.fuel,
        "deadline_s": limits.deadline_s,
        "output_bytes": limits.output_bytes,
        "output_keep": checked_keep,
        "stream_output": stream_output,
        "max_file_calls": limits.file_calls,
        "max_open_files": limits.open_files,
        "host_door_enabled": door_enabled,
        "max_host_request_bytes": router.initial_cap,
        "yield_oversize_door": router.yield_oversize,
        "determinism": determinism.to_native_dict() if determinism is not None else None,
    }


_FsLayout = tuple[
    list[tuple[str, str, bool]],
    list[dict[str, Any]],
    _mounts._MountDispatcher,
    str,
    _PrivateRoot | None,
]


def _start_machine_or_cleanup(
    target: _RunTarget,
    run_cfg: dict[str, Any],
    native_grants: list[tuple[str, str, bool]],
    extra_protected_dirs: list[tuple[str, str]] | None,
    router: _DoorRouter,
    private_root: _PrivateRoot | None,
    feed_to_end: OutputFeed | None,
) -> Any:
    judge_ctx: dict[str, Any] = {"artifacts_dirs": target.artifact_dirs}
    if extra_protected_dirs:
        judge_ctx["extra_protected_dirs"] = extra_protected_dirs
    try:
        return target.engine.start_step_machine(
            target.pre, run_cfg, native_grants, judge_ctx, target.native_snap
        )
    except BaseException as exc:
        router.close()
        if private_root is not None:
            private_root.cleanup()
        if feed_to_end is not None:
            feed_to_end._end()
        raise translate_native_error(exc) from None


def _start_prepared_run(
    *,
    target: _RunTarget,
    fs_layout: _FsLayout,
    checked_env: dict[str, str],
    checked_cwd: str | None,
    checked_stdin: bytes,
    checked_on_output: Callable[[OutputChunk], object] | None,
    checked_keep: Literal["head", "tail"],
    host: Callable[[bytes], bytes | bytearray | memoryview] | None,
    tools: tuple[Tool, ...] | None,
    gate: Callable[[ToolCall], Any] | None,
    results_mode: str | None,
    limits: _CheckedLimits,
    determinism: DeterminismConfig | None,
    cancel: threading.Event | None,
    loop: asyncio.AbstractEventLoop | None,
    extra_protected_dirs: list[tuple[str, str]] | None = None,
) -> dict[str, Any]:
    native_grants, inline_mounts, dispatcher, guest_home, private_root = fs_layout
    # The caller claimed the feed while it checked its arguments; this run ends it.
    feed_to_end = checked_on_output if isinstance(checked_on_output, OutputFeed) else None
    machine_ref: list[Any] = []

    def _update_cap(new_cap: int | None) -> None:
        if machine_ref:
            machine_ref[0].set_max_host_request_bytes(new_cap)

    router = _build_door_router(
        raw_host=host,
        tools=tools,
        gate=gate,
        results_mode=results_mode,
        max_tool_calls=limits.tool_calls,
        max_tool_request_bytes=limits.tool_request_bytes,
        max_host_request_bytes=limits.host_request_bytes,
        output_bytes=limits.output_bytes,
        cancel=cancel,
        deadline_s=limits.deadline_s,
        loop=loop,
        on_cap_change=_update_cap,
    )
    door_enabled = host is not None or tools is not None or results_mode is not None
    run_cfg = _build_run_config(
        target=target,
        inline_mounts=inline_mounts,
        guest_home=guest_home,
        checked_env=checked_env,
        checked_cwd=checked_cwd,
        checked_stdin=checked_stdin,
        stream_output=checked_on_output is not None,
        checked_keep=checked_keep,
        door_enabled=door_enabled,
        router=router,
        limits=limits,
        determinism=determinism,
    )
    machine = _start_machine_or_cleanup(
        target, run_cfg, native_grants, extra_protected_dirs, router, private_root, feed_to_end
    )
    machine_ref.append(machine)
    return {
        "machine": machine,
        "dispatcher": dispatcher,
        "router": router,
        "relay": _OutputRelay(checked_on_output, limits.output_bytes),
        "private_root": private_root,
        "feed_to_end": feed_to_end,
        "image_sha": target.image_sha,
        "deadline_s": limits.deadline_s,
        "cancel": cancel,
    }


def _run_sync_impl(params: Mapping[str, Any]) -> Completed:
    ctx = _validate_and_prepare_run(params, asynchronous=False, loop=None)
    machine = ctx["machine"]
    try:
        done = _drive_step_machine_sync(
            machine,
            dispatcher=ctx["dispatcher"],
            router=ctx["router"],
            relay=ctx["relay"],
            cancel=ctx["cancel"],
            deadline_s=ctx["deadline_s"],
        )
        return _build_completed(
            done["output"],
            dispatcher=ctx["dispatcher"],
            router=ctx["router"],
            image_sha256=ctx["image_sha"],
        )
    finally:
        machine.close()
        ctx["router"].close()
        if ctx["private_root"] is not None:
            ctx["private_root"].cleanup()


async def _drive_async_and_clean_up(
    ctx: dict[str, Any], executor: concurrent.futures.Executor | None
) -> Completed:
    """Drive a started run on the loop to its end, then close all it opened, however it ends."""
    machine = ctx["machine"]
    try:
        done = await _drive_step_machine_async(
            machine,
            dispatcher=ctx["dispatcher"],
            router=ctx["router"],
            relay=ctx["relay"],
            executor=executor,
            deadline_s=ctx["deadline_s"],
        )
        return _build_completed(
            done["output"],
            dispatcher=ctx["dispatcher"],
            router=ctx["router"],
            image_sha256=ctx["image_sha"],
        )
    finally:
        machine.close()
        ctx["router"].close()
        if ctx["feed_to_end"] is not None:
            ctx["feed_to_end"]._end()
        if ctx["private_root"] is not None:
            ctx["private_root"].cleanup()


async def _run_async_impl(
    params: Mapping[str, Any], executor: concurrent.futures.Executor | None
) -> Completed:
    loop = asyncio.get_running_loop()
    ctx = _validate_and_prepare_run(params, asynchronous=True, loop=loop)
    return await _drive_async_and_clean_up(ctx, executor)


def run(
    program: str,
    argv: Iterable[str] = (),
    *,
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    import_path: Iterable[str] = (),
    local_imports: bool = False,
    env: Mapping[str, str] | None = None,
    cwd: str | None = None,
    stdin: bytes | bytearray | memoryview | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    snapshot: bool | Snapshot = True,
    fuel: int | None = None,
    deadline_s: float | None = _UNSET,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    cache_dir: str | os.PathLike[str] | None | bool = None,
    artifacts: Artifacts | None = None,
    cancel: threading.Event | None = None,
    max_file_calls: int | None = _UNSET,
    tools: Iterable[Tool | Callable[..., Any]] | None = None,
    gate: Callable[[ToolCall], Any] | None = None,
    max_tool_calls: int | None = _UNSET,
    max_host_request_bytes: int | None = _UNSET,
    max_tool_request_bytes: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
    on_output: Callable[[OutputChunk], object] | None = None,
    output_keep: Literal["head", "tail"] = "head",
    results: bool = False,
    figures: bool = False,
    determinism: DeterminismConfig | None = None,
) -> Completed:
    """Run the program named `program` with `argv` in a sandbox, synchronously, and return its
    `Completed` result."""
    return _run_sync_impl(locals())


async def run_async(
    program: str,
    argv: Iterable[str] = (),
    *,
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    import_path: Iterable[str] = (),
    local_imports: bool = False,
    env: Mapping[str, str] | None = None,
    cwd: str | None = None,
    stdin: bytes | bytearray | memoryview | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    snapshot: bool | Snapshot = True,
    fuel: int | None = None,
    deadline_s: float | None = _UNSET,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    cache_dir: str | os.PathLike[str] | None | bool = None,
    artifacts: Artifacts | None = None,
    executor: concurrent.futures.Executor | None = None,
    max_file_calls: int | None = _UNSET,
    tools: Iterable[Tool | Callable[..., Any]] | None = None,
    gate: Callable[[ToolCall], Any] | None = None,
    max_tool_calls: int | None = _UNSET,
    max_host_request_bytes: int | None = _UNSET,
    max_tool_request_bytes: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
    on_output: Callable[[OutputChunk], object] | None = None,
    output_keep: Literal["head", "tail"] = "head",
    results: bool = False,
    figures: bool = False,
    determinism: DeterminismConfig | None = None,
) -> Completed:
    """Run the program named `program` with `argv` in a sandbox, asynchronously, without holding
    worker threads across awaits."""
    params = dict(locals())
    exec_arg = params.pop("executor")
    return await _run_async_impl(params, exec_arg)


from wasiverse._wasm_run import run_wasm as run_wasm  # noqa: E402,F401
from wasiverse._wasm_run import run_wasm_async as run_wasm_async  # noqa: E402,F401
