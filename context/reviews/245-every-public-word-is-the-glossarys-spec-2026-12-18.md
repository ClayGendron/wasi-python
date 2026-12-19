# Review of 245 — Every public word is the glossary's

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** the specification as drafted, against the code of `wasiverse-build` (read in the tree before other agents began editing; the facts the findings turn on were confirmed again at `a874fca1`)
- **Run:** none; a review of a specification before it is built
- **Re-ran:** nothing. Read only, by instruction. One read-only scan counted names in the fast slice's checks. Every claim is READ or INFERRED.
- **Box:** cut short by the orchestrator, at about 40 minutes. The rows the orchestrator deferred (`unlink` to `remove`, `--seed`/`--virtual-clock` to `--deterministic`, Part 4's sweep of words) are reviewed only where they touch the rest.

## Claims about today's code

1. Part 1, the origin's rows. READ: `crates/wasiverse-core/src/snapshot.rs:33-54` and `crates/wasiverse/src/snapshot.rs:14-45` hold `prelude`, `prelude_sha256`, `prelude_fuel`, `snapshot_bytes`, `image_sha256`, `snapshot_sha256`, `stdlib_zip_sha256`, `engine_version`, `kind`, `parent_sha256`, as the rows say. `kind` is `"checkpoint"` or `"prelude"` (core 78-86). The new names collide with no field of the origin (`program`, `home`, `sandbox_paths`, `env_names`, `made_at` stay). The engine's own `SnapshotProvenance` already says `binary_sha256` and `library_sha256` (core 60-72). Holds.
2. Part 1, what a run left. READ: `Completed.trapped` and `Completed.image_sha256` (`front_door.rs:79-90`), `OutputChunk.cut` (`options.rs:175`), `SnapshotFailed { output: Option<Box<SnapshotOutput>> }` with `trapped` (`error.rs:33-37`, 359-366), the reason `"trapped"` (`wasiverse-core/src/session.rs:448`, 482; `crates/wasiverse/src/session.rs:547`), `Session::ended()` (`session.rs:242`), Python `Session.ended` (`_session.py:396`), Node `endedReason` (`index.d.ts:477`). The command's line is `wasiverse: the program trapped ({reason})` (`cli/run.rs:557`). Holds. `SnapshotFailed.reason` also carries every stop reason, `"deadline"` among them, through `trapped_string()` (core `session.rs:1130-1132`, 1197-1199); Part 2's row does not list it (Finding 9).
3. Part 2, the limits. READ: Rust `memory_bytes`, `deadline`, `fuel_limit`, `output_bytes`, `max_host_request_bytes`, `host`, `max_tool_calls` (`options.rs:312-351`, 417-456, 537-584); `allow_host_door` on `RunOptions` only (338); `idle`, `lifetime`, `shutdown: Duration` (450-454); `turn_deadline()`, `snapshot_deadline()` (488, 495); turn builders `deadline`, `no_deadline`, `fuel_limit`, `no_fuel_limit`, `output_bytes`, `no_output_bytes` (553-584). Python and Node match `tests_wasiverse/public_api.txt` and `index.d.ts:222-305`. Nothing named `timeout` exists on `RunOptions`, `SessionOptions` or `TurnOptions`. `Tool::timeout()` and `ToolBuilder::timeout` (`tools/mod.rs:139`, 181), Python `tool(timeout_s=)` and Node `ToolSpec.timeoutMs` are on other types and other functions. No collision.
4. Part 2, the command. READ: the flags are `--memory-mib`, `--deadline-s`, `--fuel`, `--output-bytes`, `--grant-rw`, `--seed`, `--virtual-clock` (`cli/run.rs:36-56`, 157-221). None of `--max-memory-mib`, `--timeout-s`, `--max-fuel`, `--max-output-bytes`, `--grant-writable`, `--deterministic`, `--store`, `--catalog` exists in any subcommand. The flags in use are `--all`, `--allow-unattested-test-manifest`, `--base-url`, `--cache`, `--cache-dir`, `--compile`, `--cpu-profile`, `--cwd`, `--dir`, `--entrypoint`, `--env`, `--from`, `--grant`, `--json`, `--manifest`, `--max-*`, `--no-download`, `--out`, `--program(s)`, `--system-cache`, `--target`, `--wasm`. No collision. The rows name the new flags but not two of the old ones: `--fuel` and `--output-bytes` are the flags renamed (Finding 10).
5. Part 2, the host call and the rest. READ: `RawHost`, `RawHostFn` (`options.rs:197-200`), `Event::Raw`, `Answer::Raw` (`drive.rs:36`, 55), `MountProvider` (`options.rs:91`), `DeterminismConfig` (Rust 109, Python `_types.py:333`), `DeterminismOptions` (Node `index.d.ts:88`), `PROTOCOL` (Rust `tools/mod.rs:48`, Python `tools.PROTOCOL`, Node `index.d.ts:548`, 602), Python `Mount.provider` (`_types.py:180`), Node `PathSource` and `HandleSource` (`index.d.ts:131`, 143). None of `Determinism`, `OnHostCall`, `HostCall`, `FileProvider` (Node and Rust), `HandleFileProvider` (Node and Rust) or `PROTOCOL_VERSION` exists. Node's `ERROR_CODES.PROTOCOL` is a key of another object and stays. No collision.
6. Part 3. READ: `Catalogue` and `WasiverseOptions::catalogue` (`lib.rs:34`, `front_door.rs:111`). A type `Catalog` collides with nothing: the crate `wasiverse_catalog` is another path, and `program::catalog` and `Wasiverse::catalog()` are values. `catalog --json` keys per program are `name`, `tier`, `version`, `licence`, `exec_model`, `aliases`, `roles`, `download_bytes`, `unpacked_bytes`, `has_host_door`, `supports_sessions`, `supports_snapshots`, `description` (`cli/catalog.rs:102-120`), so `tools`, `sessions` and `snapshots` are free there. In the catalog file (`crates/wasiverse-manifest/artifacts.toml`, `ProgramEntry` at `wasiverse-manifest/src/lib.rs:93-120`) they are free too. `download --json`'s top key `downloaded` (`cli/download.rs:283`) is on another object than `Program`. `compile --json` says `guest_sha256` (`cli/compile.rs:165`). Holds.
7. The counters. READ: Rust `Stats { compiled, loaded, written, snapshots_made, snapshots_restored, sessions_open, tool_threads_running, tool_calls_left_running }` (`front_door.rs:157-177`). The command's `stats` lacks `tool_calls_left_running` (`cli/run.rs:533-541`), as Decision 8 says.
8. Python `HandleFileProvider` has no `remove` today; `WritableFileProvider.remove` is on another protocol (`_types.py:118-160`). (Row deferred.)

## Findings, most severe first

1. **High. Acceptance criterion 9 cannot be met, and the retired-names test must be scoped by name** (criterion 9; Part 4's retired-names table). Several old names stay as live names or words elsewhere, by design. `memory_bytes` is Part 1's new origin field and Part 2's old option. Node's `memoryBytes` is the same. `ended` is also `RunningCalls::ended()` (`tools/bound.rs:66`) and `Answer::Ended` (`drive.rs:73`). `output`, `host`, `kind`, `fuel`, `cut`, `loaded`, `written`, `idle`, `shutdown` and `installed` are words in kept names and kept prose. `unlink` is WASI's own `path_unlink_file`. The published lower crates keep `fuel_limit`, `deadline_s` and `guest_path` (`wasiverse_core::config::Defaults`, `HostGrant`). Failure: the builder reaches the end of the build with criterion 9 red and nothing but the test to change. **Fix:** each row of the retired-names table names its type, option set or JSON object, as the spec's own description says ("where it must not appear"). Criterion 9 becomes "the test of retired names passes", not a bare `grep`. Between Parts 1 and 2, `memory_bytes` means both a size and a limit. Say so, and let the Part 2 row match option sets only.

2. **High. `tool_threads_running` does not count calls in any library, so `tool_calls_running` is a new count, not a rename** (Decision 8; Part 3 row). READ: no code in `crates/wasiverse` or the Node binding raises it. The front door's tool threads (`tools/bound.rs:231`) and its inline calls (`bound.rs:207`) are never counted. Only Python counts, through `internal::adjust_tool_threads` (`crates/wasiverse/src/internal.rs:109`, `wasiverse-py/src/lib.rs:44`). Python counts one per gate call and one per tool call, each on its own `_Call` thread (`python/wasiverse/_door_tools.py:265-272`). It also counts one for each private event loop while the loop lives (`_door_tools.py:169`, 202), and a session keeps its loop across turns. So **an async tool's call is counted once, by its call thread**, plus the loop's +1 for as long as the session lives. The legacy check `test_an_async_tool_that_ignores_its_cancel_is_bounded` asserts `before + 5` for four calls for that reason (`tests/checks/test_v1_4_embedding.py:5284`; it is already excluded in `parity_map.toml:693`). Rust's own doc, "Python's and the front door's alike" (`front_door.rs:168`), is false. Failure: a renamed counter reads 0 for every Rust and Node call, and in Python reads 1 for an idle session. **Fix:** say that this row adds counting in `Bound::run` (both paths) and in Node, and drops Python's loop thread and gate calls from the count. Or defer the rename with the other three rows and keep `tool_threads_running`, with the doc corrected.

3. **Medium. Renaming the catalog's keys can silently turn every program's sessions, snapshots and tools off** (Part 3, the catalog-file row). READ: `has_host_door`, `supports_sessions` and `supports_snapshots` are `#[serde(default)]` with no `deny_unknown_fields` (`wasiverse-manifest/src/lib.rs:101-106`). The generator reads them with `prog.get(..., False)` (`release/generate_wasiverse_manifest.py:262-264`) from a second copy, `manifests/artifacts.toml`, that the Scope does not name. Failure: rename the file and miss the struct or the template, and every program reads `false` with no error. A caller's `--catalog` file with the old keys does the same (Decision 2). **Fix:** make the three fields required, or deny unknown keys. Name `manifests/artifacts.toml` and the generator's reads in Part 3. Add a check that `python` has `sessions`, `snapshots` and `tools` after a parse.

4. **Medium. Not reading `WASI_PYTHON_CACHE` in the engine drops a protection, not a name** (Decision 8; Part 3 row). READ: the engine reads it only to add the folder it names to the caches that no writable grant may reach (`wasiverse-core/src/platform/posix.rs:116`, `windows.rs:65`, through `all_computable_cache_dirs` in `grants.rs:65`, 301). Python reads it as its own cache when `WASIVERSE_CACHE` is unset (`python/wasiverse/_artifacts.py:22`, 33). Nothing else reads it. Without it, a wasiverse run may be granted write over a wasi_python cache at a custom path. The default `~/.cache/wasi_python` stays protected (posix 104-114), and wasi_python's own record says its refusal is the guard against a rewrite in place. The adapter is not affected: it sets `WASIVERSE_CACHE` first (`run_legacy_parity.py`, `run_pytest_on_wasiverse`). **Fix:** stop Python using it as a cache folder, and keep the engine's protection. Or ask the owner, since this weakens a guard.

5. **Medium. The adapter has no translation layer today, and Decision 9 assumes one** (Decision 9). READ: the shim binds `wasi_python.<name> = wasiverse.<name>` for all of `wasiverse.__all__` (`run_legacy_parity.py`, `install_wasi_python_shim`). `Session` is a subclass that only maps the constructor, and results are wasiverse's own objects. The adapter's guest driver passes `host`, `fuel`, `deadline_s`, `memory_bytes`, `output_bytes`, `max_host_request_bytes`, `allow_host_door` and `DeterminismConfig`, and reads the private glue's `"trapped"`. Translating "keyword arguments in, fields and classes out" takes:
   - a keyword map in `_legacy`, `Session.__init__`, a new `Session.run`/`run_async`, and `make_snapshot`;
   - a proxy for `Completed` (`trapped`, `image_sha256`), for `SnapshotOrigin` (`image_sha256`, `parent_sha256`, and the rest), for `ToolRecord.frames`, and for `SnapshotFailed.completed`;
   - an `ended` property, and the `stats()` keys (`loaded`, `snapshots_restored`, `tool_threads_running` are read at `test_v1_4_embedding.py:603-606`);
   - `ArtifactsMissing` bound to `NotDownloaded`;
   - `"timeout"` mapped back to `"deadline"` for stop reasons and ended reasons only, never for `ToolOutcome.outcome`, whose `"timeout"` both products share;
   - the same code in the subprocess shim package.

   It can be done, at about 150 to 250 lines. **Fix:** say the layer is new, put it in one place in the adapter, and list it as a judge change. Rough counts in the fast slice's 47 checks, by a scan of test bodies (helpers not counted): `trapped` 9, `ended` 6, `fuel=` 11, `host=` 5, `image_sha256` 2, `deadline_s` 2, `memory_bytes` 2, the value `"deadline"` 1, `output_bytes` 1, `max_tool_calls` 1, `idle_s`/`shutdown_s` 1, `provider=` 0 (checks write `Mount(provider, path)` by position), `DeterminismConfig` 0, `NotInstalled` 0. Across all of `tests/checks/`: `.trapped` 135 lines in 15 files, `fuel=` 103 lines, `host=` 64 lines, `deadline_s` 47 lines.

6. **Medium. Places the Scope does not reach, which break only in the release.**
   - `guests/verify_all.py` (Stage 1, `wasiverse-release.yml:298`, 304) calls the Python library with `.trapped` and `DeterminismConfig`: 85 matching lines in it and `guests/_verify_oracles.py`. It also passes `argv=`, which `run_wasm` does not take, so it may already be stale (INFERRED).
   - `wasiverse-release.yml` passes `--dir` at 1944, 1945, 2641 and 2642, sets `WASIVERSE_ARTIFACTS` at 1959, 1976, 2037 and 2049, and reads `stats["loaded"]` at 1951, 1969 and 2649.
   - `release/android_emulator_check.sh:16` sets `WASIVERSE_ARTIFACTS`.
   - `crates/wasiverse-tools` (the conformance drivers) has `--manifest`.

   **Fix:** list these in Part 3's Scope. Add a test that reads the workflow for the old names.

7. **Medium. Names the tables miss.**
   - The conformance cases use `guest_path` 12 times, `host_door` 3 times, `seed_hex`, `virtual_clock` and `trapped_non_null` (`conformance/cases.json`). `sessions.json` uses `"guest"`/`"host"` grant keys and `"cut"`. The fixtures are named `host_door.wat` and `tool_frames.wat`.
   - The catalog file key `guest_role` and its field (`wasiverse-manifest/src/lib.rs:79`, `release/generate_wasiverse_manifest.py:290`).
   - `PrepareStep::Guest`, which is hidden but reached through `Error::Prepare` (`error.rs:212`).
   - The parameters of the public `Snapshot::check(program, snapshot_sha256, stdlib_zip_sha256, memory_limit)` (`crates/wasiverse/src/snapshot.rs:116-127`).
   - The hidden flag `--allow-unattested-test-manifest`.
   - Package metadata: crates.io keywords `"catalogue"` (`wasiverse-catalog`, `wasiverse-manifest` `Cargo.toml:12`), "Pinned guest catalog manifest" (`wasiverse-manifest/Cargo.toml:14`), and "runtime" in Node's `package.json:4`.

   **Fix:** add rows, or list each under Decision 7 with its reason.

8. **Low. Part 4's claim about manual pins is false.** The generator copies `manual_sha256` from the template and computes nothing (`generate_wasiverse_manifest.py:270`). The manuals are compiled into the crate (`wasiverse-manifest/manuals/`), so no program is built. **Fix:** "the builder writes each manual's new SHA-256 into both catalog files".

9. **Low.** Part 2's `"deadline"` row should add `SnapshotFailed.reason` (claim 2). Part 1's Rust row keeps the type `SnapshotOutput` under a field named `completed`. Say whether it becomes `Completed` or stays, and why.

10. **Low.** Part 2's rows name `--max-fuel` and `--max-output-bytes` and not the flags they replace (`--fuel`, `--output-bytes`). Decision 8's `tool_calls_left_running` in `stats` names no part. Part 1 needs `test_glossary.py`, which Part 4 describes, so say that Part 1 creates it. `max_host_call_bytes` bounds the request alone (`options.rs:325-326`); its doc must say so.

11. **Low (deferred rows, for when they return).** `--seed S --virtual-clock` equals `deterministic(S)` exactly (`cli/run.rs:358-371` against `options.rs:132-143`, READ). `--seed` alone and `--virtual-clock` alone have no equivalent after the change, and `docs/wasiverse/cli.md:63` documents both. `FsRequest::Unlink`'s record name also comes from a literal `"unlink"` at `wasiverse-wasi-p1/src/syscalls/path.rs:709`, not from `method_name()` alone.

12. **Low. Part 4's test is not buildable as described for words retired in one sense** (Part 4, "Retired words"). A whole-word match on "call", "step", "module", "runtime", "source", "set", "host", "image" or "install" fires on the senses the glossary keeps: `image/png` (`index.d.ts:388`), the code `RUNTIME`, a program's `host` module, `Mount.source`, "tool call". Python's docs show re-exported Rust docs from `wasiverse-wasi-p1`, which say "guest" (`fs.rs:13`, 407), and a scan of `crates/wasiverse/src` misses them. **Fix:** match whole words only for words retired in every sense. Match the others by phrase. Deferred with Part 4.

## Constitution checks
- §4: no program's imports or exports, no artifact set, no recipe. Finding 4 weakens a grant guard and is the owner's to agree. §4.1 patches: none.
- Pins: `release/committed_pins.py` compares only file pins (`PIN_FIELDS`: role, asset name, SHA-256, sizes; line 31). **No pin or released file depends on `licence`, `has_host_door`, `supports_sessions` or `supports_snapshots`.** The released `artifacts.toml` is read only for those file pins (`wasiverse-release.yml:856-868`). The two committed catalog copies and the generator must change together (Finding 3).

## The owner's choices
The spec's three steps past the rulings: `lifetime` stays (agree). The catalog file's keys follow `catalog --json` (agree, with Finding 3's guard). `FsRequest::Unlink` becomes `Remove` (deferred). Finding 4 is a new question for the owner.

## The parts
Each part can land green in order once Finding 1 is fixed. Parts 1 and 2 both touch `memory_bytes` (Finding 1). Part 1 needs Part 4's test harness (Finding 10). The adapter's layer (Finding 5) grows in every part. In one pass, Findings 1 to 3 decide whether the build ends green.

## Disposition (filled in by the author)

The specification gained a section, "How it is built, revised 2026-12-18", the same day. The owner asked for the work inside an hour, so parts 1 to 3 are built as one pass.

1. Settled. One pass leaves no state between parts. Criterion 9 is the test of retired names, whose data file leaves out an old name that is also a new one or a kept word.
2. Settled by deferring the row. `tool_threads_running` keeps its name.
3. Written in. Both copies of the catalog file, the parser, the generator and the expected manifests change together, with a run that shows `python` keeps its three capabilities.
4. Taken. The engine keeps its read. Python alone stops using the variable.
5. Written in, and given to the agent that owns the adapter with the review's counts.
6. Written in. The three release-time files are in scope. `crates/wasiverse-tools`' `--manifest` is read by the Rust agent and renamed only if it names the catalog file.
7. Deferred, each named in the new section's table. `Snapshot::check`'s parameters change with the origin's fields.
8. Taken. Manual pins are written by hand.
9. Taken. `"deadline"` becomes `"timeout"` in a failed snapshot's reason. `SnapshotOutput` keeps its name.
10. Taken where it bears on the pass: the old flags are in the rename table, and the command's `stats` gains the count in the pass. `max_host_call_bytes`' doc sentence waits for the pass of words.
11. Deferred with their rows.
12. Deferred with part 4. The test of retired words needs a rule for each word.

The reviewer has not read these answers. The built change's review reads the specification as revised.

## Verdict
Do not build yet: Findings 1 and 2 must be settled in the text first, by scoping criterion 9 and the retired-names rows, and by deferring or redefining `tool_calls_running`. Findings 3 to 7 are written in before Part 3.
