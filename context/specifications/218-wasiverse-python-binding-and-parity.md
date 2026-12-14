# 218: Wasiverse Python binding and full parity with wasi-python

- **Status:** landed on `wasiverse-build`, 2026-12-14
- **Owner:** Clay Gendron
- **Kind:** **structural**, Python binding
- **Depends on:** Specification 217 (`crates/wasiverse-core`, `crates/wasiverse-wasi-p1`, `crates/wasiverse-manifest`)
- **Research it stands on:** `context/research/2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md`, `context/research/2026-12-13-what-wasiverse-must-carry-from-wasi-python.md`, `context/research/2026-12-11-wasiverse-architecture-plan.md`

## Decisions

1. **Zero-dependency `cp311-abi3` PyO3 wheel beside `src/wasi_python`.** Add `crates/wasiverse-py` (`pyo3 = "0.24"`, `abi3-py311`, `py.allow_threads(...)`, with `extension-module = ["pyo3/extension-module"]` as an explicit feature enabled by `python/pyproject.toml`'s `maturin` build backend so `cargo test --workspace` and `cargo clippy --workspace --all-targets` link cleanly without missing Python symbols and `maturin` packs all `python/wasiverse/` sources cleanly inside its project root) and pure-Python package `python/wasiverse/` carrying zero runtime Python dependencies (`dependencies = []`, empty `Requires-Dist`). `src/wasi_python/` and `tests/` remain untouched.
2. **Steppable sync and async execution for both one-shot calls and sessions.** One-shot `run()` and `run_async()` drive `wasiverse_core::step::StepMachine`; `Session.run()` and `Session.run_async()` drive `wasiverse_core::session::TurnStepMachine` (added to `wasiverse-core` in W1) so neither one-shot calls nor async session turns block any worker thread while awaiting async Python providers, tools, gates, or sleeps, and idle sessions still return `(Store, Instance)` and hold zero fiber stacks. Sessions instantiate on a `PoolConfig::on_demand()` engine so idle sessions never exhaust one-shot pooling slots.
3. **Single Python process-state owner (`python/wasiverse/_process.py`).** All Python-side mutable state (`defaults`, engine handles, session registry, active tool thread count, background reaper handle, warning sink bridge) lives in one `_Process` object in `python/wasiverse/_process.py` with documented lock order (`_process.lock -> core locks`), `os.register_at_fork(after_in_child=...)` state reset, `atexit` session close, lock-free `WarningSink` forwarding into `warnings.warn`, and `tool_threads_running` synced atomically into `wasiverse_core::process::process().stats.tool_threads_running`.
4. **Explicit `Session` lifecycle state machine and injectable-clock reaper.** `python/wasiverse/_session.py` implements an explicit `_SessionPhase` enum (`OPENING`, `OPEN`, `TURN`, `STOPPING`, `ENDED`) and transition table, plus an idle/lifetime reaper taking an injectable `clock` parameter on `_Process` so idle/lifetime tests assert exact counts with zero wall-clock sleeps.
5. **Retained grant guards, configurable door budget, and live output offsets.** `NativeStepMachine` and `NativeSession` own `Option<ActiveGrantGuard>` directly for their exact lifetime (never dropping a grant guard before the guest finishes). `Step::NeedsHost` carries `stdout_bytes_written` and `stderr_bytes_written` so `results=True`/`figures=True` populate `Display.stdout_at` and `Display.stderr_at` accurately. Raw `host=` calls default to `max_host_request_bytes = 1 MiB`; calls with `tools=` or `results=True` configure `max_host_request_bytes = max(tool_request_bytes, 16 MiB)` while enforcing pre-copy framing caps and recording `too_large` outcomes.
6. **Complete public surface, CLI name, env vars, and typed error mapping.** Expose `run`, `run_async`, `run_wasm`, `Completed`, `Defaults`, `defaults`, `set_defaults`, `Grant`, `Mount`, `HandleMount`, `FileProvider`, `WritableFileProvider`, `HandleFileProvider`, `Stat`, `Errno`, `FileRecord`, `FileFault`, `RefusedWrite`, `OutputChunk`, `OutputFeed`, `Display`, `Session`, `SessionEnded`, `Snapshot`, `SnapshotOrigin`, `SnapshotFailed`, `SnapshotMismatch`, `make_snapshot`, `make_package_snapshot`, `Artifacts`, `ArtifactsMissing`, `Package`, `artifacts`, `artifact_dir`, `packages`, `stats`, `DeterminismConfig`, and `wasiverse.tools` (`PROTOCOL = 1`, `Tool`, `ToolCall`, `ToolError`, `ToolDenied`, `ToolOutcome`, `ToolRecord`, `tool`, `stubs`). Multi-program dispatch takes `program: str = "python"` on `run`/`run_async`. Environment variables are `WASIVERSE_ARTIFACTS` and `WASIVERSE_CACHE` (falling back to `WASI_PYTHON_ARTIFACTS` when running the pinned Python set if unset). The Python CLI script entry point is named `wasiverse-py` (preserving `wasiverse` exclusively for the standalone Rust CLI in Specification 219). `CoreError` maps deterministically: `InvalidGrant -> ValueError`, `SnapshotMismatch -> SnapshotMismatch`, `SnapshotFailed -> SnapshotFailed`, `SessionEnded -> SessionEnded`, `Artifact -> ArtifactsMissing`, `DisallowedImport/MissingExport/PoolExhausted/ForkAfterEngine/ProtocolViolation/Wasmtime -> RuntimeError`. `FileProvider` exceptions are caught, recorded as `FileFault`, and mapped to `Errno.EIO`; `OutputChunk.cut` marks truncated output chunks.
7. **Cancellation and `asyncio.CancelledError` draining.** Passing `cancel: threading.Event` or pressing `Ctrl-C` triggers `CancelHandle::cancel()`. On `asyncio.CancelledError`, `run_async()` cancels the `CancelHandle`, awaits completion of the single in-flight executor slice so no background thread touches a dropped machine, drops the machine (releasing the pool slot), and re-raises `CancelledError`.
8. **Ported judge tree, closed parity map categories, and defined fuel tolerance.** `tests_wasiverse/` carries `public_api.txt` and `parity_map.toml` assigning every accepted entry in `context/progress/accepted.json` to one of four closed categories (`ported`, `legacy_runner_internal`, `upstream_release_tier`, `build_recipe_only`) with its target test or concise reason. Fuel parity between `wasiverse.run` and `wasi_python.run` on the same `python-snapshot.wasm` workload must agree within `2.0%` (accounting only for minor differences in owned WASI preview1 bootstrap glue).

## Intent

Build Milestone W2: the zero-dependency Python package backed by `wasiverse-core`, proving full feature parity with `wasi-python` 0.1.8 across one-shot sync/async calls, limits, grants, virtual mounts, tool protocol, streaming output, results/figures, sessions, snapshots/checkpoints, arbitrary `.wasm`, multi-program execution, stats, and CLI.

## Design

### Crate and package layout

- `crates/wasiverse-py/`: `Cargo.toml`, `src/{lib,convert,engine,step,session,snapshot}.rs` (`#![deny(unsafe_code)]`, PyO3 `abi3-py311` module `wasiverse._native` exposing `NativeEngine`, `NativeStepMachine`, `NativeSession`, `NativeTurnStepMachine`, `NativeSnapshot`, `native_stats`, `native_set_tool_threads_delta`, `native_set_warning_callback`).
- `python/`: `pyproject.toml` (`maturin` build backend targeting `../crates/wasiverse-py/Cargo.toml` with `python-source = "."` and empty runtime `dependencies`), `wasiverse/{__init__,_process,_types,_artifacts,_packages,_mounts,_runner,_session,_snapshot,_results,_tool_schema,_tool_host,tools,cli}.py`, `_native.pyi`, `py.typed`.

### Dependencies

| Package / Crate | Version | Features / Role | Reason | Licence (§4.12) |
|---|---|---|---|---|
| `pyo3` (Rust) | `0.24` | `abi3-py311`, optional `extension-module` | Stable-ABI Python 3.11+ native bindings without linking `libpython` in wheel | MIT OR Apache-2.0 |
| `wasiverse-core` (Rust) | path | default | Shared sandbox engine, step machine, sessions, snapshots, grant judge | Apache-2.0 |
| `wasiverse-manifest` (Rust) | path | default | Catalog metadata and SHA-256 helpers | Apache-2.0 |
| `wasiverse-wasi-p1` (Rust) | path | `os-fs` | WASI types, mounts, and determinism controls | Apache-2.0 |
| `maturin` (build-system) | `>=1.7,<2` | PEP 517 wheel build backend only (not a runtime dep) | Builds zero-dependency `cp311-abi3` wheel from `crates/wasiverse-py` | MIT OR Apache-2.0 |

## Scope

In scope: `crates/wasiverse-py`, `python/wasiverse/`, `tests_wasiverse/` (unit, hostile-guest, mounts, tools, output/results/figures, sessions, snapshots, arbitrary `.wasm`, multi-program dispatch, `public_api.txt`, `parity_map.toml`, fuel parity test, and extending `repo_hygiene.rs` to cover `python/wasiverse/` and `tests_wasiverse/`).

Out of scope: modifying `src/wasi_python/` or `tests/`, publishing wheels to PyPI, or freezing `wasi-python`.

## Acceptance criteria

1. `crates/wasiverse-py` builds a zero-dependency `cp311-abi3` wheel (`Requires-Dist` empty) and installs into `.venv`, while `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` pass cleanly.
2. `uv run pytest tests_wasiverse -q` passes every parity group against pinned v0.1.8 `python-snapshot.wasm` + `python-stdlib.zip` (with zero wall-clock sleep assertions): `run`, `run_async` (including async providers/tools and `CancelledError` draining), defaults/limits, `Grant`/`Mount`/`HandleMount`, `wasiverse.tools` (`PROTOCOL = 1`, `gate`, `stubs`, timeout/abandoned tracking), `on_output`/`OutputFeed`, `results=True`/`figures=True`, `Session` (`turn`, `run_async`, `quit`, `shutdown`, `checkpoint`, idle/lifetime via injectable clock), `Snapshot` (`make_snapshot`, `make_package_snapshot`, `save`, `load`, `check`), `stats()`, `run_wasm()`, and `wasiverse-py` CLI.
3. `tests_wasiverse/test_parity_map.py` passes, verifying every entry in `context/progress/accepted.json` maps to one of the four closed categories in `tests_wasiverse/parity_map.toml` and every public symbol matches `tests_wasiverse/public_api.txt`.
4. Fuel parity test confirms `wasiverse.run` and `wasi_python.run` agree on `fuel_used` within `2.0%` on the same `python-snapshot.wasm` workload.
5. `uv run ruff check python/wasiverse tests_wasiverse`, `uv run ruff format --check python/wasiverse tests_wasiverse`, `uv run mypy --strict python/wasiverse`, and `cargo test -p wasiverse-core --test repo_hygiene` pass with zero errors.

## Landing notes

Landed on `wasiverse-build` (2026-12-14) after pre-build structural review (`context/reviews/218-wasiverse-python-binding-and-parity-spec-2026-12-13.md`). Built zero-dependency `cp311-abi3` wheel (`crates/wasiverse-py` + `python/pyproject.toml` + `python/wasiverse/`), full parity suite and closed 2,484-check `parity_map.toml` (`tests_wasiverse/`, 31 passed including `<= 2.0%` fuel parity vs `wasi_python`), `ruff`/`mypy --strict`/`cargo clippy`/`cargo fmt`/`repo_hygiene`/`tests/lint` green with `src/`/`tests/`/`scripts/` untouched. Independent post-build review (`context/reviews/218-wasiverse-python-binding-and-parity-pr-2026-12-14.md`) passed Round 3 (`Lands`, all 8 structural rows `Strong`).
