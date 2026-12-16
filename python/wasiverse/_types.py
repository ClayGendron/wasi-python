"""Public data types, protocols, enums, and exceptions for wasiverse.

Adapted from `wasi_python`'s public contract so embedders can move cleanly to the Rust-backed
multi-runtime sandbox with zero runtime Python dependencies.
"""

from __future__ import annotations

import asyncio
import collections
import enum
import inspect
import math
import operator
import os
import types
from collections.abc import AsyncIterator, Mapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import TYPE_CHECKING, Any, Protocol

if TYPE_CHECKING:
    from wasiverse.tools import ToolRecord

_UNSET: Any = object()

DEFAULT_MEMORY_BYTES = 1024 * 1024 * 1024
DEFAULT_DEADLINE_S = 60.0
DEFAULT_OUTPUT_BYTES = 16 * 1024 * 1024
DEFAULT_FILE_CALLS = 10_000
DEFAULT_TOOL_CALLS = 1_000
DEFAULT_TOOL_REQUEST_BYTES = 16 * 1024 * 1024
DEFAULT_HOST_REQUEST_BYTES = 1 * 1024 * 1024
DEFAULT_OPEN_FILES = 1_024
DEFAULT_SESSION_IDLE_S = 900.0
DEFAULT_SESSION_LIFETIME_S = 3600.0
DEFAULT_SESSION_SHUTDOWN_S = 5.0
MAX_MEMORY_BYTES = 4 * 1024 * 1024 * 1024


def _default_async_workers() -> int:
    return min(8, os.cpu_count() or 1)


class ArtifactsMissing(RuntimeError):
    """Raised when no usable runtime artifact set can be located or verified."""


class SessionEnded(RuntimeError):
    """Raised when a session operation is attempted after the session has ended."""

    def __init__(self, reason: str) -> None:
        self.reason = reason
        super().__init__(f"the session has ended: {reason}")


class SnapshotFailed(RuntimeError):
    """Raised when capturing a snapshot or checkpoint fails."""

    def __init__(
        self,
        message: str,
        *,
        reason: str = "error",
        completed: Completed | None = None,
    ) -> None:
        super().__init__(message)
        self.reason = reason
        self.completed = completed


class SnapshotMismatch(ValueError):
    """Raised when a snapshot is corrupt, incompatible with the runtime set, or unsafe."""


class Errno(enum.IntEnum):
    """Closed set of WASI preview1 errno values a virtual mount provider may return."""

    EACCES = 2
    EBUSY = 10
    ECANCELED = 11
    EDQUOT = 19
    EEXIST = 20
    EFBIG = 22
    EINVAL = 28
    EIO = 29
    EISDIR = 31
    ENAMETOOLONG = 37
    ENOENT = 44
    ENOSPC = 51
    ENOSYS = 52
    ENOTDIR = 54
    ENOTEMPTY = 55
    ENOTSUP = 58
    EPERM = 63
    EROFS = 69
    ESTALE = 72
    ETIMEDOUT = 73
    EXDEV = 75


@dataclass(frozen=True)
class Artifacts:
    """Paths to a Python runtime artifact set."""

    snapshot: Path
    plain: Path
    stdlib_zip: Path
    manifest: Path


@dataclass(frozen=True)
class Stat:
    """Metadata returned by a virtual mount provider's `stat` operation."""

    kind: str
    size: int = 0
    mtime_ns: int = 0


class FileProvider(Protocol):
    """Read-only path-based virtual filesystem provider protocol."""

    def stat(self, path: str) -> Any: ...
    def list(self, path: str) -> Any: ...
    def read(self, path: str) -> Any: ...


class WritableFileProvider(FileProvider, Protocol):
    """Writable path-based virtual filesystem provider protocol."""

    def write(self, path: str, data: bytes) -> Any: ...
    def mkdir(self, path: str) -> Any: ...
    def remove(self, path: str) -> Any: ...
    def rmdir(self, path: str) -> Any: ...
    def rename(self, src: str, dst: str) -> Any: ...


