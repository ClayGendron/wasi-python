# Review of 236 — The Python binding names the front door alone

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** round one, the uncommitted tree over `75c8eeb` on `wasiverse-build` (`git diff HEAD`, 16 files, and the untracked specification), against specification 236, `AGENTS.md`, this folder's README and H6 of `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`. Round two, `2f812d5`, the whole change with round one's fixes, the head I sign.
- **Run:** none. This work lands by direct commit to `wasiverse-build`, with no pull request, CI run or news file (the owner's rulings in `../decisions.md`, 2026-12-16 and 2026-12-14). No run dispatched, no `gh`.
- **Box:** 25 minutes; exceeded for the probes.
- **Re-ran:** (EXECUTED, one worker, Rust 1.100.0) `tests_wasiverse/test_crate_layers.py` → 6 passed; `cargo test -p wasiverse --test reader_surface` → 6 passed; `cargo test -p wasiverse --lib engine_kind` → 3 passed; `tests/lint` → 14 passed; `test_rust_page.py` and `test_front_pages.py` → 34 passed, 2 skipped; `cargo tree -p wasiverse-py --depth 1` → `pyo3` and `wasiverse` alone; `cargo tree -e features` on this tree and on a copy of `75c8eeb` (its three manifests checked equal to `git show HEAD:`) → the same 147 crates with the same features, but for `wasiverse` (`[download]` → `[cache,cranelift,download,os-fs,pooling]`) and `wasiverse-core` (loses only the name `default`); every `wasmtime*` line equal. Two probes of my own against the installed wheel (below). (READ) the builder's logs: `cargo-test-236.log` 259 passed, 0 failed, 3 ignored; `after-236-no-addon.log` 779 passed, 324 skipped; `doc-236.log` one warning, in `program.rs`, which this change does not touch; the builder's probe, 57 cases, `before.txt` and `after.txt` byte-identical (I diffed them). Round two, on `2f812d5`, the tree clean but for this file: `test_session_multi_turn_async_quit_checkpoint_and_reaper` → 1 passed; `cargo check -p wasiverse-py` → clean; read each fix in `git show 2f812d5`.

Labels: EXECUTED, I ran it; READ, I read it; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. The layer check passes with no entry for the Python binding — met (EXECUTED). No `.rs` file or `Cargo.toml` under `crates/wasiverse-py` names a lower crate in either spelling, in code or comment (EXECUTED grep). The check's other entry is unchanged; the deletion is the list shrinking as built. "Seen failing first" is the author's word (INFERRED: true by construction, the list held these files).
2. `cargo tree -p wasiverse-py --depth 1` — met (EXECUTED).
3. The table of engine errors — met; the table is below (READ every arm; EXECUTED where marked).
4. `tests_wasiverse` counts and `public_api.txt` — met (READ the log; EXECUTED `git diff --quiet` on `public_api.txt`).
5. Conformance through four hosts — the builder's word (READ its report; not re-run).
6. A provider in `wasiverse` names alone — met (EXECUTED). It names `wasiverse::FileStat` and nine more, so it cannot compile without the re-exports (INFERRED).
7. Formatters, linters, tests — met by the logs (READ); clippy and fmt not re-run.

**Criterion 3's table.** `Error::from` sends only these engine variants to `Error::Engine`, and nothing else in the crate builds an `EngineError` (READ: `error.rs:393` is the one constructor). For each, before is `core_err_to_py` at `75c8eeb`, after is `error_to_py`'s engine arm.

| engine variant | before | after |
|---|---|---|
| `Io(e)` | `OSError(e)` | `OSError(detail)`, which is `e`; `EXECUTED` through a snapshot save |
| `EngineConfig(s)` | `ValueError(s)` | `ValueError(detail)`, which is `s` |
| `PoolExhausted` | `NativePoolExhausted(its Display)` | the same, since `Error`'s Display is the engine's |
| `ForkAfterEngine`, `DisallowedImport`, `MissingExport`, `ProtocolViolation`, `UnverifiedModule`, `Manifest`, `WasiSetup`, `Wasmtime` | `RuntimeError(its Display)` | the same; `Wasmtime` `EXECUTED` (junk module) |

`SessionEnded`, `SnapshotMismatch`, `SnapshotFailed`, `InvalidGrant`, `InvalidCwd` and `Artifact` never become `Error::Engine`, and their front-door arms are unchanged. A snapshot's `load`, `save` and `check` can meet only `SnapshotMismatch`, `InvalidGrant` and `Io` (READ: `snapshot.rs`, `grants.rs:250-320`, the platform file helpers return `io::Result`). All three keep type and words, because `snapshot_file_error` keeps a grant's bare reason and `refused` keeps a mismatch's (EXECUTED in the builder's probe). An `Artifact` or a `SnapshotFailed` there would now be worded differently, but neither can arise (READ). The working-directory check meets only `InvalidCwd`, whose Display is its bare message, so `ValueError(message)` is unchanged (READ; EXECUTED in the probe).

