"use strict";

const {
  ERROR_CODES,
  toBuffer,
  normalizeU64Opt,
  assertNoBigInt,
  mapJsErrno,
  fsErr,
} = require("./errors.cjs");

const DEFAULT_MAX_STAGED_BYTES = 64 * 1024 * 1024;

class Mount {
  constructor(handlers) {
    this.handlers = handlers || {};
  }
}

class HandleMount {
  constructor(handlers) {
    this.handlers = handlers || {};
  }
}

function pathIno(pathKey) {
  let h = 2166136261n;
  for (let i = 0; i < pathKey.length; i += 1) {
    h ^= BigInt(pathKey.charCodeAt(i));
    h = (h * 16777619n) & 0x7fffffffn;
  }
  return Number(h | 1n);
}

function makeStat(info, pathKey) {
  const isDir = info && info.fileType === "directory";
  return {
    dev: 1,
    ino: Number((info && info.inode) || (pathKey ? pathIno(pathKey) : 1)),
    file_type: isDir ? "Directory" : "RegularFile",
    nlink: Number((info && info.nlink) || 1),
    size: Number((info && info.size) || 0),
    atim_ns: Number((info && info.atimeNs) || 0),
    mtim_ns: Number((info && info.mtimeNs) || 0),
    ctim_ns: Number((info && info.ctimeNs) || 0),
  };
}

function buildDirPage(dirPath, items, cursor, maxEntries) {
  const entries = (items || []).map((entry) => {
    const childPath = dirPath === "/" ? `/${entry.name}` : `${dirPath}/${entry.name}`;
    return {
      name: entry.name,
      file_type: entry.fileType === "directory" ? "Directory" : "RegularFile",
      ino: pathIno(childPath),
    };
  });
  const start = cursor ? Number(cursor) || 0 : 0;
  const page = entries.slice(start, start + maxEntries);
  const next = start + page.length < entries.length ? String(start + page.length) : null;
  return { DirPage: { entries: page, next_cursor: next } };
}

function normMountPath(raw) {
  const stripped = String(raw || "").replace(/^\/+|\/+$/g, "");
  return stripped ? `/${stripped}` : "/";
}

class StagingBudget {
  constructor(limitBytes) {
    this.limitBytes = limitBytes;
    this.usedBytes = 0;
  }

  tryAdjust(oldHeld, newHeld) {
    if (!Number.isSafeInteger(newHeld) || newHeld < 0) return false;
    if (newHeld <= oldHeld) {
      this.usedBytes = Math.max(0, this.usedBytes - (oldHeld - newHeld));
      return true;
    }
    const delta = newHeld - oldHeld;
    if (this.usedBytes + delta > this.limitBytes) return false;
    this.usedBytes += delta;
    return true;
  }

  release(held) {
    if (held > 0) this.usedBytes = Math.max(0, this.usedBytes - held);
  }
}

class PathMountAdapter {
  constructor(handlers, writable, sharedBudget) {
    this.h = handlers;
    this.writable = Boolean(writable);
    const cap = Number(handlers && handlers.maxStagedBytes);
    this.mountCap = Number.isFinite(cap) && cap > 0 ? cap : DEFAULT_MAX_STAGED_BYTES;
    this.budget = sharedBudget || new StagingBudget(this.mountCap);
    this.nextHandle = 1;
    this.handles = new Map();
  }

  _requireHandle(id) {
    const h = this.handles.get(id);
    if (!h) throw fsErr("bad handle", "EBADF");
    return h;
  }

  _reserveHandleBytes(oldHeld, newHeld) {
    if (newHeld > this.mountCap) throw fsErr("staged size exceeds mount limit", "EFBIG");
    if (!this.budget.tryAdjust(oldHeld, newHeld)) {
      throw fsErr("staged size exceeds run-wide limit", "EFBIG");
    }
  }

  _registerOpened(pathKey, st, buf, openFlags, fdFlags, created, wantWrite) {
    const isDir = Boolean(st && st.fileType === "directory");
    if (openFlags && openFlags.directory && !isDir) {
      throw fsErr("not a directory", "ENOTDIR");
    }
    if (isDir && wantWrite) {
      throw fsErr("is a directory", "EISDIR");
    }
    this._reserveHandleBytes(0, buf.length);
    const id = this.nextHandle++;
    const dirty = Boolean(created || (openFlags && openFlags.truncate));
    const statObj = makeStat({ ...st, size: isDir ? 0 : buf.length }, pathKey);
    this.handles.set(id, {
      path: pathKey,
      isDir,
      writable: Boolean(wantWrite && this.writable),
      append: Boolean(fdFlags && fdFlags.append),
      buf,
      held: buf.length,
      dirty,
      stat: statObj,
      dirEntries: null,
    });
    return { Opened: { handle: id, stat: statObj } };
  }

