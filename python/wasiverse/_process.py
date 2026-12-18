"""Single owner of Python-side process state, locks, engines, executors, sessions, and fork hooks.

Documented lock acquisition order (never acquire out of order):
1. `_process.lock` (engine map, executor, live session weakset)
2. Core locks inside `wasiverse._native` (`live_dirs -> cache -> ticker`)

Warning callbacks from `wasiverse-core` are dispatched after core releases all internal locks and
never acquire `_process.lock`.
"""

from __future__ import annotations

import atexit
import concurrent.futures
import os
import threading
import time
import warnings
import weakref
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from wasiverse._types import (
    DEFAULT_MEMORY_BYTES,
    Completed,
    NotInstalled,
    NotSupported,
    SessionEnded,
    SnapshotFailed,
    SnapshotMismatch,
    UnknownProgram,
    _default_async_workers,
)

if TYPE_CHECKING:
    from wasiverse import _native
    from wasiverse._session import Session


class _Process:
    """Process-wide singleton state container reset automatically after `os.fork()`."""

    def __init__(self) -> None:
        self.lock = threading.RLock()
        self._native_mod: Any = None
        self._front_doors: dict[
            tuple[str | None, str | None, bool, bool, bool, str | None], Any
        ] = {}
        self._run_engines: dict[tuple[str | None, bool, bool], _native.NativeEngine] = {}
        self._session_engines: dict[tuple[str | None, bool, bool], _native.NativeEngine] = {}
        self._pre_modules: dict[
            tuple[int, str, bool], tuple[tuple[int, int, int, int, int], _native.NativePreModule]
        ] = {}
        self._executor: concurrent.futures.ThreadPoolExecutor | None = None
        self._sessions: weakref.WeakSet[Session] = weakref.WeakSet()
        self._reaper_stop = threading.Event()
        self._reaper_thread: threading.Thread | None = None
        self.clock: Callable[[], float] = time.monotonic
        self.digests: dict[tuple[str, int, int, int, int, int], str] = {}
        self.versions: dict[tuple[str, int, int, int, int, int], str] = {}
        self.guest_packages: dict[str, tuple[tuple[int, int, int, int, int], bool]] = {}
        self.host_features: dict[str, tuple[tuple[int, int, int, int, int], frozenset[str]]] = {}
        self.packages: dict[tuple[str, int, int, int, int, int], tuple[Any, ...]] = {}
        self._catalog: Any = None
        self._tool_threads_running: int = 0
        self._abandoned_tool_threads: int = 0
        self._warning_installed: bool = False

    def load_native(self) -> Any:
        """Lazily import `wasiverse._native` and install the lock-free warning bridge once."""
        if self._native_mod is not None:
            return self._native_mod
        from wasiverse import _native as native

        with self.lock:
            self._native_mod = native
            if not self._warning_installed:
                native.native_set_warning_callback(_forward_core_warning)
                self._warning_installed = True
            if self._tool_threads_running > 0:
                native.native_set_tool_threads_delta(self._tool_threads_running)
        return native

    def catalog(self, parse: Callable[[], Any]) -> Any:
        """Return the parsed catalogue, parsing it with `parse` on the first call in a process."""
        with self.lock:
            if self._catalog is None:
                self._catalog = parse()
            return self._catalog

    def reset_catalog(self) -> None:
        """Forget the parsed catalogue, so a check that supplies another manifest is read afresh."""
        with self.lock:
            self._catalog = None

    def get_executor(self) -> concurrent.futures.ThreadPoolExecutor:
        """Return the process-owned worker pool of the async entries that are given no
        `executor=`: the CPU count's workers, at most 8, made at the first use."""
        with self.lock:
            if self._executor is None:
                self._executor = concurrent.futures.ThreadPoolExecutor(
                    max_workers=_default_async_workers(),
                    thread_name_prefix="wasiverse-worker",
                )
            return self._executor

    def front_door(
        self,
        *,
        cache_dir: str | None,
        disable_cache: bool,
        canonicalize_nans: bool = False,
        memory_bytes: int | None = DEFAULT_MEMORY_BYTES,
        catalogue: str | None = None,
    ) -> Any:
        """Return the front door over the store `$WASIVERSE_ARTIFACTS` names, else the default
        one, kept for the process. A run of at most 1 GiB uses a pooled engine; a larger one, or
        one with no memory limit, an engine that makes each instance on demand. `catalogue`, as
        JSON, stands in for the built-in catalogue."""
        native = self.load_native()
        store = os.environ.get("WASIVERSE_ARTIFACTS") or None
        pooled = memory_bytes is not None and memory_bytes <= DEFAULT_MEMORY_BYTES
        key = (store, cache_dir, disable_cache, canonicalize_nans, pooled, catalogue)
        with self.lock:
            door = self._front_doors.get(key)
            if door is None:
                try:
                    door = native.NativeWasiverse(
                        store=store,
                        cache_dir=cache_dir,
                        disable_cache=disable_cache,
                        pooling=pooled,
                        canonicalize_nans=canonicalize_nans,
                        catalogue=catalogue,
                    )
                except BaseException as exc:
                    raise translate_native_error(exc) from None
                self._front_doors[key] = door
            return door

    def run_engine(
        self,
        *,
        cache_dir: str | None,
        disable_cache: bool,
        canonicalize_nans: bool = False,
        memory_bytes: int | None = DEFAULT_MEMORY_BYTES,
    ) -> _native.NativeEngine:
        """Return a pooled `NativeEngine` for <= 1 GiB runs, or on-demand above 1 GiB / uncapped."""
        if memory_bytes is None or memory_bytes > DEFAULT_MEMORY_BYTES:
            return self.session_engine(
                cache_dir=cache_dir,
                disable_cache=disable_cache,
                canonicalize_nans=canonicalize_nans,
            )
        native = self.load_native()
        key = (cache_dir, disable_cache, canonicalize_nans)
        with self.lock:
            eng = self._run_engines.get(key)
            if eng is None:
                eng = native.NativeEngine(
                    pooling=True,
                    max_instances=16,
                    max_memory_bytes=DEFAULT_MEMORY_BYTES,
                    cache_dir=cache_dir,
                    disable_cache=disable_cache,
                    canonicalize_nans=canonicalize_nans,
                )
                self._run_engines[key] = eng
            return eng

    def session_engine(
        self,
        *,
        cache_dir: str | None,
        disable_cache: bool,
        canonicalize_nans: bool = False,
    ) -> _native.NativeEngine:
        """Return an on-demand `NativeEngine` so idle sessions never starve pooled one-shot runs."""
        native = self.load_native()
        key = (cache_dir, disable_cache, canonicalize_nans)
        with self.lock:
            eng = self._session_engines.get(key)
            if eng is None:
                eng = native.NativeEngine(
                    pooling=False,
                    max_instances=16,
                    max_memory_bytes=DEFAULT_MEMORY_BYTES,
                    cache_dir=cache_dir,
                    disable_cache=disable_cache,
                    canonicalize_nans=canonicalize_nans,
                )
                self._session_engines[key] = eng
            return eng

    def load_pre_module(
        self,
        engine: _native.NativeEngine,
        wasm_path: str,
        *,
        expected_sha256: str | None,
        allow_host_door: bool,
    ) -> _native.NativePreModule:
        """Load or compile `wasm_path` and cache the `InstancePre` by file stat stamp."""
        try:
            st = os.stat(wasm_path)
        except OSError as exc:
            raise NotInstalled(f"{wasm_path} cannot be read ({exc})") from None
        stamp = (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns)
        key = (id(engine), os.path.abspath(wasm_path), allow_host_door)
        with self.lock:
            hit = self._pre_modules.get(key)
            if hit is not None and hit[0] == stamp:
                if expected_sha256 is None or hit[1].sha256 == expected_sha256:
                    return hit[1]
        try:
            pre = engine.load_or_compile_file(wasm_path, expected_sha256, allow_host_door)
        except BaseException as exc:
            raise translate_native_error(exc) from None
        with self.lock:
            self._pre_modules[key] = (stamp, pre)
        return pre

    def register_session(self, session: Session) -> None:
        with self.lock:
            self._sessions.add(session)
            self._ensure_reaper_locked()

    def unregister_session(self, session: Session) -> None:
        with self.lock:
            self._sessions.discard(session)

    def _ensure_reaper_locked(self) -> None:
        if self._reaper_thread is not None and self._reaper_thread.is_alive():
            return
        self._reaper_stop.clear()
        t = threading.Thread(
            target=self._reaper_loop,
            name="wasiverse-session-reaper",
            daemon=True,
        )
        t.start()
        self._reaper_thread = t

    def _reaper_loop(self) -> None:
        while not self._reaper_stop.wait(1.0):
            self.reap_sessions()
            with self.lock:
                if not self._sessions:
                    return

    def reap_sessions(self) -> int:
        """Close any open sessions past their idle or lifetime bound using `self.clock()`."""
        now = self.clock()
        with self.lock:
            live = list(self._sessions)
        reaped = 0
        for s in live:
            if s._reap_if_expired(now):
                reaped += 1
        return reaped

    def adjust_tool_threads(self, delta: int) -> int:
        with self.lock:
            self._tool_threads_running = max(0, self._tool_threads_running + delta)
            native = self._native_mod
        if native is not None:
            return int(native.native_set_tool_threads_delta(delta))
        return self._tool_threads_running

    def adjust_abandoned_tool_threads(self, delta: int) -> int:
        with self.lock:
            self._abandoned_tool_threads = max(0, self._abandoned_tool_threads + delta)
            return self._abandoned_tool_threads

    def abandoned_tool_threads(self) -> int:
        with self.lock:
            return self._abandoned_tool_threads

    def shutdown_all(self) -> None:
        self._reaper_stop.set()
        with self.lock:
            sessions = list(self._sessions)
            self._sessions.clear()
            executors = [] if self._executor is None else [self._executor]
            self._executor = None
            native = self._native_mod
        for s in sessions:
            try:
                s.close()
            except Exception:
                pass
        for ex in executors:
            try:
                ex.shutdown(wait=False, cancel_futures=True)
            except Exception:
                pass
        if native is not None:
            try:
                native.native_set_warning_callback(None)
            except Exception:
                pass


