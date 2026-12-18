"""wasiverse: sandboxed WebAssembly runtimes backed by a single Rust Wasmtime core.

Importing this package loads no native WebAssembly engine until execution (`run`, `run_async`,
`run_wasm`, `run_wasm_async`, `open_session`, `make_snapshot`, `Snapshot.load`, or `stats`).
`catalog()` and `manual()` load the native module to read the compiled-in catalogue, but they
start no engine and compile nothing.
"""

from __future__ import annotations

from wasiverse._artifacts import artifact_dir, artifacts, catalog, manual
from wasiverse._download import download
from wasiverse._packages import Package, packages
from wasiverse._runner import (
    run,
    run_async,
    run_wasm,
    run_wasm_async,
    stats,
)
from wasiverse._session import Session, open_session
from wasiverse._snapshot import Snapshot, make_package_snapshot, make_snapshot
from wasiverse._types import (
    Artifacts,
    Completed,
    DeterminismConfig,
    Display,
    Errno,
    FileFault,
    FileProvider,
    FileRecord,
    Grant,
    HandleFileProvider,
    HandleMount,
    Mount,
    NotInstalled,
    NotSupported,
    OutputChunk,
    OutputFeed,
    Program,
    RefusedWrite,
    SessionEnded,
    SnapshotFailed,
    SnapshotMismatch,
    SnapshotOrigin,
    Stat,
    UnknownProgram,
    WritableFileProvider,
)
from wasiverse.tools import ToolDenied, ToolError

__version__ = "0.1.0"

__all__ = [
    "Artifacts",
    "Completed",
    "DeterminismConfig",
    "Display",
    "Errno",
    "FileFault",
    "FileProvider",
    "FileRecord",
    "Grant",
    "HandleFileProvider",
    "HandleMount",
    "Mount",
    "NotInstalled",
    "NotSupported",
    "OutputChunk",
    "OutputFeed",
    "Package",
    "Program",
    "RefusedWrite",
    "Session",
    "SessionEnded",
    "Snapshot",
    "SnapshotFailed",
    "SnapshotMismatch",
    "SnapshotOrigin",
    "Stat",
    "ToolDenied",
    "ToolError",
    "UnknownProgram",
    "WritableFileProvider",
    "artifact_dir",
    "artifacts",
    "catalog",
    "download",
    "make_package_snapshot",
    "make_snapshot",
    "manual",
    "open_session",
    "packages",
    "run",
    "run_async",
    "run_wasm",
    "run_wasm_async",
    "stats",
]
