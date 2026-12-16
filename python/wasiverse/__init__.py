"""wasiverse: sandboxed WebAssembly runtimes backed by a single Rust Wasmtime core.

Importing this package loads no native WebAssembly engine until execution (`run`, `run_async`,
`run_wasm`, `run_wasm_async`, `Session`, `make_snapshot`, `Snapshot.load`, or `stats`).
"""

from __future__ import annotations

from wasiverse._artifacts import artifact_dir, artifacts
from wasiverse._download import download
from wasiverse._packages import Package, packages
from wasiverse._runner import (
    defaults,
    run,
    run_async,
    run_wasm,
    run_wasm_async,
    set_defaults,
    stats,
)
from wasiverse._session import Session
from wasiverse._snapshot import Snapshot, make_package_snapshot, make_snapshot
from wasiverse._types import (
    Artifacts,
    ArtifactsMissing,
    Completed,
    Defaults,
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
    OutputChunk,
    OutputFeed,
    RefusedWrite,
    SessionEnded,
    SnapshotFailed,
    SnapshotMismatch,
    SnapshotOrigin,
    Stat,
    WritableFileProvider,
)

__version__ = "0.1.0"

__all__ = [
    "Artifacts",
    "ArtifactsMissing",
    "Completed",
    "Defaults",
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
    "OutputChunk",
    "OutputFeed",
    "Package",
    "RefusedWrite",
    "Session",
    "SessionEnded",
    "Snapshot",
    "SnapshotFailed",
    "SnapshotMismatch",
    "SnapshotOrigin",
    "Stat",
    "WritableFileProvider",
    "artifact_dir",
    "artifacts",
    "defaults",
    "download",
    "make_package_snapshot",
    "make_snapshot",
    "packages",
    "run",
    "run_async",
    "run_wasm",
    "run_wasm_async",
    "set_defaults",
    "stats",
]
