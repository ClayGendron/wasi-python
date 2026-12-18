"use strict";

const path = require("node:path");
const fs = require("node:fs");
const { performance } = require("node:perf_hooks");

const {
  ERROR_CODES,
  normalizeError,
  errorMessageOf,
  toBuffer,
  normalizeU64Opt,
  assertNoBigInt,
  mapJsErrno,
} = require("./lib/errors.cjs");
const { Mount, HandleMount, prepareRunPayload } = require("./lib/mounts.cjs");
const { nativePackageDir } = require("./lib/platform.cjs");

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
  const dir = nativePackageDir();
  try {
    cachedNative = require(path.join(dir, "wasiverse.node"));
    return cachedNative;
  } catch (err) {
    const wrapped = new Error(
      `Failed to load the native wasiverse addon from ${dir}: ${errorMessageOf(err)}`
    );
    wrapped.code = ERROR_CODES.RUNTIME;
    throw wrapped;
  }
}

const SLEEP_SAB = new Int32Array(new SharedArrayBuffer(4));

function sleepSyncBounded(durationNs, deadlineAt, cancelHandle) {
  const durMs = Math.ceil(Number(durationNs || 0) / 1e6);
  if (durMs <= 0 || (cancelHandle && cancelHandle.isCancelled)) return;
  let target = performance.now() + durMs;
  if (deadlineAt !== null && deadlineAt < target) target = deadlineAt;
  while (!(cancelHandle && cancelHandle.isCancelled)) {
    const rem = target - performance.now();
    if (rem <= 0) break;
    Atomics.wait(SLEEP_SAB, 0, 0, Math.min(Math.ceil(rem), 20));
  }
}

async function sleepAsyncBounded(durationNs, deadlineAt, signal) {
  const durMs = Math.ceil(Number(durationNs || 0) / 1e6);
  if (durMs <= 0 || (signal && signal.aborted)) return;
  let target = performance.now() + durMs;
  if (deadlineAt !== null && deadlineAt < target) target = deadlineAt;
  while (!(signal && signal.aborted)) {
    const rem = target - performance.now();
    if (rem <= 0) return;
    await new Promise((resolve) => {
      const onAbort = () => {
        clearTimeout(timer);
        resolve();
      };
      const timer = setTimeout(() => {
        if (signal) signal.removeEventListener("abort", onAbort);
        resolve();
      }, Math.ceil(rem));
      if (signal) signal.addEventListener("abort", onAbort, { once: true });
    });
  }
}

function raceWithAbortAndDeadline(promise, signal, deadlineAt) {
  const racers = [promise];
  let timer = null;
  let onAbort = null;
  if (signal) {
    if (signal.aborted) return Promise.resolve({ interrupted: true });
    racers.push(
      new Promise((resolve) => {
        onAbort = () => resolve({ interrupted: true });
        signal.addEventListener("abort", onAbort, { once: true });
      })
    );
  }
  if (deadlineAt !== null) {
    const rem = Math.max(0, Math.ceil(deadlineAt - performance.now()));
    racers.push(
      new Promise((resolve) => {
        timer = setTimeout(() => resolve({ interrupted: true }), rem);
      })
    );
  }
  return Promise.race(racers).finally(() => {
    if (timer !== null) clearTimeout(timer);
    if (signal && onAbort) signal.removeEventListener("abort", onAbort);
  });
}

function handleHostRequestSync(req, opts, mountTable, deadlineAt, cancelHandle) {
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
  if (req.kind === "sleep") {
    sleepSyncBounded(req.durationNs, deadlineAt, cancelHandle);
    return { kind: "slept", seq };
  }
  if (req.kind === "clock_time_get") return { kind: "clock_time", seq, ns: null };
  if (req.kind === "random_get") return { kind: "random_bytes", seq, bytesB64: null };
  return { kind: "slept", seq };
}

