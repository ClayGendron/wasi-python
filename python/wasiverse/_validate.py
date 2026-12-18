"""Pure argument validation helpers for `wasiverse` runs, sessions, and snapshots."""

from __future__ import annotations

import os
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, Literal

from wasiverse._mounts import _HANDLE_READ_METHODS, _HANDLE_WRITE_METHODS
from wasiverse._mounts import _READ_METHODS as _MOUNT_READ_METHODS
from wasiverse._mounts import _WRITE_METHODS as _MOUNT_WRITE_METHODS
from wasiverse._types import (
    _UNSET,
    DEFAULT_DEADLINE_S,
    DEFAULT_FILE_CALLS,
    DEFAULT_HOST_REQUEST_BYTES,
    DEFAULT_MEMORY_BYTES,
    DEFAULT_OPEN_FILES,
    DEFAULT_OUTPUT_BYTES,
    DEFAULT_TOOL_CALLS,
    DEFAULT_TOOL_REQUEST_BYTES,
    MAX_MEMORY_BYTES,
    DeterminismConfig,
    Grant,
    Mount,
    OutputChunk,
    OutputFeed,
    _check_positive_float,
    _check_positive_int,
    _check_text,
    _is_async_callable,
)

if TYPE_CHECKING:
    from wasiverse.tools import Tool, ToolCall

ZIP_GUEST = "/usr/local/lib"


def _check_guest_path(
    where: str, value: Any, *, allow_root: bool = False, reserve_stdlib: bool = True
) -> str:
    if not isinstance(value, str):
        raise TypeError(f"{where}: sandbox path must be a str, not {type(value).__name__}")
    path = _check_text(f"{where}: sandbox path", value)
    if not path.startswith("/"):
        raise ValueError(f"{where}: sandbox path must be absolute; got {path!r}")
    if path == "/":
        if allow_root:
            return path
        raise ValueError(f"{where}: sandbox path '/' is reserved for root=")
    if any(part in ("", ".", "..") for part in path.split("/")[1:]):
        raise ValueError(f"{where}: invalid sandbox path {path!r}")
    if reserve_stdlib and (path == ZIP_GUEST or path.startswith(ZIP_GUEST + "/")):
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


def _check_grants(grants: Any, *, reserve_stdlib: bool = True) -> tuple[Grant, ...]:
    if isinstance(grants, (str, bytes, bytearray, Grant)) or not isinstance(grants, Iterable):
        raise TypeError(f"grants must be an iterable of Grant, not {type(grants).__name__}")
    out: list[Grant] = []
    seen: set[str] = set()
    for i, g in enumerate(grants):
        if not isinstance(g, Grant):
            raise TypeError(f"grants[{i}] must be a Grant, not {type(g).__name__}")
        guest = _check_guest_path(
            f"grants[{i}]", g.sandbox_path, allow_root=False, reserve_stdlib=reserve_stdlib
        )
        if type(g.writable) is not bool:
            raise TypeError(f"grants[{i}]: writable must be bool")
        if guest in seen:
            raise ValueError(f"grants[{i}]: duplicate sandbox path {guest!r}")
        seen.add(guest)
        out.append(
            Grant(
                _check_host_path(f"grants[{i}].host_path", g.host_path), guest, writable=g.writable
            )
        )
    return tuple(out)


def _check_mounts(
    mounts: Any, grants: tuple[Grant, ...], root: str | bool | None, *, reserve_stdlib: bool = True
) -> tuple[Mount, ...]:
    if isinstance(mounts, (str, bytes, bytearray, Mount)) or not isinstance(mounts, Iterable):
        raise TypeError(f"mounts must be an iterable of Mount, not {type(mounts).__name__}")
    grant_guests = {g.sandbox_path for g in grants}
    seen: set[str] = set()
    out: list[Mount] = []
    for i, m in enumerate(mounts):
        if not isinstance(m, Mount):
            raise TypeError(f"mounts[{i}] must be a Mount, not {type(m).__name__}")
        guest = _check_guest_path(
            f"mounts[{i}]", m.sandbox_path, allow_root=True, reserve_stdlib=reserve_stdlib
        )
        if type(m.writable) is not bool:
            raise TypeError(f"mounts[{i}]: writable must be bool")
        if guest == "/" and root is not False:
            raise ValueError(
                "a mount at '/' serves the whole filesystem and cannot be combined with root="
            )
        if guest in grant_guests:
            raise ValueError(f"mounts[{i}]: sandbox path {guest!r} collides with a Grant")
        if guest in seen:
            raise ValueError(f"mounts[{i}]: duplicate sandbox path {guest!r}")
        seen.add(guest)
        if not m.serves_handles:
            for req in _MOUNT_READ_METHODS:
                if not callable(getattr(m.provider, req, None)):
                    raise TypeError(f"mounts[{i}].provider is missing method {req!r}")
            if m.writable:
                for req in _MOUNT_WRITE_METHODS:
                    if not callable(getattr(m.provider, req, None)):
                        raise TypeError(f"writable mounts[{i}].provider is missing method {req!r}")
        out.append(m)
    return tuple(out)