def _forward_core_warning(category: str, message: str) -> None:
    warnings.warn(f"[{category}] {message}", RuntimeWarning, stacklevel=2)


def _translate_snapshot_failed(exc: BaseException, msg: str) -> SnapshotFailed:
    args = exc.args
    if len(args) >= 2 and isinstance(args[0], str) and isinstance(args[1], str):
        detail, reason = args[0], args[1]
        completed: Completed | None = None
        if len(args) >= 3 and isinstance(args[2], dict):
            d = args[2]
            completed = Completed(
                exit_code=d["exit_code"],
                stdout=bytes(d["stdout"]),
                stderr=bytes(d["stderr"]),
                trapped=d["trapped"],
                fuel_used=d["fuel_used"],
            )
            if completed.trapped is not None and reason not in ("open file", "exit"):
                reason = "trapped"
        return SnapshotFailed(detail, reason=reason, completed=completed)
    reason = "error"
    detail = msg
    if msg.startswith("snapshot failed (") and "): " in msg:
        sep = msg.index("): ")
        reason = msg[len("snapshot failed (") : sep].replace("_", " ")
        detail = msg[sep + 3 :]
    elif "open file" in msg.lower() or "open descriptor" in msg.lower():
        reason = "open file"
    return SnapshotFailed(detail, reason=reason, completed=None)


