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
    | "ERR_WASIVERSE_UNKNOWN_PROGRAM";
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
export type ProgramRunOptions = Omit<RunOptions, "args" | "entrypoint">;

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

export declare class Session {
  readonly phase: SessionPhase;
  readonly endedReason: string | null;
  readonly shutdownOutcome: "clean" | "skipped" | "trapped" | null;
  run(code: string, options?: TurnOptions): TurnResult;
  runAsync(code: string, options?: TurnOptions): Promise<TurnResult>;
  checkpoint(): Buffer;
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
  openSession(wasmBytes: Buffer | Uint8Array, options?: RunOptions): Session;
  stats(): ProcessStats;
  close(): void;
  [Symbol.dispose](): void;
}

export declare function runWasm(wasmBytes: Buffer | Uint8Array, options?: RunOptions): RunResult;
export declare function runWasmAsync(wasmBytes: Buffer | Uint8Array, options?: RunOptions): Promise<RunResult>;
export declare function openSession(wasmBytes: Buffer | Uint8Array, options?: RunOptions): Session;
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
export declare function stats(): ProcessStats;
export declare function setWarningHandler(handler?: ((category: string, message: string) => void) | null): void;
export declare function resetStatsForTest(): void;

declare const defaultExport: {
  Engine: typeof Engine;
  StepMachine: typeof StepMachine;
  Session: typeof Session;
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
  stats: typeof stats;
  setWarningHandler: typeof setWarningHandler;
  resetStatsForTest: typeof resetStatsForTest;
};
export default defaultExport;
