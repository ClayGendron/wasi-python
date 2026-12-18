export type ErrorCode =
  | "ERR_WASIVERSE_UNKNOWN_PROGRAM"
  | "ERR_WASIVERSE_NOT_INSTALLED"
  | "ERR_WASIVERSE_NOT_SUPPORTED"
  | "ERR_WASIVERSE_SESSION_ENDED"
  | "ERR_WASIVERSE_SNAPSHOT_MISMATCH"
  | "ERR_WASIVERSE_SNAPSHOT_FAILED"
  | "ERR_WASIVERSE_TOOL_ERROR"
  | "ERR_WASIVERSE_TOOL_DENIED"
  | "ERR_WASIVERSE_INVALID"
  | "ERR_WASIVERSE_INVALID_GRANT"
  | "ERR_WASIVERSE_DISALLOWED_IMPORT"
  | "ERR_WASIVERSE_POOL_EXHAUSTED"
  | "ERR_WASIVERSE_PROTOCOL"
  | "ERR_WASIVERSE_RUNTIME"
  | "ERR_WASIVERSE_UNSUPPORTED_PLATFORM"
  | "ERR_WASIVERSE_NATIVE_PACKAGE_MISSING";

export interface WasiverseError extends Error {
  code: ErrorCode;
  /** With `ERR_WASIVERSE_SNAPSHOT_FAILED`: why the snapshot was refused. */
  reason?: string;
  /** With `ERR_WASIVERSE_SNAPSHOT_FAILED`: the output of the code that ran, or `null` if none ran. */
  completed?: Readonly<{
    exitCode: number | null;
    trapped: string | null;
    stdout: Buffer;
    stderr: Buffer;
    fuelUsed: null;
  }> | null;
}

export declare const ERROR_CODES: Readonly<{
  /** No catalogue program has this name; the message lists the catalogue. */
  UNKNOWN_PROGRAM: "ERR_WASIVERSE_UNKNOWN_PROGRAM";
  /** The program is in the catalogue and not downloaded; the message names `wasiverse download`. */
  NOT_INSTALLED: "ERR_WASIVERSE_NOT_INSTALLED";
  /** The program has no sessions, no snapshots, or no package listing; the message lists those that do. */
  NOT_SUPPORTED: "ERR_WASIVERSE_NOT_SUPPORTED";
  /** The session has ended; the message gives the reason. */
  SESSION_ENDED: "ERR_WASIVERSE_SESSION_ENDED";
  /** A snapshot was given to another program, or to one whose files changed since. */
  SNAPSHOT_MISMATCH: "ERR_WASIVERSE_SNAPSHOT_MISMATCH";
  /** A snapshot could not be made: a file was left open, or its code failed. */
  SNAPSHOT_FAILED: "ERR_WASIVERSE_SNAPSHOT_FAILED";
  /** A tool's own error, as `ToolError` carries it. */
  TOOL_ERROR: "ERR_WASIVERSE_TOOL_ERROR";
  /** A refusal of a tool call, as `ToolDenied` carries it. */
  TOOL_DENIED: "ERR_WASIVERSE_TOOL_DENIED";
  /** An argument was wrong: an option out of range, or one the program cannot take. */
  INVALID: "ERR_WASIVERSE_INVALID";
  /** A grant the engine judged unsafe, or a working folder no grant or mount serves. */
  INVALID_GRANT: "ERR_WASIVERSE_INVALID_GRANT";
  /** The module imports a function the engine does not offer. */
  DISALLOWED_IMPORT: "ERR_WASIVERSE_DISALLOWED_IMPORT";
  /** Every pooled instance is in use. */
  POOL_EXHAUSTED: "ERR_WASIVERSE_POOL_EXHAUSTED";
  /** A step or an answer came out of turn. */
  PROTOCOL: "ERR_WASIVERSE_PROTOCOL";
  /** Any other failure of the engine or the store. */
  RUNTIME: "ERR_WASIVERSE_RUNTIME";
  /** This machine's platform has no native package; the message lists the supported ones. */
  UNSUPPORTED_PLATFORM: "ERR_WASIVERSE_UNSUPPORTED_PLATFORM";
  /** This machine's platform has a native package, and it is not installed. */
  NATIVE_PACKAGE_MISSING: "ERR_WASIVERSE_NATIVE_PACKAGE_MISSING";
}>;

