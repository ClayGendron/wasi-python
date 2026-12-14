"""Host-driven virtual mounts (`Mount` path-staging adapter and `HandleMount` direct dispatcher).

Handles both synchronous and `async def` Python providers seamlessly over `wasiverse-core`'s
18-operation handle-based `FsRequest` yield protocol. Catches `Exception` (never `BaseException`,
so `KeyboardInterrupt` and `SystemExit` propagate cleanly), maps `OSError` by errno/class name to
WASI `Errno`, and records `FileRecord` (`calls`, `faults`, `refused`, `refused_total`).
"""

from __future__ import annotations

import errno as _host_errno
import hashlib
import inspect
import types
from collections.abc import Iterable
from dataclasses import dataclass
from typing import Any

from wasiverse._types import (
    MAX_MEMORY_BYTES,
    Errno,
    FileFault,
    FileRecord,
    HandleMount,
    Mount,
    RefusedWrite,
    Stat,
)

_MAX_FAULTS = 1000
_MAX_REFUSED = 1000
_READ_METHODS = ("stat", "list", "read")
_WRITE_METHODS = ("write", "mkdir", "remove", "rmdir", "rename")
_ALL_METHODS = (*_READ_METHODS, *_WRITE_METHODS)

_HOST_ERRNO_MAP: dict[int, Errno] = {}
for _member in Errno:
    _host_num = getattr(_host_errno, _member.name, None)
    if isinstance(_host_num, int):
        _HOST_ERRNO_MAP[_host_num] = _member

_OSERROR_SUBCLASS_MAP: tuple[tuple[type[OSError], Errno], ...] = (
    (FileNotFoundError, Errno.ENOENT),
    (FileExistsError, Errno.EEXIST),
    (IsADirectoryError, Errno.EISDIR),
    (NotADirectoryError, Errno.ENOTDIR),
    (PermissionError, Errno.EACCES),
    (TimeoutError, Errno.ETIMEDOUT),
)


def _oserror_to_errno(exc: OSError) -> Errno | None:
    if isinstance(exc.errno, int):
        mapped = _HOST_ERRNO_MAP.get(exc.errno)
        if mapped is not None:
            return mapped
        return None
    for cls, code in _OSERROR_SUBCLASS_MAP:
        if isinstance(exc, cls):
            return code
    return None


def _described(exc: Exception) -> str:
    name = type(exc).__name__
    lines = str(exc).strip().splitlines()
    return f"{name}: {lines[0]}"[:200] if lines else name


def _normalize_mount_path(path: str) -> str:
    stripped = path.strip("/")
    return "/" if not stripped else f"/{stripped}"


def _path_ino(path: str) -> int:
    h = hashlib.blake2b(path.encode("utf-8"), digest_size=8).digest()
    return int.from_bytes(h, "little") | 1


def _validate_stat(val: Any) -> dict[str, Any] | None:
    if not isinstance(val, Stat):
        return None
    if val.kind not in ("file", "dir"):
        return None
    if isinstance(val.size, bool) or not isinstance(val.size, int) or not 0 <= val.size < 2**63:
        return None
    if (
        isinstance(val.mtime_ns, bool)
        or not isinstance(val.mtime_ns, int)
        or not 0 <= val.mtime_ns < 2**64
    ):
        return None
    return {"kind": val.kind, "size": val.size, "mtime_ns": val.mtime_ns}


@dataclass
class _StagedHandle:
    path: str
    is_dir: bool
    writable: bool
    append: bool
    buf: bytearray
    dirty: bool
    mtime_ns: int
    dir_entries: list[tuple[str, str, int]] | None = None
    held: int = 0


