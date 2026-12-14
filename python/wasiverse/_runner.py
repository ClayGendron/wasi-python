"""Core sync/async execution engine driving `wasiverse._native` step machines.

Implements `run`, `run_async`, `run_wasm`, `stats`, `defaults`, and `set_defaults` with full
argument checking, host-door routing (`host=` / `tools=` / `results=` / `figures=`), streaming
`OutputChunk` / `OutputFeed` delivery, `cancel` / `Ctrl-C` / `asyncio.CancelledError` draining,
and virtual mount dispatch (`Mount` / `HandleMount`).
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import os
import secrets
import shutil
import signal
import tempfile
import threading
import time
import warnings
from collections.abc import Callable, Iterable, Mapping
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
    Defaults,
    DeterminismConfig,
    Display,
    FileRecord,
    Grant,
    HandleMount,
    Mount,
    OutputChunk,
    OutputFeed,
    _check_positive_float,
    _check_positive_int,
    _check_text,
    _is_async_callable,
)

if TYPE_CHECKING:
    from wasiverse._snapshot import Snapshot
    from wasiverse._tool_host import _ToolHost
    from wasiverse.tools import Tool, ToolCall, ToolRecord

ARGV0 = "/usr/local/bin/python.wasm"
ZIP_GUEST = "/usr/local/lib"
MPL_DATA_INNER = "matplotlib/mpl-data.zip"
MPL_DATA_GUEST_SUFFIX = "matplotlib/mpl-data"
BASE_ENV = {"TMPDIR": "/tmp", "PYTHONTZPATH": ""}
_CANCEL_POLL_S = 0.01


def defaults() -> Defaults:
    """Return the process-wide `Defaults` read by calls that omit explicit limits."""
    return process().get_defaults()


def set_defaults(new: Defaults) -> Defaults:
    """Replace the process-wide `Defaults` and return the previous value."""
    return process().set_defaults(new)


def stats() -> dict[str, int]:
    """Return a snapshot of the 7 process-wide observability counters."""
    native = process().load_native()
    return dict(native.native_stats())


def _check_guest_path(where: str, value: Any, *, allow_root: bool = False) -> str:
    if not isinstance(value, str):
        raise TypeError(f"{where}: guest path must be a str, not {type(value).__name__}")
    path = _check_text(f"{where}: guest path", value)
    if not path.startswith("/"):
        raise ValueError(f"{where}: guest path must be absolute; got {path!r}")
    if path == "/":
        if allow_root:
            return path
        raise ValueError(f"{where}: guest path '/' is reserved for root=")
    if any(part in ("", ".", "..") for part in path.split("/")[1:]):
        raise ValueError(f"{where}: invalid guest path {path!r}")
    if path == ZIP_GUEST or path.startswith(ZIP_GUEST + "/"):
        raise ValueError(f"{where}: {path!r} is reserved for the runtime ({ZIP_GUEST})")
    return path


def _check_host_path(where: str, value: Any) -> str:
    if isinstance(value, (bytes, bytearray)):
        raise TypeError(f"{where} must be a str or os.PathLike[str], not bytes")
    try:
        path = os.fspath(value)
    except TypeError:
        raise TypeError(
            f"{where} must be a str or os.PathLike[str], not {type(value).__name__}"
        ) from None
    if not isinstance(path, str):
        raise TypeError(f"{where} must be a str or os.PathLike[str], not bytes")
    path = _check_text(where, path)
    if not path:
        raise ValueError(f"{where} is empty")
    return path


def _check_root(root: Any) -> str | bool | None:
    if root is None or root is False:
        return False
    if root is True:
        return None
    return _check_host_path("root", root)


def _check_grants(grants: Any) -> tuple[Grant, ...]:
    if isinstance(grants, (str, bytes, bytearray, Grant)) or not isinstance(grants, Iterable):
        raise TypeError(f"grants must be an iterable of Grant, not {type(grants).__name__}")
    out: list[Grant] = []
    seen: set[str] = set()
    for i, g in enumerate(grants):
        if not isinstance(g, Grant):
            raise TypeError(f"grants[{i}] must be a Grant, not {type(g).__name__}")
        guest = _check_guest_path(f"grants[{i}]", g.guest, allow_root=False)
        if type(g.writable) is not bool:
            raise TypeError(f"grants[{i}]: writable must be bool")
        if guest in seen:
            raise ValueError(f"grants[{i}]: duplicate guest path {guest!r}")
        seen.add(guest)
        out.append(Grant(_check_host_path(f"grants[{i}].host", g.host), guest, writable=g.writable))
    return tuple(out)


def _check_mounts(
    mounts: Any, grants: tuple[Grant, ...], root: str | bool | None
) -> tuple[Mount | HandleMount, ...]:
    if isinstance(mounts, (str, bytes, bytearray, Mount, HandleMount)) or not isinstance(
        mounts, Iterable
    ):
        raise TypeError(
            f"mounts must be an iterable of Mount/HandleMount, not {type(mounts).__name__}"
        )
    grant_guests = {g.guest for g in grants}
    seen: set[str] = set()
    out: list[Mount | HandleMount] = []
    for i, m in enumerate(mounts):
        if not isinstance(m, (Mount, HandleMount)):
            raise TypeError(f"mounts[{i}] must be Mount or HandleMount, not {type(m).__name__}")
        guest = _check_guest_path(f"mounts[{i}]", m.guest, allow_root=True)
        if type(m.writable) is not bool:
            raise TypeError(f"mounts[{i}]: writable must be bool")
        if guest == "/" and root is not False:
            raise ValueError("a mount at '/' cannot be combined with root=")
        if guest in grant_guests:
            raise ValueError(f"mounts[{i}]: guest path {guest!r} collides with a Grant")
        if guest in seen:
            raise ValueError(f"mounts[{i}]: duplicate guest path {guest!r}")
        seen.add(guest)
        if isinstance(m, Mount):
            for req in ("stat", "list", "read"):
                if not callable(getattr(m.provider, req, None)):
                    raise TypeError(f"mounts[{i}].provider is missing method {req!r}")
            if m.writable:
                for req in ("write", "mkdir", "remove", "rmdir", "rename"):
                    if not callable(getattr(m.provider, req, None)):
                        raise TypeError(f"writable mounts[{i}].provider is missing method {req!r}")
        out.append(m)
    return tuple(out)


def _check_import_path(
    import_path: Any,
    grants: tuple[Grant, ...],
    mounts: tuple[Mount | HandleMount, ...],
) -> tuple[str, ...]:
    if isinstance(import_path, (str, bytes, bytearray)) or not isinstance(import_path, Iterable):
        raise TypeError(f"import_path must be an iterable of str, not {type(import_path).__name__}")
    entries: list[str] = []
    for i, raw in enumerate(import_path):
        entry = _check_guest_path(f"import_path[{i}]", raw, allow_root=False)
        served = False
        for g in grants:
            if entry == g.guest or entry.startswith(g.guest + "/"):
                if g.writable:
                    raise ValueError(f"import_path[{i}] ({entry!r}) cannot sit on a writable Grant")
                served = True
                break
        if not served:
            for m in mounts:
                if entry == m.guest or entry.startswith(m.guest + "/"):
                    if m.writable:
                        raise ValueError(
                            f"import_path[{i}] ({entry!r}) cannot sit on a writable Mount"
                        )
                    served = True
                    break
        if not served:
            raise ValueError(
                f"import_path[{i}] ({entry!r}) must be served by a read-only Grant or Mount"
            )
        entries.append(entry)
    return tuple(entries)


def _check_env(env: Any) -> dict[str, str]:
    if env is None:
        return {}
    if not isinstance(env, Mapping):
        raise TypeError(f"env must be a Mapping[str, str] or None, not {type(env).__name__}")
    out: dict[str, str] = {}
    for k, v in env.items():
        ks = _check_text("env key", k)
        if not ks or "=" in ks:
            raise ValueError(f"invalid env key {ks!r}")
        if ks.startswith("_PYTHON_"):
            raise ValueError(f"env key {ks!r} is reserved")
        out[ks] = _check_text(f"env[{ks!r}]", v)
    return out


def _check_stdin(stdin: Any) -> bytes:
    if stdin is None:
        return b""
    if not isinstance(stdin, (bytes, bytearray, memoryview)):
        raise TypeError(f"stdin must be bytes-like or None, not {type(stdin).__name__}")
    return bytes(stdin)


def _check_argv(argv: Any) -> tuple[str, ...]:
    if isinstance(argv, (str, bytes, bytearray)) or not isinstance(argv, Iterable):
        raise TypeError(f"argv must be an iterable of str, not {type(argv).__name__}")
    return tuple(_check_text(f"argv[{i}]", a) for i, a in enumerate(argv))


def _check_on_output(value: Any, *, asynchronous: bool) -> Callable[[OutputChunk], object] | None:
    if value is None:
        return None
    if not callable(value):
        raise TypeError(f"on_output must be callable or None; got {type(value).__name__}")
    if _is_async_callable(value):
        raise TypeError("on_output must be synchronous")
    if isinstance(value, OutputFeed) and not asynchronous:
        raise TypeError("OutputFeed requires run_async or Session.run_async")
    fn: Callable[[OutputChunk], object] = value
    return fn


def _check_output_keep(value: Any) -> Literal["head", "tail"]:
    if value == "head":
        return "head"
    if value == "tail":
        return "tail"
    raise ValueError(f"output_keep must be 'head' or 'tail'; got {value!r}")


def _check_tools(
    tools: Any, gate: Any, host: Any
) -> tuple[tuple[Tool, ...] | None, Callable[[ToolCall], Any] | None]:
    if gate is not None and not callable(gate):
        raise TypeError(f"gate must be callable or None; got {type(gate).__name__}")
    if tools is None:
        if gate is not None:
            raise TypeError("gate= requires tools=")
        return None, None
    if host is not None:
        raise TypeError("tools= and host= cannot be passed together")
    if isinstance(tools, (str, bytes, bytearray)) or not isinstance(tools, Iterable):
        raise TypeError(
            f"tools must be an iterable of Tool or callables, not {type(tools).__name__}"
        )
    from wasiverse.tools import Tool, tool

    out: list[Tool] = []
    seen: set[str] = set()
    for i, item in enumerate(tools):
        t = item if isinstance(item, Tool) else tool(item)
        if t.name in seen:
            raise ValueError(f"tools[{i}]: duplicate tool name {t.name!r}")
        seen.add(t.name)
        out.append(t)
    return tuple(out), gate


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


@dataclass
class _DoorRouter:
    """Routes Host Door calls (`ToolCall` and `ToolCallOversize`) across raw/tool/result hosts."""

    raw_host: Callable[[bytes], bytes | bytearray | memoryview] | None
    tool_host: _ToolHost | None
    result_host: _results._ResultHost | None
    yield_oversize: bool
    initial_cap: int | None
    owns_tool_loop: bool = True
    _cancel_check: Callable[[], bool] | None = None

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
    if tools is not None:
        from wasiverse import _tool_host

        p = process()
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
            _rearm_tool_bounded(shared_bounded, cancel=cancel, deadline_s=deadline_s)
            bounded = shared_bounded
        else:
            bounded = _make_tool_bounded(cancel=cancel, deadline_s=deadline_s)
        tool_host = _tool_host._ToolHost(
            tools,
            gate=gate,
            max_calls=max_tool_calls,
            invoke=bounded,
            tool_loop=t_loop,
            max_bytes=max_tool_request_bytes,
        )
    if results_mode is not None:
        result_host = _results._ResultHost(tool_host, output_bytes, on_cap_change=on_cap_change)
        init_cap = result_host.current_pre_copy_cap()
        return _DoorRouter(None, tool_host, result_host, True, init_cap, owns_tool_loop=owns_loop)
    if tool_host is not None:
        from wasiverse import _tool_host

        return _DoorRouter(
            None, tool_host, None, True, _tool_host._TOOL_REQUEST_BYTES, owns_tool_loop=owns_loop
        )
    return _DoorRouter(raw_host, None, None, False, max_host_request_bytes)


class _PrivateRoot:
    """Private 0700 temporary host root directory cleaned up after a call or session finishes."""

    def __init__(self) -> None:
        self.path = Path(tempfile.mkdtemp(prefix="wasiverse-root-"))
        try:
            os.chmod(self.path, 0o700)
        except OSError:
            pass
        (self.path / "usr" / "local" / "lib").mkdir(parents=True, exist_ok=True)
        (self.path / "tmp").mkdir(parents=True, exist_ok=True)

    def cleanup(self) -> None:
        shutil.rmtree(self.path, ignore_errors=True)


def _configure_root_and_home(
    *,
    root: str | bool | None,
    grants: tuple[Grant, ...],
    mounts: tuple[Mount | HandleMount, ...],
    memory_bytes: int | None,
    fixed_home: str | None,
) -> tuple[list[tuple[str, str, bool]], list[dict[str, Any]], str, _PrivateRoot | None]:
    """Configure `/` and `$HOME` without mutating caller host paths before grant judging.

    A call with `root=False` and no writable `/tmp` grant gets nothing writable: only an empty
    read-only `MemFs` at `$HOME` and no `/tmp` mount.
    """
    native_grants: list[tuple[str, str, bool]] = []
    inline_mounts: list[dict[str, Any]] = []
    private_root: _PrivateRoot | None = None
    guest_home = fixed_home or f"/tmp/.home-{secrets.token_hex(8)}"
    has_root_mount = any(m.guest == "/" for m in mounts)
    has_tmp_grant_or_mount = any(g.guest == "/tmp" for g in grants) or any(
        m.guest == "/tmp" for m in mounts
    )
    has_writable_tmp = any(g.guest == "/tmp" and g.writable for g in grants) or any(
        m.guest == "/tmp" and m.writable for m in mounts
    )
    if root is None:
        private_root = _PrivateRoot()
        native_grants.append((str(private_root.path), "/", True))
        if not has_tmp_grant_or_mount and guest_home.startswith("/tmp/"):
            rel_home = guest_home[len("/tmp/") :]
            (private_root.path / "tmp" / rel_home).mkdir(parents=True, exist_ok=True)
    elif isinstance(root, str):
        native_grants.append((str(Path(root)), "/", True))
        if not has_tmp_grant_or_mount:
            inline_mounts.append(
                {
                    "kind": "mem",
                    "guest": guest_home,
                    "writable": True,
                    "max_bytes": min(memory_bytes or 64 * 1024 * 1024, 64 * 1024 * 1024),
                }
            )
    elif not has_root_mount:
        if has_writable_tmp:
            if fixed_home is None:
                guest_home = "/tmp"
        else:
            inline_mounts.append(
                {
                    "kind": "mem",
                    "guest": guest_home,
                    "writable": False,
                    "max_bytes": 0,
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
            }
        )
        inline_mounts.append(
            {
                "kind": "zip_inner",
                "guest": f"{ZIP_GUEST}/{zip_name}/{MPL_DATA_GUEST_SUFFIX}",
                "host_zip_path": str(python_stdlib_zip),
                "inner_member": MPL_DATA_INNER,
                "optional": True,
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
    files_rec: FileRecord | None = dispatcher.recorder.snapshot() if dispatcher.active else None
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
) -> dict[str, Any]:
    """Drive a `NativeStepMachine` or `NativeTurnStepMachine` synchronously with Ctrl-C & cancel."""
    cancel_handle = machine.cancel_handle()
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
            )
    finally:
        done_ev.set()
        if watcher is not None:
            watcher.join(timeout=1.0)
        if in_main and prev_sigint is not None:
            signal.signal(signal.SIGINT, prev_sigint)


async def _drain_in_flight(in_flight: asyncio.Future[dict[str, Any]], cancel_handle: Any) -> None:
    """Wait until the active executor slice exits, resisting repeated `CancelledError`."""
    cancel_handle.cancel()
    while not in_flight.done():
        try:
            await asyncio.shield(in_flight)
        except asyncio.CancelledError:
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
        if deadline_at is not None:
            dur_s = min(dur_s, max(0.0, deadline_at - time.monotonic()))
        await asyncio.sleep(dur_s)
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


def _resolve_python_target(
    *,
    engine: Any,
    argv: tuple[str, ...],
    snapshot: bool | Snapshot,
    artifacts: Artifacts | None,
    tools: tuple[Tool, ...] | None,
    results_mode: str | None,
    import_path: tuple[str, ...],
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
            snapshot._native.check(bin_sha, zip_sha, memory_bytes)
        except BaseException as exc:
            raise translate_native_error(exc) from None
        native_snap = snapshot._native
        image_sha = snapshot.origin.image_sha256
    if tools is not None and not _artifacts._has_guest_package(found.manifest):
        raise ArtifactsMissing(
            f"{found.manifest} has no guest tools package; tools= requires a set built with it"
        )
    wasm_file = found.snapshot if use_snap_bin else found.plain
    pre = process().load_pre_module(
        engine, str(wasm_file), expected_sha256=checked_bin, allow_host_door=True
    )
    ver_tag = _artifacts._version_tag(found.manifest)
    guest_args = [ARGV0, *_results._flag(results_mode), *_import_prelude(import_path), *argv]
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
    memory_bytes: int | None,
    cache_dir: str | os.PathLike[str] | None | bool,
    determinism: DeterminismConfig | None,
) -> _RunTarget:
    from wasiverse._snapshot import Snapshot

    cache_path, disable_cache = _artifacts.resolve_cache_dir(cache_dir)
    canon_nans = determinism.canonicalize_nans if determinism is not None else False
    engine = process().run_engine(
        cache_dir=cache_path, disable_cache=disable_cache, canonicalize_nans=canon_nans
    )
    if program == "python":
        return _resolve_python_target(
            engine=engine,
            argv=argv,
            snapshot=snapshot,
            artifacts=artifacts,
            tools=tools,
            results_mode=results_mode,
            import_path=import_path,
            memory_bytes=memory_bytes,
        )
    if isinstance(snapshot, Snapshot):
        raise TypeError("Snapshot objects are only supported with program='python'")
    spec = _artifacts._resolve_non_python_program(program)
    pre = process().load_pre_module(
        engine,
        str(spec.wasm_path),
        expected_sha256=spec.expected_sha256,
        allow_host_door=spec.allow_host_door,
    )
    return _RunTarget(
        engine=engine,
        pre=pre,
        guest_args=[spec.guest_argv0, *argv],
        entrypoint=spec.entrypoint,
        stdlib_zip=None,
        ver_tag=None,
        native_snap=None,
        image_sha=None,
        artifact_dirs=[str(spec.wasm_path.parent)],
    )


@dataclass(frozen=True)
class _CheckedLimits:
    fuel: int | None
    deadline_s: float | None
    memory_bytes: int | None
    output_bytes: int | None
    file_calls: int | None
    tool_calls: int | None
    host_request_bytes: int | None
    tool_request_bytes: int | None
    open_files: int | None


def _check_limits(p: Mapping[str, Any], lim: Defaults) -> _CheckedLimits:
    def _opt_int(key: str, default: int | None, *, allow_zero: bool = True) -> int | None:
        val = p.get(key, _UNSET)
        return default if val is _UNSET else _check_positive_int(key, val, allow_zero=allow_zero)

    def _opt_float(key: str, default: float | None) -> float | None:
        val = p.get(key, _UNSET)
        return default if val is _UNSET else _check_positive_float(key, val)

    eff_mem = _opt_int("memory_bytes", lim.memory_bytes, allow_zero=False)
    if eff_mem is not None and eff_mem > MAX_MEMORY_BYTES:
        raise ValueError(f"memory_bytes cannot exceed 4 GiB ({MAX_MEMORY_BYTES})")
    det = p.get("determinism")
    if det is not None and not isinstance(det, DeterminismConfig):
        raise TypeError(f"determinism must be DeterminismConfig or None, not {type(det).__name__}")
    return _CheckedLimits(
        fuel=_check_positive_int("fuel", p.get("fuel"), allow_zero=True),
        deadline_s=_opt_float("deadline_s", lim.deadline_s),
        memory_bytes=eff_mem,
        output_bytes=_opt_int("output_bytes", lim.output_bytes),
        file_calls=_opt_int("max_file_calls", lim.file_calls),
        tool_calls=_opt_int("max_tool_calls", lim.tool_calls),
        host_request_bytes=_opt_int("max_host_request_bytes", lim.host_request_bytes),
        tool_request_bytes=_opt_int("max_tool_request_bytes", lim.tool_request_bytes),
        open_files=_opt_int("max_open_files", lim.open_files, allow_zero=False),
    )


def _check_sync_host(host: Any) -> Callable[[bytes], bytes | bytearray | memoryview] | None:
    if host is None:
        return None
    if not callable(host):
        raise TypeError(f"host must be callable or None, not {type(host).__name__}")
    if _is_async_callable(host):
        raise TypeError("raw host= callback must be synchronous; use tools= for async handlers")
    fn: Callable[[bytes], bytes | bytearray | memoryview] = host
    return fn


def _validate_and_prepare_run(
    p: Mapping[str, Any],
    *,
    asynchronous: bool,
    loop: asyncio.AbstractEventLoop | None,
) -> dict[str, Any]:
    checked_argv = _check_argv(p["argv"])
    program = p["program"]
    if not isinstance(program, str) or not program:
        raise TypeError("program must be a non-empty str")
    checked_root = _check_root(p["root"])
    checked_grants = _check_grants(p["grants"])
    checked_mounts = _check_mounts(p["mounts"], checked_grants, checked_root)
    checked_import_path = _check_import_path(p["import_path"], checked_grants, checked_mounts)
    checked_env = _check_env(p["env"])
    checked_stdin = _check_stdin(p["stdin"])
    host = _check_sync_host(p["host"])
    checked_tools, checked_gate = _check_tools(p["tools"], p["gate"], host)
    results_mode = _results._check_results(p["results"], p["figures"], host, checked_argv)
    checked_on_output = _check_on_output(p["on_output"], asynchronous=asynchronous)
    checked_keep = _check_output_keep(p["output_keep"])
    cl = _check_limits(p, defaults())
    det: DeterminismConfig | None = p["determinism"]
    target = _resolve_run_target(
        program=program,
        argv=checked_argv,
        snapshot=p["snapshot"],
        artifacts=p["artifacts"],
        tools=checked_tools,
        results_mode=results_mode,
        import_path=checked_import_path,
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
    )
    return _start_prepared_run(
        target=target,
        fs_layout=fs_layout,
        checked_env=checked_env,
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
    )


def _build_run_config(
    *,
    target: _RunTarget,
    inline_mounts: list[dict[str, Any]],
    guest_home: str,
    checked_env: dict[str, str],
    checked_stdin: bytes,
    stream_output: bool,
    checked_keep: Literal["head", "tail"],
    door_enabled: bool,
    router: _DoorRouter,
    limits: _CheckedLimits,
    determinism: DeterminismConfig | None,
) -> dict[str, Any]:
    return {
        "entrypoint": target.entrypoint,
        "args": target.guest_args,
        "env": {**BASE_ENV, "HOME": guest_home, **checked_env},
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


def _start_prepared_run(
    *,
    target: _RunTarget,
    fs_layout: _FsLayout,
    checked_env: dict[str, str],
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
) -> dict[str, Any]:
    native_grants, inline_mounts, dispatcher, guest_home, private_root = fs_layout
    feed_to_end: OutputFeed | None = None
    if isinstance(checked_on_output, OutputFeed):
        checked_on_output._claim()
        feed_to_end = checked_on_output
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
        checked_stdin=checked_stdin,
        stream_output=checked_on_output is not None,
        checked_keep=checked_keep,
        door_enabled=door_enabled,
        router=router,
        limits=limits,
        determinism=determinism,
    )
    judge_ctx: dict[str, Any] = {"artifacts_dirs": target.artifact_dirs}
    try:
        machine = target.engine.start_step_machine(
            target.pre, run_cfg, native_grants, judge_ctx, target.native_snap
        )
    except BaseException as exc:
        router.close()
        if private_root is not None:
            private_root.cleanup()
        if feed_to_end is not None:
            feed_to_end._end()
        raise translate_native_error(exc) from None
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


async def _run_async_impl(
    params: Mapping[str, Any], executor: concurrent.futures.Executor | None
) -> Completed:
    loop = asyncio.get_running_loop()
    ctx = _validate_and_prepare_run(params, asynchronous=True, loop=loop)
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


def run(
    argv: Iterable[str],
    *,
    program: str = "python",
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    import_path: Iterable[str] = (),
    env: Mapping[str, str] | None = None,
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
    """Run one sandboxed program synchronously and return its `Completed` result."""
    return _run_sync_impl(locals())


async def run_async(
    argv: Iterable[str],
    *,
    program: str = "python",
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    import_path: Iterable[str] = (),
    env: Mapping[str, str] | None = None,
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
    """Run one sandboxed program asynchronously without holding worker threads across awaits."""
    params = dict(locals())
    exec_arg = params.pop("executor")
    return await _run_async_impl(params, exec_arg)


def _run_wasm_impl(p: Mapping[str, Any]) -> Completed:
    wasm = p["wasm"]
    wasm_bytes = (
        bytes(wasm)
        if isinstance(wasm, (bytes, bytearray, memoryview))
        else Path(os.fspath(wasm)).read_bytes()
    )
    checked_argv = _check_argv(p["argv"])
    checked_root = _check_root(p["root"])
    checked_grants = _check_grants(p["grants"])
    checked_mounts = _check_mounts(p["mounts"], checked_grants, checked_root)
    checked_env = _check_env(p["env"])
    checked_stdin = _check_stdin(p["stdin"])
    host = _check_sync_host(p["host"])
    checked_on_output = _check_on_output(p["on_output"], asynchronous=False)
    checked_keep = _check_output_keep(p["output_keep"])
    cl = _check_limits(p, defaults())
    det: DeterminismConfig | None = p["determinism"]
    canon_nans = det.canonicalize_nans if det is not None else False
    engine = process().run_engine(cache_dir=None, disable_cache=False, canonicalize_nans=canon_nans)
    try:
        pre = engine.prepare_arbitrary_wasm(wasm_bytes, host is not None)
    except BaseException as exc:
        raise translate_native_error(exc) from None
    fs_layout = _prepare_filesystem_layout(
        root=checked_root,
        grants=checked_grants,
        mounts=checked_mounts,
        python_stdlib_zip=None,
        python_version_tag=None,
        memory_bytes=cl.memory_bytes,
    )
    target = _RunTarget(
        engine=engine,
        pre=pre,
        guest_args=list(checked_argv) or ["guest.wasm"],
        entrypoint=p["entrypoint"],
        stdlib_zip=None,
        ver_tag=None,
        native_snap=None,
        image_sha=None,
        artifact_dirs=_artifacts.best_effort_artifact_dirs(),
    )
    ctx = _start_prepared_run(
        target=target,
        fs_layout=fs_layout,
        checked_env=checked_env,
        checked_stdin=checked_stdin,
        checked_on_output=checked_on_output,
        checked_keep=checked_keep,
        host=host,
        tools=None,
        gate=None,
        results_mode=None,
        limits=cl,
        determinism=det,
        cancel=p["cancel"],
        loop=None,
    )
    machine = ctx["machine"]
    try:
        done = _drive_step_machine_sync(
            machine,
            dispatcher=ctx["dispatcher"],
            router=ctx["router"],
            relay=ctx["relay"],
            cancel=ctx["cancel"],
        )
        return _build_completed(
            done["output"], dispatcher=ctx["dispatcher"], router=ctx["router"], image_sha256=None
        )
    finally:
        machine.close()
        ctx["router"].close()
        if ctx["private_root"] is not None:
            ctx["private_root"].cleanup()


def run_wasm(
    wasm: bytes | bytearray | memoryview | str | os.PathLike[str],
    argv: Iterable[str] = (),
    *,
    entrypoint: str = "command",
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    env: Mapping[str, str] | None = None,
    stdin: bytes | bytearray | memoryview | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    fuel: int | None = None,
    deadline_s: float | None = _UNSET,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    cancel: threading.Event | None = None,
    max_file_calls: int | None = _UNSET,
    max_host_request_bytes: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
    on_output: Callable[[OutputChunk], object] | None = None,
    output_keep: Literal["head", "tail"] = "head",
    determinism: DeterminismConfig | None = None,
) -> Completed:
    """Compile and run an arbitrary untrusted `.wasm` module through the process-private in-memory
    LRU cache (never persisted to disk `.cwasm`), enforcing strict two-channel import validation."""
    return _run_wasm_impl(locals())
