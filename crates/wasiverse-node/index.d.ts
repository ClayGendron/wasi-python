export interface WasiverseError extends Error {
  code:
    | "ERR_WASIVERSE_INVALID_GRANT"
    | "ERR_WASIVERSE_DISALLOWED_IMPORT"
    | "ERR_WASIVERSE_POOL_EXHAUSTED"
    | "ERR_WASIVERSE_SESSION_ENDED"
    | "ERR_WASIVERSE_SNAPSHOT_MISMATCH"
    | "ERR_WASIVERSE_PROTOCOL"
    | "ERR_WASIVERSE_CONCURRENT_STEP"
    | "ERR_WASIVERSE_RUNTIME"
    | "ERR_WASIVERSE_UNSUPPORTED_PLATFORM"
    | "ERR_WASIVERSE_NATIVE_PACKAGE_MISSING"
    | "ERR_WASIVERSE_NOT_INSTALLED"
    | "ERR_WASIVERSE_UNKNOWN_PROGRAM"
    | "ERR_WASIVERSE_NOT_OFFERED";
}

export declare const ERROR_CODES: Readonly<{
  INVALID_GRANT: "ERR_WASIVERSE_INVALID_GRANT";
  DISALLOWED_IMPORT: "ERR_WASIVERSE_DISALLOWED_IMPORT";
  POOL_EXHAUSTED: "ERR_WASIVERSE_POOL_EXHAUSTED";
  SESSION_ENDED: "ERR_WASIVERSE_SESSION_ENDED";
  SNAPSHOT_MISMATCH: "ERR_WASIVERSE_SNAPSHOT_MISMATCH";
  PROTOCOL: "ERR_WASIVERSE_PROTOCOL";
  CONCURRENT_STEP: "ERR_WASIVERSE_CONCURRENT_STEP";
  RUNTIME: "ERR_WASIVERSE_RUNTIME";
  /** This machine's platform has no native package; the message lists the supported ones. */
  UNSUPPORTED_PLATFORM: "ERR_WASIVERSE_UNSUPPORTED_PLATFORM";
  /** This machine's platform has a native package, and it is not installed. */
  NATIVE_PACKAGE_MISSING: "ERR_WASIVERSE_NATIVE_PACKAGE_MISSING";
  /** The program is in the catalogue and not downloaded; the message names `wasiverse download`. */
  NOT_INSTALLED: "ERR_WASIVERSE_NOT_INSTALLED";
  /** No catalogue program has this name; the message lists the catalogue. */
  UNKNOWN_PROGRAM: "ERR_WASIVERSE_UNKNOWN_PROGRAM";
  /**
   * The program's catalogue entry has no sessions, no snapshots, or no package listing; the
   * message names the program and lists those that have it.
   */
  NOT_OFFERED: "ERR_WASIVERSE_NOT_OFFERED";
}>;

export interface EngineOptions {
  pooling?: boolean;
  totalCoreInstances?: number;
  maxMemoryBytes?: number;
  tableElements?: number;
  canonicalizeNans?: boolean;
  cpuProfile?: "portable" | "native";
  cacheDir?: string;
  disableCache?: boolean;
  allowSystemCache?: boolean;
  /** The store a by-name call reads, in place of `$WASIVERSE_ARTIFACTS` or the platform's folder. */
  storeDir?: string;
  /** A catalogue file a by-name call reads, in place of the built-in catalogue. */
  manifestPath?: string;
}

export interface HostGrantSpec {
  hostPath: string;
  guestPath: string;
  writable?: boolean;
}

export interface DeterminismOptions {
  seedHex?: string;
  virtualClock?: boolean;
  realtimeStartNs?: number | bigint | string;
  monotonicStartNs?: number | bigint | string;
  tickPerCallNs?: number | bigint | string;
  sortReaddir?: boolean;
  normalizeFilestat?: boolean;
}

export interface PathStat {
  fileType?: "file" | "directory";
  size?: number;
  atimeNs?: number;
  mtimeNs?: number;
  ctimeNs?: number;
  inode?: number;
  nlink?: number;
}