def _check_sync_providers(mounts: tuple[Mount, ...], *, async_entry: str) -> None:
    """Refuse a provider method that a synchronous run can reach but can never await.

    Every call of such a method would fail, so the run is refused before any work, naming the
    entry that awaits it. A method that is optional, or one the mount cannot reach, is not read.
    """
    for i, m in enumerate(mounts):
        if m.serves_handles:
            names = _HANDLE_READ_METHODS + (_HANDLE_WRITE_METHODS if m.writable else ())
        else:
            names = _MOUNT_READ_METHODS + (_MOUNT_WRITE_METHODS if m.writable else ())
        for name in names:
            fn = getattr(m.provider, name, None)
            if callable(fn) and _is_async_callable(fn):
                raise TypeError(
                    f"mounts[{i}] at {m.sandbox_path!r}: provider method {name!r} is async, and a "
                    f"synchronous call cannot await it; use {async_entry}"
                )


def _match_import_server(
    entry: str,
    grants: tuple[Grant, ...],
    mounts: tuple[Mount, ...],
    root: str | bool | None,
) -> tuple[str, bool, str] | None:
    best: tuple[int, str, bool, str] | None = None
    if root is not False:
        best = (1, "root", True, "root")
    for j, g in enumerate(grants):
        if entry == g.sandbox_path or entry.startswith(g.sandbox_path + "/"):
            if best is None or len(g.sandbox_path) > best[0]:
                best = (len(g.sandbox_path), "grant", g.writable, f"grants[{j}]")
    for j, m in enumerate(mounts):
        if (
            entry == m.sandbox_path
            or (m.sandbox_path == "/" and entry.startswith("/"))
            or entry.startswith(m.sandbox_path + "/")
        ):
            if best is None or len(m.sandbox_path) > best[0]:
                best = (len(m.sandbox_path), "mount", m.writable, f"mounts[{j}]")
    return None if best is None else (best[1], best[2], best[3])


def _check_import_path(
    import_path: Any,
    grants: tuple[Grant, ...],
    mounts: tuple[Mount, ...],
    root: str | bool | None = False,
) -> tuple[str, ...]:
    if isinstance(import_path, (str, bytes, bytearray)) or not isinstance(import_path, Iterable):
        raise TypeError(f"import_path must be an iterable of str, not {type(import_path).__name__}")
    entries: list[str] = []
    seen: set[str] = set()
    for i, raw in enumerate(import_path):
        entry = _check_guest_path(f"import_path[{i}]", raw, allow_root=True)
        if entry == "/":
            raise ValueError(f"import_path[{i}]: / cannot be on the import path")
        if entry in seen:
            raise ValueError(f"import_path[{i}]: duplicate import_path {entry!r}")
        seen.add(entry)
        srv = _match_import_server(entry, grants, mounts, root)
        if srv is None:
            raise ValueError(f"import_path[{i}] {entry!r}: no grant serves it")
        kind, writable, where = srv
        if kind == "mount":
            raise ValueError(
                f"import_path[{i}] {entry!r} is served by {where}; "
                "only a read-only grant may serve it"
            )
        if writable:
            raise ValueError(
                f"import_path[{i}] {entry!r} is served by {where}, which is writable; "
                "only a read-only grant may serve it"
            )
        prefix = entry + "/"
        for j, g in enumerate(grants):
            if g.writable and g.sandbox_path.startswith(prefix):
                raise ValueError(f"import_path[{i}] {entry!r}: writable grants[{j}] lies under it")
        for j, m in enumerate(mounts):
            if m.sandbox_path.startswith(prefix):
                raise ValueError(f"import_path[{i}] {entry!r}: mounts[{j}] lies under it")
        entries.append(str.__str__(entry))
    return tuple(entries)


