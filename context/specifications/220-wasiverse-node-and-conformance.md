# 220: Wasiverse Node and Bun binding and cross-host conformance suite

- **Status:** implemented, 2026-12-14
- **Owner:** Clay Gendron
- **Kind:** **structural**, Node/Bun binding and conformance
- **Depends on:** Specification 217 (`crates/wasiverse-core`), Specification 218 (`crates/wasiverse-py`)
- **Research it stands on:** `context/research/2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md`, `context/research/2026-12-11-wasiverse-architecture-plan.md`, `context/research/2026-12-11-wasiverse-ten-spike-validation.md`

## Decisions

1. **Zero-Tokio, zero-dependency NAPI-RS native addon (`crates/wasiverse-node`).** Build a Node-API v9 `cdylib` (`#![deny(unsafe_code)]`) using `napi = { version = "2", default-features = false, features = ["napi9", "serde-json"] }` (explicitly excluding `napi/async` so zero `tokio` enters the dependency graph), verified on both Node 22 and Bun 1.2, with zero runtime `dependencies` in `package.json`. Keep `crates/wasiverse-node` as an independent `cdylib` package (excluded from default workspace non-Node unit test linking so `cargo test --workspace` never fails on missing dynamic `napi_*` symbols, while `cargo clippy --manifest-path crates/wasiverse-node/Cargo.toml --lib -- -D warnings` gates it strictly).
2. **Dedicated bounded Rust worker pool + `Env::create_deferred` (`JsDeferred`).** All worker pool state, lifecycle hooks, and warning sinks live in one module (`crates/wasiverse-node/src/process.rs`). Async `step()` offloads CPU slices to a dedicated bounded Rust worker thread pool (`max_workers = num_cpus.clamp(2, 16)`, bounded queue `256`, worker threads detached/cleanly stopped via `napi_add_env_cleanup_hook` so `worker_threads` and normal Node/Bun processes exit cleanly with zero leaked handles) and settles JS promises via `Env::create_deferred` / `JsDeferred::resolve` (never `napi::Task`, bypassing Bun's 2-thread and Node's 4-thread libuv pools). Each `StepMachine` / `TurnStepMachine` holds an atomic `in_flight: AtomicBool` rejecting concurrent `step()` calls with `ERR_WASIVERSE_CONCURRENT_STEP`, plus explicit `close()` / `cancel()` / `[Symbol.dispose]()` releasing pool slots immediately.
3. **Steppable sessions on an on-demand engine.** `Session` drives `wasiverse_core::session::TurnStepMachine` (added in W1) on an on-demand `SandboxEngine` with an explicit `SessionPhase` lifecycle (`open`, `in_turn`, `stopping`, `ended`), supporting `run(code, opts)` (sync), `runAsync(code, opts)` (async with JS mounts/door), `checkpoint()`, `close()`, and `[Symbol.dispose]()`, holding zero fiber stacks while idle.
4. **Explicit JS/TS public contract, safe defaults, and typed error codes.** `RunOptions` enforces §4.15 safe defaults (`memoryBytes = 1 GiB`, `deadlineMs = 60_000`, `outputBytes = 16 MiB`, `fuelLimit = null`, `maxFileCalls = 10_000`, `maxOpenFiles = 1_024`, `maxHostRequestBytes = 1 MiB`, zero writable grants by default). Binary fields (`stdin`, `stdout`, `stderr`, door frames, `wasmBytes`) use `Buffer` / `Uint8Array`. `fuelUsed` is returned as a JS `number` (safe integer up to $2^{53}-1$, with `fuelLimit` accepting `number | bigint | null`) and `null` on epoch interrupts so `JSON.stringify` works cleanly. `AbortSignal` hooks directly to `CancelHandle::cancel()`. `runWasm` / `runWasmAsync` use `ArbitraryWasmCache` exclusively (never disk `.cwasm`). Host grants retain `ActiveGrantGuard` inside the active machine/session. JS `Mount` / `HandleMount` and `host` callbacks catch thrown JS errors, record `FileFault` / `DOOR_HOST_FAULT`, and never panic native code. Every `CoreError` maps to an `Error` carrying a stable `code` property (`ERR_WASIVERSE_INVALID_GRANT`, `ERR_WASIVERSE_DISALLOWED_IMPORT`, `ERR_WASIVERSE_POOL_EXHAUSTED`, `ERR_WASIVERSE_SESSION_ENDED`, `ERR_WASIVERSE_SNAPSHOT_MISMATCH`, `ERR_WASIVERSE_PROTOCOL`, `ERR_WASIVERSE_CONCURRENT_STEP`, `ERR_WASIVERSE_RUNTIME`). Warnings forward lock-free via an optional JS callback or `process.emitWarning`.
5. **Dual CJS/ESM package exports and platform loader.** `crates/wasiverse-node/package.json` defines `exports` for both CommonJS (`index.cjs`) and ESM (`index.mjs` using `createRequire`), ships `index.d.ts`, and loads the local `.node` binary with `optionalDependencies` fallback naming (`@wasiverse/native-<platform>-<arch>`).
6. **Four-host conformance suite (`conformance/`).** Fixtures live as `.wat` text sources compiled at runtime (zero tracked `.wasm` binaries). `conformance/cases.json` defines base64 binary I/O, args, env, determinism seed, fuel cap, mounts, door frames, and expected `exit_code`, `stdout_b64`, `stderr_b64`, `trapped`, and `fuel_used` (`null` on interrupt). `conformance/run_conformance.py` executes every case across Rust (`wasiverse-core`), Python (`wasiverse-py`), Node 22 (`wasiverse-node`), and Bun 1.2 (`wasiverse-node`), asserting exact parity across all fields including `fuel_used`.

