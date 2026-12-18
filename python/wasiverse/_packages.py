"""Python package listing read from the stdlib zip's `.dist-info` folders on the host.

Adapted from `wasi_python._packages` so `packages("python")` starts no guest and loads no
native engine.
"""

from __future__ import annotations

import importlib.metadata
import os
import re
import zipfile
from dataclasses import dataclass
from zipfile import ZipFile

from wasiverse import _artifacts
from wasiverse._process import process
from wasiverse._types import Artifacts, NotInstalled, NotSupported, UnknownProgram

MEMBER_BYTES = 1 << 20
_LINE_BREAKER = re.compile(r"[\x00-\x1f\x7f-\x9f\u2028\u2029]")


@dataclass(frozen=True, slots=True)
class Package:
    """One Python package in the artifact set, as `packages("python")` lists it."""

    name: str
    version: str
    imports: tuple[str, ...]

    def __str__(self) -> str:
        if not self.imports:
            return f"{self.name} {self.version}"
        return f"{self.name} {self.version} (import {', '.join(self.imports)})"


# The one program whose files carry a package listing: Python's standard-library zip.
LISTED = "python"


def packages(program: str, artifacts: Artifacts | None = None) -> tuple[Package, ...]:
    """List every package the program `program` carries, without starting a guest.

    Only Python has a package listing: its packages are read from the standard-library zip of
    its artifact set. Any other catalogue name raises `ValueError`, and so does an unknown one.
    """
    _check_listed(program)
    if artifacts is None:
        artifacts = _artifacts.artifacts()
    elif not isinstance(artifacts, Artifacts):
        raise TypeError(f"packages takes an Artifacts or None; got {type(artifacts).__name__}")
    path = artifacts.stdlib_zip
    try:
        resolved = str(path.resolve())
        named = os.stat(path)
    except OSError as e:
        raise NotInstalled(f"{path} cannot be read ({e})") from None
    cache = process().packages
    found = cache.get((resolved, *_artifacts._stamp(named)))
    if found is not None:
        return found
    try:
        fd = os.open(path, _artifacts._OPEN_FLAGS)
        with os.fdopen(fd, "rb") as f:
            opened, named = os.fstat(fd), os.stat(path)
            with ZipFile(f) as zf:
                found = _read_zip(zf, path)
    except NotInstalled:
        raise
    except Exception as e:
        raise NotInstalled(f"{path} cannot be read ({type(e).__name__}: {e})") from e
    if os.path.samestat(opened, named):
        cache[(resolved, *_artifacts._stamp(named))] = found
    return found


def _check_listed(program: object) -> None:
    """Refuse, before any file is read, a program that is not a name, is not in the catalogue,
    or keeps no package listing."""
    if not isinstance(program, str):
        raise TypeError(
            f'packages() takes a program name, as in packages("{LISTED}"); '
            f"got {type(program).__name__}"
        )
    cat = _artifacts._catalog()
    entry = cat.by_name.get(program)
    if entry is None:
        raise UnknownProgram(f"unknown name {program!r}; known names: {', '.join(cat.names)}")
    if entry["name"] != LISTED:
        raise NotSupported(f"{program!r} has no package listing; only {LISTED!r} has one today")


def _read_zip(zf: ZipFile, path: os.PathLike[str]) -> tuple[Package, ...]:
    folders: set[str] = set()
    for info in zf.infolist():
        top, sep, _ = info.filename.partition("/")
        if sep and top.endswith(".dist-info"):
            folders.add(top)
            if info.file_size > MEMBER_BYTES:
                raise NotInstalled(
                    f"{path}: {info.filename} holds {info.file_size} bytes, over 1 MiB"
                )
    found = [_package(zf, folder, path) for folder in sorted(folders)]
    return tuple(sorted(found, key=lambda p: (_normalized(p.name), p.name, p.version)))


def _package(zf: ZipFile, folder: str, path: os.PathLike[str]) -> Package:
    dist = importlib.metadata.PathDistribution(zipfile.Path(zf, folder + "/"))
    where = f"{path}: {folder}"
    try:
        meta = dist.metadata
        name = _header(meta, "Name")
        version = _header(meta, "Version")
        top_level = dist.read_text("top_level.txt")
    except (UnicodeDecodeError, ValueError) as e:
        raise NotInstalled(f"{where} cannot be read ({e})") from e
    if not name or not version:
        raise NotInstalled(f"{where} has no Name or no Version in its METADATA")
    imports = tuple(sorted(set((top_level or "").split())))
    for text in (name, version, *imports):
        if _LINE_BREAKER.search(text):
            raise NotInstalled(f"{where}: {text!r} holds a control character")
    return Package(name, version, imports)


def _header(meta: importlib.metadata.PackageMetadata | None, key: str) -> str | None:
    values = meta.get_all(key) if meta is not None else None
    return str(values[0]) if values else None


def _normalized(name: str) -> str:
    return re.sub(r"[-_.]+", "-", name).lower()