  _dispatchLocal(kind, p) {
    if (kind === "ReadAt") {
      const h = this._requireHandle(p.handle);
      if (h.isDir) throw fsErr("is a directory", "EISDIR");
      const start = Math.min(Number(p.offset) || 0, h.buf.length);
      const end = Math.min(start + Number(p.max_bytes || 0), h.buf.length);
      return { Bytes: Array.from(h.buf.subarray(start, end)) };
    }
    if (kind === "Write") {
      const h = this._requireHandle(p.handle);
      if (!this.writable || !h.writable) throw fsErr("read-only", "EPERM");
      const chunk = Buffer.from(p.data);
      const isAppend = p.target === "Append" || h.append;
      const offset = isAppend
        ? h.buf.length
        : Number(p.target && p.target.At !== undefined ? p.target.At : 0);
      if (!Number.isSafeInteger(offset) || offset < 0) {
        throw fsErr("invalid write offset", "EINVAL");
      }
      const nextLen = Math.max(h.buf.length, offset + chunk.length);
      this._reserveHandleBytes(h.held, nextLen);
      const nextBuf = Buffer.alloc(nextLen);
      h.buf.copy(nextBuf, 0);
      chunk.copy(nextBuf, offset);
      h.buf = nextBuf;
      h.held = nextLen;
      h.dirty = true;
      h.stat.size = h.buf.length;
      return { Written: chunk.length };
    }
    if (kind === "SetSize") {
      const h = this._requireHandle(p.handle);
      if (!this.writable || !h.writable) throw fsErr("read-only", "EPERM");
      const nextSize = Number(p.size);
      if (!Number.isSafeInteger(nextSize) || nextSize < 0) {
        throw fsErr("invalid file size", "EINVAL");
      }
      this._reserveHandleBytes(h.held, nextSize);
      const nextBuf = Buffer.alloc(nextSize);
      h.buf.copy(nextBuf, 0, 0, Math.min(h.buf.length, nextSize));
      h.buf = nextBuf;
      h.held = nextSize;
      h.dirty = true;
      h.stat.size = nextSize;
      return "Unit";
    }
    if (kind === "SetFlags") {
      const h = this._requireHandle(p.handle);
      h.append = Boolean(p.fd_flags && p.fd_flags.append);
      return "Unit";
    }
    if (kind === "StatHandle") return { Stat: this._requireHandle(p.handle).stat };
    return null;
  }

