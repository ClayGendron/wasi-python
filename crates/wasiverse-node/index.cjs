"use strict";

const path = require("node:path");
const fs = require("node:fs");

const DEFAULT_MAX_STAGED_BYTES = 64 * 1024 * 1024;

const ERROR_CODES = Object.freeze({
  INVALID_GRANT: "ERR_WASIVERSE_INVALID_GRANT",
  DISALLOWED_IMPORT: "ERR_WASIVERSE_DISALLOWED_IMPORT",
  POOL_EXHAUSTED: "ERR_WASIVERSE_POOL_EXHAUSTED",
  SESSION_ENDED: "ERR_WASIVERSE_SESSION_ENDED",
  SNAPSHOT_MISMATCH: "ERR_WASIVERSE_SNAPSHOT_MISMATCH",
  PROTOCOL: "ERR_WASIVERSE_PROTOCOL",
  CONCURRENT_STEP: "ERR_WASIVERSE_CONCURRENT_STEP",
  RUNTIME: "ERR_WASIVERSE_RUNTIME",
});

const CODE_PREFIX_RE = /^\[(ERR_WASIVERSE_[A-Z_]+)\]\s*/;

function normalizeError(err) {
  if (!(err instanceof Error)) {
    const wrapped = new Error(String(err));
    wrapped.code = ERROR_CODES.RUNTIME;
    return wrapped;
  }
  const match = CODE_PREFIX_RE.exec(err.message);
  if (match) {
    err.code = match[1];
    err.message = err.message.slice(match[0].length);
  } else if (!err.code || err.code === "GenericFailure") {
    err.code = ERROR_CODES.RUNTIME;
  }
  return err;
}

function errorMessageOf(err) {
  if (err && typeof err === "object" && "message" in err && err.message !== undefined) {
    return String(err.message);
  }
  return String(err);
}

function resolvePlatformKey() {
  const osMap = { linux: "linux", darwin: "macos", win32: "windows" };
  const archMap = { x64: "x86_64", arm64: "aarch64" };
  const osKey = osMap[process.platform] || process.platform;
  const archKey = archMap[process.arch] || process.arch;
  return `${osKey}-${archKey}`;
}

let cachedNative = null;

function loadNative() {
  if (cachedNative) return cachedNative;
  const candidates = [];
  if (process.env.WASIVERSE_NATIVE_ADDON) {
    candidates.push(process.env.WASIVERSE_NATIVE_ADDON);
  }
  candidates.push(path.join(__dirname, "wasiverse.node"));
  for (const file of candidates) {
    if (fs.existsSync(file)) {
      cachedNative = require(file);
      return cachedNative;
    }
  }
  const pkgName = `@wasiverse/native-${resolvePlatformKey()}`;
  try {
    cachedNative = require(pkgName);
    return cachedNative;
  } catch (err) {
    const wrapped = new Error(
      `Failed to load native wasiverse addon (checked ./wasiverse.node and ${pkgName}): ${errorMessageOf(err)}`
    );
    wrapped.code = ERROR_CODES.RUNTIME;
    throw wrapped;
  }
}

function toBuffer(input) {
  if (Buffer.isBuffer(input)) return input;
  if (input instanceof Uint8Array) {
    return Buffer.from(input.buffer, input.byteOffset, input.byteLength);
  }
  if (typeof input === "string") return Buffer.from(input, "utf8");
  const err = new TypeError("expected Buffer, Uint8Array, or string");
  err.code = ERROR_CODES.PROTOCOL;
  throw err;
}

function normalizeFuelLimit(val) {
  if (val === undefined) return undefined;
  if (val === null) return null;
  if (typeof val === "bigint") {
    if (val < 0n || val > BigInt(Number.MAX_SAFE_INTEGER)) {
      const err = new RangeError("fuelLimit out of safe integer range");
      err.code = ERROR_CODES.RUNTIME;
      throw err;
    }
    return Number(val);
  }
  if (typeof val !== "number" || !Number.isInteger(val) || val < 0) {
    const err = new RangeError("fuelLimit must be a non-negative integer, bigint, or null");
    err.code = ERROR_CODES.RUNTIME;
    throw err;
  }
  return val;
}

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