## Intent

Build Milestone W4: the zero-Tokio, zero-dependency Node 22 and Bun 1.2 binding over `wasiverse-core` and the four-host conformance suite proving Rust, Python, Node, and Bun produce identical results and fuel counts.

## Design

### Crate and file layout

- `crates/wasiverse-node/`: `Cargo.toml`, `build.rs`, `src/lib.rs`, `src/process.rs`, `src/worker.rs`, `src/convert.rs`, `package.json`, `index.cjs`, `index.mjs`, `index.d.ts`, `test/node_bun.test.mjs`.
- `conformance/`: `cases.json`, `fixtures/*.wat`, `run_conformance.py`, plus a small Rust conformance runner binary or test harness.

### Dependencies

| Crate | Version | Features | Reason | Licence (§4.12) |
|---|---|---|---|---|
| `wasiverse-core` | path | default | Shared sandbox engine, step machine, sessions, grant judge | Apache-2.0 |
| `wasiverse-wasi-p1` | path | `os-fs` | WASI types, mounts, and determinism controls | Apache-2.0 |
| `wasiverse-manifest` | path | default | Catalog metadata and SHA-256 helpers | Apache-2.0 |
| `serde` | `1` | `derive` | Request/reply and options serialization | MIT OR Apache-2.0 |
| `serde_json` | `1` | default | Structured host request/reply marshaling | MIT OR Apache-2.0 |
| `napi` | `2` | `default-features = false`, `napi9`, `serde-json` | Zero-Tokio Node-API v9 bindings for Node 22 and Bun 1.2 | MIT |
| `napi-derive` | `2` | default | Proc macros for NAPI-RS exports | MIT |
| `napi-build` | `2` | default | Build script configuring Node-API linker flags | MIT |

## Scope

In scope: `crates/wasiverse-node` (built and verified on Node 22 and Bun 1.2), `conformance/` four-host parity suite, and extending `repo_hygiene.rs` to scan `conformance/`, `.mjs`, `.cjs`, and `.d.ts`.

Out of scope: publishing to npm or cross-compiling macOS/Windows `.node` binaries locally.

## Acceptance criteria

1. `cargo tree --manifest-path crates/wasiverse-node/Cargo.toml --edges no-dev` contains zero `tokio` and zero `wasmtime-wasi`; `cargo clippy --manifest-path crates/wasiverse-node/Cargo.toml --lib -- -D warnings` and `cargo fmt --check` pass cleanly.
2. `crates/wasiverse-node` builds `wasiverse.node` and passes `test/node_bun.test.mjs` under BOTH `node` (v22) and `bun` (v1.2), proving: `>= 8` concurrent suspended `runWasmAsync` calls complete without libuv deadlock, clean child-process exit with zero lingering handles, 1-slot crash/cancel reuse, `AbortSignal` cancellation, JS virtual mounts, Host Door callbacks, deterministic replay, `Session` turns, `index.d.ts` runtime export parity, and zero wall-clock sleep assertions.
3. `conformance/run_conformance.py` passes across all four hosts (Rust, Python, Node 22, Bun 1.2), asserting byte-identical `exit_code`, `stdout`, `stderr`, `trapped`, and exact `fuel_used` on every case.
4. `crates/wasiverse-node/package.json` declares zero runtime `dependencies`, `uv run ruff check conformance/`, and `cargo test -p wasiverse-core --test repo_hygiene` pass with zero errors.

## Landing notes

Landed on `wasiverse-build` on 2026-12-14 after Round 2 independent structural review (`context/reviews/220-wasiverse-node-and-conformance-pr-2026-12-14.md`, verdict `Lands`, R1–R8 all Strong). Verified: `cargo tree --manifest-path crates/wasiverse-node/Cargo.toml --edges no-dev` has 0 `tokio`, 0 `wasmtime-wasi`, and 0 `pyo3`; `cargo clippy` and `cargo fmt --check` pass cleanly; `node 22.23.5` and `bun 1.2.14` each pass 9/9 tests in `crates/wasiverse-node/test/node_bun.test.mjs` (including 12-way suspended barrier, clean child exit, 1-slot trap/fuel/abort recovery, writable `Mount` `At`/`commit`/`Badf`/`EFBIG`, explicit `null` limit overrides, `Session` streaming/checkpoint/error abort, `StepMachine` `[Symbol.dispose]` + `ERR_WASIVERSE_CONCURRENT_STEP`, and `Engine.close()`); `conformance/run_conformance.py` passes 10/10 `.wat` cases identically across Rust, Python, Node 22, and Bun 1.2 including exact `fuel_used` (`null` on cancel); `python/wasiverse/_runner.py` isolated non-Python `env` and extracted `_wasm_run.py` (56/56 `tests_wasiverse` passed, `mypy --strict` and `ruff` clean); and `repo_hygiene` plus `tests/lint` pass with legacy `wasi-python` paths untouched.