class HandleFileProvider(Protocol):
    """Handle-based virtual filesystem provider protocol (9 handle ops + 5 path ops + optional)."""

    def open(
        self,
        path: str,
        *,
        folder_only: bool,
        follow_symlinks: bool,
        create: bool,
        directory: bool,
        exclusive: bool,
        truncate: bool,
        access: str,
        append: bool,
    ) -> Any: ...
    def read_at(self, handle: int, offset: int, max_bytes: int) -> Any: ...
    def write(
        self, handle: int, data: bytes, *, offset: int | None = None, append: bool = False
    ) -> Any: ...
    def set_size(self, handle: int, size: int) -> Any: ...
    def set_flags(self, handle: int, *, append: bool = False, nonblock: bool = False) -> Any: ...
    def stat_handle(self, handle: int) -> Any: ...
    def sync(self, handle: int, *, data_only: bool = False) -> Any: ...
    def close(self, handle: int, *, commit: bool = True) -> Any: ...
    def readdir_page(
        self, handle: int, cursor: str | None = None, max_entries: int = 256
    ) -> Any: ...
    def stat_path(self, path: str, *, follow_symlinks: bool = True) -> Any: ...
    def mkdir(self, path: str) -> Any: ...
    def unlink(self, path: str) -> Any: ...
    def rmdir(self, path: str) -> Any: ...
    def rename(self, old_path: str, new_path: str) -> Any: ...


@dataclass(frozen=True)
class Grant:
    """Host directory granted to a guest at `guest`, read-only unless `writable=True`."""

    host: str | os.PathLike[str]
    guest: str
    writable: bool = field(default=False, kw_only=True)


@dataclass(frozen=True)
class Mount:
    """Path-based virtual mount backed by a `FileProvider` or `WritableFileProvider`."""

    provider: FileProvider
    guest: str
    writable: bool = field(default=False, kw_only=True)


@dataclass(frozen=True)
class HandleMount:
    """Handle-based virtual mount backed directly by a `HandleFileProvider`."""

    provider: HandleFileProvider
    guest: str
    writable: bool = field(default=False, kw_only=True)


@dataclass(frozen=True)
class FileFault:
    """One virtual mount provider call that raised an unexpected exception or bad answer."""

    method: str
    path: str
    error: str


@dataclass(frozen=True)
class RefusedWrite:
    """One write-half operation refused by a mount provider or blocked by limits."""

    mount: str
    method: str
    paths: tuple[str, ...]
    errno: Errno
    at: str
    cause: str


@dataclass(frozen=True)
class FileRecord:
    """Counts of provider calls, recorded faults, and refused writes for a run."""

    calls: Mapping[str, int]
    faults: tuple[FileFault, ...] = ()
    refused: tuple[RefusedWrite, ...] = ()
    refused_total: int = 0


@dataclass(frozen=True)
class OutputChunk:
    """One streamed piece of stdout or stderr delivered to `on_output`."""

    stream: str
    data: bytes
    cut: bool = False


class OutputFeed:
    """Async iterator adapter passed as `on_output=` to `run_async` or `Session.run_async`."""

    def __init__(self) -> None:
        self._chunks: collections.deque[OutputChunk] = collections.deque()
        self._waiter: asyncio.Future[None] | None = None
        self._used = False
        self._ended = False

    def __call__(self, chunk: OutputChunk) -> None:
        self._chunks.append(chunk)
        self._wake()

    async def follow(self, task: asyncio.Future[Any]) -> AsyncIterator[OutputChunk]:
        while True:
            if self._chunks:
                yield self._chunks.popleft()
                continue
            if self._ended or task.done():
                return
            waiter = self._waiter = asyncio.get_running_loop().create_future()
            try:
                await asyncio.wait({waiter, task}, return_when=asyncio.FIRST_COMPLETED)
            finally:
                self._waiter = None
                waiter.cancel()

    def _claim(self) -> None:
        if self._used:
            raise TypeError("this OutputFeed has served a call already; a feed serves one call")
        self._used = True

    def _end(self) -> None:
        self._ended = True
        self._wake()

    def _wake(self) -> None:
        waiter = self._waiter
        if waiter is not None and not waiter.done():
            waiter.set_result(None)


@dataclass(frozen=True, slots=True)
class Display:
    """One rich value or `display()` output captured from a guest when `results=True`."""

    __hash__ = None  # type: ignore[assignment]  # unhashable dataclass with Mapping field

    data: Mapping[str, str | bytes]
    truncated: tuple[str, ...] = ()
    stdout_at: int = 0
    stderr_at: int = 0

    def __post_init__(self) -> None:
        object.__setattr__(self, "data", types.MappingProxyType(dict(self.data)))
        object.__setattr__(self, "truncated", tuple(self.truncated))


