"""Starting images (`Snapshot`, `make_snapshot`, `make_package_snapshot`).

Wraps `wasiverse-core`'s `.wpsnap` zlib format, provenance metadata (`SnapshotOrigin`), and
guarded `save()`/`load()`/`check()` verification.
"""

from __future__ import annotations

import datetime
import keyword
import os
import re
from collections.abc import Callable, Iterable, Mapping
from pathlib import Path
from typing import Any, NamedTuple

from wasiverse import _artifacts, _mounts, _runner
from wasiverse._process import process, translate_native_error
from wasiverse._types import (
    _UNSET,
    Artifacts,
    ArtifactsMissing,
    DeterminismConfig,
    Grant,
    HandleMount,
    Mount,
    SnapshotFailed,
    SnapshotMismatch,
    SnapshotOrigin,
    _check_text,
)

DEADLINE_S = 600.0
MAX_CODE_BYTES = 16 * 1024 * 1024
PACKAGE_LINE = "x-snapshot-package"
_DISTRIBUTION = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?\Z")


def _origin_from_dict(d: dict[str, Any]) -> SnapshotOrigin:
    return SnapshotOrigin(
        prelude=str(d["prelude"]),
        prelude_sha256=str(d["prelude_sha256"]),
        prelude_fuel=d["prelude_fuel"],
        image_bytes=int(d["image_bytes"]),
        image_sha256=str(d["image_sha256"]),
        home=str(d["home"]),
        guest_paths=tuple(d["guest_paths"]),
        env_names=tuple(d["env_names"]),
        snapshot_sha256=str(d["snapshot_sha256"]),
        stdlib_zip_sha256=str(d["stdlib_zip_sha256"]),
        wasi_python=str(d["wasi_python"]),
        made_at=str(d["made_at"]),
        kind=str(d.get("kind", "prelude")),
        parent_sha256=d.get("parent_sha256"),
        program=str(d.get("program", "python")),
    )


class Snapshot:
    """Immutable captured linear memory image paired with its validated `SnapshotOrigin`."""

    def __init__(self, native_snapshot: Any) -> None:
        self._native = native_snapshot
        self._origin = _origin_from_dict(native_snapshot.origin())

    @property
    def origin(self) -> SnapshotOrigin:
        return self._origin

    def save(self, path: str | os.PathLike[str]) -> None:
        """Save this snapshot atomically to `path` (`0600`) after checking grant overlap."""
        target = _runner._check_host_path("path", path)
        try:
            self._native.save(target)
        except BaseException as exc:
            raise translate_native_error(exc) from None

    @classmethod
    def load(cls, path: str | os.PathLike[str]) -> Snapshot:
        """Load and verify a `.wpsnap` snapshot file from `path`."""
        target = _runner._check_host_path("path", path)
        native = process().load_native()
        try:
            return cls(native.NativeSnapshot.load(target))
        except BaseException as exc:
            raise translate_native_error(exc) from None

    def check(self, artifacts: Artifacts | None = None) -> None:
        """Verify that this snapshot matches the files of the program that made it: for Python
        the active or supplied `Artifacts` set, for another program its installed session file."""
        if self._origin.program != "python":
            if artifacts is not None:
                raise ValueError(
                    "artifacts= names a Python set: it is for 'python', "
                    f"not {self._origin.program!r}"
                )
            _runner._check_start_image(self, self._origin.program, None)
            return
        if artifacts is None:
            found, checked = _artifacts._found_and_checked(True)
            bin_sha, zip_sha = checked.binary, checked.zip
        else:
            if not isinstance(artifacts, Artifacts):
                raise TypeError(
                    f"artifacts must be Artifacts or None, not {type(artifacts).__name__}"
                )
            found = artifacts
            bin_sha = _artifacts._digest(found.snapshot)
            zip_sha = _artifacts._digest(found.stdlib_zip)
        try:
            self._native.check("python", bin_sha, zip_sha, None)
        except BaseException as exc:
            raise translate_native_error(exc) from None


