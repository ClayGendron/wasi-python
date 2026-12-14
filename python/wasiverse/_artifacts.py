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


def _python_release_tag() -> str | None:
    default_tag, index, _ = _catalog_index()
    entry = index.get("python")
    if entry is None:
        return default_tag or None
    return str(entry.get("release_tag") or default_tag) or None


def _find_python_set_dir(base: Path | None, python_tag: str | None) -> Path | None:
    if base is None:
        return None
    candidates: list[Path] = [base]
    if python_tag:
        candidates.append(base / python_tag / "python")
    candidates.append(base / "python")
    for cand in candidates:
        if (cand / "MANIFEST").is_file():
            return cand
    return None


def artifact_dir() -> Path:
    """Return the directory holding the Python runtime artifact set."""
    python_tag = _python_release_tag()
    env = os.environ.get(_WASIVERSE_ARTIFACTS_ENV) or os.environ.get(_LEGACY_ARTIFACTS_ENV)
    if env:
        base = Path(env).resolve()
        return _find_python_set_dir(base, python_tag) or base
    default_store = _default_store_dir()
    for d in (default_store, _CHECKOUT_ARTIFACT_DIR, _PACKAGE_ARTIFACT_DIR):
        found = _find_python_set_dir(d, python_tag)
        if found is not None:
            return found
    raise ArtifactsMissing(
        f"no runtime artifacts found: ${_WASIVERSE_ARTIFACTS_ENV} and ${_LEGACY_ARTIFACTS_ENV} "
        f"are unset, and none of {default_store}, {_CHECKOUT_ARTIFACT_DIR}, or "
        f"{_PACKAGE_ARTIFACT_DIR} has MANIFEST"
    )


def _default_store_dir() -> Path | None:
    raw = process().load_native().native_default_artifacts_dir()
    return Path(raw).resolve() if raw else None


def best_effort_artifact_dirs() -> list[str]:
    """Return every computable artifact directory path (even if absent) for grant-overlap checks."""
    out: list[str] = []
    for var in (_WASIVERSE_ARTIFACTS_ENV, _LEGACY_ARTIFACTS_ENV):
        raw = os.environ.get(var)
        if raw:
            p = str(Path(raw).resolve())
            if p not in out:
                out.append(p)
    default_store = _default_store_dir()
    for d in (default_store, _CHECKOUT_ARTIFACT_DIR, _PACKAGE_ARTIFACT_DIR):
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
    expected_sha256: str
    entrypoint: str
    allow_host_door: bool
    guest_argv0: str
    stdlib_path: Path | None


def _catalog_index() -> tuple[str, dict[str, dict[str, object]], list[str]]:
    raw = tomllib.loads(process().load_native().native_catalog_manifest_toml())
    default_tag = str(raw.get("release_tag", ""))
    index: dict[str, dict[str, object]] = {}
    canonical_names: list[str] = []
    programs = raw.get("programs", [])
    if isinstance(programs, list):
        for item in programs:
            if not isinstance(item, dict):
                continue
            name = item.get("name")
            if not isinstance(name, str) or not name:
                continue
            canonical_names.append(name)
            index[name] = item
            aliases = item.get("aliases", [])
            if isinstance(aliases, list):
                for alias in aliases:
                    if isinstance(alias, str) and alias:
                        index[alias] = item
    return default_tag, index, sorted(canonical_names)


def canonical_program_name(program: str) -> str:
    """Resolve a catalog program name or alias to its canonical manifest name."""
    _, index, canonical_names = _catalog_index()
    entry = index.get(program)
    if entry is None:
        known = ", ".join(canonical_names)
        raise ValueError(f"unknown program {program!r}; known programs: {known}")
    return str(entry["name"])


def _program_search_roots() -> list[Path]:
    roots: list[Path] = []
    env = os.environ.get(_WASIVERSE_ARTIFACTS_ENV)
    if env:
        roots.append(Path(env).resolve())
    default_store = _default_store_dir()
    if default_store is not None and default_store not in roots:
        roots.append(default_store)
    if _REPO_ROOT is not None:
        for rel in (Path("build") / "guests", Path("build") / "artifacts"):
            cand = _REPO_ROOT / rel
            if cand not in roots:
                roots.append(cand)
    return roots


