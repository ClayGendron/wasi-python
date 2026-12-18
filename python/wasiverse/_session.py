"""Persistent sandbox `Session` with explicit lifecycle state machine and injectable-clock reaper.

Runs on an on-demand `NativeEngine` (`PoolConfig::on_demand()`) so idle sessions never starve
one-shot pooled runs, and drives `NativeTurnStepMachine` so `Session.run_async()` never holds a
worker thread across async Python mounts, tools, gates, or sleeps.
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import dataclasses
import datetime
import enum
import os
import threading
import weakref
from collections.abc import Callable, Iterable, Mapping
from pathlib import Path
from typing import TYPE_CHECKING, Any, Literal

from wasiverse import _artifacts, _drive, _mounts, _results, _run, _runner
from wasiverse._process import process, translate_native_error
from wasiverse._types import (
    _UNSET,
    DEFAULT_SESSION_IDLE_S,
    DEFAULT_SESSION_LIFETIME_S,
    DEFAULT_SESSION_SHUTDOWN_S,
    Artifacts,
    ArtifactsMissing,
    Completed,
    DeterminismConfig,
    Grant,
    HandleMount,
    Mount,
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


_CANNOT_ENTER = "wasiverse: cannot enter working directory "


def _cleanup_private_root(root: _runner._PrivateRoot) -> None:
    root.cleanup()


def _finalize_session_resources(
    owner_pid: int,
    native: Any,
    sync_fs_cb: Any,
    private_root: _runner._PrivateRoot | _DoorRoot | None,
    tool_loop: Any | None,
) -> None:
    if os.getpid() != owner_pid:
        return
    try:
        native.close(sync_fs_cb)
    except Exception:
        pass
    if tool_loop is not None:
        try:
            tool_loop.close()
        except Exception:
            pass
    if private_root is not None:
        private_root.cleanup()


def _finalize_door_session(owner_pid: int, native: Any) -> None:
    """Close a session the caller dropped unclosed; a forked child lets its copy go unrun."""
    try:
        if os.getpid() != owner_pid:
            native.forget()
        else:
            native.close()
    except Exception:
        pass


def _at_front_door(p: Mapping[str, Any], tools: Any, results_mode: str | None) -> bool:
    """Whether the front door runs the session. Tools and results, a Python set given by its
    files, and Python's plain file still take the engine directly."""
    return (
        tools is None
        and results_mode is None
        and p["artifacts"] is None
        and p["snapshot"] is not False
    )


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


@dataclasses.dataclass(frozen=True)
class _SessionTarget:
    """The file a session opens and what its program needs beside it.

    Python's carry its standard library, its version tag and, from a `Snapshot`, the image to
    start from. Another program's carry its reactor file and the library it mounts, if any."""

    wasm_file: Path
    wasm_sha256: str | None
    allow_host_door: bool
    artifact_dirs: list[str]
    use_snap_bin: bool = False
    stdlib_zip: Path | None = None
    stdlib_sha256: str = ""
    ver_tag: str | None = None
    perl_stdlib_zip: Path | None = None
    native_snap: Any = None
    parent_sha: str | None = None


