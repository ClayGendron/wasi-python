"""Pinned catalog artifact downloader backed by the native Rust ArtifactStore."""

from __future__ import annotations

import os
from collections.abc import Iterable
from pathlib import Path
from typing import Any

from wasiverse import _artifacts
from wasiverse._process import process


def _normalize_program_list(programs: str | Iterable[str]) -> list[str]:
    if isinstance(programs, str):
        items = [p.strip() for p in programs.split(",") if p.strip()]
    else:
        items = []
        for item in programs:
            if not isinstance(item, str):
                raise TypeError(f"program name must be str, got {type(item).__name__}")
            stripped = item.strip()
            if stripped:
                items.append(stripped)
    if not items:
        raise ValueError("programs must specify at least one program name or 'all'")
    return items


def download(
    programs: str | Iterable[str] = "python",
    *,
    dir: str | os.PathLike[str] | None = None,
    cache_dir: str | os.PathLike[str] | None | bool = None,
    cpu_profile: str = "portable",
    base_url: str | None = None,
    manifest: str | os.PathLike[str] | None = None,
    allow_unattested_test_manifest: bool = False,
    from_dir: str | os.PathLike[str] | None = None,
) -> list[dict[str, Any]]:
    """Download and SHA-256 verify pinned catalog programs and matching precompiled modules.

    Uses the exact same versioned store layout (`<store>/<release_tag>/<local_path>`) and
    guarded `.cwasm` module cache as the `wasiverse download` command, with a zero-write,
    zero-HTTP read-only fast-path when files are already verified on disk. With no `base_url`,
    `$WASIVERSE_BASE_URL` names a mirror when it is set. `from_dir` reads the release's files by
    name from a folder instead, and opens no socket.
    """
    if from_dir is not None and base_url is not None:
        raise ValueError("from_dir and base_url cannot be combined")
    selected = _normalize_program_list(programs)
    resolved_store: str | None
    if dir is not None:
        resolved_store = str(Path(os.fspath(dir)).resolve())
    else:
        env_store = os.environ.get("WASIVERSE_ARTIFACTS")
        resolved_store = str(Path(env_store).resolve()) if env_store else None
    resolved_cache, disable_cache = _artifacts.resolve_cache_dir(cache_dir)
    manifest_str = str(Path(os.fspath(manifest)).resolve()) if manifest is not None else None
    from_str = str(Path(os.fspath(from_dir)).resolve()) if from_dir is not None else None
    native = process().load_native()
    rows: list[dict[str, Any]] = list(
        native.native_download_programs(
            selected,
            store_dir=resolved_store,
            cache_dir=resolved_cache,
            disable_cache=disable_cache,
            cpu_profile=cpu_profile,
            base_url=base_url,
            manifest_path=manifest_str,
            allow_unattested_test_manifest=allow_unattested_test_manifest,
            from_dir=from_str,
        )
    )
    return rows
