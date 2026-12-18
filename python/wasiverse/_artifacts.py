"""Artifact discovery, SHA256SUMS verification, and multi-program catalog lookup.

Adapted from `wasi_python._artifacts` to support `WASIVERSE_ARTIFACTS` with `WASI_PYTHON_ARTIFACTS`
fallback, as well as catalog-based multi-program lookup (`program="python"`, `"awk"`, etc.).
"""

from __future__ import annotations

import hashlib
import json
import os
import tomllib
from pathlib import Path
from typing import BinaryIO, NamedTuple

from wasiverse._process import process
from wasiverse._types import Artifacts, ArtifactsMissing, Program

_PACKAGE_ARTIFACT_DIR = Path(__file__).resolve().parent / "artifacts"
_WASIVERSE_ARTIFACTS_ENV = "WASIVERSE_ARTIFACTS"
_LEGACY_ARTIFACTS_ENV = "WASI_PYTHON_ARTIFACTS"
_WASIVERSE_CACHE_ENV = "WASIVERSE_CACHE"
_LEGACY_CACHE_ENV = "WASI_PYTHON_CACHE"
_OPEN_FLAGS = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_BINARY", 0)
GUEST_PACKAGE = "recipes/guest/host/tools.py"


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
    cat = _catalog()
    entry = cat.by_name.get("python")
    if entry is None:
        return cat.default_tag or None
    return str(entry.get("release_tag") or cat.default_tag) or None


def _role_name(entry: dict[str, object], role: str) -> str:
    """Return the file name the catalogue gives one role of a program (for example `MANIFEST`)."""
    item = _role_file(entry, role)
    if item is None:
        raise ArtifactsMissing(f"the catalogue has no {role!r} file for {entry.get('name')!r}")
    return Path(str(item["local_path"])).name


def _role_file(entry: dict[str, object], role: str) -> dict[str, object] | None:
    files = entry.get("files", [])
    if not isinstance(files, list):
        return None
    return next((f for f in files if isinstance(f, dict) and f.get("role") == role), None)


def _python_entry() -> dict[str, object]:
    entry = _catalog().by_name.get("python")
    if entry is None:
        raise ArtifactsMissing("the catalogue has no python program")
    return entry


def _find_python_set_dir(base: Path | None, python_tag: str | None) -> Path | None:
    if base is None:
        return None
    marker = _role_name(_python_entry(), "manifest")
    candidates: list[Path] = [base]
    if python_tag:
        candidates.append(base / python_tag / "python")
    candidates.append(base / "python")
    for cand in candidates:
        if (cand / marker).is_file():
            return cand
    return None


def _python_set_dir() -> Path | None:
    """Return the folder `run` reads the Python set from, or `None` when no root holds one.

    An artifacts variable names the only root searched; otherwise the user's default store, a
    checkout's build folder and the package folder are searched in that order.
    """
    python_tag = _python_release_tag()
    env = os.environ.get(_WASIVERSE_ARTIFACTS_ENV) or os.environ.get(_LEGACY_ARTIFACTS_ENV)
    if env:
        base = Path(env).resolve()
        return _find_python_set_dir(base, python_tag) or base
    for d in (_default_store_dir(), _CHECKOUT_ARTIFACT_DIR, _PACKAGE_ARTIFACT_DIR):
        found = _find_python_set_dir(d, python_tag)
        if found is not None:
            return found
    return None


