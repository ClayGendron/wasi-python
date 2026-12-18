"""Starting images (`Snapshot`, `make_snapshot`).

Wraps `wasiverse-core`'s `.wpsnap` zlib format, provenance metadata (`SnapshotOrigin`), and
guarded `save()`/`load()`/`check()` verification.
"""

from __future__ import annotations

import os
import re
from collections.abc import Callable, Iterable, Mapping
from typing import Any, NamedTuple

from wasiverse import _validate
from wasiverse._process import process, translate_native_error
from wasiverse._types import (
    _UNSET,
    Grant,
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
        target = _validate._check_host_path("path", path)
        try:
            self._native.save(target)
        except BaseException as exc:
            raise translate_native_error(exc) from None

    @classmethod
    def load(cls, path: str | os.PathLike[str]) -> Snapshot:
        """Load and verify a `.wpsnap` snapshot file from `path`."""
        target = _validate._check_host_path("path", path)
        native = process().load_native()
        try:
            return cls(native.NativeSnapshot.load(target))
        except BaseException as exc:
            raise translate_native_error(exc) from None

    def check(self) -> None:
        """Verify that the program that made this snapshot is in the store with the same files,
        so a session or a run can start from it."""
        from wasiverse import _run

        door = _run.front_door(None, None, None)
        try:
            door.check_snapshot(self._native)
        except BaseException as exc:
            raise translate_native_error(exc) from None


class _SnapshotArgs(NamedTuple):
    """A snapshot maker's arguments, checked before the Python set is looked up."""

    root: str | bool | None
    grants: tuple[Grant, ...]
    mounts: tuple[Mount, ...]
    import_path: tuple[str, ...]
    env: dict[str, str]
    host: Callable[[bytes], bytes | bytearray | memoryview] | None
    limits: _validate._CheckedLimits


def _check_snapshot_args(p: Mapping[str, Any]) -> _SnapshotArgs:
    checked_root = _validate._check_root(p["root"])
    checked_grants = _validate._check_grants(p["grants"])
    checked_mounts = _validate._check_mounts(p["mounts"], checked_grants, checked_root)
    checked_import_path = _validate._check_import_path(
        p["import_path"], checked_grants, checked_mounts, root=checked_root
    )
    checked_env = _validate._check_env(p["env"])
    # An image carries no directory of a call: `cwd` is not taken here, and `PWD` is refused.
    _validate._check_cwd(
        None, checked_env, checked_grants, checked_mounts, checked_root, reserve_stdlib=True
    )
    host = _validate._check_sync_host(p["host"])
    cl = _validate._check_limits(p)
    return _SnapshotArgs(
        checked_root, checked_grants, checked_mounts, checked_import_path, checked_env, host, cl
    )


def _check_snapshot_source(code: Any, packages: Any) -> tuple[str | None, list[str] | None]:
    """The code, or the distribution names, a snapshot is made from: exactly one of the two,
    with `packages=True` for every package the program lists."""
    if code is not None and packages is not None:
        raise TypeError("make_snapshot() takes code or packages, not both")
    if code is not None:
        checked = _check_text("code", code)
        if len(checked.encode("utf-8")) > MAX_CODE_BYTES:
            raise ValueError(f"code must be at most {MAX_CODE_BYTES:,} bytes as UTF-8")
        return checked, None
    if packages is True:
        return None, None
    if packages is None:
        raise TypeError("make_snapshot() takes code, or packages: a list of names or True")
    if isinstance(packages, (str, bytes, bytearray)) or not isinstance(packages, Iterable):
        raise TypeError(
            f"packages must be an iterable of str or True, not {type(packages).__name__}"
        )
    wanted = [_check_text("package", p) for p in packages]
    if not wanted:
        raise ValueError("packages must not be empty; pass packages=True for every package")
    for raw in wanted:
        if not _DISTRIBUTION.match(raw):
            raise ValueError(f"invalid package distribution name {raw!r}")
    return None, wanted


def _raw_host(
    host: Callable[[bytes], bytes | bytearray | memoryview] | None,
) -> Callable[[bytes], bytes | None] | None:
    """The caller's raw host as the front door calls it: an answer, or None for no answer."""
    if host is None:
        return None

    def answer(frame: bytes) -> bytes | None:
        try:
            reply = host(bytes(frame))
        except Exception:
            return None
        return bytes(reply) if isinstance(reply, (bytes, bytearray, memoryview)) else None

    return answer


def make_snapshot(
    program: str,
    code: str | None = None,
    packages: Iterable[str] | bool | None = None,
    *,
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount] = (),
    import_path: Iterable[str] = (),
    env: Mapping[str, str] | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    fuel: int | None = None,
    deadline_s: float | None = DEADLINE_S,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    max_file_calls: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
) -> Snapshot:
    """Run `code`, or import `packages` (`True` for every package the program lists), once in a
    new session of `program`, and keep its memory as a `Snapshot`. Clocks and random bytes are
    fixed while it runs, so nothing of the host's is kept in the image."""
    from wasiverse import _run

    return _make_snapshot(_run.call_params(locals()))


def _make_snapshot(p: Mapping[str, Any]) -> Snapshot:
    from wasiverse import _run

    program, packages = p["program"], p["packages"]
    _validate._check_program(program, entry="make_snapshot")
    checked_code, wanted = _check_snapshot_source(p["code"], packages)
    checked = _check_snapshot_args(p)
    opts = _run.options(
        layout=_run.Layout(checked.root, checked.grants, checked.mounts),
        env=checked.env,
        cwd=None,
        stdin=b"",
        host=checked.host is not None,
        on_output=None,
        output_keep="head",
        limits=checked.limits,
        determinism=None,
        import_path=checked.import_path,
    )
    dispatcher = _run.dispatcher(checked.mounts, checked.limits)

    def serve(req: dict[str, Any]) -> dict[str, Any]:
        return dispatcher.handle_sync(0, req)

    source = (checked_code, wanted, packages is True)
    door = _run.front_door(p, None, None)
    native = _run.make_snapshot(door, program, source, opts, serve, _raw_host(checked.host))
    return Snapshot(native)


__all__ = [
    "Snapshot",
    "SnapshotFailed",
    "SnapshotMismatch",
    "SnapshotOrigin",
    "make_snapshot",
]