/** Where a front door keeps programs and compiled modules, and how it makes instances. */
export interface WasiverseOptions {
  /** The store's folder, in place of `$WASIVERSE_ARTIFACTS` or the platform's folder. */
  store?: string;
  /** Where compiled modules are kept, in place of the default cache. */
  cacheDir?: string;
  /** Keep no compiled modules. */
  disableCache?: boolean;
  /** Keep instances ready in a pool, each of at most 1 GiB, rather than make each on demand. */
  pooling?: boolean;
}

/** A folder of the host, `hostPath`, that a program sees at `sandboxPath`; read-only unless `writable`. */
export interface Grant {
  hostPath: string;
  sandboxPath: string;
  writable?: boolean;
}

/** Each field is the library's field of the same name; one left out changes nothing. */
export interface DeterminismOptions {
  /** The random source's key, 32 bytes; `null` draws from the host. */
  seed?: Buffer | Uint8Array | null;
  /** The realtime clock's start. With `monotonicStartNs`, either one makes the clocks virtual. */
  realtimeStartNs?: number | bigint | null;
  monotonicStartNs?: number | bigint | null;
  /** How far a virtual clock moves on each reading. */
  tickPerCallNs?: number | bigint;
  /** Whether a sleep moves a virtual clock forward rather than waiting. */
  advanceOnPollSleep?: boolean;
  /** List each folder in name order. */
  sortReaddir?: boolean;
  /** Give every file the same times and owner. */
  normalizeFilestat?: boolean;
  /** Give every NaN one bit pattern, so floating-point results repeat on every machine. */
  canonicalizeNans?: boolean;
}

export interface PathStat {
  /** `"file"` or `"dir"`, as Python names them; a file when left out. */
  kind?: "file" | "dir";
  size?: number;
  atimeNs?: number;
  mtimeNs?: number;
  ctimeNs?: number;
  inode?: number;
  nlink?: number;
}

export interface PathListEntry {
  name: string;
  /** `"file"` or `"dir"`, as Python names them; a file when left out. */
  kind?: "file" | "dir";
}

/** Files a mount holds in memory. A writable one counts against the run's `maxStagedBytes`. */
export interface MemorySource {
  files: Record<string, Buffer | Uint8Array | string>;
  /** Empty folders, by path. */
  dirs?: string[];
}

/** A mount served by path: the handlers the program's file calls reach. */
export interface PathSource {
  stat(path: string): PathStat | Promise<PathStat>;
  list(path: string): PathListEntry[] | Promise<PathListEntry[]>;
  read(path: string): Buffer | Uint8Array | string | Promise<Buffer | Uint8Array | string>;
  write?(path: string, data: Buffer): void | Promise<void>;
  mkdir?(path: string): void | Promise<void>;
  remove?(path: string): void | Promise<void>;
  rmdir?(path: string): void | Promise<void>;
  rename?(oldPath: string, newPath: string): void | Promise<void>;
}

/** A mount served by open handle: one function answers each file request as the engine writes it. */
export interface HandleSource {
  handle(request: Record<string, unknown>): unknown | Promise<unknown>;
}

/** A folder a program sees at `sandboxPath`, whose files `source` serves. */
export declare class Mount {
  constructor(
    source: MemorySource | PathSource | HandleSource,
    sandboxPath: string,
    options?: { writable?: boolean }
  );
  readonly source: MemorySource | PathSource | HandleSource;
  readonly sandboxPath: string;
  readonly writable: boolean;
  readonly kind: "memory" | "paths" | "handles";
}