async function handleHostRequestAsync(req, opts, mountTable, deadlineAt, signal) {
  const seq = req.seq;
  if (req.kind === "fs") {
    const opKey = Object.keys(req.request)[0];
    const mountId = req.request[opKey].mount_id;
    const target = mountTable.get(mountId);
    if (!target) {
      return { kind: "fs", seq, error: { errno: "NoSys", message: "missing mount", is_fault: true } };
    }
    try {
      const work = Promise.resolve().then(() =>
        target instanceof HandleMount
          ? target.handlers.handle(req.request)
          : target.dispatchAsync(req.request)
      );
      const outcome = await raceWithAbortAndDeadline(
        work.then((reply) => ({ interrupted: false, reply })),
        signal,
        deadlineAt
      );
      if (outcome.interrupted) {
        return { kind: "fs", seq, error: { errno: "Canceled", message: "interrupted", is_fault: false } };
      }
      return { kind: "fs", seq, reply: outcome.reply };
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
      const work = Promise.resolve().then(() => opts.host(frame));
      const outcome = await raceWithAbortAndDeadline(
        work.then((out) => ({ interrupted: false, out })),
        signal,
        deadlineAt
      );
      if (outcome.interrupted || outcome.out === null || outcome.out === undefined) {
        return { kind: "tool_call", seq, responseB64: null };
      }
      return { kind: "tool_call", seq, responseB64: toBuffer(outcome.out).toString("base64") };
    } catch {
      return { kind: "tool_call", seq, responseB64: null };
    }
  }
  if (req.kind === "tool_call_oversize") return { kind: "tool_call", seq, responseB64: null };
  if (req.kind === "output_flush") {
    const chunk = Buffer.from(req.bytesB64, "base64");
    try {
      const cb = req.stream === "stdout" ? opts.onStdout : req.stream === "stderr" ? opts.onStderr : null;
      if (cb) {
        const outcome = await raceWithAbortAndDeadline(
          Promise.resolve().then(() => cb(chunk)).then(() => ({ interrupted: false })),
          signal,
          deadlineAt
        );
        if (outcome.interrupted) {
          return { kind: "output_flushed", seq, brokenPipe: true };
        }
      }
      return { kind: "output_flushed", seq, brokenPipe: false };
    } catch {
      return { kind: "output_flushed", seq, brokenPipe: true };
    }
  }
  if (req.kind === "sleep") {
    await sleepAsyncBounded(req.durationNs, deadlineAt, signal);
    return { kind: "slept", seq };
  }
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

function resolveDeadlineAt(opts) {
  if (opts.deadlineMs === null) return null;
  if (typeof opts.deadlineMs === "number" && Number.isFinite(opts.deadlineMs) && opts.deadlineMs > 0) {
    return performance.now() + opts.deadlineMs + 2;
  }
  return performance.now() + 60000 + 2;
}

function driveSyncMachine(machine, opts, mountTable) {
  const deadlineAt = resolveDeadlineAt(opts);
  const cancelHandle = machine.cancelHandle();
  let reply = null;
  try {
    for (;;) {
      const step = machine.stepSync(reply);
      if (step.kind === "done") return decodeOutput(step.output);
      if (step.kind === "yielded") {
        reply = null;
        continue;
      }
      reply = handleHostRequestSync(step.request, opts, mountTable, deadlineAt, cancelHandle);
    }
  } catch (err) {
    throw normalizeError(err);
  } finally {
    machine.close();
  }
}

async function driveAsyncMachine(machine, opts, mountTable) {
  const signal = opts.signal;
  const deadlineAt = resolveDeadlineAt(opts);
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
      reply = await handleHostRequestAsync(step.request, opts, mountTable, deadlineAt, signal);
    }
  } catch (err) {
    throw normalizeError(err);
  } finally {
    if (signal) signal.removeEventListener("abort", onAbort);
    machine.close();
  }
}