def artifact_dir() -> Path:
    """Return the directory holding the Python runtime artifact set."""
    found = _python_set_dir()
    if found is not None:
        return found
    raise ArtifactsMissing(
        f"no runtime artifacts found: ${_WASIVERSE_ARTIFACTS_ENV} and ${_LEGACY_ARTIFACTS_ENV} "
        f"are unset, and none of {_default_store_dir()}, {_CHECKOUT_ARTIFACT_DIR}, or "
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


def _artifacts_in(d: Path) -> Artifacts:
    entry = _python_entry()
    return Artifacts(
        snapshot=d / _role_name(entry, "snapshot"),
        plain=d / _role_name(entry, "plain"),
        stdlib_zip=d / _role_name(entry, "stdlib"),
        manifest=d / _role_name(entry, "manifest"),
    )


def artifacts() -> Artifacts:
    """Return the `Artifacts` paths inside `artifact_dir()`."""
    found = _artifacts_in(artifact_dir())
    if not found.manifest.is_file():
        raise ArtifactsMissing(f"{found.manifest.parent} has no MANIFEST")
    return found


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


def _host_features(manifest: Path) -> frozenset[str]:
    """The words of MANIFEST's x-host-features line: what the set's start step takes from the
    host. A set built before the line names none."""
    key = str(manifest)
    stamp = _stamp(os.stat(manifest))
    cache = process().host_features
    hit = cache.get(key)
    if hit is not None and hit[0] == stamp:
        return hit[1]
    words: frozenset[str] = frozenset()
    for line in manifest.read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if parts and parts[0] == "x-host-features":
            words = frozenset(parts[1:])
            break
    cache[key] = (stamp, words)
    return words


def _require_local_imports(manifest: Path) -> None:
    """Refuse local_imports=True on a set whose start step cannot take it: an older start step
    skips the host's flag as an option it does not know, so the program would run without its
    folder on the import path and without the source-only rule, and nothing would say so."""
    if "local-imports" not in _host_features(manifest):
        raise ArtifactsMissing(
            f"{manifest} does not name local-imports on its x-host-features line; "
            "local_imports=True needs a Python set built with it"
        )


class _Checked(NamedTuple):
    binary: str
    zip: str


def _found_and_checked(snapshot: bool) -> tuple[Artifacts, _Checked]:
    files = default_run_files("python", snapshot=snapshot)
    if files.missing:
        raise ArtifactsMissing(_missing_message(files))
    found = _artifacts_in(files.found["manifest"].parent)
    sums_path = files.found["checksums"]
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


class _Catalog(NamedTuple):
    default_tag: str
    by_name: dict[str, dict[str, object]]
    canonical_names: list[str]
    programs: list[dict[str, object]]
    names: list[str]
    head: dict[str, object]


def _parse_catalog() -> _Catalog:
    raw = tomllib.loads(process().load_native().native_catalog_manifest_toml())
    default_tag = str(raw.get("release_tag", ""))
    index: dict[str, dict[str, object]] = {}
    programs: list[dict[str, object]] = []
    items = raw.get("programs", [])
    for item in items if isinstance(items, list) else []:
        if not isinstance(item, dict):
            continue
        name = item.get("name")
        if not isinstance(name, str) or not name:
            continue
        programs.append(item)
        index[name] = item
        aliases = item.get("aliases", [])
        if isinstance(aliases, list):
            for alias in aliases:
                if isinstance(alias, str) and alias:
                    index[alias] = item
    canonical = sorted(str(p["name"]) for p in programs)
    head = {k: v for k, v in raw.items() if k != "programs"}
    return _Catalog(default_tag, index, canonical, programs, sorted(index), head)


def _catalog() -> _Catalog:
    """Return the compiled-in catalogue, parsed once in a process and held on the process object."""
    cat: _Catalog = process().catalog(_parse_catalog)
    return cat


def _catalog_index() -> tuple[str, dict[str, dict[str, object]], list[str]]:
    cat = _catalog()
    return cat.default_tag, cat.by_name, cat.canonical_names


def _unknown_program(program: str) -> ValueError:
    known = ", ".join(_catalog().canonical_names)
    return ValueError(f"unknown program {program!r}; known programs: {known}")


def canonical_program_name(program: str) -> str:
    """Resolve a catalog program name or alias to its canonical manifest name."""
    entry = _catalog().by_name.get(program)
    if entry is None:
        raise _unknown_program(program)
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


def _files_of(entry: dict[str, object]) -> list[dict[str, object]]:
    items = entry.get("files", [])
    return [i for i in items if isinstance(i, dict)] if isinstance(items, list) else []


def catalogue_override() -> str | None:
    """The catalogue in force as JSON, when it is not the one built in, else None.

    A file of the catalogue that the search for the program's files finds is named by its
    absolute path, which the store reads in place of its own folder."""
    cat = _catalog()
    if cat is process().catalog(_parse_catalog):
        return None
    tag = cat.default_tag
    programs = []
    for entry in cat.programs:
        files = []
        for item in _files_of(entry):
            local = str(item.get("local_path", ""))
            found = _locate_catalog_file(local, str(entry.get("release_tag") or tag))
            files.append(
                {
                    "asset_name": Path(local).name,
                    "size_bytes": 0,
                    **item,
                    "local_path": str(found.resolve()) if found else local,
                }
            )
        programs.append({**entry, "files": files})
    return json.dumps({**cat.head, "programs": programs}, sort_keys=True, default=str)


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


class RunFiles(NamedTuple):
    """The files a default run of one program needs: those found, by role, and those not found.

    `guest_role` names the role of the guest binary the run would load. Notices and precompiled
    modules are never listed, since a run does not need them.
    """

    program: str
    found: dict[str, Path]
    missing: tuple[str, ...]
    guest_role: str | None


def _python_run_files(entry: dict[str, object], snapshot: bool) -> RunFiles:
    d = _python_set_dir()
    binary = "snapshot" if snapshot else "plain"
    found: dict[str, Path] = {}
    missing: list[str] = []
    for role in ("manifest", "checksums", binary, "stdlib"):
        name = _role_name(entry, role)
        path = d / name if d is not None else None
        if path is not None and path.is_file():
            found[role] = path
        else:
            missing.append(name)
    return RunFiles("python", found, tuple(missing), binary)


def _program_run_files(entry: dict[str, object], default_tag: str) -> RunFiles:
    canonical = str(entry["name"])
    release_tag = str(entry.get("release_tag") or default_tag)
    found: dict[str, Path] = {}
    missing: list[str] = []
    guests = _ordered_guest_files(entry)
    guest_role: str | None = None
    for candidate in guests:
        path = _locate_catalog_file(str(candidate["local_path"]), release_tag)
        if path is not None:
            guest_role = str(candidate["role"])
            found[guest_role] = path
            break
    if guest_role is None:
        missing.append(Path(str(guests[0]["local_path"])).name if guests else f"{canonical}.wasm")
    stdlib = _role_file(entry, "stdlib")
    if stdlib is not None:
        path = _locate_catalog_file(str(stdlib["local_path"]), release_tag)
        if path is not None:
            found["stdlib"] = path
        else:
            missing.append(Path(str(stdlib["local_path"])).name)
    return RunFiles(canonical, found, tuple(missing), guest_role)


def default_run_files(program: str, *, snapshot: bool = True) -> RunFiles:
    """Answer which files a default `run` of `program` needs and where it finds them.

    This is the one owner of that answer: `run` asks it for paths and `catalog()` asks it for
    presence. It only checks that files exist; it opens and hashes none, and `run` verifies
    digests afterwards. It reads the folders afresh on each call.
    """
    cat = _catalog()
    entry = cat.by_name.get(program)
    if entry is None:
        raise _unknown_program(program)
    if entry["name"] == "python":
        return _python_run_files(entry, snapshot)
    return _program_run_files(entry, cat.default_tag)


def _missing_message(files: RunFiles) -> str:
    env = (
        f"${_WASIVERSE_ARTIFACTS_ENV} or ${_LEGACY_ARTIFACTS_ENV}"
        if files.program == "python"
        else f"${_WASIVERSE_ARTIFACTS_ENV}"
    )
    return (
        f"program {files.program!r} needs {', '.join(files.missing)}, not found; install it with "
        f"`wasiverse download {files.program}` or set {env}"
    )


def entrypoint_for(entry: dict[str, object], role: str) -> str:
    """Return how a run enters a program's guest file of `role`: `reactor` or `command`."""
    reactor = str(entry.get("exec_model", "command")) == "reactor"
    return "reactor" if reactor and role in ("snapshot", "reactor") else "command"


def _verified(path: Path, want_sha: str) -> Path:
    try:
        got_sha = _digest(path)
    except OSError as exc:
        raise ArtifactsMissing(f"{path} cannot be read ({exc})") from None
    if got_sha != want_sha:
        raise ArtifactsMissing(
            f"{path} failed SHA-256 verification "
            f"(got {got_sha[:16]}..., expected {want_sha[:16]}...)"
        )
    return path


def _resolve_non_python_program(program: str) -> _ProgramSpec:
    """Resolve a non-Python catalog program or alias via the embedded manifest and verify pins."""
    files = default_run_files(program)
    if files.missing:
        raise ArtifactsMissing(_missing_message(files))
    entry = _catalog().by_name[program]
    assert files.guest_role is not None
    chosen = _role_file(entry, files.guest_role)
    assert chosen is not None
    expected_sha = str(chosen["sha256"]).lower()
    wasm_path = _verified(files.found[files.guest_role], expected_sha)
    stdlib_path: Path | None = None
    stdlib = _role_file(entry, "stdlib")
    if stdlib is not None:
        stdlib_path = _verified(files.found["stdlib"], str(stdlib["sha256"]).lower())
    return _ProgramSpec(
        name=files.program,
        wasm_path=wasm_path,
        expected_sha256=expected_sha,
        entrypoint=entrypoint_for(entry, files.guest_role),
        allow_host_door=bool(entry.get("has_host_door", False)),
        guest_argv0=program,
        stdlib_path=stdlib_path,
    )


def programs_with(flag: str) -> list[str]:
    """The canonical names of the catalogue programs whose manifest entry sets `flag` true."""
    return sorted(str(p["name"]) for p in _catalog().programs if p.get(flag) is True)


def has_snapshots(program: str) -> bool:
    """Whether the catalogue entry of `program`, a name or an alias, says it has snapshots."""
    entry = _catalog().by_name.get(program)
    return entry is not None and entry.get("supports_snapshots") is True


def session_program(program: str) -> dict[str, object]:
    """The catalogue entry of a program a session may open, by name or alias. An unknown name, and
    a program whose manifest entry says it has no sessions, are refused by name."""
    entry = _catalog().by_name.get(program)
    if entry is None:
        raise _unknown_program(program)
    if entry.get("supports_sessions") is not True:
        with_sessions = ", ".join(programs_with("supports_sessions"))
        raise ValueError(f"{program!r} has no sessions; programs with sessions: {with_sessions}")
    return entry


def _resolve_session_file(program: str) -> _ProgramSpec:
    """The file a session of a program other than Python opens, verified against its pin: the
    entry's `reactor` file, whose `turn` export runs each turn, and its library, if it has one.
    A run of the same program may take another file; a session never does."""
    cat = _catalog()
    entry = cat.by_name[program]
    canonical = str(entry["name"])
    reactor = _role_file(entry, "reactor")
    if reactor is None:
        raise ArtifactsMissing(f"{canonical!r} names no reactor file, which its sessions need")
    release_tag = str(entry.get("release_tag") or cat.default_tag)
    wanted = [reactor, *[f for f in (_role_file(entry, "stdlib"),) if f is not None]]
    found: dict[str, Path] = {}
    missing: list[str] = []
    for item in wanted:
        path = _locate_catalog_file(str(item["local_path"]), release_tag)
        if path is None:
            missing.append(Path(str(item["local_path"])).name)
        else:
            found[str(item["role"])] = _verified(path, str(item["sha256"]).lower())
    if missing:
        raise ArtifactsMissing(_missing_message(RunFiles(canonical, {}, tuple(missing), None)))
    return _ProgramSpec(
        name=canonical,
        wasm_path=found["reactor"],
        expected_sha256=str(reactor["sha256"]).lower(),
        entrypoint="reactor",
        allow_host_door=bool(entry.get("has_host_door", False)),
        guest_argv0=program,
        stdlib_path=found.get("stdlib"),
    )


def catalog() -> tuple[Program, ...]:
    """Return every catalogue program, by tier and then name, as the command line lists them.

    `installed` is true when a default `run` of the program would find its files. Finding them
    takes no network, opens and hashes no file, and compiles nothing; `run` still verifies digests.
    """
    programs = sorted(_catalog().programs, key=lambda p: (int(str(p["tier"])), str(p["name"])))
    from wasiverse import _run

    door = _run.front_door(None, None, None)
    installed = {str(p["name"]): bool(p["installed"]) for p in door.catalog()}
    out: list[Program] = []
    for p in programs:
        name = str(p["name"])
        aliases = p.get("aliases", [])
        out.append(
            Program(
                name=name,
                aliases=tuple(str(a) for a in aliases) if isinstance(aliases, list) else (),
                tier=int(str(p["tier"])),
                version=str(p["version"]),
                licence=str(p["licence"]),
                description=str(p["description"]),
                exec_model=str(p["exec_model"]),
                has_host_door=bool(p.get("has_host_door", False)),
                supports_sessions=bool(p.get("supports_sessions", False)),
                supports_snapshots=bool(p.get("supports_snapshots", False)),
                installed=installed[name],
            )
        )
    return tuple(out)


def manual(name: str) -> str:
    """Return the manual of any name the catalogue answers to, whether or not it is installed.

    Raises `ValueError` listing every name, programs and aliases alike, for an unknown name.
    """
    if not isinstance(name, str):
        raise TypeError(f"name must be a str, not {type(name).__name__}")
    cat = _catalog()
    manuals = (cat.by_name.get(name) or {}).get("manuals")
    file = manuals.get(name) if isinstance(manuals, dict) else None
    text: str | None = None
    if isinstance(file, str):
        text = process().load_native().native_manual_text(file)
    if text is None:
        raise ValueError(f"unknown name {name!r}; known names: {', '.join(cat.names)}")
    return text
