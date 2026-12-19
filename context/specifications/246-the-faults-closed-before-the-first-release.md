# 246: The faults closed before the first release

- **Status:** drafted and built 2026-12-19, at the owner's request of that day to finish the code that should precede 0.1.0 (landing notes below).
- **Owner:** Clay Gendron
- **Kind:** small fixes in the engine, the front door, the three libraries, the command and the pages. Not structural: no new global state, no `unsafe`, no new dependency, no new platform branch, and no private wasmtime-py use. No guest, artifact set or build recipe changes.
- **Depends on:** 243, 244, 245.
- **Research it stands on:** `../research/2026-12-18-the-night-of-milestones-2-and-3.md`, section 5, "Known faults left in the code" (READ), and the gaps recorded in the landing notes of 244 and 245.

## Intent

The known faults that a first user would meet are closed before the version is cut. Each is small. Together they make the three libraries and the command say the same thing where they said different things.

## Decisions

1. A snapshot over a limit takes the front door's existing `Invalid`, not a new error. Every other size past its limit is `Invalid` already, and a new public name before the first release would need the owner's ruling.
2. The origin of a snapshot made from code is set where the snapshot is made, in the front door's session module, so Python's path is untouched.
3. A snapshot made from code on a program other than Python records no `code_fuel_used`. The front door does not read the turn's fuel there, and a wrong number is worse than none.
4. Python's `max_staged_bytes`, when named, is the bound outright, as in Rust and Node. When it is not named, the bound is what it was: the smaller of the memory limit and 64 MiB.
5. The Rust leg of the snapshot test builds its driver with `cargo build` inside the test, as the session conformance runner and the install helpers already do.
6. **The owner's rulings, 2026-12-19, after items 1 to 8 were pushed.** State failures take a new code named `INVALID_STATE` (asked with the alternatives `WRONG_STATE` and `NOT_READY`). The three disk failures (a mount's host folder or the root folder that cannot be opened) keep `INVALID`: the argument names a folder that cannot be used.

## Design

1. **A snapshot over a size limit is refused as a limit.** A snapshot whose memory is over the memory limit, a snapshot file whose header or declared memory is over what a load reads, was refused as `SnapshotMismatch`, the error for a snapshot of another program. It is now the engine's `SnapshotTooLarge`, which the front door answers as `Invalid` (`INVALID`), the kind every other size past its limit has. The words do not change. A declared size of zero, or one that is not a whole number of pages, is still a mismatch. A file whose first line is longer than a snapshot's is still "not a snapshot".
2. **A snapshot made from code says so for every program.** `make_snapshot` from code on a program other than Python runs the code as a session's first turn and keeps the session's memory. Its origin said `made_from: "session"` with no code. It now says `made_from: "code"` with the code and its SHA-256, as Python's does. `session.snapshot()` still says `"session"`.
3. **`snapshots_made` counts snapshots made.** The process's count rose on every snapshot rebuilt from its parts: a load, a check, a clone. It now rises once when a snapshot is made (a `make_snapshot` or a session's `snapshot()`), and never on a save, a load, a check or a clone.
4. **Node's `SessionEnded` carries its reason, and `ToolDenied` is a `ToolError`.** An error with the code `ERR_WASIVERSE_SESSION_ENDED` has `reason` (`"closed"`, `"quit"`, `"expired"`, and the rest), as Python's has. `ToolDenied` extends `ToolError`, as it does in Python, so one `catch` of `ToolError` sees both.
5. **The command takes `--root <folder>`.** `wasiverse run --root <folder>` gives the program a host folder as `/`, writable, as `root=` does in the three libraries.
6. **Python has the names the other two libraries have.** `Completed.displays_truncated` is its own field, and `"displays"` no longer appears in `truncated` (which names streams). `Mount.kind` says `"handles"` or `"paths"`. `max_staged_bytes` is an option of `run`, `run_async`, `Session`, `open_session`, `make_snapshot`, `run_wasm` and `run_wasm_async`, and a write that would stage more than it across the mounts fails with `EFBIG`.
7. **A Rust leg in the snapshot test across libraries.** A snapshot Python saved loads in Rust, and one Rust saved loads in Python, with the same fifteen origin fields. A small driver in `wasiverse-tools` is the Rust side.
8. **The pages say what the code does.** `run-or-session.md` said a turn's fuel limit works only in some sessions. A turn can set its own fuel limit in any session. The command's page and the sandbox page name `--root`.
9. **A call at the wrong moment has its own code.** A step before the last event was answered, an answer when nothing waits for one, an answer of the wrong kind, a step or a cancel of a call when no tool call waits, a step of a run that has ended, and a step or an answer when no turn is running were `Invalid` (`INVALID`), the code for a wrong argument. They are `Error::InvalidState`, code `INVALID_STATE`, in Rust, and `ERR_WASIVERSE_INVALID_STATE` in Node. Python raises `RuntimeError` for them, with no new class. The words do not change.

## Scope

In scope: the eight items above, their checks, and the pins they move. Out of scope, by name:

- `PROTOCOL` stays the code for a program that broke the protocol with its host. The engine's own out-of-turn refusals keep it; the front door refuses first, so a caller does not meet them.
- `python/wasiverse/cli.py` stays: the older product's checks run through it.

## Acceptance criteria

