"""Artifact discovery, SHA256SUMS verification, and multi-program catalog lookup.

Adapted from `wasi_python._artifacts` to support `WASIVERSE_ARTIFACTS` with `WASI_PYTHON_ARTIFACTS`
fallback, as well as catalog-based multi-program lookup (`program="python"`, `"awk"`, etc.).
"""

from __future__ import annotations

import hashlib
import os
import tomllib
from pathlib import Path
from typing import BinaryIO, NamedTuple

from wasiverse._process import process
from wasiverse._types import Artifacts, ArtifactsMissing

_PACKAGE_ARTIFACT_DIR = Path(__file__).resolve().parent / "artifacts"
_WASIVERSE_ARTIFACTS_ENV = "WASIVERSE_ARTIFACTS"
_LEGACY_ARTIFACTS_ENV = "WASI_PYTHON_ARTIFACTS"
_WASIVERSE_CACHE_ENV = "WASIVERSE_CACHE"
_LEGACY_CACHE_ENV = "WASI_PYTHON_CACHE"
_OPEN_FLAGS = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_BINARY", 0)
GUEST_PACKAGE = "recipes/guest/host/tools.py"
SET_SUMS = "SHA256SUMS"


def _repo_root() -> Path | None:
    """Locate the checkout root when running from `<repo>/python/wasiverse/`."""
    pkg = Path(__file__).resolve().parent
    if pkg.parent.name != "python":
        return None
    repo = pkg.parent.parent
    if (repo / "Cargo.toml").is_file() and (repo / "manifests" / "artifacts.toml").is_file():
        return repo
    return None


def _checkout_artifact_dir() -> Path | None:
    repo = _repo_root()
    if repo is None:
        return None
    return repo / "build" / "artifacts"


_REPO_ROOT = _repo_root()
_CHECKOUT_ARTIFACT_DIR = _checkout_artifact_dir()


def resolve_cache_dir(cache_dir: str | os.PathLike[str] | None | bool) -> tuple[str | None, bool]:
    """Resolve `cache_dir=` into `(explicit_dir, disable_cache)` honoring env fallbacks."""
    if cache_dir is False:
        return None, True
    if cache_dir is True:
        raise TypeError("cache_dir must be a path, None, or False; not True")
    if cache_dir is not None:
        return str(Path(os.fspath(cache_dir)).resolve()), False
    env = os.environ.get(_WASIVERSE_CACHE_ENV) or os.environ.get(_LEGACY_CACHE_ENV)
    if env:
        return str(Path(env).resolve()), False
    return None, False


def artifact_dir() -> Path:
    """Return the directory holding the Python runtime artifact set."""
    env = os.environ.get(_WASIVERSE_ARTIFACTS_ENV) or os.environ.get(_LEGACY_ARTIFACTS_ENV)
    if env:
        return Path(env).resolve()
    for d in (_CHECKOUT_ARTIFACT_DIR, _PACKAGE_ARTIFACT_DIR):
        if d is not None and (d / "MANIFEST").is_file():
            return d
    raise ArtifactsMissing(
        f"no runtime artifacts found: ${_WASIVERSE_ARTIFACTS_ENV} and ${_LEGACY_ARTIFACTS_ENV} "
        f"are unset, and neither {_CHECKOUT_ARTIFACT_DIR} nor {_PACKAGE_ARTIFACT_DIR} has MANIFEST"
    )


def best_effort_artifact_dirs() -> list[str]:
    """Return every computable artifact directory path (even if absent) for grant-overlap checks."""
    out: list[str] = []
    for var in (_WASIVERSE_ARTIFACTS_ENV, _LEGACY_ARTIFACTS_ENV):
        raw = os.environ.get(var)
        if raw:
            p = str(Path(raw).resolve())
            if p not in out:
                out.append(p)
    for d in (_CHECKOUT_ARTIFACT_DIR, _PACKAGE_ARTIFACT_DIR):
        if d is not None:
            p = str(d)
            if p not in out:
                out.append(p)
    return out


def artifacts() -> Artifacts:
    """Return the `Artifacts` paths inside `artifact_dir()`."""
    d = artifact_dir()
    manifest = d / "MANIFEST"
    if not manifest.is_file():
        raise ArtifactsMissing(f"{d} has no MANIFEST")
    return Artifacts(
        snapshot=d / "python-snapshot.wasm",
        plain=d / "python.wasm",
        stdlib_zip=d / "python-stdlib.zip",
        manifest=manifest,
    )


def _stamp(st: os.stat_result) -> tuple[int, int, int, int, int]:
    return (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns)


def _hash_stream(f: BinaryIO) -> str:
    h = hashlib.sha256()
    for block in iter(lambda: f.read(1 << 20), b""):
        h.update(block)
    return h.hexdigest()


def _digest(path: Path) -> str:
    resolved = str(path.resolve())
    digests = process().digests
    found = digests.get((resolved, *_stamp(os.stat(path))))
    if found is not None:
        return found
    fd = os.open(path, _OPEN_FLAGS)
    with os.fdopen(fd, "rb") as f:
        opened, named = os.fstat(fd), os.stat(path)
        digest = _hash_stream(f)
    if os.path.samestat(opened, named):
        digests[(resolved, *_stamp(named))] = digest
    return digest