  dispatchSync(req) {
    const kind = Object.keys(req)[0];
    const p = req[kind];
    const local = this._dispatchLocal(kind, p);
    if (local !== null) return local;
    if (kind === "StatPath") {
      const pathKey = normMountPath(p.path);
      return { Stat: makeStat(this.h.stat(pathKey), pathKey) };
    }
    if (kind === "Open") {
      const pathKey = normMountPath(p.path);
      const flags = p.open_flags || {};
      const wantDir = Boolean(p.folder_only || flags.directory);
      const wantWrite =
        p.access === "WriteOnly" ||
        p.access === "ReadWrite" ||
        Boolean(flags.create) ||
        Boolean(flags.truncate);
      if (wantWrite && !this.writable) throw fsErr("read-only", "EPERM");
      let st;
      let created = false;
      try {
        st = this.h.stat(pathKey);
        if (flags.create && flags.exclusive) throw fsErr("file exists", "EEXIST");
      } catch (err) {
        if (mapJsErrno(err) !== "NoEnt" || !flags.create || wantDir) throw err;
        if (!this.writable || !this.h.write) throw fsErr("read-only", "EPERM");
        st = { fileType: "file", size: 0 };
        created = true;
      }
      const isDir = Boolean(st && st.fileType === "directory");
      if (wantDir && !isDir) throw fsErr("not a directory", "ENOTDIR");
      const buf =
        !isDir && !created && !flags.truncate ? toBuffer(this.h.read(pathKey)) : Buffer.alloc(0);
      return this._registerOpened(pathKey, st, buf, flags, p.fd_flags, created, wantWrite);
    }
    if (kind === "Sync") {
      const h = this._requireHandle(p.handle);
      if (h.dirty && this.writable && this.h.write) {
        this.h.write(h.path, h.buf);
        h.dirty = false;
      }
      return "Unit";
    }
    if (kind === "Close") {
      const h = this.handles.get(p.handle);
      this.handles.delete(p.handle);
      if (h) {
        try {
          if (h.dirty && p.commit && this.writable && this.h.write) this.h.write(h.path, h.buf);
        } finally {
          this.budget.release(h.held);
          h.held = 0;
        }
      }
      return "Unit";
    }
    if (kind === "ReaddirPage") {
      const h = this._requireHandle(p.handle);
      if (!h.isDir) throw fsErr("not a directory", "ENOTDIR");
      if (!p.cursor || h.dirEntries === null) {
        h.dirEntries = this.h.list(h.path) || [];
      }
      return buildDirPage(h.path, h.dirEntries, p.cursor, p.max_entries);
    }
    if (kind === "Mkdir") {
      if (!this.writable || !this.h.mkdir) throw fsErr("read-only", "EPERM");
      this.h.mkdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Unlink") {
      if (!this.writable || !this.h.remove) throw fsErr("read-only", "EPERM");
      this.h.remove(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rmdir") {
      if (!this.writable || !this.h.rmdir) throw fsErr("read-only", "EPERM");
      this.h.rmdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rename") {
      if (!this.writable || !this.h.rename) throw fsErr("read-only", "EPERM");
      this.h.rename(normMountPath(p.old_path), normMountPath(p.new_path));
      return "Unit";
    }
    throw fsErr(`unsupported fs op ${kind}`, "ENOTSUP");
  }

  async dispatchAsync(req) {
    const kind = Object.keys(req)[0];
    const p = req[kind];
    const local = this._dispatchLocal(kind, p);
    if (local !== null) return local;
    if (kind === "StatPath") {
      const pathKey = normMountPath(p.path);
      return { Stat: makeStat(await this.h.stat(pathKey), pathKey) };
    }
    if (kind === "Open") {
      const pathKey = normMountPath(p.path);
      const flags = p.open_flags || {};
      const wantDir = Boolean(p.folder_only || flags.directory);
      const wantWrite =
        p.access === "WriteOnly" ||
        p.access === "ReadWrite" ||
        Boolean(flags.create) ||
        Boolean(flags.truncate);
      if (wantWrite && !this.writable) throw fsErr("read-only", "EPERM");
      let st;
      let created = false;
      try {
        st = await this.h.stat(pathKey);
        if (flags.create && flags.exclusive) throw fsErr("file exists", "EEXIST");
      } catch (err) {
        if (mapJsErrno(err) !== "NoEnt" || !flags.create || wantDir) throw err;
        if (!this.writable || !this.h.write) throw fsErr("read-only", "EPERM");
        st = { fileType: "file", size: 0 };
        created = true;
      }
      const isDir = Boolean(st && st.fileType === "directory");
      if (wantDir && !isDir) throw fsErr("not a directory", "ENOTDIR");
      const buf =
        !isDir && !created && !flags.truncate
          ? toBuffer(await this.h.read(pathKey))
          : Buffer.alloc(0);
      return this._registerOpened(pathKey, st, buf, flags, p.fd_flags, created, wantWrite);
    }
    if (kind === "Sync") {
      const h = this._requireHandle(p.handle);
      if (h.dirty && this.writable && this.h.write) {
        await this.h.write(h.path, h.buf);
        h.dirty = false;
      }
      return "Unit";
    }
    if (kind === "Close") {
      const h = this.handles.get(p.handle);
      this.handles.delete(p.handle);
      if (h) {
        try {
          if (h.dirty && p.commit && this.writable && this.h.write) {
            await this.h.write(h.path, h.buf);
          }
        } finally {
          this.budget.release(h.held);
          h.held = 0;
        }
      }
      return "Unit";
    }
    if (kind === "ReaddirPage") {
      const h = this._requireHandle(p.handle);
      if (!h.isDir) throw fsErr("not a directory", "ENOTDIR");
      if (!p.cursor || h.dirEntries === null) {
        h.dirEntries = (await this.h.list(h.path)) || [];
      }
      return buildDirPage(h.path, h.dirEntries, p.cursor, p.max_entries);
    }
    if (kind === "Mkdir") {
      if (!this.writable || !this.h.mkdir) throw fsErr("read-only", "EPERM");
      await this.h.mkdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Unlink") {
      if (!this.writable || !this.h.remove) throw fsErr("read-only", "EPERM");
      await this.h.remove(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rmdir") {
      if (!this.writable || !this.h.rmdir) throw fsErr("read-only", "EPERM");
      await this.h.rmdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rename") {
      if (!this.writable || !this.h.rename) throw fsErr("read-only", "EPERM");
      await this.h.rename(normMountPath(p.old_path), normMountPath(p.new_path));
      return "Unit";
    }
    throw fsErr(`unsupported fs op ${kind}`, "ENOTSUP");
  }
}

function prepareRunPayload(options, addonDir) {
  const opts = options || {};
  const mountTable = new Map();
  let nextMountId = 1;
  const nativeMounts = [];
  const memNum =
    typeof opts.memoryBytes === "number" && Number.isFinite(opts.memoryBytes)
      ? opts.memoryBytes
      : DEFAULT_MAX_STAGED_BYTES;
  const runBudget = new StagingBudget(Math.min(memNum, DEFAULT_MAX_STAGED_BYTES));
  if (opts.mounts) {
    for (const [guestPath, spec] of Object.entries(opts.mounts)) {
      if (spec instanceof Mount || spec instanceof HandleMount) {
        const id = nextMountId++;
        const writable = Boolean(spec.handlers && spec.handlers.writable);
        const adapter =
          spec instanceof Mount ? new PathMountAdapter(spec.handlers, writable, runBudget) : spec;
        mountTable.set(id, adapter);
        nativeMounts.push({ kind: "host_yield", guestPath, writable, mountId: id });
      } else if (spec && typeof spec === "object" && spec.files && typeof spec.files === "object") {
        const files = Object.entries(spec.files).map(([rel, data]) => [
          rel,
          toBuffer(data).toString("base64"),
        ]);
        nativeMounts.push({
          kind: "mem",
          guestPath,
          writable: Boolean(spec.writable),
          maxBytes: spec.maxBytes,
          dirs: spec.dirs || [],
          files,
        });
      } else {
        const err = new TypeError(
          `mount '${guestPath}' must be a Mount, HandleMount, or MemoryMountSpec with a files object`
        );
        err.code = ERROR_CODES.INVALID_GRANT;
        throw err;
      }
    }
  }
  let determinism = opts.determinism;
  if (determinism && typeof determinism === "object") {
    determinism = { ...determinism };
    for (const k of ["realtimeStartNs", "monotonicStartNs", "tickPerCallNs"]) {
      if (typeof determinism[k] === "bigint") {
        determinism[k] = determinism[k].toString();
      }
    }
  }
  const nativeOpts = {
    args: opts.args,
    env: opts.env,
    cwd: opts.cwd,
    stdinB64: opts.stdin !== undefined ? toBuffer(opts.stdin).toString("base64") : undefined,
    entrypoint: opts.entrypoint,
    memoryBytes: normalizeU64Opt(opts.memoryBytes, "memoryBytes"),
    deadlineMs: opts.deadlineMs,
    fuelLimit: normalizeU64Opt(opts.fuelLimit, "fuelLimit"),
    fuelSlice: normalizeU64Opt(opts.fuelSlice, "fuelSlice"),
    outputBytes: normalizeU64Opt(opts.outputBytes, "outputBytes"),
    outputKeep: opts.outputKeep,
    streamOutput: Boolean(opts.onStdout || opts.onStderr || opts.streamOutput),
    maxFileCalls: normalizeU64Opt(opts.maxFileCalls, "maxFileCalls"),
    maxOpenFiles: normalizeU64Opt(opts.maxOpenFiles, "maxOpenFiles"),
    maxHostRequestBytes: normalizeU64Opt(opts.maxHostRequestBytes, "maxHostRequestBytes"),
    hostDoorEnabled: Boolean(opts.host || opts.hostDoorEnabled),
    yieldOversizeDoor: Boolean(opts.yieldOversizeDoor),
    determinism,
    grants: opts.grants || [],
    mounts: nativeMounts,
    artifactsDirs: opts.artifactsDirs || [],
    addonDir,
  };
  assertNoBigInt(nativeOpts, "options");
  return { nativeOpts, mountTable };
}

module.exports = {
  Mount,
  HandleMount,
  StagingBudget,
  PathMountAdapter,
  prepareRunPayload,
};