def _locate_catalog_file(local_path: str, release_tag: str) -> Path | None:
    rel = Path(local_path)
    for root in _program_search_roots():
        for cand in (root / release_tag / rel, root / rel, root / rel.name):
            if cand.is_file():
                return cand
    return None


def _ordered_guest_files(entry: dict[str, object]) -> list[dict[str, object]]:
    files = entry.get("files", [])
    if not isinstance(files, list):
        return []
    exec_model = str(entry.get("exec_model", "command"))
    priority = (
        ("snapshot", "reactor", "plain", "wasm")
        if exec_model == "reactor"
        else ("snapshot", "plain", "reactor", "wasm")
    )
    ordered: list[dict[str, object]] = []
    for role in priority:
        for item in files:
            if isinstance(item, dict) and item.get("role") == role:
                ordered.append(item)
    return ordered


def _resolve_verified_stdlib(entry: dict[str, object], release_tag: str) -> Path | None:
    files = entry.get("files", [])
    if not isinstance(files, list):
        return None
    stdlib_file = next(
        (f for f in files if isinstance(f, dict) and f.get("role") == "stdlib"),
        None,
    )
    if stdlib_file is None:
        return None
    local_path = str(stdlib_file["local_path"])
    want_sha = str(stdlib_file["sha256"]).lower()
    found = _locate_catalog_file(local_path, release_tag)
    if found is None:
        prog = str(entry["name"])
        raise ArtifactsMissing(
            f"program {prog!r} stdlib ({Path(local_path).name}) not found; install it with "
            f"`wasiverse download --programs {prog}` or set ${_WASIVERSE_ARTIFACTS_ENV}"
        )
    try:
        got_sha = _digest(found)
    except OSError as exc:
        raise ArtifactsMissing(f"{found} cannot be read ({exc})") from None
    if got_sha != want_sha:
        raise ArtifactsMissing(
            f"{found} failed SHA-256 verification "
            f"(got {got_sha[:16]}..., expected {want_sha[:16]}...)"
        )
    return found


def _resolve_non_python_program(program: str) -> _ProgramSpec:
    """Resolve a non-Python catalog program or alias via the embedded manifest and verify pins."""
    default_tag, index, canonical_names = _catalog_index()
    entry = index.get(program)
    if entry is None:
        known = ", ".join(canonical_names)
        raise ValueError(f"unknown program {program!r}; known programs: {known}")
    canonical = str(entry["name"])
    release_tag = str(entry.get("release_tag") or default_tag)
    guest_files = _ordered_guest_files(entry)
    chosen_file: dict[str, object] | None = None
    wasm_path: Path | None = None
    for candidate in guest_files:
        path = _locate_catalog_file(str(candidate["local_path"]), release_tag)
        if path is not None:
            chosen_file = candidate
            wasm_path = path
            break
    if chosen_file is None or wasm_path is None:
        want_name = (
            Path(str(guest_files[0]["local_path"])).name if guest_files else f"{canonical}.wasm"
        )
        raise ArtifactsMissing(
            f"program {canonical!r} binary ({want_name}) not found; install it with "
            f"`wasiverse download --programs {canonical}` or set ${_WASIVERSE_ARTIFACTS_ENV}"
        )
    expected_sha = str(chosen_file["sha256"]).lower()
    try:
        got_sha = _digest(wasm_path)
    except OSError as exc:
        raise ArtifactsMissing(f"{wasm_path} cannot be read ({exc})") from None
    if got_sha != expected_sha:
        raise ArtifactsMissing(
            f"{wasm_path} failed SHA-256 verification "
            f"(got {got_sha[:16]}..., expected {expected_sha[:16]}...)"
        )
    exec_model = str(entry.get("exec_model", "command"))
    role = str(chosen_file.get("role", "plain"))
    entrypoint = (
        "reactor" if exec_model == "reactor" and role in ("snapshot", "reactor") else "command"
    )
    stdlib_path = _resolve_verified_stdlib(entry, release_tag)
    return _ProgramSpec(
        name=canonical,
        wasm_path=wasm_path,
        expected_sha256=expected_sha,
        entrypoint=entrypoint,
        allow_host_door=bool(entry.get("has_host_door", False)),
        guest_argv0=program,
        stdlib_path=stdlib_path,
    )
