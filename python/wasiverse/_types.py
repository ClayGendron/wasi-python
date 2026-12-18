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
DEFAULT_SESSION_LIFETIME_S: float | None = None  # a session ends on idle or close, not on age
DEFAULT_SESSION_SHUTDOWN_S = 5.0
MAX_MEMORY_BYTES = 4 * 1024 * 1024 * 1024


def _default_async_workers() -> int:
    return min(8, os.cpu_count() or 1)


class NotInstalled(RuntimeError):
    """The program is in the catalogue and its files are not in the store, or do not match
    their pins."""


class UnknownProgram(ValueError):
    """The name is not in the catalogue."""


class NotSupported(ValueError):
    """The program has no sessions, snapshots, tools or package listing."""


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
    """A folder of the host, `host_path`, that a program sees at `sandbox_path`; read-only unless
    `writable=True`."""

    host_path: str | os.PathLike[str]
    sandbox_path: str
    writable: bool = field(default=False, kw_only=True)


@dataclass(frozen=True)
class Mount:
    """A folder a program sees at `sandbox_path`, whose files the caller's `provider` serves.

    A provider answers by path (`FileProvider`, or `WritableFileProvider` for a writable mount),
    or by open handle (`HandleFileProvider`): one with a `read_at` method is taken as the latter."""

    provider: FileProvider | HandleFileProvider
    sandbox_path: str
    writable: bool = field(default=False, kw_only=True)

    @property
    def serves_handles(self) -> bool:
        """Whether the provider answers by open handle rather than by path."""
        return callable(getattr(self.provider, "read_at", None))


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
    """Where a starting image came from: the program that made it and the exact files it ran.

    `program` is the catalogue name of that program; a start of any other program is refused by
    name. `snapshot_sha256` is the SHA-256 of the module whose memory the image is,
    `stdlib_zip_sha256` that of the program's library file (empty when it has none), and
    `wasi_python` the version of the engine that made it."""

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
    program: str = "python"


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