def _resolve_snapshot_artifacts(
    artifacts: Artifacts | None,
) -> tuple[Artifacts, str, str, str | None]:
    if artifacts is not None:
        if not isinstance(artifacts, Artifacts):
            raise TypeError(f"artifacts must be Artifacts or None, not {type(artifacts).__name__}")
        found = artifacts
        return found, _artifacts._digest(found.snapshot), _artifacts._digest(found.stdlib_zip), None
    found, checked = _artifacts._found_and_checked(True)
    return found, checked.binary, checked.zip, checked.binary


class _SnapshotArgs(NamedTuple):
    """A snapshot maker's arguments, checked before the Python set is looked up."""

    root: str | bool | None
    grants: tuple[Grant, ...]
    mounts: tuple[Mount | HandleMount, ...]
    import_path: tuple[str, ...]
    env: dict[str, str]
    host: Callable[[bytes], bytes | bytearray | memoryview] | None
    limits: _runner._CheckedLimits


def _check_snapshot_args(p: Mapping[str, Any]) -> _SnapshotArgs:
    checked_root = _runner._check_root(p["root"])
    checked_grants = _runner._check_grants(p["grants"])
    checked_mounts = _runner._check_mounts(p["mounts"], checked_grants, checked_root)
    checked_import_path = _runner._check_import_path(
        p["import_path"], checked_grants, checked_mounts, root=checked_root
    )
    checked_env = _runner._check_env(p["env"])
    # An image carries no directory of a call: `cwd` is not taken here, and `PWD` is refused.
    _runner._check_cwd(
        None, checked_env, checked_grants, checked_mounts, checked_root, reserve_stdlib=True
    )
    host = _runner._check_sync_host(p["host"])
    cl = _runner._check_limits(p)
    return _SnapshotArgs(
        checked_root, checked_grants, checked_mounts, checked_import_path, checked_env, host, cl
    )


def _make_snapshot_impl(p: Mapping[str, Any], checked: _SnapshotArgs | None = None) -> Snapshot:
    checked_code = _check_text("code", p["code"])
    if len(checked_code.encode("utf-8")) > MAX_CODE_BYTES:
        raise ValueError(f"code must be at most {MAX_CODE_BYTES:,} bytes as UTF-8")
    if checked is None:
        checked = _check_snapshot_args(p)
    checked_root, checked_grants, checked_mounts, checked_import_path = checked[:4]
    checked_env, host, cl = checked.env, checked.host, checked.limits
    found, bin_sha, zip_sha, checked_bin = _resolve_snapshot_artifacts(p["artifacts"])
    cache_path, disable_cache = _artifacts.resolve_cache_dir(p["cache_dir"])
    engine = process().session_engine(cache_dir=cache_path, disable_cache=disable_cache)
    pre = process().load_pre_module(
        engine, str(found.snapshot), expected_sha256=checked_bin, allow_host_door=True
    )
    ver_tag = _artifacts._version_tag(found.manifest)
    fixed_home = "/tmp/.home-snapshot"
    native_grants, inline_mounts, dispatcher, guest_home, private_root = (
        _runner._prepare_filesystem_layout(
            root=checked_root,
            grants=checked_grants,
            mounts=checked_mounts,
            python_stdlib_zip=found.stdlib_zip,
            python_version_tag=ver_tag,
            memory_bytes=cl.memory_bytes,
            fixed_home=fixed_home,
        )
    )
    return _prepare_snapshot_native(
        engine=engine,
        pre=pre,
        prelude=checked_code,
        checked_import_path=checked_import_path,
        bin_sha=bin_sha,
        zip_sha=zip_sha,
        guest_home=guest_home,
        checked_grants=checked_grants,
        checked_mounts=checked_mounts,
        checked_env=checked_env,
        native_grants=native_grants,
        inline_mounts=inline_mounts,
        dispatcher=dispatcher,
        private_root=private_root,
        host=host,
        cl=cl,
        manifest_dir=str(found.manifest.parent),
    )