def _import_path_protected_dirs(
    import_path: tuple[str, ...],
    grants: tuple[Grant, ...],
) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for i, entry in enumerate(import_path):
        best: tuple[int, int, Grant] | None = None
        for j, g in enumerate(grants):
            if not g.writable and (
                entry == g.sandbox_path or entry.startswith(g.sandbox_path + "/")
            ):
                if best is None or len(g.sandbox_path) > best[0]:
                    best = (len(g.sandbox_path), j, g)
        if best is not None:
            _, j, g = best
            label = f"import_path[{i}] {entry!r} (served by grants[{j}], whose folder holds it)"
            out.append((label, str(g.host_path)))
    return out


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


def _check_cwd(
    cwd: Any,
    env: Mapping[str, str],
    grants: tuple[Grant, ...],
    mounts: tuple[Mount, ...],
    root: str | bool | None,
    *,
    reserve_stdlib: bool,
) -> str | None:
    """Check the call's working directory with the core's own rule, before any module is compiled
    or loaded: its type, its spelling, `PWD` in `env` (`cwd` is the only way to say it), then
    whether the call's root, a grant or a mount serves it. The core checks again at the start."""
    if cwd is not None and not isinstance(cwd, str):
        raise TypeError(f"cwd must be a str or None, not {type(cwd).__name__}")
    checked = None if cwd is None else _check_text("cwd", cwd)
    served = (["/"] if root is not False else []) + [g.sandbox_path for g in grants]
    served += [m.sandbox_path for m in mounts]
    from wasiverse._process import process, translate_native_error

    native = process().load_native()
    try:
        native.native_check_cwd(checked, list(env), served)
    except BaseException as exc:
        raise translate_native_error(exc) from None
    if (
        checked is not None
        and reserve_stdlib
        and (checked == ZIP_GUEST or checked.startswith(ZIP_GUEST + "/"))
    ):
        raise ValueError(f"cwd {checked!r} is reserved for the runtime ({ZIP_GUEST})")
    return checked


def _check_stdin(stdin: Any) -> bytes:
    if stdin is None:
        return b""
    if not isinstance(stdin, (bytes, bytearray, memoryview)):
        raise TypeError(f"stdin must be bytes-like or None, not {type(stdin).__name__}")
    return bytes(stdin)


def _check_program(program: Any, *, entry: str) -> str:
    """The program's name, the first argument of `run`, `run_async` and `Session`. A list in its
    place is an argv given without the name, so the message shows the order the call takes."""
    if isinstance(program, str) and program:
        return program
    got = "an empty str" if isinstance(program, str) else type(program).__name__
    if entry == "Session":
        raise TypeError(
            f'open_session() takes the program name first, as in open_session("python"); got {got}'
        )
    if entry == "make_snapshot":
        raise TypeError(
            "make_snapshot() takes the program name first, as in "
            f'make_snapshot("python", "import json"); got {got}'
        )
    shown = 'run("python", ["-c", "pass"])'
    if entry == "run_async":
        shown = 'await run_async("python", ["-c", "pass"])'
    raise TypeError(
        f"{entry}() takes the program name first and its arguments second, as in {shown}; got {got}"
    )


def _check_argv(argv: Any) -> tuple[str, ...]:
    if isinstance(argv, (str, bytes, bytearray)) or not isinstance(argv, Iterable):
        raise TypeError(f"args must be an iterable of str, not {type(argv).__name__}")
    return tuple(_check_text(f"args[{i}]", a) for i, a in enumerate(argv))


LOCAL_IMPORTS_FLAG = "-Xhost-local-imports"


def _check_local_imports(value: Any, *, python: bool, argv: tuple[str, ...]) -> bool:
    """`local_imports`, before any work: a bool, and on only for the Python program. A Python
    caller's argv may not begin with the flag that carries it to the guest, on or off, so a caller
    cannot turn on what the embedder left off."""
    if type(value) is not bool:
        raise TypeError(f"local_imports must be True or False; got {type(value).__name__}")
    if value and not python:
        raise ValueError(
            "local_imports= is for the Python program alone: "
            "other programs reach the files beside them by their own rules"
        )
    if python and argv and argv[0] == LOCAL_IMPORTS_FLAG:
        raise ValueError(
            f"argv may not begin with {LOCAL_IMPORTS_FLAG}: pass local_imports= instead"
        )
    return value