def _load_session_module(
    target: _SessionTarget,
    cache_dir: str | os.PathLike[str] | None | bool,
    determinism: DeterminismConfig | None,
) -> tuple[Any, Any]:
    """The session engine and the session's module, compiled or read from the cache and
    checked against its digest."""
    cache_path, disable_cache = _artifacts.resolve_cache_dir(cache_dir)
    canon_nans = determinism.canonicalize_nans if determinism is not None else False
    engine = process().session_engine(
        cache_dir=cache_path, disable_cache=disable_cache, canonicalize_nans=canon_nans
    )
    pre = process().load_pre_module(
        engine,
        str(target.wasm_file),
        expected_sha256=target.wasm_sha256,
        allow_host_door=target.allow_host_door,
    )
    return engine, pre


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
        mounts: Iterable[Mount | HandleMount] = (),
        import_path: Iterable[str] = (),
        local_imports: bool = False,
        env: Mapping[str, str] | None = None,
        cwd: str | None = None,
        host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
        snapshot: bool | Snapshot = True,
        fuel: int | None = None,
        deadline_s: float | None = _UNSET,
        memory_bytes: int | None = _UNSET,
        output_bytes: int | None = _UNSET,
        cache_dir: str | os.PathLike[str] | None | bool = None,
        artifacts: Artifacts | None = None,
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
        self._init_from_params(params)

    def _init_fields(self) -> None:
        """The session's state before it opens."""
        self._owner_pid = os.getpid()
        self._door = False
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
        self._private_root: _runner._PrivateRoot | _DoorRoot | None = None
        self._root_finalizer: weakref.finalize[Any, Any] | None = None
        self._tool_bounded: Any = None
        self._tool_loop: Any = None
        self._use_snap_bin: bool = True
        self._metered: bool = False
        self._had_completed_turn: bool = False
        self._turn_thread_id: int | None = None
        self._active_turn_cancel: _TurnCancel | None = None

    def _init_from_params(self, p: Mapping[str, Any]) -> None:
        self._init_fields()
        self._argv0 = _runner._check_program(p["program"], entry="Session")
        entry = _artifacts.session_program(self._argv0)
        self._program = str(entry["name"])
        python = self._program == "python"
        self._local_imports = _runner._check_local_imports(
            p["local_imports"], python=python, argv=()
        )
        checked_root = _runner._check_root(p["root"])
        checked_grants = _runner._check_grants(p["grants"], reserve_stdlib=python)
        checked_mounts = _runner._check_mounts(
            p["mounts"], checked_grants, checked_root, reserve_stdlib=python
        )
        checked_import_path = _runner._check_import_path(
            p["import_path"], checked_grants, checked_mounts, root=checked_root
        )
        checked_env = _runner._check_env(p["env"])
        self._cwd = _runner._check_cwd(
            p["cwd"],
            checked_env,
            checked_grants,
            checked_mounts,
            checked_root,
            reserve_stdlib=python,
        )
        host = _runner._check_sync_host(p["host"])
        checked_tools, checked_gate = _runner._check_tools(p["tools"], p["gate"], host)
        results_mode = _results._check_results(p["results"], p["figures"], host, ())
        if not python:
            _runner._refuse_what_python_alone_has(
                self._argv0,
                entry="session",
                import_path=checked_import_path,
                results_mode=results_mode,
                artifacts=p["artifacts"],
                snapshot=p["snapshot"],
            )
        cl = _runner._check_limits(p)
        eff_idle, eff_life, eff_shut = _session_bounds(p)
        self._door = _at_front_door(p, checked_tools, results_mode)
        if self._door:
            return self._open_at_front_door(
                _run.Layout(checked_root, checked_grants, checked_mounts),
                (eff_idle, eff_life, eff_shut),
                p,
                env=checked_env,
                host=host,
                import_path=checked_import_path,
                cl=cl,
            )
        self._init_session_state(
            checked_root=checked_root,
            checked_grants=checked_grants,
            checked_mounts=checked_mounts,
            checked_import_path=checked_import_path,
            checked_env=checked_env,
            host=host,
            checked_tools=checked_tools,
            checked_gate=checked_gate,
            results_mode=results_mode,
            cl=cl,
            eff_idle=eff_idle,
            eff_life=eff_life,
            eff_shut=eff_shut,
            snapshot=p["snapshot"],
            artifacts=p["artifacts"],
            cache_dir=p["cache_dir"],
            determinism=p["determinism"],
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
        cl: _runner._CheckedLimits,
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
        )
        opts.update(idle_s=idle, lifetime_s=life, shutdown_s=shut)
        dispatcher = _run.dispatcher(layout.mounts, cl)
        door = _run.front_door(p["cache_dir"], determinism, None)

        def serve(req: dict[str, Any]) -> dict[str, Any]:
            return dispatcher.handle_sync(0, req)

        self._dispatcher = dispatcher
        self._raw_host = host
        self._metered = cl.fuel is not None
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
        if self._door:
            native.close()
        else:
            native.close(self._sync_fs_callback)

    def _session_target(
        self,
        snapshot: bool | Snapshot,
        artifacts: Artifacts | None,
        memory_bytes: int | None,
        tools: tuple[Tool, ...] | None,
    ) -> _SessionTarget:
        """Find and verify the file this session opens, before any engine is made."""
        from wasiverse._snapshot import Snapshot

        if not isinstance(snapshot, (bool, Snapshot)):
            raise TypeError(f"snapshot must be bool or Snapshot, not {type(snapshot).__name__}")
        if self._program == "python":
            return self._python_target(snapshot, artifacts, memory_bytes, tools)
        spec = _artifacts._resolve_session_file(self._argv0)
        dirs = [str(spec.wasm_path.parent)]
        if spec.stdlib_path is not None:
            dirs.append(str(spec.stdlib_path.parent))
        native_snap = None
        if isinstance(snapshot, Snapshot):
            native_snap = _runner._check_start_image(snapshot, self._program, memory_bytes)
        return _SessionTarget(
            wasm_file=spec.wasm_path,
            wasm_sha256=spec.expected_sha256,
            allow_host_door=spec.allow_host_door,
            artifact_dirs=list(dict.fromkeys([*dirs, *_artifacts.best_effort_artifact_dirs()])),
            stdlib_sha256=(
                _artifacts._digest(spec.stdlib_path) if spec.stdlib_path is not None else ""
            ),
            perl_stdlib_zip=spec.stdlib_path if spec.name == "perl" else None,
            native_snap=native_snap,
            parent_sha=snapshot.origin.image_sha256 if isinstance(snapshot, Snapshot) else None,
        )

    def _python_target(
        self,
        snapshot: bool | Snapshot,
        artifacts: Artifacts | None,
        memory_bytes: int | None,
        tools: tuple[Tool, ...] | None,
    ) -> _SessionTarget:
        from wasiverse._snapshot import Snapshot

        use_snap_bin = True if isinstance(snapshot, Snapshot) else bool(snapshot)
        if artifacts is not None:
            if not isinstance(artifacts, Artifacts):
                raise TypeError(
                    f"artifacts must be Artifacts or None, not {type(artifacts).__name__}"
                )
            found, checked_bin, checked_zip = artifacts, None, None
        else:
            found, checked = _artifacts._found_and_checked(use_snap_bin)
            checked_bin, checked_zip = checked.binary, checked.zip
        native_snap = None
        parent_sha: str | None = None
        if isinstance(snapshot, Snapshot):
            bin_sha = checked_bin or _artifacts._digest(found.snapshot)
            zip_sha = checked_zip or _artifacts._digest(found.stdlib_zip)
            try:
                snapshot._native.check("python", bin_sha, zip_sha, memory_bytes)
            except BaseException as exc:
                raise translate_native_error(exc) from None
            native_snap = snapshot._native
            parent_sha = snapshot.origin.image_sha256
        if tools is not None and not _artifacts._has_guest_package(found.manifest):
            raise ArtifactsMissing(
                f"{found.manifest} has no guest tools package; tools= requires a set built with it"
            )
        if self._local_imports:
            _artifacts._require_local_imports(found.manifest)
        return _SessionTarget(
            wasm_file=found.snapshot if use_snap_bin else found.plain,
            wasm_sha256=checked_bin,
            allow_host_door=True,
            artifact_dirs=[str(found.manifest.parent)],
            use_snap_bin=use_snap_bin,
            stdlib_zip=found.stdlib_zip,
            stdlib_sha256=checked_zip or _artifacts._digest(found.stdlib_zip),
            ver_tag=_artifacts._version_tag(found.manifest),
            native_snap=native_snap,
            parent_sha=parent_sha,
        )

    def _guest_start(
        self, checked_env: dict[str, str], checked_import_path: tuple[str, ...], home: str
    ) -> tuple[list[str], dict[str, str]]:
        """The session's argv and environment. Python's carry the host's flags, the import path and
        the runtime's variables; another program's are its name as the caller gave it and the
        caller's environment alone, as a run of it has."""
        if self._program != "python":
            return [self._argv0], dict(checked_env)
        args = [
            _runner.ARGV0,
            *_results._flag(self._results_mode),
            *_runner._local_flag(self._local_imports),
            *(str.__str__(e) for e in checked_import_path),
        ]
        return args, {**_runner.BASE_ENV, "HOME": home, **checked_env}

    def _init_session_state(
        self,
        *,
        checked_root: str | bool | None,
        checked_grants: tuple[Grant, ...],
        checked_mounts: tuple[Mount | HandleMount, ...],
        checked_import_path: tuple[str, ...],
        checked_env: dict[str, str],
        host: Callable[[bytes], bytes | bytearray | memoryview] | None,
        checked_tools: tuple[Tool, ...] | None,
        checked_gate: Callable[[ToolCall], Any] | None,
        results_mode: str | None,
        cl: _runner._CheckedLimits,
        eff_idle: float | None,
        eff_life: float | None,
        eff_shut: float,
        snapshot: bool | Snapshot,
        artifacts: Artifacts | None,
        cache_dir: str | os.PathLike[str] | None | bool,
        determinism: DeterminismConfig | None,
    ) -> None:
        from wasiverse._snapshot import Snapshot

        target = self._session_target(snapshot, artifacts, cl.memory_bytes, checked_tools)
        engine, pre = _load_session_module(target, cache_dir, determinism)
        native_grants, inline_mounts, dispatcher, guest_home, private_root = (
            _runner._prepare_filesystem_layout(
                root=checked_root,
                grants=checked_grants,
                mounts=checked_mounts,
                python_stdlib_zip=target.stdlib_zip,
                python_version_tag=target.ver_tag,
                memory_bytes=cl.memory_bytes,
                fixed_home=snapshot.origin.home if isinstance(snapshot, Snapshot) else None,
                perl_stdlib_zip=target.perl_stdlib_zip,
            )
        )
        self._store_session_fields(
            use_snap_bin=target.use_snap_bin,
            private_root=private_root,
            dispatcher=dispatcher,
            guest_home=guest_home,
            checked_grants=checked_grants,
            checked_mounts=checked_mounts,
            checked_env=checked_env,
            snapshot_sha=target.wasm_sha256 or _artifacts._digest(target.wasm_file),
            stdlib_sha=target.stdlib_sha256,
            parent_sha=target.parent_sha,
            results_mode=results_mode,
            host=host,
            checked_tools=checked_tools,
            checked_gate=checked_gate,
            cl=cl,
            eff_idle=eff_idle,
            eff_life=eff_life,
        )
        args, env = self._guest_start(checked_env, checked_import_path, guest_home)
        self._open_native_session(
            engine=engine,
            pre=pre,
            inline_mounts=inline_mounts,
            native_grants=native_grants,
            native_snap=target.native_snap,
            checked_grants=checked_grants,
            args=args,
            env=env,
            checked_import_path=checked_import_path,
            cl=cl,
            eff_shut=eff_shut,
            determinism=determinism,
            artifact_dirs=target.artifact_dirs,
        )

    def _store_session_fields(
        self,
        *,
        use_snap_bin: bool,
        private_root: _runner._PrivateRoot | None,
        dispatcher: _mounts._MountDispatcher,
        guest_home: str,
        checked_grants: tuple[Grant, ...],
        checked_mounts: tuple[Mount | HandleMount, ...],
        checked_env: dict[str, str],
        snapshot_sha: str,
        stdlib_sha: str,
        parent_sha: str | None,
        results_mode: str | None,
        host: Callable[[bytes], bytes | bytearray | memoryview] | None,
        checked_tools: tuple[Tool, ...] | None,
        checked_gate: Callable[[ToolCall], Any] | None,
        cl: _runner._CheckedLimits,
        eff_idle: float | None,
        eff_life: float | None,
    ) -> None:
        self._use_snap_bin = use_snap_bin
        self._metered = cl.fuel is not None
        self._private_root = private_root
        if private_root is not None:
            self._root_finalizer = weakref.finalize(self, _cleanup_private_root, private_root)
        self._dispatcher = dispatcher
        self._guest_home = guest_home
        self._guest_paths = tuple(
            sorted(
                {
                    _runner.ZIP_GUEST,
                    *(g.guest for g in checked_grants),
                    *(m.guest for m in checked_mounts),
                }
            )
        )
        self._env_names = tuple(sorted(checked_env.keys()))
        self._snapshot_sha = snapshot_sha
        self._stdlib_sha = stdlib_sha
        self._parent_sha = parent_sha
        self._results_mode = results_mode
        self._raw_host = host
        self._tools = checked_tools
        self._gate = checked_gate
        self._max_tool_calls = cl.tool_calls
        self._max_tool_request_bytes = cl.tool_request_bytes
        self._max_host_request_bytes = cl.host_request_bytes
        self._default_fuel = cl.fuel
        self._default_deadline = cl.deadline_s
        self._default_output = cl.output_bytes
        self._idle_s = eff_idle
        self._lifetime_s = eff_life
        self._opened_at = process().clock()
        self._last_activity = self._opened_at
        if checked_tools is not None:
            from wasiverse import _tool_host

            self._tool_bounded = _runner._make_tool_bounded(cancel=None, deadline_s=cl.deadline_s)
            self._tool_loop = _tool_host._ToolLoop(loop=None, count=process().adjust_tool_threads)

    def _open_native_session(
        self,
        *,
        engine: Any,
        pre: Any,
        inline_mounts: list[dict[str, Any]],
        native_grants: list[tuple[str, str, bool]],
        native_snap: Any,
        checked_grants: tuple[Grant, ...],
        args: list[str],
        env: dict[str, str],
        checked_import_path: tuple[str, ...],
        cl: _runner._CheckedLimits,
        eff_shut: float,
        determinism: DeterminismConfig | None,
        artifact_dirs: list[str],
    ) -> None:
        door_enabled = (
            self._raw_host is not None or self._tools is not None or self._results_mode is not None
        )
        yield_oversize = self._tools is not None or self._results_mode is not None
        init_door_cap = cl.host_request_bytes
        if self._results_mode is not None and cl.output_bytes is not None:
            init_door_cap = max(
                _results.ESCAPE * cl.output_bytes + _results.ENVELOPE,
                (1 << 20) if self._tools is not None else 0,
            )
        elif self._tools is not None:
            init_door_cap = 1 << 20
        session_cfg: dict[str, Any] = {
            "args": args,
            "env": env,
            "cwd": self._cwd,
            "mounts": inline_mounts,
            "memory_bytes": cl.memory_bytes,
            "fuel_limit": cl.fuel,
            "deadline_s": cl.deadline_s,
            "output_bytes": cl.output_bytes,
            "max_file_calls": cl.file_calls,
            "max_open_files": cl.open_files,
            "host_door_enabled": door_enabled,
            "max_host_request_bytes": init_door_cap,
            "yield_oversize_door": yield_oversize,
            "determinism": determinism.to_native_dict() if determinism is not None else None,
            "idle_s": self._idle_s,
            "lifetime_s": self._lifetime_s,
            "shutdown_s": eff_shut,
        }
        judge_ctx: dict[str, Any] = {
            "artifacts_dirs": artifact_dirs,
            "extra_protected_dirs": _runner._import_path_protected_dirs(
                checked_import_path, checked_grants
            ),
        }
        try:
            self._native = engine.open_session(
                pre, session_cfg, native_grants, judge_ctx, native_snap, self._sync_fs_callback
            )
        except BaseException as exc:
            self._finish_ended_locked("open failed", "skipped")
            raise translate_native_error(exc) from None
        self._install_finalizer()
        self._transition(_SessionPhase.OPEN)
        process().register_session(self)

    def _install_finalizer(self) -> None:
        if self._root_finalizer is not None:
            self._root_finalizer.detach()
        dispatcher = self._dispatcher

        def _gc_sync_fs(seq: int, req: dict[str, Any]) -> dict[str, Any]:
            if req.get("kind") == "fs":
                return dispatcher.handle_sync(seq, req)
            return {"seq": seq, "kind": "slept"}

        self._root_finalizer = weakref.finalize(
            self,
            _finalize_session_resources,
            self._owner_pid,
            self._native,
            _gc_sync_fs,
            self._private_root,
            self._tool_loop,
        )

    def _transition(self, target: _SessionPhase) -> None:
        allowed = _TRANSITIONS[self._phase]
        if target not in allowed:
            raise SessionEnded(f"invalid session transition {self._phase.value} -> {target.value}")
        self._phase = target

    def _sync_fs_callback(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        if req.get("kind") == "fs":
            return self._dispatcher.handle_sync(seq, req)
        return {"seq": seq, "kind": "slept"}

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
                    raise RuntimeError("checkpoint() requires a turn that returned")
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

    def checkpoint(self) -> Snapshot:
        """Capture a `Snapshot` of this live session's memory."""
        from wasiverse._snapshot import Snapshot

        if not _artifacts.has_snapshots(self._argv0):
            raise ValueError(
                f"{self._argv0!r} has no snapshots, so its session cannot be checkpointed; "
                "programs with snapshots: "
                f"{', '.join(_artifacts.programs_with('supports_snapshots'))}"
            )
        if self._program == "python" and not self._use_snap_bin:
            raise ValueError("checkpoint() requires the snapshot binary")
        native = self._claim_turn_slot(require_completed_turn=True)
        made_at = datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ")
        try:
            if self._door:
                return Snapshot(native.snapshot())
            native_snap = native.checkpoint(
                self._program,
                self._snapshot_sha,
                self._stdlib_sha,
                self._guest_home,
                list(self._guest_paths),
                list(self._env_names),
                made_at,
                self._parent_sha,
            )
            return Snapshot(native_snap)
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
        if not self._metered and eff_fuel is not None:
            raise ValueError("fuel cannot be set on an unmetered session")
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
        checked_stdin = _runner._check_stdin(stdin)
        checked_on_output = _runner._check_on_output(on_output, asynchronous=asynchronous)
        checked_keep = _runner._check_output_keep(output_keep)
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

    def _start_turn_machine(
        self,
        *,
        native: Any,
        checked_code: bytes,
        checked_stdin: bytes,
        checked_on_output: Callable[[OutputChunk], object] | None,
        checked_keep: Literal["head", "tail"],
        eff_fuel: int | None,
        eff_deadline: float | None,
        eff_out: int | None,
        turn_cancel: _TurnCancel,
        loop: asyncio.AbstractEventLoop | None,
    ) -> dict[str, Any]:
        feed_to_end: OutputFeed | None = None
        if isinstance(checked_on_output, OutputFeed):
            checked_on_output._claim()
            feed_to_end = checked_on_output
        turn_ref: list[Any] = []

        def _update_cap(new_cap: int | None) -> None:
            if turn_ref:
                turn_ref[0].set_max_host_request_bytes(new_cap)

        router = _runner._build_door_router(
            raw_host=self._raw_host,
            tools=self._tools,
            gate=self._gate,
            results_mode=self._results_mode,
            max_tool_calls=self._max_tool_calls,
            max_tool_request_bytes=self._max_tool_request_bytes,
            max_host_request_bytes=self._max_host_request_bytes,
            output_bytes=eff_out,
            cancel=turn_cancel,
            deadline_s=eff_deadline,
            loop=loop,
            on_cap_change=_update_cap,
            shared_bounded=self._tool_bounded,
            shared_tool_loop=self._tool_loop,
        )
        native.set_max_host_request_bytes(router.initial_cap)
        turn_cfg: dict[str, Any] = {
            "code": checked_code,
            "stdin": checked_stdin,
            "fuel_limit": eff_fuel,
            "deadline_s": eff_deadline,
            "output_bytes": eff_out,
            "output_keep": checked_keep,
            "stream_output": checked_on_output is not None,
            "override_fuel": True,
            "override_deadline": True,
            "override_output": True,
        }
        try:
            turn_machine = native.start_turn(turn_cfg)
        except BaseException as exc:
            router.close()
            if feed_to_end is not None:
                feed_to_end._end()
            self._release_turn_slot(native, native.ended(), native.shutdown_outcome())
            self._turn_done.set()
            raise translate_native_error(exc) from None
        turn_ref.append(turn_machine)
        return {
            "native": native,
            "turn_machine": turn_machine,
            "router": router,
            "relay": _runner._OutputRelay(checked_on_output, eff_out),
            "feed_to_end": feed_to_end,
            "deadline_s": eff_deadline,
            "turn_cancel": turn_cancel,
        }

    def _begin_turn(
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
        loop: asyncio.AbstractEventLoop | None,
    ) -> dict[str, Any]:
        (
            checked_code,
            checked_stdin,
            checked_on_output,
            checked_keep,
            eff_fuel,
            eff_deadline,
            eff_out,
        ) = self._validate_turn_args(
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
        if self._lifetime_s is not None:
            rem_life = max(0.001, (self._opened_at + self._lifetime_s) - process().clock())
            eff_deadline = rem_life if eff_deadline is None else min(eff_deadline, rem_life)
        turn_cancel = _TurnCancel(cancel)
        native = self._claim_turn_slot(turn_cancel=turn_cancel)
        self._dispatcher.recorder.reset_turn()
        return self._start_turn_machine(
            native=native,
            checked_code=checked_code,
            checked_stdin=checked_stdin,
            checked_on_output=checked_on_output,
            checked_keep=checked_keep,
            eff_fuel=eff_fuel,
            eff_deadline=eff_deadline,
            eff_out=eff_out,
            turn_cancel=turn_cancel,
            loop=loop,
        )

    def _finish_turn_state(
        self,
        native: Any,
        finished_token: Any,
        router: _runner._DoorRouter,
    ) -> Completed:
        try:
            out = native.finish_turn(finished_token, self._sync_fs_callback)
        except BaseException as exc:
            raise translate_native_error(exc) from None
        ended_now = native.ended()
        if ended_now is None:
            self._had_completed_turn = True
        self._release_turn_slot(native, ended_now, native.shutdown_outcome())
        if ended_now is not None and ended_now.startswith(_CANNOT_ENTER):
            # The guest could not enter the session's directory in the first turn's setup, so the
            # turn's code never ran: the session ended at its opening, and the reason is the line.
            raise SessionEnded(ended_now)
        return _runner._build_completed(
            out,
            dispatcher=self._dispatcher,
            router=router,
            image_sha256=self._parent_sha,
        )

    def _abort_turn_state(self, native: Any, default_reason: str) -> None:
        with self._lock:
            self._turn_thread_id = None
            self._active_turn_cancel = None
            reason = "closed" if self._close_requested else default_reason
        try:
            if self._door:
                native.close()
            else:
                native.abort_in_flight_turn(reason)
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
        """Check a turn's arguments, take the session's turn and begin it at the front door."""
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
        answers = _drive.Answers(
            dispatcher=self._dispatcher, host=self._raw_host, on_output=checked_on_output
        )
        return native, answers, turn_cancel, feed

    def _door_abort(
        self, turn: tuple[Any, _drive.Answers, _TurnCancel, OutputFeed | None], reason: str
    ) -> None:
        native, _, _, feed = turn
        if feed is not None:
            feed._end()
        self._abort_turn_state(native, reason)
        self._turn_done.set()

    def _door_finish(
        self,
        turn: tuple[Any, _drive.Answers, _TurnCancel, OutputFeed | None],
        drive: Callable[[], dict[str, Any]],
    ) -> Completed:
        """Drive the turn to its end and give the session back for the next turn."""
        native, answers, _, feed = turn
        try:
            out = drive()
        except BaseException:
            self._door_abort(turn, "error")
            raise
        if feed is not None:
            feed._end()
        ended_now = native.ended()
        if ended_now is None:
            self._had_completed_turn = True
        self._release_turn_slot(native, ended_now, native.shutdown_outcome())
        self._turn_done.set()
        if ended_now is not None and ended_now.startswith(_CANNOT_ENTER):
            raise SessionEnded(ended_now)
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
        if self._door:
            turn = self._door_turn(
                code, fuel, deadline_s, output_bytes, stdin, on_output, output_keep, cancel, False
            )
            return self._door_finish(turn, lambda: _drive.drive_sync(*turn[:2], cancel=turn[2]))
        ctx = self._begin_turn(
            code=code,
            fuel=fuel,
            deadline_s=deadline_s,
            output_bytes=output_bytes,
            stdin=stdin,
            on_output=on_output,
            output_keep=output_keep,
            cancel=cancel,
            asynchronous=False,
            loop=None,
        )
        turn_machine = ctx["turn_machine"]
        native = ctx["native"]
        completed_turn = False
        try:
            done = _runner._drive_step_machine_sync(
                turn_machine,
                dispatcher=self._dispatcher,
                router=ctx["router"],
                relay=ctx["relay"],
                cancel=ctx["turn_cancel"],
                deadline_s=ctx["deadline_s"],
            )
            res = self._finish_turn_state(native, done["finished"], ctx["router"])
            completed_turn = True
            return res
        finally:
            turn_machine.close()
            ctx["router"].close()
            if not completed_turn:
                self._abort_turn_state(native, "error")
            self._turn_done.set()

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
        if self._door:
            turn = self._door_turn(
                code, fuel, deadline_s, output_bytes, stdin, on_output, output_keep, None, True
            )
            try:
                out = await _drive.drive_async(*turn[:2], executor=executor)
            except BaseException:
                self._door_abort(turn, "cancelled")
                raise
            return self._door_finish(turn, lambda: out)
        ctx = self._begin_turn(
            code=code,
            fuel=fuel,
            deadline_s=deadline_s,
            output_bytes=output_bytes,
            stdin=stdin,
            on_output=on_output,
            output_keep=output_keep,
            cancel=None,
            asynchronous=True,
            loop=loop,
        )
        turn_machine = ctx["turn_machine"]
        native = ctx["native"]
        completed_turn = False
        try:
            done = await _runner._drive_step_machine_async(
                turn_machine,
                dispatcher=self._dispatcher,
                router=ctx["router"],
                relay=ctx["relay"],
                executor=executor,
                deadline_s=ctx["deadline_s"],
            )
            res = self._finish_turn_state(native, done["finished"], ctx["router"])
            completed_turn = True
            return res
        finally:
            turn_machine.close()
            ctx["router"].close()
            if ctx["feed_to_end"] is not None:
                ctx["feed_to_end"]._end()
            if not completed_turn:
                self._abort_turn_state(native, "cancelled")
            self._turn_done.set()

    def close(self) -> None:
        """Close cleanly; if a turn is active, cancel it and wait before releasing grants/root."""
        if os.getpid() != self._owner_pid:
            if self._root_finalizer is not None:
                self._root_finalizer.detach()
                self._root_finalizer = None
            self._ended_reason = self._ended_reason or "closed"
            self._shutdown_outcome = self._shutdown_outcome or "skipped"
            self._phase = _SessionPhase.ENDED
            if self._door and self._native is not None:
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
                    cancel_h = (
                        None
                        if self._native is None
                        else self._native
                        if self._door
                        else self._native.cancel_handle()
                    )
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