export interface PathListEntry {
  name: string;
  fileType?: "file" | "directory";
}

export interface PathMountHandlers {
  writable?: boolean;
  maxStagedBytes?: number;
  stat(path: string): PathStat | Promise<PathStat>;
  list(path: string): PathListEntry[] | Promise<PathListEntry[]>;
  read(path: string): Buffer | Uint8Array | string | Promise<Buffer | Uint8Array | string>;
  write?(path: string, data: Buffer): void | Promise<void>;
  mkdir?(path: string): void | Promise<void>;
  remove?(path: string): void | Promise<void>;
  rmdir?(path: string): void | Promise<void>;
  rename?(oldPath: string, newPath: string): void | Promise<void>;
}

export interface HandleMountHandlers {
  writable?: boolean;
  handle(request: Record<string, unknown>): unknown | Promise<unknown>;
}

export interface MemoryMountSpec {
  writable?: boolean;
  maxBytes?: number;
  dirs?: string[];
  files: Record<string, Buffer | Uint8Array | string>;
}

export declare class Mount {
  readonly handlers: PathMountHandlers;
  constructor(handlers: PathMountHandlers);
}

export declare class HandleMount {
  readonly handlers: HandleMountHandlers;
  constructor(handlers: HandleMountHandlers);
}

export interface RunOptions {
  args?: string[];
  /** The guest's environment. It may not set `PWD`: name the working directory with `cwd`. */
  env?: Record<string, string>;
  /**
   * The guest's working directory: an absolute guest path that a grant or mount of this call
   * serves (`"/"` always is). The guest reads it as `PWD` and enters it at its start, or exits
   * with status 125 and one line on stderr. A bad spelling, `PWD` in `env`, or a directory
   * nothing serves is refused before the guest starts, with `ERR_WASIVERSE_INVALID_GRANT`.
   * Unset, the guest starts at `/` and its environment holds no `PWD`.
   */
  cwd?: string;
  stdin?: Buffer | Uint8Array | string;
  entrypoint?: "command" | "reactor" | string;
  memoryBytes?: number | null;
  deadlineMs?: number | null;
  fuelLimit?: number | bigint | null;
  fuelSlice?: number;
  outputBytes?: number | null;
  outputKeep?: "head" | "tail";
  streamOutput?: boolean;
  onStdout?: (chunk: Buffer) => void | Promise<void>;
  onStderr?: (chunk: Buffer) => void | Promise<void>;
  maxFileCalls?: number | null;
  maxOpenFiles?: number | null;
  maxHostRequestBytes?: number | null;
  hostDoorEnabled?: boolean;
  yieldOversizeDoor?: boolean;
  host?: (
    frame: Buffer
  ) => Buffer | Uint8Array | string | null | undefined | Promise<Buffer | Uint8Array | string | null | undefined>;
  determinism?: DeterminismOptions;
  grants?: HostGrantSpec[];
  mounts?: Record<string, Mount | HandleMount | MemoryMountSpec>;
  artifactsDirs?: string[];
  signal?: AbortSignal;
}