def _build_snapshot_session_cfg(
    *,
    checked_import_path: tuple[str, ...],
    guest_home: str,
    checked_env: dict[str, str],
    inline_mounts: list[dict[str, Any]],
    host_enabled: bool,
    cl: _runner._CheckedLimits,
) -> dict[str, Any]:
    # Deterministic clocks and zero entropy while preparing snapshots so no host secrets freeze in.
    det = DeterminismConfig(
        seed=bytes(32),
        realtime_start_ns=0,
        monotonic_start_ns=0,
        tick_per_call_ns=0,
        advance_on_poll_sleep=False,
        sort_readdir=True,
        normalize_filestat=True,
    )
    return {
        "args": [_runner.ARGV0, *(str.__str__(e) for e in checked_import_path)],
        "env": {**_runner.BASE_ENV, "HOME": guest_home, **checked_env},
        "mounts": inline_mounts,
        "memory_bytes": cl.memory_bytes,
        "fuel_limit": cl.fuel,
        "deadline_s": cl.deadline_s,
        "output_bytes": cl.output_bytes,
        "max_file_calls": cl.file_calls,
        "max_open_files": cl.open_files,
        "host_door_enabled": host_enabled,
        "max_host_request_bytes": cl.host_request_bytes,
        "yield_oversize_door": False,
        "determinism": det.to_native_dict(),
        "shutdown_s": 0.0,
    }


def _prepare_snapshot_native(
    *,
    engine: Any,
    pre: Any,
    prelude: str,
    checked_import_path: tuple[str, ...],
    bin_sha: str,
    zip_sha: str,
    guest_home: str,
    checked_grants: tuple[Grant, ...],
    checked_mounts: tuple[Mount | HandleMount, ...],
    checked_env: dict[str, str],
    native_grants: list[tuple[str, str, bool]],
    inline_mounts: list[dict[str, Any]],
    dispatcher: _mounts._MountDispatcher,
    private_root: _runner._PrivateRoot | None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None,
    cl: _runner._CheckedLimits,
    manifest_dir: str,
) -> Snapshot:
    session_cfg = _build_snapshot_session_cfg(
        checked_import_path=checked_import_path,
        guest_home=guest_home,
        checked_env=checked_env,
        inline_mounts=inline_mounts,
        host_enabled=host is not None,
        cl=cl,
    )
    guest_paths = sorted(
        {_runner.ZIP_GUEST, *(g.guest for g in checked_grants), *(m.guest for m in checked_mounts)}
    )
    env_names = sorted(checked_env.keys())
    made_at = datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ")

    def _host_cb(seq: int, req: dict[str, Any]) -> dict[str, Any]:
        if req.get("kind") == "fs":
            return dispatcher.handle_sync(seq, req)
        if req.get("kind") == "tool_call" and host is not None:
            try:
                ans = host(bytes(req["frame"]))
                resp = bytes(ans) if isinstance(ans, (bytes, bytearray, memoryview)) else None
            except Exception:
                resp = None
            return {"seq": seq, "kind": "tool_call", "response": resp}
        return {"seq": seq, "kind": "slept"}

    judge_ctx: dict[str, Any] = {
        "artifacts_dirs": [manifest_dir],
        "extra_protected_dirs": _runner._import_path_protected_dirs(
            checked_import_path, checked_grants
        ),
    }
    try:
        native_snap = engine.prepare_snapshot(
            pre,
            session_cfg,
            prelude,
            "python",
            bin_sha,
            zip_sha,
            guest_home,
            guest_paths,
            env_names,
            made_at,
            native_grants,
            judge_ctx,
            _host_cb,
        )
        return Snapshot(native_snap)
    except BaseException as exc:
        raise translate_native_error(exc) from None
    finally:
        if private_root is not None:
            private_root.cleanup()