/** What `tool()` takes. */
export interface ToolSpec {
  /** A letter, then up to 63 letters, digits, or underscores. */
  name: string;
  description: string;
  /** An object schema the arguments must fit, in the protocol's subset. */
  inputSchema: Record<string, unknown>;
  outputSchema?: Record<string, unknown> | null;
  /**
   * Answers a call. Bytes arrive as a Buffer where the schema says base64, and an integer
   * JavaScript cannot hold exactly as a BigInt. Throw `ToolError` or `ToolDenied` for the
   * program to read the message; any other throw reaches it as an internal error.
   */
  fn(args: any): unknown | Promise<unknown>;
  /** How long an async run waits for `fn`. */
  timeoutMs?: number | null;
  /** Whether `fn` checks its own input, so the schema is not checked here. */
  validatesInput?: boolean;
  readOnly?: boolean;
  destructive?: boolean;
  idempotent?: boolean;
  openWorld?: boolean;
}

export declare class Tool {
  private constructor();
  readonly name: string;
  readonly description: string;
  readonly inputSchema: Record<string, unknown>;
  readonly outputSchema: Record<string, unknown> | null;
  readonly timeoutMs: number | null;
  readonly validatesInput: boolean;
  readonly readOnly: boolean;
  readonly destructive: boolean;
  readonly idempotent: boolean;
  readonly openWorld: boolean;
}

/** A tool a program may call. */
export declare function tool(spec: ToolSpec): Tool;

/** A tool's failure the program reads as the tool's own error. */
export declare class ToolError extends Error {
  constructor(message: string);
  readonly code: "ERR_WASIVERSE_TOOL_ERROR";
}

/** A refusal of a call, by the gate or by the tool. */
export declare class ToolDenied extends Error {
  constructor(message: string);
  readonly code: "ERR_WASIVERSE_TOOL_DENIED";
}

/** One tool call, as the gate sees it. */
export interface ToolCall {
  seq: number;
  tool: Tool;
  arguments: any;
  requestBytes: number;
}

/** The options a run and a session share. A limit left out is the default; `null` is none. */
export interface CommonOptions {
  env?: Record<string, string>;
  /** The working folder: an absolute sandbox path a grant or a mount serves (`"/"` always is). */
  cwd?: string;
  /** A private folder as the program's `/` (`true`), or this host folder, writable. */
  root?: boolean | string | null;
  grants?: Grant[];
  mounts?: Mount[];
  /** Python's alone: folders added to its import path. */
  importPath?: string[];
  /** Python's alone: let it import from its working folder. */
  localImports?: boolean;
  memoryBytes?: number | null;
  deadlineMs?: number | null;
  fuelLimit?: number | bigint | null;
  outputBytes?: number | null;
  maxFileCalls?: number | null;
  maxOpenFiles?: number | null;
  maxHostRequestBytes?: number | null;
  /** The most bytes the writable mounts hold together, files open included, in the host's
   * memory. By default the smaller of `memoryBytes` and 64 MiB. A number named here is not
   * bounded by `memoryBytes`. Unlike other limits, `null` gives the default, not no bound. */
  maxStagedBytes?: number | bigint | null;
  /** The raw host: the function answers each request the program sends, or `null` for none. */
  host?: (
    frame: Buffer
  ) => Buffer | Uint8Array | string | null | undefined | Promise<Buffer | Uint8Array | string | null | undefined>;
  /** Tools the program may call. */
  tools?: Tool[];
  /** Allows (`true`) or refuses (`false`, or a thrown `ToolDenied`) each call before its tool runs. */
  gate?: (call: ToolCall) => boolean | Promise<boolean>;
  /** The most frames a run or a turn may send. Default 1000. */
  maxToolCalls?: number | null;
  /** The most request bytes a run or a turn may send. Default 16 MiB. */
  maxToolRequestBytes?: number | null;
  determinism?: DeterminismOptions;
  /** Python's alone: keep its last expression's value and each `display()` in `Completed`. */
  results?: boolean;
  /** With `results`, keep each figure shown too. */
  figures?: boolean;
}

export interface RunOptions extends CommonOptions {
  stdin?: Buffer | Uint8Array | string;
  outputKeep?: "head" | "tail";
  /** Receives each piece of output as it is written. */
  onOutput?: (chunk: OutputChunk) => void | Promise<void>;
  /** Stops an async run. */
  signal?: AbortSignal;
  /** A snapshot to start a catalogue program from. */
  snapshot?: Snapshot;
}