export interface TurnOptions {
  stdin?: Buffer | Uint8Array | string;
  deadlineMs?: number | null;
  fuelLimit?: number | bigint | null;
  fuelSlice?: number;
  outputBytes?: number | null;
  outputKeep?: "head" | "tail";
  streamOutput?: boolean;
  onStdout?: (chunk: Buffer) => void | Promise<void>;
  onStderr?: (chunk: Buffer) => void | Promise<void>;
  host?: RunOptions["host"];
  signal?: AbortSignal;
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

export interface FileRecord {
  calls: Record<string, number>;
  faults: FileFault[];
  refused: RefusedWrite[];
  refused_total: number;
}

export interface RunResult {
  exitCode: number | null;
  trapped: string | null;
  stdout: Buffer;
  stderr: Buffer;
  stdoutTruncated: boolean;
  stderrTruncated: boolean;
  stdoutDroppedBytes: number;
  stderrDroppedBytes: number;
  fuelUsed: number | null;
  peakMemoryBytes: number;
  fileRecord: FileRecord;
}

export interface TurnResult extends RunResult {
  endedSession: boolean;
}

/** One catalogue program: the same eleven fields in every library. */
export interface Program {
  name: string;
  aliases: string[];
  tier: number;
  version: string;
  licence: string;
  description: string;
  execModel: "command" | "reactor";
  hasHostDoor: boolean;
  supportsSessions: boolean;
  supportsSnapshots: boolean;
  /** Whether every file a run of the program reads is in the store. */
  installed: boolean;
}

/** One file a download checked against its pin and keeps in the store. */
export interface DownloadedFile {
  program: string;
  role: string;
  path: string;
  sha256: string;
  sizeBytes: number;
}

/**
 * How a catalogue program runs: a module's options without `args` and `entrypoint`. The host
 * door's options, `host` and `hostDoorEnabled`, are among them.
 */
export type ProgramRunOptions = Omit<RunOptions, "args" | "entrypoint"> & {
  /** A checkpoint to start from. The program's catalogue entry must have snapshots. */
  snapshot?: Snapshot;
};

/**
 * How a session of a catalogue program runs: a run's options, each turn's limits by default, and
 * the session's own bounds. A bound left out is the default; `null` is none.
 */
export interface ProgramSessionOptions extends ProgramRunOptions {
  /** How long the session may go with no turn before it ends. Default 900000 (15 minutes). */
  idleMs?: number | null;
  /** How long the session may live from its opening. Default `null`, no bound. */
  lifetimeMs?: number | null;
  /** How long the program's own shutdown may take at a close. Default 5000; not `null`. */
  shutdownMs?: number;
}

/** Where a starting image came from: the fields Python and Rust name, in camelCase. */
export interface SnapshotOrigin {
  /** The catalogue name of the program that made the image. */
  program: string;
  /** `"checkpoint"` for a live session's image. */
  kind: string;
  prelude: string;
  preludeSha256: string;
  preludeFuel: number | null;
  imageBytes: number;
  imageSha256: string;
  home: string;
  guestPaths: string[];
  envNames: string[];
  /** The SHA-256 of the module whose memory the image is. */
  snapshotSha256: string;
  /** The SHA-256 of the program's library file, or `""` when it has none. */
  stdlibZipSha256: string;
  /** The version of the engine that made the image. */
  wasiPython: string;
  /** When it was made, in UTC, as `YYYY-MM-DDTHH:MM:SSZ`. */
  madeAt: string;
  /** The image the session that made it had started from, if any. */
  parentSha256: string | null;
}

/** One package a program carries. */
export interface Package {
  name: string;
  version: string;
  /** The names it is imported by, sorted. */
  imports: string[];
}

/**
 * A starting image: a checkpoint of a session opened by name. A session or a run of the same
 * program starts from it with `{ snapshot }`; another program's is refused by name.
 */
export declare class Snapshot {
  private constructor();
  static load(path: string): Snapshot;
  readonly origin: SnapshotOrigin;
  readonly image: Buffer;
  /** Save with owner-only permissions, replacing any file at `path` in one step. */
  save(path: string): void;
  /** Check that the program it names is downloaded with the files that made it. */
  check(): void;
}

export type SessionPhase = "open" | "in_turn" | "stopping" | "ended";

export interface ProcessStats {
  compiled: number;
  loaded: number;
  written: number;
  snapshotsMade: number;
  snapshotsRestored: number;
  sessionsOpen: number;
  toolThreadsRunning: number;
}

export interface CancelHandle {
  readonly isCancelled: boolean;
  cancel(): void;
}

export declare class StepMachine {
  cancelHandle(): CancelHandle;
  cancel(): void;
  setMaxHostRequestBytes(cap: number | null): void;
  stepSync(reply?: Record<string, unknown> | null): Record<string, unknown>;
  stepAsync(reply?: Record<string, unknown> | null): Promise<Record<string, unknown>>;
  close(): void;
  [Symbol.dispose](): void;
}

/**
 * A program kept alive across turns. `Checkpoint` is what `checkpoint()` returns: a `Snapshot` for
 * a session opened by a program's name, the raw image for one opened from a module's bytes.
 */
export declare class Session<Checkpoint extends Snapshot | Buffer = Snapshot> {
  /** The program's name as the session was opened with it; `null` for a module's bytes. */
  readonly program: string | null;
  readonly phase: SessionPhase;
  readonly endedReason: string | null;
  readonly shutdownOutcome: "clean" | "skipped" | "trapped" | null;
  run(code: string, options?: TurnOptions): TurnResult;
  runAsync(code: string, options?: TurnOptions): Promise<TurnResult>;
  checkpoint(): Checkpoint;
  close(): void;
  [Symbol.dispose](): void;
}

export declare class Engine {
  constructor(options?: EngineOptions);
  startWasm(wasmBytes: Buffer | Uint8Array, options?: RunOptions): { machine: StepMachine; mountTable: Map<number, unknown> };
  runWasm(wasmBytes: Buffer | Uint8Array, options?: RunOptions): RunResult;
  runWasmAsync(wasmBytes: Buffer | Uint8Array, options?: RunOptions): Promise<RunResult>;
  startProgram(
    name: string,
    args?: string[],
    options?: ProgramRunOptions
  ): { machine: StepMachine; mountTable: Map<number, unknown> };
  run(name: string, args?: string[], options?: ProgramRunOptions): RunResult;
  runAsync(name: string, args?: string[], options?: ProgramRunOptions): Promise<RunResult>;
  /** Open a session of a downloaded catalogue program by name or alias; it never downloads. */
  openSession(program: string, options?: ProgramSessionOptions): Session<Snapshot>;
  openSession(wasmBytes: Buffer | Uint8Array, options?: RunOptions): Session<Buffer>;
  checkSnapshot(snapshot: Snapshot): void;
  packages(program: string): Package[];
  stats(): ProcessStats;
  close(): void;
  [Symbol.dispose](): void;
}

export declare function runWasm(wasmBytes: Buffer | Uint8Array, options?: RunOptions): RunResult;
export declare function runWasmAsync(wasmBytes: Buffer | Uint8Array, options?: RunOptions): Promise<RunResult>;
/** Open a session of a downloaded catalogue program by name or alias; it never downloads. */
export declare function openSession(program: string, options?: ProgramSessionOptions): Session<Snapshot>;
export declare function openSession(wasmBytes: Buffer | Uint8Array, options?: RunOptions): Session<Buffer>;
/** Fetch each named catalogue program once, checking every file against its pin. */
export declare function download(names: string[]): Promise<DownloadedFile[]>;
/** Run a downloaded catalogue program by name or alias; it never downloads. */
export declare function run(name: string, args?: string[], options?: ProgramRunOptions): RunResult;
/** Run a downloaded catalogue program by name or alias off the JavaScript thread. */
export declare function runAsync(
  name: string,
  args?: string[],
  options?: ProgramRunOptions
): Promise<RunResult>;
/** Every catalogue program, by tier and then name. */
export declare function catalog(): Program[];
/** The manual of any name the catalogue answers to, or `null`. */
export declare function manual(name: string): string | null;
/** The packages a program carries, read without starting it. Only Python has a listing. */
export declare function packages(program: string): Package[];
export declare function stats(): ProcessStats;
export declare function setWarningHandler(handler?: ((category: string, message: string) => void) | null): void;
export declare function resetStatsForTest(): void;

declare const defaultExport: {
  Engine: typeof Engine;
  StepMachine: typeof StepMachine;
  Session: typeof Session;
  Snapshot: typeof Snapshot;
  Mount: typeof Mount;
  HandleMount: typeof HandleMount;
  ERROR_CODES: typeof ERROR_CODES;
  runWasm: typeof runWasm;
  runWasmAsync: typeof runWasmAsync;
  openSession: typeof openSession;
  download: typeof download;
  run: typeof run;
  runAsync: typeof runAsync;
  catalog: typeof catalog;
  manual: typeof manual;
  packages: typeof packages;
  stats: typeof stats;
  setWarningHandler: typeof setWarningHandler;
  resetStatsForTest: typeof resetStatsForTest;
};
export default defaultExport;