- `crates/wasiverse/tests/snapshot_faults.rs` holds items 1 to 3, and `crates/wasiverse-core/tests/crash_and_security.rs` the engine's side of item 1.
- `crates/wasiverse-node/test/node_bun.test.mjs` holds item 4 on Node and Bun.
- `crates/wasiverse/tests/command.rs` holds item 5.
- `tests_wasiverse/test_python_parity_names.py`, `tests_wasiverse/public_api.txt` and `tests_wasiverse/test_tools_results_output.py` hold item 6.
- `tests_wasiverse/test_snapshot_across_libraries.py` holds item 7, and runs in the conformance job.
- `crates/wasiverse/tests/session_life.rs` and `crates/wasiverse/tests/stepping.rs` hold item 9 in Rust (the kind, the code, and the words), and `crates/wasiverse-node/test/node_bun.test.mjs` on Node and Bun.
- The common gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, the minimum Rust version's check, `cargo test`, `tests_wasiverse`, the conformance cases through four libraries, the session cases, Node and Bun, `ruff`, `mypy --strict`, `tests/lint`, and the parity adapter's fast slice.

## Landing notes

Built 2026-12-19 in one pass above `4244d58c`: five Opus builders, each with its own files (the engine and front door's snapshot code, Node, the command and the pages, the Rust leg of the snapshot test, Python's names), worked in the main tree without building, and the orchestrator joined the parts, built once, and fixed what broke by hand.

- **What landed.** All eight items of the Design. The engine's `SnapshotTooLarge` and its `Invalid` at the front door, `Snapshot::made` at the two places that make a snapshot (`crates/wasiverse-core/src/session.rs`), the origin of a snapshot made from code set in `snapshot_after_a_turn` (`crates/wasiverse/src/session.rs`), Node's `reason` and `ToolDenied extends ToolError`, the command's `--root`, Python's `displays_truncated`, `Mount.kind` and `max_staged_bytes`, the driver `crates/wasiverse-tools/src/bin/snapshot_driver.rs`, and the pages.
- **Joined by hand.** The two `Snapshot::made` call sites and `restore_memory_image`'s own "exceeds the memory limit" (now `SnapshotTooLarge` too) were outside the snapshot builder's files. The origin fix moved from the front door's `make_snapshot` into `snapshot_after_a_turn`, so Python's path is not touched.
- **Pins that moved.** `crates/wasiverse/tests/reader_surface.rs` (a check over its limit is `INVALID`), `crates/wasiverse-core/tests/crash_and_security.rs` (the engine's kind), `tests_wasiverse/test_sessions_snapshots_wasm_cli.py` (a run and a session from a snapshot over the memory limit raise a plain `ValueError`, not `SnapshotMismatch`; the test is renamed), `tests_wasiverse/test_tools_results_output.py` (reads `displays_truncated`), `tests_wasiverse/public_api.txt` (eight lines), and `conformance/sessions.py` (the Python reader of a case's `cut` reads `displays_truncated`).
- **Judge change.** `tests_wasiverse/run_legacy_parity.py` adds `"displays"` back into `truncated` for the older product's checks, which read the old view. The floor is unchanged at 486.
- **Review.** `../reviews/246-the-faults-closed-before-the-first-release-pr-2026-12-19.md`, a fresh sub-agent, two readings. The first found three pins the change broke (the conformance reader, `reader_surface.rs`, the Python test above) and this file's missing sections; each was fixed and read again. Its two Lows are answered by Decisions 3 and 5. The second reading's verdict begins "Lands".
- **Gates, on the tree as committed.** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and the minimum Rust version's check pass. `cargo test --workspace --no-fail-fast`: 320 passed, 3 ignored. `tests_wasiverse`: 913 passed, 289 skipped, and one failure (a retired word in a new docstring of `python/wasiverse/_run.py`) fixed and rerun with the 17 tests the fixes touch. The snapshot test across libraries, with every leg required: 14 passed with the names test. Conformance: 35 cases identical across Rust, Python, Node, and Bun. Sessions: 20 case runs. Node and Bun: three files each. `ruff`, `ruff format --check`, `mypy --strict`, `tests/lint` 14 passed. The parity adapter's fast slice: 47 passed.
- **Not done.** The items of Scope. A snapshot made from code on a program other than Python records no `code_fuel_used` (Decision 3). JS, Perl and rg are not built on this machine, so their cases skip here and run where their programs exist.
- **Item 9, the same day, above `807dd11c`.** Built by the orchestrator after the owner's rulings (Decision 6). `Error::InvalidState` and `INVALID_STATE` in `crates/wasiverse/src/error.rs`, `invalid_state()` in `options.rs`, eight refusals in `drive.rs` and two in `session.rs` moved to it, Node's `ran_out` and its code in `lib/errors.cjs` and `index.d.ts`, the kind in both session drivers, and a row each in the Rust and Node pages. The one refusal left as `INVALID` in `drive.rs` names a value the caller passed. The three in `tools/bound.rs` (a function that panicked, a tool thread that could not start or ended without an answer) are neither kind and are untouched. The checks were changed with the code, not seen failing first: `session_life.rs` and `stepping.rs` now hold the kind and the code, and the Node test's two pins name the new code. The review's third reading begins "Lands"; its one Low, the list of codes in `Error::code`'s comment, is fixed.
- **Gates for item 9.** The whole check again on the tree as committed: `cargo fmt --check`, clippy, the minimum Rust version. `cargo test --workspace`: 320 passed, 3 ignored. `tests_wasiverse`: 914 passed, 289 skipped. Conformance 35 cases across four libraries, sessions 20 case runs, Node and Bun three files each, `ruff`, `ruff format --check`, `mypy --strict`, `tests/lint` 14 passed, and the parity adapter's fast slice 47 passed.
- **CI.** The run on the pushed head is named here once it is read.