/** A module of the caller's own also names where it starts. */
export interface WasmRunOptions extends Omit<RunOptions, "snapshot" | "importPath" | "localImports"> {
  /** `"command"` (`_start`, the default), `"reactor"` (`_initialize`, then `run`), or an export's name. */
  entrypoint?: "command" | "reactor" | string;
  /** Let a module that imports the raw callback start with no `host` and no `tools`; its
   * requests are then told there is no host. */
  allowHostDoor?: boolean;
}

export interface SessionOptions extends CommonOptions {
  /** A snapshot to start from. */
  snapshot?: Snapshot;
  /** How long the session may go with no turn before it ends. Default 900000 (15 minutes). */
  idleMs?: number | null;
  /** How long the session may live from its opening. Default `null`, no bound. */
  lifetimeMs?: number | null;
  /** How long the program's own shutdown may take at a close. Default 5000; not `null`. */
  shutdownMs?: number;
}

/** One turn's input and limits. A limit left out is the session's; `null` lifts it for this turn. */
export interface TurnOptions {
  stdin?: Buffer | Uint8Array | string;
  deadlineMs?: number | null;
  fuelLimit?: number | bigint | null;
  outputBytes?: number | null;
  outputKeep?: "head" | "tail";
  /** Receives each piece of output as it is written. */
  onOutput?: (chunk: OutputChunk) => void | Promise<void>;
  signal?: AbortSignal;
}

/** One piece of output, as it was written. */
export interface OutputChunk {
  readonly stream: "stdout" | "stderr";
  readonly data: Buffer;
  /** Whether the stream reached its limit here. */
  readonly cut: boolean;
}

export interface FileFault {
  method: string;
  path: string;
  error: string;
}

export interface RefusedWrite {
  mount: string;
  method: string;
  paths: string[];
  errno: string;
  at: string;
  cause: string;
}

/** Counts of provider calls, recorded faults, and refused writes. */
export interface FileRecord {
  calls: Record<string, number>;
  faults: FileFault[];
  refused: RefusedWrite[];
  refusedTotal: number;
}

/** One frame, as the record lists it. */
export interface ToolOutcome {
  seq: number;
  op: "list" | "call" | null;
  tool: string | null;
  /** `"ok"`, or the kind of failure the program was told. */
  outcome: string;
  message: string | null;
  requestBytes: number;
  responseBytes: number;
  /** An error not meant for the program: its first line. */
  fault: string | null;
  /** Whether the tool still ran when the program was answered. */
  abandoned: boolean;
}

/** Every frame of a run or a turn counted, the first 1,000 listed. */
export interface ToolRecord {
  frames: number;
  outcomes: ToolOutcome[];
  unlisted: number;
  abandoned: number;
}

/** How a run or a session's turn ended. */
export declare class Completed {
  private constructor();
  readonly exitCode: number | null;
  readonly trapped: string | null;
  readonly stdout: Buffer;
  readonly stderr: Buffer;
  readonly fuelUsed: number | null;
  /** The streams cut at the output limit. */
  readonly truncated: ("stdout" | "stderr")[];
  /** The SHA-256 of the snapshot the run or session started from, if any. */
  readonly imageSha256: string | null;
  readonly files: FileRecord;
  /** The tool record, when the run or the session served tools. */
  readonly tools: ToolRecord | null;
  /** With `results`, the value of Python's last expression, if it had one. */
  readonly value: Display | null;
  /** With `results`, each other display, in the order sent. */
  readonly displays: readonly Display[];
  /** Whether a display was cut, refused, or not kept. */
  readonly displaysTruncated: boolean;
}

/** One display Python sent. */
export declare class Display {
  private constructor();
  /** Its content by MIME type: text, or a Buffer for `image/png`. `text/plain` is always there. */
  readonly data: Readonly<Record<string, string | Buffer>>;
  /** The MIME types cut to fit. */
  readonly truncated: readonly string[];
  /** The bytes of standard output written before it. */
  readonly stdoutAt: number;
  /** The bytes of standard error written before it. */
  readonly stderrAt: number;
}