function mapJsErrno(err) {
  const code = err && typeof err === "object" ? String(err.code || "").toUpperCase() : "";
  const map = {
    ENOENT: "NoEnt",
    EEXIST: "Exist",
    EISDIR: "IsDir",
    ENOTDIR: "NotDir",
    EACCES: "Acces",
    EPERM: "Perm",
    EROFS: "Rofs",
    EINVAL: "Inval",
    EBADF: "Badf",
    EFBIG: "Fbig",
    ENOTEMPTY: "NotEmpty",
    ENAMETOOLONG: "NameTooLong",
    ELOOP: "Loop",
    ENOSPC: "NoSpc",
    ENOSYS: "NoSys",
    ENOTSUP: "NotSup",
  };
  return map[code] || "Io";
}

function makeStat(info) {
  const isDir = info && info.fileType === "directory";
  return {
    dev: 1,
    ino: Number((info && info.inode) || 1),
    file_type: isDir ? "Directory" : "RegularFile",
    nlink: Number((info && info.nlink) || 1),
    size: Number((info && info.size) || 0),
    atim_ns: Number((info && info.atimeNs) || 0),
    mtim_ns: Number((info && info.mtimeNs) || 0),
    ctim_ns: Number((info && info.ctimeNs) || 0),
  };
}

function buildDirPage(items, cursor, maxEntries) {
  const entries = (items || []).map((entry, idx) => ({
    name: entry.name,
    file_type: entry.fileType === "directory" ? "Directory" : "RegularFile",
    ino: idx + 2,
  }));
  const start = cursor ? Number(cursor) || 0 : 0;
  const page = entries.slice(start, start + maxEntries);
  const next = start + page.length < entries.length ? String(start + page.length) : null;
  return { DirPage: { entries: page, next_cursor: next } };
}

function normMountPath(raw) {
  const stripped = String(raw || "").replace(/^\/+|\/+$/g, "");
  return stripped ? `/${stripped}` : "/";
}

function fsErr(message, code) {
  return Object.assign(new Error(message), { code });
}

class PathMountAdapter {
  constructor(handlers, writable) {
    this.h = handlers;
    this.writable = Boolean(writable);
    const cap = Number(handlers && handlers.maxStagedBytes);
    this.maxStagedBytes = Number.isFinite(cap) && cap > 0 ? cap : DEFAULT_MAX_STAGED_BYTES;
    this.nextHandle = 1;
    this.handles = new Map();
  }

  _requireHandle(id) {
    const h = this.handles.get(id);
    if (!h) throw fsErr("bad handle", "EBADF");
    return h;
  }

  _registerOpened(pathKey, st, buf, openFlags, created) {
    const isDir = Boolean(st && st.fileType === "directory");
    if (openFlags && openFlags.directory && !isDir) {
      throw fsErr("not a directory", "ENOTDIR");
    }
    const id = this.nextHandle++;
    const dirty = Boolean(created || (openFlags && openFlags.truncate));
    const statObj = makeStat({ ...st, size: buf.length });
    this.handles.set(id, { path: pathKey, isDir, buf, dirty, stat: statObj });
    return { Opened: { handle: id, stat: statObj } };
  }