def _version_tag(manifest: Path) -> str:
    versions = process().versions
    key = (str(manifest), *_stamp(os.stat(manifest)))
    if key not in versions:
        for line in manifest.read_text(encoding="utf-8").splitlines():
            if line.startswith("python "):
                major, minor = line.split()[1].split(".")[:2]
                versions[key] = f"{major}{minor}"
                break
        else:
            raise ValueError(f"{manifest} has no python line")
    return versions[key]


def _has_guest_package(manifest: Path) -> bool:
    key = str(manifest)
    stamp = _stamp(os.stat(manifest))
    cache = process().guest_packages
    hit = cache.get(key)
    if hit is not None and hit[0] == stamp:
        return hit[1]
    found = False
    for line in manifest.read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[0] == "recipe" and parts[-1] == GUEST_PACKAGE:
            found = True
            break
    cache[key] = (stamp, found)
    return found


class _Checked(NamedTuple):
    binary: str
    zip: str


def _found_and_checked(snapshot: bool) -> tuple[Artifacts, _Checked]:
    found = artifacts()
    sums_path = found.manifest.parent / SET_SUMS
    try:
        text = sums_path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as e:
        raise ArtifactsMissing(
            f"{sums_path} cannot be read ({e}): discovered artifact sets must verify SHA256SUMS"
        ) from None
    sums: dict[str, str] = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) == 2:
            sums[parts[1].lstrip("*")] = parts[0].lower()
    binary = found.snapshot if snapshot else found.plain
    got_of: dict[Path, str] = {}
    for path in (found.manifest, binary, found.stdlib_zip):
        want = sums.get(path.name)
        if want is None or path.parent != found.manifest.parent:
            raise ArtifactsMissing(f"{path} is not listed in {sums_path}")
        try:
            got = _digest(path)
        except OSError as e:
            raise ArtifactsMissing(f"{path} cannot be read ({e})") from None
        if got != want:
            raise ArtifactsMissing(
                f"{path} does not match {sums_path} (SHA-256 {got[:16]}..., listed {want[:16]}...)"
            )
        got_of[path] = got
    return found, _Checked(got_of[binary], got_of[found.stdlib_zip])


class _ProgramSpec(NamedTuple):
    name: str
    wasm_path: Path
    expected_sha256: str | None
    entrypoint: str
    allow_host_door: bool
    guest_argv0: str


def _catalog_programs() -> dict[str, dict[str, object]]:
    if _REPO_ROOT is None:
        return {}
    manifest_path = _REPO_ROOT / "manifests" / "artifacts.toml"
    if not manifest_path.is_file():
        return {}
    data = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    guests = data.get("guests", {})
    return guests if isinstance(guests, dict) else {}


def _resolve_non_python_program(program: str) -> _ProgramSpec:
    """Resolve a non-Python program from `$WASIVERSE_ARTIFACTS` or checkout `build/guests/`."""
    catalog = _catalog_programs()
    entry = catalog.get(program)
    if entry is None and program not in (
        "awk",
        "sed",
        "utils",
        "sqlite3",
        "rg",
        "jq",
        "perl",
        "js",
    ):
        known = ", ".join(sorted({"python", *catalog.keys()}))
        raise ValueError(f"unknown program {program!r}; known programs: {known}")
    candidates: list[Path] = []
    env = os.environ.get(_WASIVERSE_ARTIFACTS_ENV)
    if env:
        base = Path(env).resolve()
        candidates.extend([base / f"{program}.wasm", base / program / f"{program}.wasm"])
    if _REPO_ROOT is not None:
        candidates.extend(
            [
                _REPO_ROOT / "build" / "guests" / program / f"{program}.wasm",
                _REPO_ROOT / "build" / "guests" / f"{program}.wasm",
                _REPO_ROOT / "build" / "artifacts" / f"{program}.wasm",
            ]
        )
    wasm_path = next((p for p in candidates if p.is_file()), None)
    if wasm_path is None:
        raise ArtifactsMissing(
            f"program {program!r} binary ({program}.wasm) not found; install it with "
            f"`wasiverse download {program}` or set ${_WASIVERSE_ARTIFACTS_ENV}"
        )
    allow_door = program in ("perl", "js")
    entrypoint = "command"
    expected_sha: str | None = None
    if isinstance(entry, dict):
        raw_door = entry.get("host_door")
        if isinstance(raw_door, bool):
            allow_door = raw_door
        raw_ep = entry.get("entrypoint")
        if isinstance(raw_ep, str) and raw_ep in ("command", "reactor"):
            entrypoint = raw_ep
    return _ProgramSpec(
        name=program,
        wasm_path=wasm_path,
        expected_sha256=expected_sha,
        entrypoint=entrypoint,
        allow_host_door=allow_door,
        guest_argv0=f"/usr/local/bin/{program}.wasm",
    )