/** One catalogue program. */
export interface Program {
  name: string;
  aliases: string[];
  version: string;
  licence: string;
  description: string;
  /** Whether every file a run of the program reads is in the store. */
  installed: boolean;
  /** Whether the program keeps a live instance across turns. */
  sessions: boolean;
  /** Whether a session of the program can be saved and started from. */
  snapshots: boolean;
  /** Whether the program can call the host's tools. */
  tools: boolean;
  /** Whether the program lists the packages it carries. */
  packages: boolean;
}

/** One file a download checked against its pin and keeps in the store. */
export interface DownloadedFile {
  program: string;
  role: string;
  path: string;
  sha256: string;
  sizeBytes: number;
}

/** Where a snapshot came from. */
export interface SnapshotOrigin {
  program: string;
  kind: string;
  prelude: string;
  preludeSha256: string;
  preludeFuel: number | null;
  snapshotBytes: number;
  imageSha256: string;
  home: string;
  sandboxPaths: string[];
  envNames: string[];
  snapshotSha256: string;
  stdlibZipSha256: string;
  engineVersion: string;
  madeAt: string;
  parentSha256: string | null;
}

/** One package a program carries. */
export interface Package {
  name: string;
  version: string;
  imports: string[];
  /** One line: the name, the version, and the names it imports as, when it has any. */
  toString(): string;
}

/** What a snapshot is made from: code, or the packages to import (`null` for all of them). */
export type SnapshotFrom = { code: string } | { packages: string[] | null };

/** A session's memory, kept to start a session or a run of the same program from. */
export declare class Snapshot {
  private constructor();
  static load(path: string): Snapshot;
  readonly origin: SnapshotOrigin;
  /** The program's linear memory when the snapshot was taken. */
  readonly memory: Buffer;
  /** Save with owner-only permissions, replacing any file at `path` in one step. */
  save(path: string): void;
  /**
   * Check that the program that made the snapshot is in the store with the same files: the store
   * of the front door that made it, or the default front door's for a loaded snapshot.
   */
  check(): void;
}

/** One live instance of a catalogue program, kept across turns. */
export declare class Session {
  private constructor();
  readonly program: string;
  /** Why the session ended, or `null` while it lives. */
  readonly endedReason: string | null;
  /** How the program's own shutdown went at a close, or `null` before one. */
  readonly shutdownOutcome: "finished" | "stopped" | "skipped" | null;
  /**
   * Run `code` as one turn. A first turn whose working folder cannot be entered runs no code:
   * it ends the session and throws `ERR_WASIVERSE_SESSION_ENDED` with the program's line.
   */
  run(code: string, options?: TurnOptions): Completed;
  runAsync(code: string, options?: TurnOptions): Promise<Completed>;
  snapshot(): Snapshot;
  close(): void;
  [Symbol.dispose](): void;
}

export interface Stats {
  compiled: number;
  loaded: number;
  written: number;
  snapshotsMade: number;
  snapshotsRestored: number;
  sessionsOpen: number;
  /** The tool calls whose threads still run, answered or not. */
  toolThreadsRunning: number;
  /** The tool calls answered as timed out or cancelled that have not ended, across the process. */
  toolCallsLeftRunning: number;
}