  _dispatchLocal(kind, p) {
    if (kind === "ReadAt") {
      const h = this._requireHandle(p.handle);
      const start = Math.min(Number(p.offset) || 0, h.buf.length);
      const end = Math.min(start + Number(p.max_bytes || 0), h.buf.length);
      return { Bytes: Array.from(h.buf.subarray(start, end)) };
    }
    if (kind === "Write") {
      const h = this._requireHandle(p.handle);
      if (!this.writable) throw fsErr("read-only", "EROFS");
      const chunk = Buffer.from(p.data);
      const offset =
        p.target === "Append" ? h.buf.length : Number(p.target && p.target.At !== undefined ? p.target.At : 0);
      if (!Number.isSafeInteger(offset) || offset < 0 || offset + chunk.length > this.maxStagedBytes) {
        throw fsErr("write exceeds staged file size limit", "EFBIG");
      }
      const nextLen = Math.max(h.buf.length, offset + chunk.length);
      const nextBuf = Buffer.alloc(nextLen);
      h.buf.copy(nextBuf, 0);
      chunk.copy(nextBuf, offset);
      h.buf = nextBuf;
      h.dirty = true;
      h.stat.size = h.buf.length;
      return { Written: chunk.length };
    }
    if (kind === "SetSize") {
      const h = this._requireHandle(p.handle);
      if (!this.writable) throw fsErr("read-only", "EROFS");
      const nextSize = Number(p.size);
      if (!Number.isSafeInteger(nextSize) || nextSize < 0 || nextSize > this.maxStagedBytes) {
        throw fsErr("file size exceeds staged limit", "EFBIG");
      }
      const nextBuf = Buffer.alloc(nextSize);
      h.buf.copy(nextBuf, 0, 0, Math.min(h.buf.length, nextSize));
      h.buf = nextBuf;
      h.dirty = true;
      h.stat.size = nextSize;
      return "Unit";
    }
    if (kind === "StatHandle") return { Stat: this._requireHandle(p.handle).stat };
    if (kind === "Sync") return "Unit";
    return null;
  }