**The download** (READ, EXECUTED). Refusals keep their order. The expansion of "all" refuses nothing, so moving it after the front door is built cannot reorder a failure. `door.catalog()` sorts by `(tier, name)`, as `programs_by_tier()` did. Building the store from a `Catalogue` is the same manifest moved through a newtype. The embedded case parses the same text as `CatalogManifest::embedded()`. My probe used a catalogue of `zed` (tier 1), `abc` (tier 2) and `mid` (tier 1) and an empty folder. `["all"]` and `["all", "zed", "all"]` each asked for `mid.wasm` first, and `["abc", "all"]` asked for `abc.wasm` first.

**Process state** (READ, EXECUTED). `adjust_tool_threads` is the deleted code with the positive path's cast written as `unsigned_abs`. EXECUTED: `+2` gave 2, `-5` gave 0, `-(2**63)` gave 0 and `+1` gave 1. `reset_stats_for_test` zeroes all seven counters. `on_warning(None)` clears the sink. A world-writable cache folder reached Python as three `RuntimeWarning`s, `[cache] ignoring untrusted module cache …`. No committed check held that bridge before this change, and none holds it now.

**Features** (EXECUTED). The binding gets the same engine as before, and no `wasiverse` code is gated on the four features it now names (READ: no `cfg(feature)` in `crates/wasiverse/src` but `cli` and `download`). `toml` is the workspace's `0.8`, already linked through the manifest crate.

**Public surface** (READ). The ten re-exports are exactly the types that `FsRequest`'s and `FsReply`'s fields need, plus `DirEntry` through `DirPage`. `MountId` and `FsHandle` are aliases of integers. `EngineErrorKind` is `#[non_exhaustive]`, and the only exhaustive match on it is inside the crate. `into_core` has no caller anywhere in the tree outside `context/`. `detail` is `pub(crate)`.

**Structure.** No `unsafe`, `tokio`, `pyo3` in the engine, or new global. `adjust_tool_threads` and `on_warning` write process state the engine already owns. Not structural, as the Kind line says.

**Writing rules** (EXECUTED scan of added lines, `tests/lint`). No code file names a specification, finding or `context/` path. The Rust page's two sentences have no colon, no em dash and no list that needs the serial comma.