@dataclass(frozen=True)
class SnapshotOrigin:
    """Fourteen-field provenance metadata binding a snapshot image to its runtime set."""

    prelude: str
    prelude_sha256: str
    prelude_fuel: int | None
    image_bytes: int
    image_sha256: str
    home: str
    guest_paths: tuple[str, ...]
    env_names: tuple[str, ...]
    snapshot_sha256: str
    stdlib_zip_sha256: str
    wasi_python: str
    made_at: str
    kind: str = "prelude"
    parent_sha256: str | None = None


@dataclass(frozen=True)
class Program:
    """One catalogue program, named as the manifest names its fields.

    `installed` is true when a default `run` of the program would find its files on this machine.
    """

    name: str
    aliases: tuple[str, ...]
    tier: int
    version: str
    licence: str
    description: str
    exec_model: str
    has_host_door: bool
    supports_sessions: bool
    supports_snapshots: bool
    installed: bool


@dataclass(frozen=True)
class DeterminismConfig:
    """WASI-boundary determinism configuration for repeatable guest replay."""

    seed: bytes | None = None
    realtime_start_ns: int | None = None
    monotonic_start_ns: int | None = None
    tick_per_call_ns: int = 0
    advance_on_poll_sleep: bool = True
    sort_readdir: bool = False
    normalize_filestat: bool = False
    canonicalize_nans: bool = False

    def __post_init__(self) -> None:
        if self.seed is not None:
            if not isinstance(self.seed, (bytes, bytearray)) or len(self.seed) != 32:
                raise ValueError("DeterminismConfig.seed must be exactly 32 bytes or None")
            object.__setattr__(self, "seed", bytes(self.seed))
        for name in ("realtime_start_ns", "monotonic_start_ns"):
            val = getattr(self, name)
            if val is not None and (type(val) is not int or val < 0):
                raise ValueError(f"DeterminismConfig.{name} must be a non-negative int or None")
        if type(self.tick_per_call_ns) is not int or self.tick_per_call_ns < 0:
            raise ValueError("DeterminismConfig.tick_per_call_ns must be a non-negative int")

    @classmethod
    def deterministic(cls, seed: bytes) -> DeterminismConfig:
        """Preset for deterministic replay: seeded ChaCha20 RNG, virtual clocks, sorted dirs."""
        return cls(
            seed=seed,
            realtime_start_ns=1_767_225_600_000_000_000,
            monotonic_start_ns=0,
            tick_per_call_ns=1_000,
            advance_on_poll_sleep=True,
            sort_readdir=True,
            normalize_filestat=True,
            canonicalize_nans=False,
        )

    def to_native_dict(self) -> dict[str, Any]:
        d: dict[str, Any] = {
            "sort_readdir": self.sort_readdir,
            "normalize_filestat": self.normalize_filestat,
        }
        if self.seed is not None:
            d["random_mode"] = "seeded"
            d["seed"] = self.seed
        else:
            d["random_mode"] = "host"
        if self.realtime_start_ns is not None or self.monotonic_start_ns is not None:
            d["clock_mode"] = "virtual"
            d["realtime_start_ns"] = self.realtime_start_ns or 0
            d["monotonic_start_ns"] = self.monotonic_start_ns or 0
            d["tick_per_call_ns"] = self.tick_per_call_ns
            d["advance_on_poll_sleep"] = self.advance_on_poll_sleep
        else:
            d["clock_mode"] = "host"
        return d


@dataclass(frozen=True)
class Completed:
    """Result of one sandboxed execution or session turn."""

    exit_code: int | None
    stdout: bytes
    stderr: bytes
    trapped: str | None
    fuel_used: int | None
    truncated: tuple[str, ...] = ()
    files: FileRecord | None = None
    tools: ToolRecord | None = None
    image_sha256: str | None = None
    value: Display | None = None
    displays: tuple[Display, ...] = ()


def _check_positive_int(
    name: str, value: Any, *, allow_none: bool = True, allow_zero: bool = False
) -> int | None:
    if value is None:
        if allow_none:
            return None
        raise TypeError(f"{name} must be an int, not None")
    if isinstance(value, bool):
        raise TypeError(f"{name} must be an int, not {type(value).__name__}")
    try:
        iv = operator.index(value)
    except TypeError:
        raise TypeError(f"{name} must be an int, not {type(value).__name__}") from None
    if (iv < 0) if allow_zero else (iv <= 0):
        bound = ">= 0" if allow_zero else "> 0"
        raise ValueError(f"{name} must be {bound}; got {iv}")
    return int(iv)