  dispatchSync(req) {
    const kind = Object.keys(req)[0];
    const p = req[kind];
    const local = this._dispatchLocal(kind, p);
    if (local !== null) return local;
    if (kind === "StatPath") return { Stat: makeStat(this.h.stat(normMountPath(p.path))) };
    if (kind === "Open") {
      const pathKey = normMountPath(p.path);
      const flags = p.open_flags || {};
      let st;
      let created = false;
      try {
        st = this.h.stat(pathKey);
        if (flags.create && flags.exclusive) throw fsErr("file exists", "EEXIST");
      } catch (err) {
        if (err && err.code === "EEXIST") throw err;
        if (!flags.create) throw err;
        if (!this.writable || !this.h.write) throw fsErr("read-only", "EROFS");
        st = { fileType: "file", size: 0 };
        created = true;
      }
      const isDir = Boolean(st && st.fileType === "directory");
      const buf = !isDir && !created && !flags.truncate ? toBuffer(this.h.read(pathKey)) : Buffer.alloc(0);
      return this._registerOpened(pathKey, st, buf, flags, created);
    }
    if (kind === "Close") {
      const h = this.handles.get(p.handle);
      this.handles.delete(p.handle);
      if (h && h.dirty && p.commit && this.writable && this.h.write) this.h.write(h.path, h.buf);
      return "Unit";
    }
    if (kind === "ReaddirPage") {
      return buildDirPage(this.h.list(this._requireHandle(p.handle).path), p.cursor, p.max_entries);
    }
    if (kind === "Mkdir" && this.h.mkdir) {
      this.h.mkdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Unlink" && this.h.remove) {
      this.h.remove(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rmdir" && this.h.rmdir) {
      this.h.rmdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rename" && this.h.rename) {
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
    if (kind === "StatPath") return { Stat: makeStat(await this.h.stat(normMountPath(p.path))) };
    if (kind === "Open") {
      const pathKey = normMountPath(p.path);
      const flags = p.open_flags || {};
      let st;
      let created = false;
      try {
        st = await this.h.stat(pathKey);
        if (flags.create && flags.exclusive) throw fsErr("file exists", "EEXIST");
      } catch (err) {
        if (err && err.code === "EEXIST") throw err;
        if (!flags.create) throw err;
        if (!this.writable || !this.h.write) throw fsErr("read-only", "EROFS");
        st = { fileType: "file", size: 0 };
        created = true;
      }
      const isDir = Boolean(st && st.fileType === "directory");
      const buf =
        !isDir && !created && !flags.truncate ? toBuffer(await this.h.read(pathKey)) : Buffer.alloc(0);
      return this._registerOpened(pathKey, st, buf, flags, created);
    }
    if (kind === "Close") {
      const h = this.handles.get(p.handle);
      this.handles.delete(p.handle);
      if (h && h.dirty && p.commit && this.writable && this.h.write) {
        await this.h.write(h.path, h.buf);
      }
      return "Unit";
    }
    if (kind === "ReaddirPage") {
      return buildDirPage(await this.h.list(this._requireHandle(p.handle).path), p.cursor, p.max_entries);
    }
    if (kind === "Mkdir" && this.h.mkdir) {
      await this.h.mkdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Unlink" && this.h.remove) {
      await this.h.remove(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rmdir" && this.h.rmdir) {
      await this.h.rmdir(normMountPath(p.path));
      return "Unit";
    }
    if (kind === "Rename" && this.h.rename) {
      await this.h.rename(normMountPath(p.old_path), normMountPath(p.new_path));
      return "Unit";
    }
    throw fsErr(`unsupported fs op ${kind}`, "ENOTSUP");
  }
}

function prepareRunPayload(options) {
  const opts = options || {};
  const mountTable = new Map();
  let nextMountId = 1;
  const nativeMounts = [];
  if (opts.mounts) {
    for (const [guestPath, spec] of Object.entries(opts.mounts)) {
      if (spec instanceof Mount || spec instanceof HandleMount) {
        const id = nextMountId++;
        const writable = Boolean(spec.handlers && spec.handlers.writable);
        const adapter = spec instanceof Mount ? new PathMountAdapter(spec.handlers, writable) : spec;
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
    stdinB64: opts.stdin !== undefined ? toBuffer(opts.stdin).toString("base64") : undefined,
    entrypoint: opts.entrypoint,
    memoryBytes: opts.memoryBytes,
    deadlineMs: opts.deadlineMs,
    fuelLimit: normalizeFuelLimit(opts.fuelLimit),
    fuelSlice: opts.fuelSlice,
    outputBytes: opts.outputBytes,
    outputKeep: opts.outputKeep,
    streamOutput: Boolean(opts.onStdout || opts.onStderr || opts.streamOutput),
    maxFileCalls: opts.maxFileCalls,
    maxOpenFiles: opts.maxOpenFiles,
    maxHostRequestBytes: opts.maxHostRequestBytes,
    hostDoorEnabled: Boolean(opts.host || opts.hostDoorEnabled),
    yieldOversizeDoor: Boolean(opts.yieldOversizeDoor),
    determinism,
    grants: opts.grants || [],
    mounts: nativeMounts,
    artifactsDirs: opts.artifactsDirs || [],
  };
  return { nativeOpts, mountTable };
}

function handleHostRequestSync(req, opts, mountTable) {
  const seq = req.seq;
  if (req.kind === "fs") {
    const opKey = Object.keys(req.request)[0];
    const mountId = req.request[opKey].mount_id;
    const target = mountTable.get(mountId);
    if (!target) {
      return { kind: "fs", seq, error: { errno: "NoSys", message: "missing mount", is_fault: true } };
    }
    try {
      const reply =
        target instanceof HandleMount ? target.handlers.handle(req.request) : target.dispatchSync(req.request);
      return { kind: "fs", seq, reply };
    } catch (err) {
      const errno = mapJsErrno(err);
      const isFault = errno === "Io" || !(err && typeof err === "object" && err.code);
      return { kind: "fs", seq, error: { errno, message: errorMessageOf(err), is_fault: isFault } };
    }
  }
  if (req.kind === "tool_call") {
    if (!opts.host) return { kind: "tool_call", seq, responseB64: null };
    try {
      const frame = Buffer.from(req.frameB64, "base64");
      const out = opts.host(frame);
      if (out === null || out === undefined) return { kind: "tool_call", seq, responseB64: null };
      return { kind: "tool_call", seq, responseB64: toBuffer(out).toString("base64") };
    } catch {
      return { kind: "tool_call", seq, responseB64: null };
    }
  }
  if (req.kind === "tool_call_oversize") return { kind: "tool_call", seq, responseB64: null };
  if (req.kind === "output_flush") {
    const chunk = Buffer.from(req.bytesB64, "base64");
    try {
      if (req.stream === "stdout" && opts.onStdout) opts.onStdout(chunk);
      if (req.stream === "stderr" && opts.onStderr) opts.onStderr(chunk);
      return { kind: "output_flushed", seq, brokenPipe: false };
    } catch {
      return { kind: "output_flushed", seq, brokenPipe: true };
    }
  }
  if (req.kind === "sleep") return { kind: "slept", seq };
  if (req.kind === "clock_time_get") return { kind: "clock_time", seq, ns: null };
  if (req.kind === "random_get") return { kind: "random_bytes", seq, bytesB64: null };
  return { kind: "slept", seq };
}

async function handleHostRequestAsync(req, opts, mountTable) {
  const seq = req.seq;
  if (req.kind === "fs") {
    const opKey = Object.keys(req.request)[0];
    const mountId = req.request[opKey].mount_id;
    const target = mountTable.get(mountId);
    if (!target) {
      return { kind: "fs", seq, error: { errno: "NoSys", message: "missing mount", is_fault: true } };
    }
    try {
      const reply =
        target instanceof HandleMount
          ? await target.handlers.handle(req.request)
          : await target.dispatchAsync(req.request);
      return { kind: "fs", seq, reply };
    } catch (err) {
      const errno = mapJsErrno(err);
      const isFault = errno === "Io" || !(err && typeof err === "object" && err.code);
      return { kind: "fs", seq, error: { errno, message: errorMessageOf(err), is_fault: isFault } };
    }
  }
  if (req.kind === "tool_call") {
    if (!opts.host) return { kind: "tool_call", seq, responseB64: null };
    try {
      const frame = Buffer.from(req.frameB64, "base64");
      const out = await opts.host(frame);
      if (out === null || out === undefined) return { kind: "tool_call", seq, responseB64: null };
      return { kind: "tool_call", seq, responseB64: toBuffer(out).toString("base64") };
    } catch {
      return { kind: "tool_call", seq, responseB64: null };
    }
  }
  if (req.kind === "tool_call_oversize") return { kind: "tool_call", seq, responseB64: null };
  if (req.kind === "output_flush") {
    const chunk = Buffer.from(req.bytesB64, "base64");
    try {
      if (req.stream === "stdout" && opts.onStdout) await opts.onStdout(chunk);
      if (req.stream === "stderr" && opts.onStderr) await opts.onStderr(chunk);
      return { kind: "output_flushed", seq, brokenPipe: false };
    } catch {
      return { kind: "output_flushed", seq, brokenPipe: true };
    }
  }
  if (req.kind === "sleep") return { kind: "slept", seq };
  if (req.kind === "clock_time_get") return { kind: "clock_time", seq, ns: null };
  if (req.kind === "random_get") return { kind: "random_bytes", seq, bytesB64: null };
  return { kind: "slept", seq };
}

function decodeOutput(raw) {
  return {
    exitCode: raw.exitCode,
    trapped: raw.trapped,
    stdout: Buffer.from(raw.stdoutB64, "base64"),
    stderr: Buffer.from(raw.stderrB64, "base64"),
    stdoutTruncated: raw.stdoutTruncated,
    stderrTruncated: raw.stderrTruncated,
    stdoutDroppedBytes: raw.stdoutDroppedBytes,
    stderrDroppedBytes: raw.stderrDroppedBytes,
    fuelUsed: raw.fuelUsed,
    peakMemoryBytes: raw.peakMemoryBytes,
    fileRecord: raw.fileRecord,
    ...(raw.endedSession !== undefined ? { endedSession: raw.endedSession } : {}),
  };
}

class StepMachine {
  constructor(nativeMachine) {
    this._native = nativeMachine;
  }

  cancelHandle() {
    return this._native.cancelHandle();
  }

  cancel() {
    this._native.cancel();
  }

  setMaxHostRequestBytes(cap) {
    if (typeof this._native.setMaxHostRequestBytes === "function") {
      this._native.setMaxHostRequestBytes(cap === undefined ? null : cap);
    }
  }

  stepSync(reply) {
    try {
      return this._native.stepSync(reply === undefined ? null : reply);
    } catch (err) {
      throw normalizeError(err);
    }
  }

  async stepAsync(reply) {
    try {
      return await this._native.stepAsync(reply === undefined ? null : reply);
    } catch (err) {
      throw normalizeError(err);
    }
  }

  close() {
    this._native.close();
  }
}

if (typeof Symbol.dispose === "symbol") {
  StepMachine.prototype[Symbol.dispose] = function disposeStepMachine() {
    this.close();
  };
}

function driveSyncMachine(machine, opts, mountTable) {
  let reply = null;
  try {
    for (;;) {
      const step = machine.stepSync(reply);
      if (step.kind === "done") return decodeOutput(step.output);
      if (step.kind === "yielded") {
        reply = null;
        continue;
      }
      reply = handleHostRequestSync(step.request, opts, mountTable);
    }
  } catch (err) {
    throw normalizeError(err);
  } finally {
    machine.close();
  }
}

async function driveAsyncMachine(machine, opts, mountTable) {
  const signal = opts.signal;
  const cancelHandle = machine.cancelHandle();
  const onAbort = () => cancelHandle.cancel();
  if (signal) {
    if (signal.aborted) {
      cancelHandle.cancel();
    } else {
      signal.addEventListener("abort", onAbort, { once: true });
    }
  }
  let reply = null;
  try {
    for (;;) {
      const step = await machine.stepAsync(reply);
      if (step.kind === "done") return decodeOutput(step.output);
      if (step.kind === "yielded") {
        reply = null;
        continue;
      }
      reply = await handleHostRequestAsync(step.request, opts, mountTable);
    }
  } catch (err) {
    throw normalizeError(err);
  } finally {
    if (signal) signal.removeEventListener("abort", onAbort);
    machine.close();
  }
}

function buildTurnPayload(opts) {
  return {
    stdinB64: opts.stdin !== undefined ? toBuffer(opts.stdin).toString("base64") : undefined,
    deadlineMs: opts.deadlineMs,
    fuelLimit: normalizeFuelLimit(opts.fuelLimit),
    fuelSlice: opts.fuelSlice,
    outputBytes: opts.outputBytes,
    outputKeep: opts.outputKeep,
    streamOutput: Boolean(opts.onStdout || opts.onStderr || opts.streamOutput),
  };
}

class Session {
  constructor(nativeSession, opts, mountTable) {
    this._native = nativeSession;
    this._opts = opts || {};
    this._mountTable = mountTable;
  }

  get phase() {
    return this._native.phase;
  }

  get endedReason() {
    return this._native.endedReason;
  }

  get shutdownOutcome() {
    return this._native.shutdownOutcome;
  }

  run(code, turnOpts) {
    const opts = { ...this._opts, ...(turnOpts || {}) };
    let turnMachine;
    try {
      turnMachine = new StepMachine(this._native.startTurn(String(code), buildTurnPayload(opts)));
    } catch (err) {
      throw normalizeError(err);
    }
    return driveSyncMachine(turnMachine, opts, this._mountTable);
  }

  async runAsync(code, turnOpts) {
    const opts = { ...this._opts, ...(turnOpts || {}) };
    let turnMachine;
    try {
      turnMachine = new StepMachine(this._native.startTurn(String(code), buildTurnPayload(opts)));
    } catch (err) {
      throw normalizeError(err);
    }
    return driveAsyncMachine(turnMachine, opts, this._mountTable);
  }

  checkpoint() {
    try {
      return this._native.checkpoint();
    } catch (err) {
      throw normalizeError(err);
    }
  }

  close() {
    this._native.close();
  }
}

if (typeof Symbol.dispose === "symbol") {
  Session.prototype[Symbol.dispose] = function disposeSession() {
    this.close();
  };
}

class Engine {
  constructor(options) {
    const native = loadNative();
    this._options = options || {};
    try {
      this._native = new native.NativeEngine(this._options);
      this._sessionEngine = null;
      this._closed = false;
    } catch (err) {
      throw normalizeError(err);
    }
  }

  _getSessionEngine() {
    if (this._closed) {
      const err = new Error("engine is closed");
      err.code = ERROR_CODES.RUNTIME;
      throw err;
    }
    if (!this._sessionEngine) {
      const native = loadNative();
      this._sessionEngine = new native.NativeEngine({ ...this._options, pooling: false });
    }
    return this._sessionEngine;
  }

  startWasm(wasmBytes, options) {
    const { nativeOpts, mountTable } = prepareRunPayload(options);
    try {
      const raw = this._native.startWasm(toBuffer(wasmBytes), nativeOpts);
      return { machine: new StepMachine(raw), mountTable };
    } catch (err) {
      throw normalizeError(err);
    }
  }

  runWasm(wasmBytes, options) {
    const opts = options || {};
    const { machine, mountTable } = this.startWasm(wasmBytes, opts);
    return driveSyncMachine(machine, opts, mountTable);
  }

  async runWasmAsync(wasmBytes, options) {
    const opts = options || {};
    const { machine, mountTable } = this.startWasm(wasmBytes, opts);
    return driveAsyncMachine(machine, opts, mountTable);
  }

  openSession(wasmBytes, options) {
    const opts = options || {};
    const { nativeOpts, mountTable } = prepareRunPayload(opts);
    try {
      const sess = this._getSessionEngine().openSession(toBuffer(wasmBytes), nativeOpts);
      return new Session(sess, opts, mountTable);
    } catch (err) {
      throw normalizeError(err);
    }
  }

  stats() {
    return stats();
  }

  close() {
    this._closed = true;
    if (this._native) {
      this._native.close();
    }
    if (this._sessionEngine) {
      this._sessionEngine.close();
      this._sessionEngine = null;
    }
  }
}

if (typeof Symbol.dispose === "symbol") {
  Engine.prototype[Symbol.dispose] = function disposeEngine() {
    this.close();
  };
}

let defaultEngine = null;

function getDefaultEngine() {
  if (!defaultEngine) defaultEngine = new Engine({});
  return defaultEngine;
}

function runWasm(wasmBytes, options) {
  return getDefaultEngine().runWasm(wasmBytes, options);
}

function runWasmAsync(wasmBytes, options) {
  return getDefaultEngine().runWasmAsync(wasmBytes, options);
}

function openSession(wasmBytes, options) {
  return getDefaultEngine().openSession(wasmBytes, options);
}

function stats() {
  return loadNative().nativeStats();
}

function resetStatsForTest() {
  return loadNative().nativeResetStatsForTest();
}

function setWarningHandler(handler) {
  const native = loadNative();
  if (handler === null) {
    native.nativeSetWarningCallback(null);
    return;
  }
  const cb =
    typeof handler === "function"
      ? handler
      : (category, message) => process.emitWarning(message, category);
  native.nativeSetWarningCallback(cb);
}

module.exports = {
  Engine,
  StepMachine,
  Session,
  Mount,
  HandleMount,
  ERROR_CODES,
  runWasm,
  runWasmAsync,
  openSession,
  stats,
  setWarningHandler,
  resetStatsForTest,
};