/** A store of catalogue programs, and the engines that run them and modules of the caller's own. */
export declare class Wasiverse {
  constructor(options?: WasiverseOptions);
  /** Fetch each named catalogue program once, checking every file against its pin. */
  /** With `fromDir`, the release's files are read from that folder, not fetched. */
  download(names: string[], options?: { fromDir?: string }): Promise<DownloadedFile[]>;
  /** Run a downloaded catalogue program by name or alias; it never downloads. */
  run(program: string, args?: string[], options?: RunOptions): Completed;
  runAsync(program: string, args?: string[], options?: RunOptions): Promise<Completed>;
  /** Run a WebAssembly module of the caller's own: its bytes or a file's path; `args` is the list it sees, its name first. */
  runWasm(wasm: Buffer | Uint8Array | string, args?: string[], options?: WasmRunOptions): Completed;
  runWasmAsync(wasm: Buffer | Uint8Array | string, args?: string[], options?: WasmRunOptions): Promise<Completed>;
  /** Open a session of a downloaded catalogue program by name or alias; it never downloads. */
  openSession(program: string, options?: SessionOptions): Session;
  /** Make a snapshot of `program` from code, or from the packages to import. */
  makeSnapshot(program: string, from: SnapshotFrom, options?: SessionOptions): Snapshot;
  /** The packages a program carries, read without starting it. Only Python has a listing. */
  packages(program: string): Package[];
  /** Every catalogue program. */
  catalog(): Program[];
  /** The manual of any name the catalogue answers to, or `null`. */
  manual(name: string): string | null;
  stats(): Stats;
}

export declare function download(
  names: string[],
  options?: { fromDir?: string }
): Promise<DownloadedFile[]>;
export declare function run(program: string, args?: string[], options?: RunOptions): Completed;
export declare function runAsync(program: string, args?: string[], options?: RunOptions): Promise<Completed>;
export declare function runWasm(wasm: Buffer | Uint8Array | string, args?: string[], options?: WasmRunOptions): Completed;
export declare function runWasmAsync(
  wasm: Buffer | Uint8Array | string,
  args?: string[],
  options?: WasmRunOptions
): Promise<Completed>;
export declare function openSession(program: string, options?: SessionOptions): Session;
export declare function makeSnapshot(program: string, from: SnapshotFrom, options?: SessionOptions): Snapshot;
export declare function packages(program: string): Package[];
export declare function catalog(): Program[];
export declare function manual(name: string): string | null;
/** The tool protocol's version, as the program sees it. */
export declare const PROTOCOL: 1;
/** The errors a mount's code may give a file call, as `code` on what it throws; any other is
 * `EIO`. `EOPNOTSUPP` is read as `ENOTSUP`. */
export declare const Errno: Readonly<{
  EACCES: "EACCES";
  EBADF: "EBADF";
  EBUSY: "EBUSY";
  ECANCELED: "ECANCELED";
  EDQUOT: "EDQUOT";
  EEXIST: "EEXIST";
  EFBIG: "EFBIG";
  EINVAL: "EINVAL";
  EIO: "EIO";
  EISDIR: "EISDIR";
  ELOOP: "ELOOP";
  ENAMETOOLONG: "ENAMETOOLONG";
  ENOENT: "ENOENT";
  ENOSPC: "ENOSPC";
  ENOSYS: "ENOSYS";
  ENOTDIR: "ENOTDIR";
  ENOTEMPTY: "ENOTEMPTY";
  ENOTSUP: "ENOTSUP";
  EPERM: "EPERM";
  EROFS: "EROFS";
  ESTALE: "ESTALE";
  ETIMEDOUT: "ETIMEDOUT";
  EXDEV: "EXDEV";
}>;
export declare function stats(): Stats;
/** The library's deterministic preset for a 32-byte seed: every field fixed. */
export declare function deterministic(seed: Buffer | Uint8Array): Required<DeterminismOptions>;

declare const defaultExport: {
  Wasiverse: typeof Wasiverse;
  Session: typeof Session;
  Snapshot: typeof Snapshot;
  Completed: typeof Completed;
  Display: typeof Display;
  Mount: typeof Mount;
  Tool: typeof Tool;
  ToolError: typeof ToolError;
  ToolDenied: typeof ToolDenied;
  ERROR_CODES: typeof ERROR_CODES;
  tool: typeof tool;
  download: typeof download;
  run: typeof run;
  runAsync: typeof runAsync;
  runWasm: typeof runWasm;
  runWasmAsync: typeof runWasmAsync;
  openSession: typeof openSession;
  makeSnapshot: typeof makeSnapshot;
  packages: typeof packages;
  catalog: typeof catalog;
  manual: typeof manual;
  PROTOCOL: typeof PROTOCOL;
  Errno: typeof Errno;
  stats: typeof stats;
  deterministic: typeof deterministic;
};
export default defaultExport;