Could not check: Windows, macOS, the manylinux wheel, the TypeScript type-check, the old wheel (the "before" column is READ from `75c8eeb` and the builder's probe), and an engine `EngineConfig` or `PoolExhausted` reached from Python.

## Findings, most severe first

1. **Low: no committed Python check holds the two new engine arms** (`crates/wasiverse-py/src/front.rs:66-77`). They are new code, and they keep the old words only because `detail` strips the prefix. Only the uncommitted probe shows this end to end. Failure: an edit to `detail` that returns `to_string()` for `Io` would give `OSError('I/O error: File name too long …')`, and every committed check would stay green. The Rust unit tests hold `detail`, but not the binding's use of it. Fix text: a check in `tests_wasiverse` that saves a snapshot to `tmp_path / ("n" * 300)`, expects `OSError`, and asserts its message does not start with `I/O error`. EXECUTED: the case raises `OSError('File name too long (os error 36)')` today.
2. **Low: Decision 4 says `Wasiverse::on_cache_warning` "is used where it is enough"** (`../specifications/236-the-python-binding-names-the-front-door-alone.md:23`). It is used nowhere in the binding, because Python forwards every category (READ). Fix text: "`Wasiverse::on_cache_warning` passes on the cache's warnings alone, and Python forwards every category, so the binding uses `internal::on_warning`."
3. **Low: `internal` grows, and H6's own table says it should shrink** (`crates/wasiverse/src/internal.rs:24-145`). The memo's table, line 420, says `internal` "shrinks to nothing once H6 is done". This change adds thirteen items to it, and the binding now names `wasiverse::internal::` nineteen times. The layer check counts only crate names, so it cannot see this. The trade is reasonable, since the engine's process state has no public home yet. But the specification does not say it departs from the memo. Fix text, under Decision 4: "This grows `wasiverse::internal`, where H6's table would shrink it. Moving the counters, the warning hook and the catalogue's text onto the public surface is left for a later part."
4. **Low: three comments say a little more than the code does.** `crates/wasiverse/tests/reader_surface.rs:7` says "every kind of reply made", but the provider never makes `Written` or `LinkTarget`; fix text: "each kind of reply a read-only mount makes". `crates/wasiverse-py/src/front.rs:66` says "three kinds" and names two; fix text: add "and a full pool is `NativePoolExhausted` with the engine's message". `crates/wasiverse/src/internal.rs:137` says "a later call replaces it", but `Wasiverse::on_cache_warning` replaces it too (READ: `front_door.rs:195`); fix text: "a later call, or a call of `Wasiverse::on_cache_warning`, replaces it".
5. **Low: the owner's ruling sits under the heading of 235** (`../decisions.md:952`). It is filed under "Thin Python, its first part: limits", and it is about the second part. Fix text: put "## Thin Python, its second part: the binding names the front door alone (2026-12-18)" before it. This touches only `context/`.

## Constitution checks
- §4 constraints. §4.1 holds, with no upstream source touched. §4.9 holds, since the new Rust tests count and compare. §4.14: this review committed and pushed nothing. No guest, artifact set or build recipe changes, so no pre-build review is owed.
- §7 never-do list: none tripped. No judge data was weakened; the layer list shrank as built.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Finding 1 — fixed in `2f812d5`: `test_session_multi_turn_async_quit_checkpoint_and_reaper` saves to a 300-character name, expects `OSError`, and holds that the message has "os error" and does not start with "I/O error"; criterion 5 names it. Confirmed EXECUTED (1 passed) and READ: the save goes through `snapshot_file_error` to the engine's `Io` arm, so a `detail` that kept the prefix turns it red. The `Config` and pool arms rest on the Rust unit tests, as before.
2. Finding 2 — fixed in `2f812d5` by the fix text (Decision 4). Confirmed READ.
3. Finding 3 — answered in writing in `2f812d5`, under Decision 4. Confirmed READ.
4. Finding 4 — fixed in `2f812d5`: the three comments, comment lines only. Confirmed READ.
5. Finding 5 — fixed in `2f812d5`: the ruling has its own heading. Confirmed READ.
6. A note on the commit, not a finding of the code: `2f812d5`'s trailer is `Co-Authored-By: Claude Fable 5.2`. AGENTS.md asks that it name the model that wrote the commit. If that model is not Fable 5.2, the trailer is rewritten before the push, while the commit is unpushed, and this verdict stands for the same tree.

## Verdict
Lands on `2f812d5`: every engine error keeps its Python type and words on every path the binding can reach, the binding's features and dependencies are as the specification says, and the five Lows are fixed or answered and confirmed.