def _check_positive_float(
    name: str, value: Any, *, allow_none: bool = True, allow_zero: bool = False
) -> float | None:
    if value is None:
        if allow_none:
            return None
        raise TypeError(f"{name} must be a number, not None")
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise TypeError(f"{name} must be a number, not {type(value).__name__}")
    f = float(value)
    if not math.isfinite(f):
        raise ValueError(f"{name} must be finite; got {value!r}")
    if (f < 0.0) if allow_zero else (f <= 0.0):
        bound = ">= 0" if allow_zero else "> 0"
        raise ValueError(f"{name} must be {bound}; got {value}")
    return f


def _check_text(name: str, value: Any) -> str:
    if not isinstance(value, str):
        raise TypeError(f"{name} must be a str, not {type(value).__name__}")
    if "\x00" in value:
        raise ValueError(f"{name} must not contain NUL bytes")
    try:
        value.encode("utf-8")
    except UnicodeEncodeError as e:
        raise ValueError(f"{name} is not valid UTF-8: {e}") from None
    return str.__str__(value)


def _is_async_callable(fn: Any) -> bool:
    if inspect.iscoroutinefunction(fn):
        return True
    return inspect.iscoroutinefunction(type(fn).__call__)


@dataclass(frozen=True)
class Defaults:
    """Process-wide safe default limits read when a call omits an explicit limit."""

    memory_bytes: int | None
    deadline_s: float | None
    output_bytes: int | None
    async_workers: int = field(default_factory=_default_async_workers)
    file_calls: int | None = DEFAULT_FILE_CALLS
    tool_calls: int | None = DEFAULT_TOOL_CALLS
    tool_request_bytes: int | None = DEFAULT_TOOL_REQUEST_BYTES
    open_files: int | None = DEFAULT_OPEN_FILES
    session_idle_s: float | None = DEFAULT_SESSION_IDLE_S
    session_lifetime_s: float | None = DEFAULT_SESSION_LIFETIME_S
    session_shutdown_s: float = DEFAULT_SESSION_SHUTDOWN_S
    host_request_bytes: int | None = DEFAULT_HOST_REQUEST_BYTES

    def __post_init__(self) -> None:
        mem = _check_positive_int("memory_bytes", self.memory_bytes)
        if mem is not None and mem > MAX_MEMORY_BYTES:
            raise ValueError(f"memory_bytes cannot exceed 4 GiB ({MAX_MEMORY_BYTES}); got {mem}")
        object.__setattr__(self, "memory_bytes", mem)
        object.__setattr__(self, "deadline_s", _check_positive_float("deadline_s", self.deadline_s))
        object.__setattr__(
            self,
            "output_bytes",
            _check_positive_int("output_bytes", self.output_bytes, allow_zero=True),
        )
        aw = _check_positive_int("async_workers", self.async_workers, allow_none=False)
        assert aw is not None
        object.__setattr__(self, "async_workers", aw)
        object.__setattr__(
            self, "file_calls", _check_positive_int("file_calls", self.file_calls, allow_zero=True)
        )
        object.__setattr__(
            self, "tool_calls", _check_positive_int("tool_calls", self.tool_calls, allow_zero=True)
        )
        object.__setattr__(
            self,
            "tool_request_bytes",
            _check_positive_int("tool_request_bytes", self.tool_request_bytes, allow_zero=True),
        )
        object.__setattr__(self, "open_files", _check_positive_int("open_files", self.open_files))
        object.__setattr__(
            self, "session_idle_s", _check_positive_float("session_idle_s", self.session_idle_s)
        )
        object.__setattr__(
            self,
            "session_lifetime_s",
            _check_positive_float("session_lifetime_s", self.session_lifetime_s),
        )
        shut = _check_positive_float(
            "session_shutdown_s", self.session_shutdown_s, allow_none=False, allow_zero=True
        )
        assert shut is not None
        object.__setattr__(self, "session_shutdown_s", shut)
        object.__setattr__(
            self,
            "host_request_bytes",
            _check_positive_int("host_request_bytes", self.host_request_bytes, allow_zero=True),
        )