def _local_flag(on: bool) -> list[str]:
    """The guest's argument for `local_imports`, placed with the host's other flags."""
    return [LOCAL_IMPORTS_FLAG] if on else []


def _check_entrypoint(value: Any) -> str:
    entry = _check_text("entrypoint", value)
    if not entry:
        raise ValueError("entrypoint must not be empty")
    return entry


def _check_wasm_source(wasm: Any) -> bytes | str:
    """Return a bytes-like module as a private copy, or a path to read it from, as a `str`."""
    if isinstance(wasm, (bytes, bytearray, memoryview)):
        return bytes(wasm)
    try:
        path = os.fspath(wasm)
    except TypeError:
        raise TypeError(
            f"wasm must be bytes-like or a str or os.PathLike[str], not {type(wasm).__name__}"
        ) from None
    if not isinstance(path, str):
        raise TypeError("wasm path must be a str or os.PathLike[str], not bytes")
    return path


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


def _claim_output_feed(on_output: Callable[[OutputChunk], object] | None) -> OutputFeed | None:
    """Claim an `OutputFeed` for this call, refusing one that has served a call already.

    It runs on the calling thread after every other argument check, so a reused feed is refused
    before any folder is made or any work is scheduled, and a feed is not used up by a call that
    an argument check refuses.
    """
    if not isinstance(on_output, OutputFeed):
        return None
    on_output._claim()
    return on_output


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


def _check_limits(p: Mapping[str, Any]) -> _CheckedLimits:
    """The call's limits: each one it names, checked, and the built-in value for each it omits."""

    def _opt_int(key: str, default: int | None, *, allow_zero: bool = True) -> int | None:
        val = p.get(key, _UNSET)
        return default if val is _UNSET else _check_positive_int(key, val, allow_zero=allow_zero)

    def _opt_float(key: str, default: float | None) -> float | None:
        val = p.get(key, _UNSET)
        return default if val is _UNSET else _check_positive_float(key, val)

    eff_mem = _opt_int("memory_bytes", DEFAULT_MEMORY_BYTES, allow_zero=False)
    if eff_mem is not None and eff_mem > MAX_MEMORY_BYTES:
        raise ValueError(f"memory_bytes cannot exceed 4 GiB ({MAX_MEMORY_BYTES})")
    det = p.get("determinism")
    if det is not None and not isinstance(det, DeterminismConfig):
        raise TypeError(f"determinism must be DeterminismConfig or None, not {type(det).__name__}")
    return _CheckedLimits(
        fuel=_check_positive_int("fuel", p.get("fuel"), allow_zero=True),
        deadline_s=_opt_float("deadline_s", DEFAULT_DEADLINE_S),
        memory_bytes=eff_mem,
        output_bytes=_opt_int("output_bytes", DEFAULT_OUTPUT_BYTES),
        file_calls=_opt_int("max_file_calls", DEFAULT_FILE_CALLS),
        tool_calls=_opt_int("max_tool_calls", DEFAULT_TOOL_CALLS),
        host_request_bytes=_opt_int("max_host_request_bytes", DEFAULT_HOST_REQUEST_BYTES),
        tool_request_bytes=_opt_int("max_tool_request_bytes", DEFAULT_TOOL_REQUEST_BYTES),
        open_files=_opt_int("max_open_files", DEFAULT_OPEN_FILES, allow_zero=False),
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


_RESULTS_FLAG = "-Xhost-results"
_FIGURES_FLAG = "-Xhost-results=figures"


def _check_results(results: Any, figures: Any, host: Any, argv: tuple[str, ...]) -> str | None:
    for name, flag in (("results", results), ("figures", figures)):
        if type(flag) is not bool:
            raise TypeError(f"{name} must be True or False; got {type(flag).__name__}")
    if figures and not results:
        raise TypeError("figures= without results= sends nothing: pass results=True too")
    if results and host is not None:
        raise TypeError(
            "results and host cannot be used together: the displays come through the import "
            "that host hands to your function; pass one"
        )
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in (_RESULTS_FLAG, _FIGURES_FLAG):
            raise ValueError(f"argv may not pass {a} before the program: pass results= instead")
        if a in ("-c", "-m") or a == "-" or not a.startswith("-"):
            break
        i += 2 if a == "-X" else 1
    if not results:
        return None
    return "figures" if figures else "results"
