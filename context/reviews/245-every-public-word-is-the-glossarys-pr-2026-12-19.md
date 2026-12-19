# Review of 245 — Every public word is the glossary's

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** the uncommitted working tree against `7dabef93` on `wasiverse-build` (217 changed files, two new files, one rename `catalogue.rs` to `catalog.rs`)
- **Run:** none yet; no pull request. The local verification run `build/logs/verify-rename.out` is the evidence, read at 00:21 UTC
- **Re-ran:** `uv run --no-sync pytest tests_wasiverse/test_glossary.py -q -p no:cacheprovider` → 6 passed, exit 0. No cargo, maturin, Node, conformance or full pytest, by the brief: a verification run was in progress on this machine.

Box: 25 minutes, read in the order of risk the brief gave. The verification run had finished these steps when read, all OK: fmt, clippy, cargo-test (278 passed, 0 failed, 3 ignored), msrv, maturin, cli, pack, install, addon. The rest (`tests_wasiverse`, conformance, sessions, the Node and Bun test files, ruff, format, mypy, `tests/lint`) had not reported; their results are the author's to report in the landing notes.

## Acceptance criteria against evidence

1. Retired-name rows fail before and pass after — met in part: EXECUTED, the test passes on the tree (6 passed). That it fails on `7dabef93` is INFERRED from the old names it lists, which are in HEAD; not run.
2. `public_api.txt` and `index.d.ts` change by the names alone — met: READ. The signature lines in `tests_wasiverse/public_api.txt` change only by the renamed keywords and `SnapshotOrigin`'s fields; `index.d.ts` likewise.
3. No test removed, every changed test says the same — met: READ. Added and removed `def test_` and `testCase(` lines are 20 and 20, each a rename of `catalogue` to `catalog`; the Rust test functions removed are the same renames. The two Node unknown-option rows the brief names (`fuelLimit`, `deadlineMs`) are not in HEAD's list, so nothing was lost against HEAD; the list gains a `host` row. Page digest lists and pinned messages change by the new words only. The report that lists them is not written yet (Finding 3).
4. Conformance through four runtimes — not seen in this run; the earlier run on this tree gave 35 cases identical.
5. Adapter fast slice and parity floor — not seen. READ: the translation layer in `tests_wasiverse/run_legacy_parity.py` lives inside `_LEGACY_RUN_SOURCE`, runs only in the legacy subprocess, maps old keywords in and old field names out, and turns `"timeout"` back into `"deadline"` only for stops, session ends and snapshot reasons, not for a tool call's own outcome. It says what the old checks said.
6. Gates — partly EXECUTED by the verification run (Rust gates, builds); the Python and Node gates had not reported.
7. Retired-words test with reasons — met: EXECUTED and READ. `glossary_retired_names.txt` gives a reason for every left-out name.
8. Snapshot read across Python, Node and Rust — INFERRED, not evidenced: all three read and write the header through `wasiverse-core/src/snapshot.rs` (format 3), and the pyo3 glue (`convert.rs:353-364`), `_snapshot.py:30-41` and Node's `snapshots.rs:36-49` name the same fields. No test saves in one and loads in another (Finding 2).
9. `grep` finds no old name — met for the tables' names (EXECUTED through the glossary test). The deferred words remain, as the brief lists.