def translate_native_error(exc: BaseException) -> BaseException:
    """Translate `_native` exception classes into public `wasiverse` exception types."""
    if _STATE._native_mod is None:
        return exc
    from wasiverse import _native as native

    msg = str(exc)
    if isinstance(exc, native.NativeArtifactsMissing):
        return NotInstalled(msg)
    if isinstance(exc, native.NativeSnapshotMismatch):
        return SnapshotMismatch(msg)
    if isinstance(exc, native.NativeUnknownProgram):
        return UnknownProgram(msg)
    if isinstance(exc, native.NativeNotSupported):
        return NotSupported(msg)
    if isinstance(exc, native.NativeSnapshotFailed):
        return _translate_snapshot_failed(exc, msg)
    if isinstance(exc, native.NativeSessionEnded):
        reason = msg
        for prefix in ("session has ended: ", "the session has ended: "):
            if reason.startswith(prefix):
                reason = reason[len(prefix) :]
                break
        return SessionEnded(reason)
    return exc


_STATE = _Process()


def process() -> _Process:
    """Return the single process-wide state owner."""
    return _STATE


def _reset_after_fork() -> None:
    global _STATE
    _STATE = _Process()


def _install_process_hooks() -> None:
    atexit.register(lambda: _STATE.shutdown_all())
    register_at_fork = getattr(os, "register_at_fork", None)
    if callable(register_at_fork):
        register_at_fork(after_in_child=_reset_after_fork)


_install_process_hooks()