class _MountRecorder:
    """Shared `FileRecord` and aggregate staging-byte accumulator across all host mounts."""

    def __init__(self, *, staging_limit: int = MAX_MEMORY_BYTES) -> None:
        self.calls: dict[str, int] = {m: 0 for m in _ALL_METHODS}
        self.faults: list[FileFault] = []
        self.refused: list[RefusedWrite] = []
        self.refused_total: int = 0
        self.staging_limit: int = max(0, staging_limit)
        self.staged_bytes: int = 0

    def try_reserve(self, old_held: int, new_held: int) -> bool:
        """Reserve `new_held` bytes in place of `old_held`, returning False if over cap."""
        if new_held < 0:
            return False
        if new_held <= old_held:
            self.staged_bytes = max(0, self.staged_bytes - (old_held - new_held))
            return True
        delta = new_held - old_held
        if self.staged_bytes + delta > self.staging_limit:
            return False
        self.staged_bytes += delta
        return True

    def release(self, held: int) -> None:
        if held > 0:
            self.staged_bytes = max(0, self.staged_bytes - held)

    def note_call(self, method: str) -> None:
        self.calls[method] = self.calls.get(method, 0) + 1

    def note_fault(self, method: str, path: str, error: str) -> None:
        if len(self.faults) < _MAX_FAULTS:
            self.faults.append(FileFault(method, path, error))

    def note_refused(
        self,
        mount: str,
        method: str,
        paths: tuple[str, ...],
        errno: Errno,
        at: str,
        cause: str,
    ) -> None:
        self.refused_total += 1
        if len(self.refused) < _MAX_REFUSED:
            self.refused.append(RefusedWrite(mount, method, paths, errno, at, cause))

    def snapshot(self) -> FileRecord:
        return FileRecord(
            calls=types.MappingProxyType(dict(self.calls)),
            faults=tuple(self.faults),
            refused=tuple(self.refused),
            refused_total=self.refused_total,
        )


def _err_reply(
    seq: int, errno: Errno, *, is_fault: bool = False, message: str = ""
) -> dict[str, Any]:
    return {
        "seq": seq,
        "kind": "fs",
        "errno": int(errno),
        "is_fault": is_fault,
        "message": message or errno.name,
    }