def make_snapshot(
    code: str,
    *,
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    import_path: Iterable[str] = (),
    env: Mapping[str, str] | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    fuel: int | None = None,
    deadline_s: float | None = DEADLINE_S,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    cache_dir: str | os.PathLike[str] | None | bool = None,
    artifacts: Artifacts | None = None,
    max_file_calls: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
) -> Snapshot:
    """Run `code` once in a deterministic fresh guest and capture its linear memory."""
    return _make_snapshot_impl(locals())


def _manifest_snapshot_packages(manifest: Path) -> dict[str, tuple[str, ...]]:
    """Parse `x-snapshot-package <dist> <import...>` lines from MANIFEST."""
    out: dict[str, tuple[str, ...]] = {}
    for line in manifest.read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[0] == PACKAGE_LINE:
            dist = _normalize_dist(parts[1])
            out[dist] = tuple(parts[2:])
    return out


def _normalize_dist(name: str) -> str:
    return re.sub(r"[-_.]+", "-", name).lower()


def _check_packages(packages: Any) -> list[str] | None:
    """The distribution names asked for, checked without the set: None asks for every one."""
    if packages is None:
        return None
    if isinstance(packages, (str, bytes, bytearray)) or not isinstance(packages, Iterable):
        raise TypeError(
            f"packages must be an iterable of str or None, not {type(packages).__name__}"
        )
    wanted = [_check_text("package", p) for p in packages]
    if not wanted:
        raise ValueError("packages must not be empty; pass None for all packages")
    for raw in wanted:
        if not _DISTRIBUTION.match(raw):
            raise ValueError(f"invalid package distribution name {raw!r}")
    return wanted


def _select_package_imports(found: Artifacts, packages: list[str] | None) -> list[str]:
    available = _manifest_snapshot_packages(found.manifest)
    if not available:
        from wasiverse import _packages

        for pkg in _packages.packages("python", found):
            if pkg.imports:
                available[_normalize_dist(pkg.name)] = pkg.imports
    if not available:
        raise ArtifactsMissing(f"{found.manifest} lists no snapshot packages")
    imports: list[str] = []
    if packages is None:
        for names in available.values():
            for n in names:
                if n not in imports:
                    imports.append(n)
        return imports
    for raw in packages:
        names_for_pkg = available.get(_normalize_dist(raw))
        if names_for_pkg is None:
            if raw.isidentifier() and not keyword.iskeyword(raw):
                names_for_pkg = (raw,)
            else:
                raise ValueError(f"unknown package {raw!r} in artifact set")
        for n in names_for_pkg:
            if n not in imports:
                imports.append(n)
    return imports


def make_package_snapshot(
    packages: Iterable[str] | None = None,
    *,
    root: str | os.PathLike[str] | bool | None = True,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    import_path: Iterable[str] = (),
    env: Mapping[str, str] | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    fuel: int | None = None,
    deadline_s: float | None = DEADLINE_S,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    cache_dir: str | os.PathLike[str] | None | bool = None,
    artifacts: Artifacts | None = None,
    max_file_calls: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
) -> Snapshot:
    """Import requested packages (or all set packages) once into a reusable `Snapshot`."""
    params = dict(locals())
    params.pop("packages")
    # Every argument that needs no Python set is checked before the set is looked up, so a
    # refused call finds, compiles and loads nothing.
    wanted = _check_packages(packages)
    checked = _check_snapshot_args(params)
    if artifacts is not None:
        if not isinstance(artifacts, Artifacts):
            raise TypeError(f"artifacts must be Artifacts or None, not {type(artifacts).__name__}")
        found = artifacts
    else:
        found, _ = _artifacts._found_and_checked(True)
    imports = _select_package_imports(found, wanted)
    params["code"] = "\n".join(f"import {name}" for name in imports) + "\n"
    params["artifacts"] = found
    return _make_snapshot_impl(params, checked)


__all__ = [
    "Snapshot",
    "SnapshotFailed",
    "SnapshotMismatch",
    "SnapshotOrigin",
    "make_package_snapshot",
    "make_snapshot",
]
