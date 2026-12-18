"""A session's file found and loaded by Python, for the sessions that do not open at the front
door yet: those with tools or results, a Python set given by its files, or Python's plain file.
"""

from __future__ import annotations

import dataclasses
import os
from pathlib import Path
from typing import TYPE_CHECKING, Any

from wasiverse import _artifacts, _runner
from wasiverse._process import process, translate_native_error
from wasiverse._types import Artifacts, ArtifactsMissing, DeterminismConfig

if TYPE_CHECKING:
    from wasiverse._snapshot import Snapshot
    from wasiverse.tools import Tool


@dataclasses.dataclass(frozen=True)
class SessionTarget:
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


def load_session_module(
    target: SessionTarget,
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


def session_target(
    program: str,
    argv0: str,
    local_imports: bool,
    start: tuple[bool | Snapshot, Artifacts | None, int | None, tuple[Tool, ...] | None],
) -> SessionTarget:
    """Find and verify the file this session opens, before any engine is made."""
    from wasiverse._snapshot import Snapshot

    snapshot, artifacts, memory_bytes, tools = start
    if not isinstance(snapshot, (bool, Snapshot)):
        raise TypeError(f"snapshot must be bool or Snapshot, not {type(snapshot).__name__}")
    if program == "python":
        return _python_target(local_imports, snapshot, artifacts, memory_bytes, tools)
    spec = _artifacts._resolve_session_file(argv0)
    dirs = [str(spec.wasm_path.parent)]
    if spec.stdlib_path is not None:
        dirs.append(str(spec.stdlib_path.parent))
    native_snap = None
    if isinstance(snapshot, Snapshot):
        native_snap = _runner._check_start_image(snapshot, program, memory_bytes)
    return SessionTarget(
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
    local_imports: bool,
    snapshot: bool | Snapshot,
    artifacts: Artifacts | None,
    memory_bytes: int | None,
    tools: tuple[Tool, ...] | None,
) -> SessionTarget:
    from wasiverse._snapshot import Snapshot

    use_snap_bin = True if isinstance(snapshot, Snapshot) else bool(snapshot)
    if artifacts is not None:
        if not isinstance(artifacts, Artifacts):
            raise TypeError(f"artifacts must be Artifacts or None, not {type(artifacts).__name__}")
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
    if local_imports:
        _artifacts._require_local_imports(found.manifest)
    return SessionTarget(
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