class _PathMountAdapter:
    """Adapts a path-based `FileProvider` / `WritableFileProvider` to the 18-op handle protocol."""

    def __init__(self, mount: Mount, recorder: _MountRecorder) -> None:
        self.mount = mount
        self.provider: Any = mount.provider
        self.guest = mount.guest
        self.writable = mount.writable
        self.rec = recorder
        self._next_handle = 1
        self._handles: dict[int, _StagedHandle] = {}

    def _call_sync(self, method: str, path: str, fn: Any, *args: Any) -> tuple[bool, Any]:
        self.rec.note_call(method)
        try:
            res = fn(*args)
            if inspect.isawaitable(res):
                close = getattr(res, "close", None)
                if callable(close):
                    close()
                self.rec.note_fault(method, path, "TypeError: async provider requires run_async")
                return False, Errno.EIO
            return True, res
        except OSError as e:
            code = _oserror_to_errno(e)
            if code is not None:
                return False, code
            self.rec.note_fault(method, path, _described(e))
            return False, Errno.EIO
        except Exception as e:
            self.rec.note_fault(method, path, _described(e))
            return False, Errno.EIO

    async def _call_async(self, method: str, path: str, fn: Any, *args: Any) -> tuple[bool, Any]:
        self.rec.note_call(method)
        try:
            res = fn(*args)
            if inspect.isawaitable(res):
                res = await res
            return True, res
        except OSError as e:
            code = _oserror_to_errno(e)
            if code is not None:
                return False, code
            self.rec.note_fault(method, path, _described(e))
            return False, Errno.EIO
        except Exception as e:
            self.rec.note_fault(method, path, _described(e))
            return False, Errno.EIO

    def _parse_stat_result(
        self, path: str, ok: bool, res: Any
    ) -> tuple[dict[str, Any] | None, Errno | None]:
        if not ok:
            return None, res if isinstance(res, Errno) else Errno.EIO
        if isinstance(res, Errno):
            return None, res
        st = _validate_stat(res)
        if st is None:
            self.rec.note_fault("stat", path, f"bad answer: {type(res).__name__}")
            return None, Errno.EIO
        st["ino"] = _path_ino(path)
        return st, None

    def _parse_read_result(
        self, path: str, ok: bool, res: Any
    ) -> tuple[bytes | None, Errno | None]:
        if not ok:
            return None, res if isinstance(res, Errno) else Errno.EIO
        if isinstance(res, Errno):
            return None, res
        if isinstance(res, (bytes, bytearray, memoryview)):
            with memoryview(res) as view:
                if self.rec.staged_bytes + view.nbytes > self.rec.staging_limit:
                    return None, Errno.EFBIG
                return view.tobytes(), None
        self.rec.note_fault("read", path, f"bad answer: {type(res).__name__}")
        return None, Errno.EIO

    def _parse_write_result(
        self, method: str, paths: tuple[str, ...], at: str, ok: bool, res: Any
    ) -> Errno | None:
        if not ok:
            code = res if isinstance(res, Errno) else Errno.EIO
            cause = "fault" if code == Errno.EIO else "refused"
            self.rec.note_refused(self.guest, method, paths, code, at, cause)
            return code
        if res is None:
            return None
        if isinstance(res, Errno):
            self.rec.note_refused(self.guest, method, paths, res, at, "refused")
            return res
        self.rec.note_fault(method, paths[0], f"bad answer: {type(res).__name__}")
        self.rec.note_refused(self.guest, method, paths, Errno.EIO, at, "fault")
        return Errno.EIO

    def _parse_list_result(
        self, path: str, ok: bool, res: Any
    ) -> tuple[list[tuple[str, str, int]] | None, Errno | None]:
        if not ok:
            return None, res
        if isinstance(res, Errno):
            return None, res
        if isinstance(res, (str, bytes, bytearray)) or not isinstance(res, Iterable):
            self.rec.note_fault("list", path, f"bad answer: {type(res).__name__}")
            return None, Errno.EIO
        entries: list[tuple[str, str, int]] = []
        seen: set[str] = set()
        for item in res:
            if not isinstance(item, tuple) or len(item) != 2:
                self.rec.note_fault("list", path, "bad answer: entry must be (name, kind)")
                return None, Errno.EIO
            name, kind = item
            if (
                not isinstance(name, str)
                or not name
                or name in (".", "..")
                or "/" in name
                or "\x00" in name
                or len(name.encode("utf-8")) > 255
                or name in seen
                or kind not in ("file", "dir")
            ):
                self.rec.note_fault("list", path, f"bad answer: invalid entry {item!r}")
                return None, Errno.EIO
            seen.add(name)
            child = f"/{name}" if path == "/" else f"{path}/{name}"
            entries.append((name, kind, _path_ino(child)))
        return entries, None

    def _alloc_handle(self, st: _StagedHandle) -> int:
        h = self._next_handle
        self._next_handle += 1
        self._handles[h] = st
        return h

    def handle_sync(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        op = req["op"]
        if op == "stat_path":
            path = _normalize_mount_path(req["path"])
            ok, res = self._call_sync("stat", path, self.provider.stat, path)
            st, err = self._parse_stat_result(path, ok, res)
            if err is not None:
                return _err_reply(seq, err)
            return {"seq": seq, "kind": "fs", "reply": "stat", "stat": st}
        if op == "open":
            return self._open_sync(seq, req)
        if op == "read_at":
            return self._read_at(seq, req)
        if op == "write":
            return self._write_handle(seq, req)
        if op == "set_size":
            return self._set_size(seq, req)
        if op == "set_flags":
            return self._set_flags(seq, req)
        if op == "stat_handle":
            return self._stat_handle(seq, req)
        if op == "readdir_page":
            return self._readdir_sync(seq, req)
        if op == "sync":
            return self._flush_sync(seq, req["handle"], at="sync")
        if op == "close":
            return self._close_sync(seq, req["handle"], req["commit"])
        if op in ("mkdir", "unlink", "rmdir", "rename"):
            return self._path_write_sync(seq, op, req)
        return _err_reply(seq, Errno.ENOTSUP)

    async def handle_async(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        op = req["op"]
        if op == "stat_path":
            path = _normalize_mount_path(req["path"])
            ok, res = await self._call_async("stat", path, self.provider.stat, path)
            st, err = self._parse_stat_result(path, ok, res)
            if err is not None:
                return _err_reply(seq, err)
            return {"seq": seq, "kind": "fs", "reply": "stat", "stat": st}
        if op == "open":
            return await self._open_async(seq, req)
        if op == "read_at":
            return self._read_at(seq, req)
        if op == "write":
            return self._write_handle(seq, req)
        if op == "set_size":
            return self._set_size(seq, req)
        if op == "set_flags":
            return self._set_flags(seq, req)
        if op == "stat_handle":
            return self._stat_handle(seq, req)
        if op == "readdir_page":
            return await self._readdir_async(seq, req)
        if op == "sync":
            return await self._flush_async(seq, req["handle"], at="sync")
        if op == "close":
            return await self._close_async(seq, req["handle"], req["commit"])
        if op in ("mkdir", "unlink", "rmdir", "rename"):
            return await self._path_write_async(seq, op, req)
        return _err_reply(seq, Errno.ENOTSUP)

    def _open_sync(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        path = _normalize_mount_path(req["path"])
        create, excl, trunc = bool(req["create"]), bool(req["exclusive"]), bool(req["truncate"])
        want_dir = bool(req["folder_only"] or req["directory"])
        access: str = req["access"]
        want_write = access in ("wo", "rw") or create or trunc
        if want_write and not self.writable:
            return _err_reply(seq, Errno.EPERM)
        ok, res = self._call_sync("stat", path, self.provider.stat, path)
        st, err = self._parse_stat_result(path, ok, res)
        if err == Errno.ENOENT and create and not want_dir:
            w_fn = self.provider.write
            wok, wres = self._call_sync("write", path, w_fn, path, b"")
            werr = self._parse_write_result("write", (path,), "open", wok, wres)
            if werr is not None:
                return _err_reply(seq, werr)
            h = self._alloc_handle(
                _StagedHandle(path, False, True, bool(req["append"]), bytearray(), False, 0)
            )
            return {
                "seq": seq,
                "kind": "fs",
                "reply": "opened",
                "handle": h,
                "stat": {"kind": "file", "size": 0, "mtime_ns": 0, "ino": _path_ino(path)},
            }
        if err is not None:
            return _err_reply(seq, err)
        assert st is not None
        if create and excl:
            return _err_reply(seq, Errno.EEXIST)
        if st["kind"] == "dir":
            if want_write:
                return _err_reply(seq, Errno.EISDIR)
            h = self._alloc_handle(
                _StagedHandle(path, True, False, False, bytearray(), False, st["mtime_ns"])
            )
            return {"seq": seq, "kind": "fs", "reply": "opened", "handle": h, "stat": st}
        if want_dir:
            return _err_reply(seq, Errno.ENOTDIR)
        if trunc:
            w_fn = self.provider.write
            wok, wres = self._call_sync("write", path, w_fn, path, b"")
            werr = self._parse_write_result("write", (path,), "open", wok, wres)
            if werr is not None:
                return _err_reply(seq, werr)
            buf = bytearray()
            st = {**st, "size": 0}
        else:
            rok, rres = self._call_sync("read", path, self.provider.read, path)
            data, rerr = self._parse_read_result(path, rok, rres)
            if rerr is not None:
                return _err_reply(seq, rerr)
            assert data is not None
            if not self.rec.try_reserve(0, len(data)):
                return _err_reply(seq, Errno.EFBIG)
            buf = bytearray(data)
            st = {**st, "size": len(buf)}
        h = self._alloc_handle(
            _StagedHandle(
                path,
                False,
                want_write,
                bool(req["append"]),
                buf,
                False,
                st["mtime_ns"],
                held=len(buf),
            )
        )
        return {"seq": seq, "kind": "fs", "reply": "opened", "handle": h, "stat": st}

    async def _open_async(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        path = _normalize_mount_path(req["path"])
        create, excl, trunc = bool(req["create"]), bool(req["exclusive"]), bool(req["truncate"])
        want_dir = bool(req["folder_only"] or req["directory"])
        access: str = req["access"]
        want_write = access in ("wo", "rw") or create or trunc
        if want_write and not self.writable:
            return _err_reply(seq, Errno.EPERM)
        ok, res = await self._call_async("stat", path, self.provider.stat, path)
        st, err = self._parse_stat_result(path, ok, res)
        if err == Errno.ENOENT and create and not want_dir:
            w_fn = self.provider.write
            wok, wres = await self._call_async("write", path, w_fn, path, b"")
            werr = self._parse_write_result("write", (path,), "open", wok, wres)
            if werr is not None:
                return _err_reply(seq, werr)
            h = self._alloc_handle(
                _StagedHandle(path, False, True, bool(req["append"]), bytearray(), False, 0)
            )
            return {
                "seq": seq,
                "kind": "fs",
                "reply": "opened",
                "handle": h,
                "stat": {"kind": "file", "size": 0, "mtime_ns": 0, "ino": _path_ino(path)},
            }
        if err is not None:
            return _err_reply(seq, err)
        assert st is not None
        if create and excl:
            return _err_reply(seq, Errno.EEXIST)
        if st["kind"] == "dir":
            if want_write:
                return _err_reply(seq, Errno.EISDIR)
            h = self._alloc_handle(
                _StagedHandle(path, True, False, False, bytearray(), False, st["mtime_ns"])
            )
            return {"seq": seq, "kind": "fs", "reply": "opened", "handle": h, "stat": st}
        if want_dir:
            return _err_reply(seq, Errno.ENOTDIR)
        if trunc:
            w_fn = self.provider.write
            wok, wres = await self._call_async("write", path, w_fn, path, b"")
            werr = self._parse_write_result("write", (path,), "open", wok, wres)
            if werr is not None:
                return _err_reply(seq, werr)
            buf = bytearray()
            st = {**st, "size": 0}
        else:
            rok, rres = await self._call_async("read", path, self.provider.read, path)
            data, rerr = self._parse_read_result(path, rok, rres)
            if rerr is not None:
                return _err_reply(seq, rerr)
            assert data is not None
            if not self.rec.try_reserve(0, len(data)):
                return _err_reply(seq, Errno.EFBIG)
            buf = bytearray(data)
            st = {**st, "size": len(buf)}
        h = self._alloc_handle(
            _StagedHandle(
                path,
                False,
                want_write,
                bool(req["append"]),
                buf,
                False,
                st["mtime_ns"],
                held=len(buf),
            )
        )
        return {"seq": seq, "kind": "fs", "reply": "opened", "handle": h, "stat": st}

    def _read_at(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        st = self._handles.get(req["handle"])
        if st is None:
            return _err_reply(seq, Errno.EINVAL)
        if st.is_dir:
            return _err_reply(seq, Errno.EISDIR)
        off, n = int(req["offset"]), int(req["max_bytes"])
        chunk = b"" if off >= len(st.buf) else bytes(st.buf[off : off + n])
        return {"seq": seq, "kind": "fs", "reply": "bytes", "data": chunk}

    def _write_handle(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        st = self._handles.get(req["handle"])
        if st is None:
            return _err_reply(seq, Errno.EINVAL)
        if not st.writable or not self.writable:
            return _err_reply(seq, Errno.EPERM)
        data = bytes(req["data"])
        pos = len(st.buf) if req["append"] or st.append else int(req["offset"])
        if pos < 0:
            return _err_reply(seq, Errno.EINVAL)
        end = pos + len(data)
        new_size = max(len(st.buf), end)
        if new_size > len(st.buf):
            if not self.rec.try_reserve(st.held, new_size):
                self.rec.note_refused(self.guest, "write", (st.path,), Errno.EFBIG, "call", "limit")
                return _err_reply(seq, Errno.EFBIG)
            st.held = new_size
            st.buf.extend(b"\x00" * (new_size - len(st.buf)))
        st.buf[pos:end] = data
        st.dirty = True
        return {"seq": seq, "kind": "fs", "reply": "written", "written": len(data)}

    def _set_size(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        st = self._handles.get(req["handle"])
        if st is None:
            return _err_reply(seq, Errno.EINVAL)
        if not st.writable or not self.writable:
            return _err_reply(seq, Errno.EPERM)
        size = int(req["size"])
        if size < 0:
            return _err_reply(seq, Errno.EINVAL)
        if size > len(st.buf):
            if not self.rec.try_reserve(st.held, size):
                self.rec.note_refused(self.guest, "write", (st.path,), Errno.EFBIG, "call", "limit")
                return _err_reply(seq, Errno.EFBIG)
            st.held = size
            st.buf.extend(b"\x00" * (size - len(st.buf)))
        elif size < len(st.buf):
            del st.buf[size:]
            self.rec.try_reserve(st.held, size)
            st.held = size
        st.dirty = True
        return {"seq": seq, "kind": "fs", "reply": "unit"}

    def _set_flags(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        st = self._handles.get(req["handle"])
        if st is None:
            return _err_reply(seq, Errno.EINVAL)
        st.append = bool(req["append"])
        return {"seq": seq, "kind": "fs", "reply": "unit"}

    def _stat_handle(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        st = self._handles.get(req["handle"])
        if st is None:
            return _err_reply(seq, Errno.EINVAL)
        return {
            "seq": seq,
            "kind": "fs",
            "reply": "stat",
            "stat": {
                "kind": "dir" if st.is_dir else "file",
                "size": 0 if st.is_dir else len(st.buf),
                "mtime_ns": st.mtime_ns,
                "ino": _path_ino(st.path),
            },
        }

    def _slice_dir_page(
        self, seq: int, entries: list[tuple[str, str, int]], cursor: str | None, max_entries: int
    ) -> dict[str, Any]:
        start = 0
        if cursor is not None:
            try:
                start = int(cursor)
            except ValueError:
                start = len(entries)
        page = entries[start : start + max_entries]
        nxt = str(start + len(page)) if start + len(page) < len(entries) else None
        return {"seq": seq, "kind": "fs", "reply": "dir_page", "entries": page, "next_cursor": nxt}

    def _cache_dir_entries(
        self, st: _StagedHandle, entries: list[tuple[str, str, int]]
    ) -> Errno | None:
        entry_bytes = sum(len(n.encode("utf-8")) + 64 for n, _, _ in entries)
        if not self.rec.try_reserve(st.held, entry_bytes):
            return Errno.EFBIG
        st.held = entry_bytes
        st.dir_entries = entries
        return None

    def _readdir_sync(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        st = self._handles.get(req["handle"])
        if st is None or not st.is_dir:
            return _err_reply(seq, Errno.ENOTDIR)
        if req["cursor"] is None or st.dir_entries is None:
            ok, res = self._call_sync("list", st.path, self.provider.list, st.path)
            entries, err = self._parse_list_result(st.path, ok, res)
            if err is not None:
                return _err_reply(seq, err)
            assert entries is not None
            cap_err = self._cache_dir_entries(st, entries)
            if cap_err is not None:
                return _err_reply(seq, cap_err)
        assert st.dir_entries is not None
        return self._slice_dir_page(seq, st.dir_entries, req["cursor"], int(req["max_entries"]))

    async def _readdir_async(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        st = self._handles.get(req["handle"])
        if st is None or not st.is_dir:
            return _err_reply(seq, Errno.ENOTDIR)
        if req["cursor"] is None or st.dir_entries is None:
            ok, res = await self._call_async("list", st.path, self.provider.list, st.path)
            entries, err = self._parse_list_result(st.path, ok, res)
            if err is not None:
                return _err_reply(seq, err)
            assert entries is not None
            cap_err = self._cache_dir_entries(st, entries)
            if cap_err is not None:
                return _err_reply(seq, cap_err)
        assert st.dir_entries is not None
        return self._slice_dir_page(seq, st.dir_entries, req["cursor"], int(req["max_entries"]))

    def _flush_sync(self, seq: int, handle: int, *, at: str) -> dict[str, Any]:
        st = self._handles.get(handle)
        if st is None:
            return _err_reply(seq, Errno.EINVAL)
        if st.dirty and self.writable:
            w_fn = self.provider.write
            ok, res = self._call_sync("write", st.path, w_fn, st.path, bytes(st.buf))
            err = self._parse_write_result("write", (st.path,), at, ok, res)
            if err is not None:
                return _err_reply(seq, err)
            st.dirty = False
        return {"seq": seq, "kind": "fs", "reply": "unit"}

    async def _flush_async(self, seq: int, handle: int, *, at: str) -> dict[str, Any]:
        st = self._handles.get(handle)
        if st is None:
            return _err_reply(seq, Errno.EINVAL)
        if st.dirty and self.writable:
            w_fn = self.provider.write
            ok, res = await self._call_async("write", st.path, w_fn, st.path, bytes(st.buf))
            err = self._parse_write_result("write", (st.path,), at, ok, res)
            if err is not None:
                return _err_reply(seq, err)
            st.dirty = False
        return {"seq": seq, "kind": "fs", "reply": "unit"}

    def _close_sync(self, seq: int, handle: int, commit: bool) -> dict[str, Any]:
        st = self._handles.pop(handle, None)
        if st is None:
            return {"seq": seq, "kind": "fs", "reply": "unit"}
        try:
            if commit and st.dirty and self.writable:
                w_fn = self.provider.write
                ok, res = self._call_sync("write", st.path, w_fn, st.path, bytes(st.buf))
                err = self._parse_write_result("write", (st.path,), "close", ok, res)
                if err is not None:
                    return _err_reply(seq, err)
            return {"seq": seq, "kind": "fs", "reply": "unit"}
        finally:
            self.rec.release(st.held)
            st.held = 0

    async def _close_async(self, seq: int, handle: int, commit: bool) -> dict[str, Any]:
        st = self._handles.pop(handle, None)
        if st is None:
            return {"seq": seq, "kind": "fs", "reply": "unit"}
        try:
            if commit and st.dirty and self.writable:
                w_fn = self.provider.write
                ok, res = await self._call_async("write", st.path, w_fn, st.path, bytes(st.buf))
                err = self._parse_write_result("write", (st.path,), "close", ok, res)
                if err is not None:
                    return _err_reply(seq, err)
            return {"seq": seq, "kind": "fs", "reply": "unit"}
        finally:
            self.rec.release(st.held)
            st.held = 0

    def _path_write_sync(self, seq: int, op: str, req: dict[str, Any]) -> dict[str, Any]:
        if not self.writable:
            return _err_reply(seq, Errno.EPERM)
        if op == "rename":
            src = _normalize_mount_path(req["old_path"])
            dst = _normalize_mount_path(req["new_path"])
            fn = self.provider.rename
            ok, res = self._call_sync("rename", src, fn, src, dst)
            err = self._parse_write_result("rename", (src, dst), "call", ok, res)
        else:
            method = "remove" if op == "unlink" else op
            path = _normalize_mount_path(req["path"])
            fn = getattr(self.provider, method)
            ok, res = self._call_sync(method, path, fn, path)
            err = self._parse_write_result(method, (path,), "call", ok, res)
        if err is not None:
            return _err_reply(seq, err)
        return {"seq": seq, "kind": "fs", "reply": "unit"}

    async def _path_write_async(self, seq: int, op: str, req: dict[str, Any]) -> dict[str, Any]:
        if not self.writable:
            return _err_reply(seq, Errno.EPERM)
        if op == "rename":
            src = _normalize_mount_path(req["old_path"])
            dst = _normalize_mount_path(req["new_path"])
            fn = self.provider.rename
            ok, res = await self._call_async("rename", src, fn, src, dst)
            err = self._parse_write_result("rename", (src, dst), "call", ok, res)
        else:
            method = "remove" if op == "unlink" else op
            path = _normalize_mount_path(req["path"])
            fn = getattr(self.provider, method)
            ok, res = await self._call_async(method, path, fn, path)
            err = self._parse_write_result(method, (path,), "call", ok, res)
        if err is not None:
            return _err_reply(seq, err)
        return {"seq": seq, "kind": "fs", "reply": "unit"}


class _HandleMountAdapter:
    """Direct 18-operation dispatcher for `HandleMount` (`HandleFileProvider`)."""

    def __init__(self, mount: HandleMount, recorder: _MountRecorder) -> None:
        self.mount = mount
        self.provider = mount.provider
        self.guest = mount.guest
        self.writable = mount.writable
        self.rec = recorder

    def _invoke_op(self, req: dict[str, Any]) -> tuple[str, str, Any]:
        op: str = req["op"]
        p = self.provider
        path = (
            _normalize_mount_path(req["path"]) if "path" in req and req["path"] is not None else ""
        )
        if op == "open":
            return (
                op,
                path,
                p.open(
                    path,
                    folder_only=bool(req["folder_only"]),
                    follow_symlinks=bool(req["follow_symlinks"]),
                    create=bool(req["create"]),
                    directory=bool(req["directory"]),
                    exclusive=bool(req["exclusive"]),
                    truncate=bool(req["truncate"]),
                    access=str(req["access"]),
                    append=bool(req["append"]),
                ),
            )
        if op == "read_at":
            return op, "", p.read_at(int(req["handle"]), int(req["offset"]), int(req["max_bytes"]))
        if op == "write":
            return (
                op,
                "",
                p.write(
                    int(req["handle"]),
                    bytes(req["data"]),
                    offset=req["offset"],
                    append=bool(req["append"]),
                ),
            )
        if op == "set_size":
            return op, "", p.set_size(int(req["handle"]), int(req["size"]))
        if op == "set_flags":
            return (
                op,
                "",
                p.set_flags(
                    int(req["handle"]), append=bool(req["append"]), nonblock=bool(req["nonblock"])
                ),
            )
        if op == "stat_handle":
            return op, "", p.stat_handle(int(req["handle"]))
        if op == "sync":
            return op, "", p.sync(int(req["handle"]), data_only=bool(req["data_only"]))
        if op == "close":
            return op, "", p.close(int(req["handle"]), commit=bool(req["commit"]))
        if op == "readdir_page":
            return (
                op,
                "",
                p.readdir_page(int(req["handle"]), req["cursor"], int(req["max_entries"])),
            )
        if op == "stat_path":
            return op, path, p.stat_path(path, follow_symlinks=bool(req["follow_symlinks"]))
        if op == "mkdir":
            return op, path, p.mkdir(path)
        if op == "unlink":
            return op, path, p.unlink(path)
        if op == "rmdir":
            return op, path, p.rmdir(path)
        if op == "rename":
            src = _normalize_mount_path(req["old_path"])
            dst = _normalize_mount_path(req["new_path"])
            return op, src, p.rename(src, dst)
        opt_fn = getattr(p, op, None)
        if not callable(opt_fn):
            return op, path, Errno.ENOTSUP
        return op, path, opt_fn(req)

    def _encode_result(self, seq: int, op: str, path: str, res: Any) -> dict[str, Any]:
        if isinstance(res, Errno):
            return _err_reply(seq, res)
        if op == "open":
            handle, stat_obj = res
            st = _validate_stat(stat_obj)
            if st is None:
                self.rec.note_fault(op, path, f"bad answer: {type(stat_obj).__name__}")
                return _err_reply(seq, Errno.EIO, is_fault=True)
            st["ino"] = _path_ino(path)
            return {"seq": seq, "kind": "fs", "reply": "opened", "handle": int(handle), "stat": st}
        if op == "read_at":
            return {"seq": seq, "kind": "fs", "reply": "bytes", "data": bytes(res)}
        if op == "write":
            return {"seq": seq, "kind": "fs", "reply": "written", "written": int(res)}
        if op in ("stat_handle", "stat_path"):
            st = _validate_stat(res)
            if st is None:
                self.rec.note_fault(op, path, f"bad answer: {type(res).__name__}")
                return _err_reply(seq, Errno.EIO, is_fault=True)
            st["ino"] = _path_ino(path or str(seq))
            return {"seq": seq, "kind": "fs", "reply": "stat", "stat": st}
        if op == "readdir_page":
            entries, next_cursor = res
            norm = [(n, k, _path_ino(n)) for n, k in entries]
            return {
                "seq": seq,
                "kind": "fs",
                "reply": "dir_page",
                "entries": norm,
                "next_cursor": next_cursor,
            }
        if op == "readlink":
            return {"seq": seq, "kind": "fs", "reply": "link_target", "target": str(res)}
        return {"seq": seq, "kind": "fs", "reply": "unit"}

    def handle_sync(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        op = req["op"]
        self.rec.note_call(op)
        try:
            op, path, res = self._invoke_op(req)
            if inspect.isawaitable(res):
                close = getattr(res, "close", None)
                if callable(close):
                    close()
                self.rec.note_fault(op, path, "TypeError: async provider requires run_async")
                return _err_reply(seq, Errno.EIO, is_fault=True)
            return self._encode_result(seq, op, path, res)
        except OSError as e:
            code = _oserror_to_errno(e)
            if code is not None:
                return _err_reply(seq, code)
            self.rec.note_fault(op, str(req.get("path", "")), _described(e))
            return _err_reply(seq, Errno.EIO, is_fault=True)
        except Exception as e:
            self.rec.note_fault(op, str(req.get("path", "")), _described(e))
            return _err_reply(seq, Errno.EIO, is_fault=True)

    async def handle_async(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        op = req["op"]
        self.rec.note_call(op)
        try:
            op, path, res = self._invoke_op(req)
            if inspect.isawaitable(res):
                res = await res
            return self._encode_result(seq, op, path, res)
        except OSError as e:
            code = _oserror_to_errno(e)
            if code is not None:
                return _err_reply(seq, code)
            self.rec.note_fault(op, str(req.get("path", "")), _described(e))
            return _err_reply(seq, Errno.EIO, is_fault=True)
        except Exception as e:
            self.rec.note_fault(op, str(req.get("path", "")), _described(e))
            return _err_reply(seq, Errno.EIO, is_fault=True)


class _MountDispatcher:
    """Dispatches `FsRequest` dicts across all `Mount` and `HandleMount` entries for one call."""

    def __init__(
        self,
        mounts: tuple[Mount | HandleMount, ...],
        *,
        staging_limit: int = MAX_MEMORY_BYTES,
    ) -> None:
        self.recorder = _MountRecorder(staging_limit=staging_limit)
        self._adapters: dict[int, _PathMountAdapter | _HandleMountAdapter] = {}
        self.native_specs: list[dict[str, Any]] = []
        for idx, m in enumerate(mounts, start=1):
            if isinstance(m, HandleMount):
                self._adapters[idx] = _HandleMountAdapter(m, self.recorder)
            else:
                self._adapters[idx] = _PathMountAdapter(m, self.recorder)
            self.native_specs.append(
                {
                    "kind": "host",
                    "mount_id": idx,
                    "guest": m.guest,
                    "writable": m.writable,
                }
            )

    @property
    def active(self) -> bool:
        return bool(self._adapters)

    def handle_sync(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        adapter = self._adapters.get(int(req["mount_id"]))
        if adapter is None:
            return _err_reply(seq, Errno.ENOENT)
        return adapter.handle_sync(seq, req)

    async def handle_async(self, seq: int, req: dict[str, Any]) -> dict[str, Any]:
        adapter = self._adapters.get(int(req["mount_id"]))
        if adapter is None:
            return _err_reply(seq, Errno.ENOENT)
        return await adapter.handle_async(seq, req)