function buildTurnPayload(opts) {
  const payload = {
    stdinB64: opts.stdin !== undefined ? toBuffer(opts.stdin).toString("base64") : undefined,
    deadlineMs: opts.deadlineMs,
    fuelLimit: normalizeU64Opt(opts.fuelLimit, "fuelLimit"),
    fuelSlice: normalizeU64Opt(opts.fuelSlice, "fuelSlice"),
    outputBytes: normalizeU64Opt(opts.outputBytes, "outputBytes"),
    outputKeep: opts.outputKeep,
    streamOutput: Boolean(opts.onStdout || opts.onStderr || opts.streamOutput),
  };
  assertNoBigInt(payload, "turnOptions");
  return payload;
}

// A starting image and where it came from: what a checkpoint of a session opened by name returns,
// for a session or a run of the same program to start from.
class Snapshot {
  constructor(nativeSnapshot) {
    if (!nativeSnapshot || typeof nativeSnapshot.save !== "function") {
      throw new TypeError("a Snapshot comes from a session's checkpoint() or Snapshot.load()");
    }
    this._native = nativeSnapshot;
  }

  static load(path) {
    try {
      return new Snapshot(loadNative().NativeSnapshot.load(String(path)));
    } catch (err) {
      throw normalizeError(err);
    }
  }

  get origin() {
    return this._native.origin;
  }

  get image() {
    return this._native.image;
  }

  save(path) {
    try {
      this._native.save(String(path));
    } catch (err) {
      throw normalizeError(err);
    }
  }

  // Check that the program this image names is downloaded with the files that made it.
  check() {
    getDefaultEngine().checkSnapshot(this);
  }
}

// The native image a start takes from `options.snapshot`, and the options without it.
function startImage(options) {
  const { snapshot, ...rest } = options || {};
  if (snapshot === undefined || snapshot === null) return { image: null, rest };
  if (!(snapshot instanceof Snapshot)) {
    const err = new TypeError("snapshot must be a Snapshot, from a checkpoint() or Snapshot.load()");
    err.code = ERROR_CODES.SNAPSHOT_MISMATCH;
    throw err;
  }
  return { image: snapshot._native, rest };
}

// A session's native options: a run's, and the session's own bounds as the caller gave them.
function sessionPayload(opts) {
  const { nativeOpts, mountTable } = prepareRunPayload(opts, __dirname);
  for (const key of ["idleMs", "lifetimeMs", "shutdownMs"]) {
    if (opts[key] !== undefined) nativeOpts[key] = opts[key];
  }
  return { nativeOpts, mountTable };
}

class Session {
  constructor(nativeSession, opts, mountTable) {
    this._native = nativeSession;
    this._opts = opts || {};
    this._mountTable = mountTable;
  }

