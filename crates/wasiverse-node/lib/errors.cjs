"use strict";

const ERROR_CODES = Object.freeze({
  UNKNOWN_PROGRAM: "ERR_WASIVERSE_UNKNOWN_PROGRAM",
  NOT_INSTALLED: "ERR_WASIVERSE_NOT_INSTALLED",
  NOT_SUPPORTED: "ERR_WASIVERSE_NOT_SUPPORTED",
  SESSION_ENDED: "ERR_WASIVERSE_SESSION_ENDED",
  SNAPSHOT_MISMATCH: "ERR_WASIVERSE_SNAPSHOT_MISMATCH",
  SNAPSHOT_FAILED: "ERR_WASIVERSE_SNAPSHOT_FAILED",
  TOOL_ERROR: "ERR_WASIVERSE_TOOL_ERROR",
  TOOL_DENIED: "ERR_WASIVERSE_TOOL_DENIED",
  INVALID: "ERR_WASIVERSE_INVALID",
  INVALID_GRANT: "ERR_WASIVERSE_INVALID_GRANT",
  DISALLOWED_IMPORT: "ERR_WASIVERSE_DISALLOWED_IMPORT",
  POOL_EXHAUSTED: "ERR_WASIVERSE_POOL_EXHAUSTED",
  PROTOCOL: "ERR_WASIVERSE_PROTOCOL",
  CONCURRENT_STEP: "ERR_WASIVERSE_CONCURRENT_STEP",
  RUNTIME: "ERR_WASIVERSE_RUNTIME",
  UNSUPPORTED_PLATFORM: "ERR_WASIVERSE_UNSUPPORTED_PLATFORM",
  NATIVE_PACKAGE_MISSING: "ERR_WASIVERSE_NATIVE_PACKAGE_MISSING",
});

// An argument the caller passed wrongly, refused before anything starts.
function invalid(message, Kind = TypeError) {
  const err = new Kind(message);
  err.code = ERROR_CODES.INVALID;
  return err;
}

const CODE_PREFIX_RE = /^\[(ERR_WASIVERSE_[A-Z_]+)(?: ([A-Za-z0-9+/=]+))?\]\s*/;

// A refused snapshot's reason, and the output of the code that ran for it as `completed`, or
// `null` when no code ran.
function addDetail(err, detail) {
  err.reason = detail.reason;
  err.completed = detail.output
    ? Object.freeze({
        exitCode: null,
        trapped: null,
        stdout: Buffer.from(detail.output.stdoutB64, "base64"),
        stderr: Buffer.from(detail.output.stderrB64, "base64"),
        fuelUsed: null,
      })
    : null;
}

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
    if (match[2]) addDetail(err, JSON.parse(Buffer.from(match[2], "base64").toString("utf8")));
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

function toBuffer(input) {
  if (Buffer.isBuffer(input)) return input;
  if (input instanceof Uint8Array) {
    return Buffer.from(input.buffer, input.byteOffset, input.byteLength);
  }
  if (typeof input === "string") return Buffer.from(input, "utf8");
  throw invalid("expected Buffer, Uint8Array, or string");
}

function normalizeU64Opt(val, name) {
  if (val === undefined) return undefined;
  if (val === null) return null;
  if (typeof val === "bigint") {
    if (val < 0n || val > 0xffffffffffffffffn) {
      throw invalid(`${name} out of u64 range`, RangeError);
    }
    return val <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(val) : val.toString();
  }
  if (typeof val !== "number" || !Number.isInteger(val) || val < 0) {
    throw invalid(`${name} must be a non-negative integer, bigint, or null`, RangeError);
  }
  return val;
}

function assertNoBigInt(value, fieldPath) {
  if (typeof value === "bigint") {
    throw invalid(`${fieldPath} must not be a BigInt`);
  }
  if (value === null || value === undefined || typeof value !== "object") return;
  if (Buffer.isBuffer(value) || ArrayBuffer.isView(value)) return;
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      assertNoBigInt(value[i], `${fieldPath}[${i}]`);
    }
    return;
  }
  for (const [k, v] of Object.entries(value)) {
    assertNoBigInt(v, `${fieldPath}.${k}`);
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

function fsErr(message, code) {
  return Object.assign(new Error(message), { code });
}

module.exports = {
  ERROR_CODES,
  invalid,
  normalizeError,
  errorMessageOf,
  toBuffer,
  normalizeU64Opt,
  assertNoBigInt,
  mapJsErrno,
  fsErr,
};