Risk 1, the two renames of `memory_bytes`. Every limit site moved to `max_memory_bytes` (Rust `options.rs` and its checks, pyo3 `front.rs` and `front_session.rs`, Python `_wasiverse.py` and `_validate.py`, Node `options.rs` and `index.cjs`, the command's `--max-memory-mib`, conformance `run_conformance.py` and the drivers), and every origin site moved to `memory_bytes`. I found no place where one took the other's meaning, except one method that is neither (Finding 1).

Risk 2, the header. `SnapshotOrigin` in core holds `program, code, code_sha256, code_fuel_used, memory_bytes, memory_sha256, home, sandbox_paths, env_names, wasm_sha256, library_sha256, wasiverse_version, made_at, made_from, parent_memory_sha256`, with `made_from` set to `session` or `code`; Python and Node read the same names (camelCase in Node).

Risk 3, agreement. `--catalog` and `--store` in `cli/run.rs`, `packages.rs`, `verify.rs`; `WASIVERSE_STORE` everywhere and `WASIVERSE_ARTIFACTS` gone; counters `loaded_from_cache`, `written_to_cache`, `snapshot_starts` in pyo3 and Node (`loadedFromCache` and kin); the reset in `process.rs:93-99` no longer zeroes `sessions_open` or `tool_threads_running`, and `test_wasm_run_async.py:195-196` asserts both reach zero. The 242 review's two Lows are fixed.

`.github/workflows/wasiverse-release.yml` (4b): comments say catalog, the command takes `--store` for `--dir`, the env var is `WASIVERSE_STORE`, and two asserts read `loaded_from_cache`. It changes no job's selection, refusal or token; its steps match the new command.

## Findings, most severe first

1. **Medium: the output buffer's public method took the snapshot's new word** (`crates/wasiverse-wasi-p1/src/output.rs:101`, callers `output.rs:143,151,159` and `state.rs:529,533`). `OutputBuffer::snapshot_bytes()` returned the captured standard output or error; the sweep renamed it `memory_bytes()`, which now reads as the snapshot's memory size. `OutputBuffer` is exported by the published crate `wasiverse-wasi-p1` (`lib.rs:26`), so the wrong name ships and a later fix is another breaking rename. Fix: rename it to `captured()` (or `bytes()`) at the definition and its five callers; no message or page changes.
2. **Low: criterion 8 has no test** (`tests_wasiverse/`, `crates/wasiverse-node/test/`). Nothing saves a format-3 snapshot in one library and loads it in another. Fix: in `test_session_programs.py`, save a snapshot from Python and load it through Node's `loadSnapshot` in a subprocess (or through the command), asserting `origin.memoryBytes` and `memorySha256`; or, if the owner accepts that one core serializer serves all three, say so in the landing notes as the evidence.
3. **Low: the landing notes still read "Not built"** (`context/specifications/245-every-public-word-is-the-glossarys.md`, "Landing notes"). Decision 10 and criterion 3 ask the report to list the changed tests and the judge changes. Fix: list the changed test files (the page digest lists, the pinned messages, the parity adapter's translation layer and its new `Mount`, `stats` and reason aliases), the left-outs of the retired-names test, and every deferral the brief names.
4. **Low: a tool refusal still says "deadline"** (`crates/wasiverse/src/tools/bound.rs:162`). The program and the model read "the run's deadline is too near to start it" while the stop reason is `timeout`. Fix: "the run's time limit is too near to start it", with its pinned test if any.
5. **Low: touched crate READMEs keep a colon-built sentence and no serial comma** (`crates/wasiverse-core/README.md`, "sessions and snapshots"; `crates/wasiverse-wasi-p1/README.md`). The lines were edited for "guest" and keep the style the wasiverse rules retire. Fix: "The engine of wasiverse. It runs WebAssembly programs in a sandbox on Wasmtime ... with grants, mounts, limits, sessions, and snapshots, ...", and the same for wasi-p1 and the catalog crate.

Noted, not this change's: `docs/wasiverse/run-or-session.md:136` says a turn's `max_fuel=` raises `ValueError` in a session opened without one, while `python.md:301` and `rust.md:310` say a turn may set it in any session. It predates the change; it wants its own fix.

On the deferrals: each is acceptable to defer. The ones a user meets first are the Rust messages that still say "guest" (`core/src/cwd.rs:39`, `grants.rs:215,264`, `cache.rs:459`, `wasi-p1/src/types.rs:475`, `syscalls/mem.rs:17`) and `#[error("deadline")]` in `core/src/step.rs:34`; they should be the next sweep, before a release names the glossary done.

## Constitution checks

- §4 constraints: no upstream patch, download or artifact touched. Code files name no specification, review, finding or `context/` path (grep of added lines, EXECUTED). Pages add no spec number or em dash in the lines read. The judge changes (parity adapter, digest lists, pinned messages) each keep their meaning under the new name.
- §7 never-do list: nothing tripped. Three earlier review files changed only by blank lines and list markers for the paragraph lint.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Finding 1 — fixed in the working tree: `OutputBuffer::captured()` at `output.rs:101` and its five callers.
2. Finding 2 — answered in writing: the landing notes say criterion 8 holds by construction and that the cross-library test is owed.
3. Finding 3 — fixed: the landing notes are written, with the Gates and CI lines left for the run in progress.
4. Finding 4 — fixed: `bound.rs:162` says "the run's timeout is too near to start it".
5. Finding 5 — fixed: the two crate READMEs open without a colon and with the serial comma.

## Second reading

Read at 00:23 UTC in the working tree, with no cargo, pytest or commit run by the reviewer. The author reports that `cargo check --workspace --all-targets` passes after the rename.

1. Finding 1, closed. `crates/wasiverse-wasi-p1/src/output.rs:101` defines `captured()`, and `output.rs:143,151,159` and `state.rs:529,533` call it. A grep finds no `.memory_bytes()` call left in `crates/`.
2. Finding 2, closed as answered. The landing notes say criterion 8 holds through the engine's one serializer and that a test saving in one library and loading in another is owed. That answer suffices for a Low.
3. Finding 3, closed, with one condition. The landing notes list what landed, the check written first, the judge changes, the deferrals, and the review. Their `Gates` and `CI` lines still read `GATES_LINE` and `CI_LINE`, and the author must fill them from the finished run before the commit.
4. Finding 4, closed. `crates/wasiverse/src/tools/bound.rs:162` now reads "the run's timeout is too near to start it", and no test pinned the old text.
5. Finding 5, closed. `crates/wasiverse-core/README.md` and `crates/wasiverse-wasi-p1/README.md` open with plain sentences and take the serial comma.

When read again, `build/logs/verify-rename.out` showed the same steps OK as at the first reading, up to addon. `tests_wasiverse`, conformance, sessions, the Node and Bun files, ruff, format, mypy, and `tests/lint` had not reported. Those results are the author's to report.

## Third reading

Read at 00:38 UTC. `build/logs/verify-rename.out`, a full run from the top on the final sources, reports every step OK except `ruff`. That includes `tests_wasiverse` with 882 passed and 289 skipped, conformance with 35 cases across Rust, Python, Node, and Bun, sessions with 16 runs, the six Node and Bun files, ruff format, mypy, `tests/lint` with 14 passed, and the adapter's fast slice with 47 passed. `ruff` refused one line over 100 columns at `tests_wasiverse/test_download_and_manifest.py:397`.

The wrapped line is sound. The string `"assert after['loaded_from_cache'] == before['loaded_from_cache'] + 1 == 1, "` is followed by `"(before, after); "`, and the two concatenate to the same probe text as before. The author reports that ruff check and ruff format pass and the file's 7 tests pass after the wrap. I did not rerun them.

Both conditions are met. The remaining steps are green, and the landing notes' Gates line is filled from this run and names the wrap and its rerun. The CI line names the push that will carry the run id, which is the most it can say before a push.

## Verdict

Lands.