  // The program's name as the session was opened with it; null for a session opened from bytes.
  get program() {
    return this._native.program ?? null;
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

  // A Snapshot for a session opened by name; the raw image, a Buffer, for one opened from bytes.
  checkpoint() {
    try {
      if (this.program === null) return this._native.checkpoint();
      return new Snapshot(this._native.checkpointSnapshot());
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
    assertNoBigInt(this._options, "engineOptions");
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
    const { nativeOpts, mountTable } = prepareRunPayload(options, __dirname);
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

  startProgram(name, args, options) {
    const { image, rest } = startImage(options);
    const { nativeOpts, mountTable } = prepareRunPayload(
      { ...rest, args: programArgs(name, args) },
      __dirname
    );
    try {
      const raw = this._native.startProgram(name, nativeOpts, image);
      return { machine: new StepMachine(raw), mountTable };
    } catch (err) {
      throw normalizeError(err);
    }
  }

  run(name, args, options) {
    const opts = options || {};
    const { machine, mountTable } = this.startProgram(name, args, opts);
    return driveSyncMachine(machine, opts, mountTable);
  }

  async runAsync(name, args, options) {
    const opts = options || {};
    const { machine, mountTable } = this.startProgram(name, args, opts);
    return driveAsyncMachine(machine, opts, mountTable);
  }

  async runWasmAsync(wasmBytes, options) {
    const opts = options || {};
    const { machine, mountTable } = this.startWasm(wasmBytes, opts);
    return driveAsyncMachine(machine, opts, mountTable);
  }

  // A session of a catalogue program by name, or of a reactor module's bytes.
  openSession(program, options) {
    const opts = options || {};
    if (typeof program !== "string") {
      const { nativeOpts, mountTable } = sessionPayload(opts);
      try {
        const sess = this._getSessionEngine().openSession(toBuffer(program), nativeOpts);
        return new Session(sess, opts, mountTable);
      } catch (err) {
        throw normalizeError(err);
      }
    }
    const { image, rest } = startImage(opts);
    const { nativeOpts, mountTable } = sessionPayload(rest);
    try {
      const sess = this._getSessionEngine().openProgramSession(program, nativeOpts, image);
      return new Session(sess, rest, mountTable);
    } catch (err) {
      throw normalizeError(err);
    }
  }

  checkSnapshot(snapshot) {
    const { image } = startImage({ snapshot });
    if (image === null) {
      throw new TypeError("checkSnapshot takes a Snapshot");
    }
    try {
      this._native.checkSnapshot(image);
    } catch (err) {
      throw normalizeError(err);
    }
  }

  packages(program) {
    if (typeof program !== "string") {
      const err = new TypeError(
        `packages() takes a program name, as in packages("python"); got ${program === null ? "null" : typeof program}`
      );
      err.code = ERROR_CODES.UNKNOWN_PROGRAM;
      throw err;
    }
    try {
      return this._native.packages(program);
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

// The words after a program's name, checked: a catalogue run takes a name and a list of strings.
function programArgs(name, args) {
  if (typeof name !== "string") {
    const err = new TypeError("the program's name must be a string");
    err.code = ERROR_CODES.UNKNOWN_PROGRAM;
    throw err;
  }
  const list = args === undefined ? [] : args;
  if (!Array.isArray(list) || !list.every((a) => typeof a === "string")) {
    const err = new TypeError("the program's arguments must be an array of strings");
    err.code = ERROR_CODES.RUNTIME;
    throw err;
  }
  return list;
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

function openSession(program, options) {
  return getDefaultEngine().openSession(program, options);
}

// The packages a program carries, read without starting it. Only Python has a listing.
function packages(program) {
  return getDefaultEngine().packages(program);
}

// Run a downloaded catalogue program by name; it never downloads.
function run(name, args, options) {
  return getDefaultEngine().run(name, args, options);
}

function runAsync(name, args, options) {
  return getDefaultEngine().runAsync(name, args, options);
}

// Fetch each named program once, checking every file against its pin, into the store.
async function download(names) {
  if (!Array.isArray(names) || !names.every((n) => typeof n === "string")) {
    const err = new TypeError("download takes an array of program names");
    err.code = ERROR_CODES.UNKNOWN_PROGRAM;
    throw err;
  }
  try {
    return await loadNative().download(names);
  } catch (err) {
    throw normalizeError(err);
  }
}

function catalog() {
  try {
    return loadNative().catalog();
  } catch (err) {
    throw normalizeError(err);
  }
}

function manual(name) {
  if (typeof name !== "string") {
    const err = new TypeError("manual takes a program's name");
    err.code = ERROR_CODES.UNKNOWN_PROGRAM;
    throw err;
  }
  return loadNative().manual(name) ?? null;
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
  Snapshot,
  Mount,
  HandleMount,
  ERROR_CODES,
  runWasm,
  runWasmAsync,
  openSession,
  download,
  run,
  runAsync,
  catalog,
  manual,
  packages,
  stats,
  setWarningHandler,
  resetStatsForTest,
};
