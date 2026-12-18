# A structural review of wasiverse before 0.1.0

- **Status:** a review, 2026-12-18, of `wasiverse-build` at commit `417f4882`, the commit that deleted the old Python driver. It is not the release's structural review, which is written on the commit before the version bump (`context/reviews/README.md`).
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), a fresh sub-agent of the session of 2026-12-17 to 18 that built milestone 2; it wrote none of the code. Its report is below, word for word.
- **Stands on:** [the design of wasiverse](2026-12-17-milestone-2-the-design-of-wasiverse.md) and [the architecture of wasiverse before 0.1.0](2026-12-17-the-architecture-of-wasiverse-before-0-1-0.md).
- **What happened next:** the findings were split among three builders the same night. `context/decisions.md` and the session's morning account say which were closed.

Labels: each finding carries **EXECUTED**, **READ**, or **INFERRED**, as the reviewer defines them in its first section.

## The reviewer's report


Everything was read from git at commit 417f4882. I changed no file, made no commit, dispatched no run and called no outside service. Three fresh sub-agents shared the reading: the Python layer, the Node layer with both bindings, and the rubric plus the wasi-python entanglement. Each holding below that they reported and that I relied on, I re-read myself in the code. One of their claims was wrong and is corrected below.

Labels:
- **EXECUTED** means a command we ran: `git show`, `git grep`, line counts, `cargo tree --offline`, and a length script on an archive copy. No build was made and no test was run.
- **READ** means code that was read.
- **INFERRED** means concluded from reading, without running anything.

The time ran from 02:20 to 02:30 Eastern, by the machine's clock.

---

## HIGH: should not ship in 0.1.0 as it is

**H1. `make_snapshot`'s default deadline is decided in two places, and they disagree.** (READ)
- Python sets 600 s: `python/wasiverse/_snapshot.py:26` `DEADLINE_S = 600.0`, which is also in the public signature in `tests_wasiverse/public_api.txt`.
- Rust uses `SessionOptions::default()`, so 60 s.
  - `crates/wasiverse/src/session.rs:432` calls `lower_session`, and `:131` sets `default_deadline: opts.deadline`.
  - The 60 comes from `wasiverse-core/src/config.rs:18`.
- Node sends 60000 ms explicitly: `crates/wasiverse-node/index.cjs:26,121`.
- `context/decisions.md` says "600 second deadline by default in every library, decided in the front door". That is not true at this commit.
- **Why it matters:** the same call times out ten times sooner in Rust and Node than in Python.
- **Fix:** give `make_snapshot` its own default in the front door (a constant, or its own options type), and delete Python's constant.

**H2. Determinism presets and defaults are written in five places, and they disagree.** (READ)
- Rust:
  - `DeterminismConfig::default()` has every field false, including `advance_on_poll_sleep` (`crates/wasiverse/src/options.rs:107`).
  - `deterministic()` sets `canonicalize_nans: true` (`options.rs:131-142`).
- Python:
  - The dataclass default is `advance_on_poll_sleep=True` (`_types.py:359`).
  - `deterministic()` sets `canonicalize_nans=False` (`_types.py:378-386`).
  - The binding also defaults `advance_on_poll_sleep` to true (`crates/wasiverse-py/src/front.rs:594`).
  - `_run.py:105-116` sends every field, so Python's values win.
- Node, `crates/wasiverse-node/src/options.rs:218-243`:
  - Any determinism object turns on `sort_readdir` and `normalize_filestat`.
  - It leaves NaNs alone.
  - `virtualClock` hard-codes `advance_on_poll_sleep=true` and the 2026-01-01 start.
- The command has a fourth preset: `crates/wasiverse/src/cli/run.rs:344-354`, which canonicalizes NaNs.
- **Why it matters:** the same options give a different run in each library, and repeatable runs are the point of this feature.
- **Fix:** one default and one preset, in Rust. Bindings convert field by field and nothing more. Node's `seedHex` and `virtualClock` shape should match the others.

**H3. The Rust crate's public surface hands out lower crates' types, so it will have to break.** (READ)
- `wasiverse::Catalogue` is `wasiverse_manifest::CatalogManifest`.
  - Re-exported at `front_door.rs:30` and in `lib.rs`.
  - It is reachable through `WasiverseOptions.catalogue`.
  - Through it, `ProgramEntry.tier`, `exec_model`, `has_host_door`, `ArtifactFile.guest_role` and `local_path` become public. These are the fields design memo §2.3 removes.
- `Error::Store(wasiverse_catalog::CatalogError)` (`error.rs:51`) holds a type that `wasiverse` does not export.
- `Snapshot` and `SnapshotOrigin` are core's own types (`lib.rs:48`).
  - `save`, `load`, `check`, `from_raw` and `load_with_max_bytes` are all public and return core's `CoreError`.
  - The decision log accepts this for `save`/`load` "for after the release", but after the release it is a breaking change.
- `pub mod listing` exposes `listing::packages(&ArtifactStore, ..)` and `check_listed(&CatalogManifest, ..)` (`listing.rs:40,150`).
- These are re-exported with no `#[non_exhaustive]`, so a later new field or new file operation is a break:
  - `FsRequest`, `FsReply`, `FsError` and `FileRecord` (wasi-p1)
  - `VerifiedFile` (catalog)
  - `SnapshotOrigin` (public fields)
- **Fix:**
  - Make `Catalogue` an opaque front-door type with `from_toml` / `from_file`.
  - Make `listing` private.
  - Have `Error::Store` wrap an opaque store error.
  - Mark every re-exported struct and enum `#[non_exhaustive]`, or give it a front-door newtype.
  - Wrap `Snapshot`'s errors now.

**H4. The snapshot file format and the snapshot's origin carry wasi-python's name and retired words in every library.** (READ)
- `wasiverse-core/src/snapshot.rs:20`: `SNAPSHOT_MAGIC = b"wasi-python snapshot\n"`.
- Field `wasi_python` holds wasiverse-core's own version (`:49,102`).
- `image_bytes`, `image_sha256` and `guest_paths` are public:
  - Python: `public_api.txt`, under `SnapshotOrigin`.
  - Node: `index.d.ts:380-387`, which adds `wasiPython`.
  - Node also exposes `Snapshot.image` (`index.d.ts:409`) and `Completed.imageSha256` (`:339`).
- **Why it matters:** saved files outlive releases. After 0.1.0, renaming these needs a reader for the old form forever.
- **Fix, now:**
  - A new magic that still reads the old one.
  - `serde(rename)` so the on-disk keys can stay while the public names change (for example `engine_version`, `memory_bytes`, `sandbox_paths`).
  - The owner names `image_sha256`, as already planned.

**H5. The Python layer still makes most decisions itself. It is larger than the front door it sits on: 9,256 lines against 8,112.** (EXECUTED counts, READ code.) None of the following is in the in-flight list.
- **Defaults are decided twice.**
  - `crates/wasiverse-py/src/front.rs:496` (`run_options`, 84 lines) builds `RunOptions` without `::default()`.
  - Python fills in every default itself (`_types.py:27-38`, `_validate.py:472-487`, `_session.py:114-133`).
  - So the front door's defaults never apply on the Python path. The values agree today.
- **Turn limits are merged in Python** (`_session.py:484-502`, `front_session.rs:88-92`), so the front door's "None means the session's" rule (`options.rs:482-488`) is never used.
- **Python reads the catalogue TOML itself** (`_artifacts.py:326-347`) and refuses unknown names before the front door does, with different words:
  - Python: "unknown program 'x'; known programs: …" (`_artifacts.py:361-363`)
  - Rust: "unknown program 'x'; the catalogue holds …" (`error.rs:190`)
- **Download lives in the pyo3 binding:** `crates/wasiverse-py/src/lib.rs:120-263`, one function of 141 lines.
  - It has its own empty-list `ValueError`, where Rust gives `UnknownProgram{""}`.
  - Its own default-store message says "pass store=", where Rust says "pass --dir".
  - It expands "all" and comma lists itself.
  - Python still defaults to `programs="python"` (`_download.py:30`, `_wasiverse.py:60`). The decision log says Python now requires the names.
- **Python has a second session state machine and a reaper** (`_session.py:46-64,331-357`, `_process.py:165`). Its idle and lifetime reasons agree with core's.
  - Correction to a sub-agent: it said the turn deadline is cut to the remaining lifetime only in Python. Core does the same cut at `wasiverse-core/src/session.rs:660-665`. The two agree; it is a duplicate, not a disagreement.
- **Validation is copied, and the wording has drifted.**
  - Mount paths: `_validate.py` against `lower.rs:66,75`.
  - The reserved `/usr/local/lib` (`_validate.py:38,292-297` against `program.rs:441`).
  - `gate=`/`tools=` (`_validate.py:420-445` against `options.rs:544-567`).
  - `import_path`: Python counts `root` as a server, Rust does not; Rust also refuses control characters (`_validate.py:166-229` against `lower.rs:331-416`).
- **Behaviour only Python has:**
  - `run_wasm` with no arguments passes `["guest.wasm"]` as the argument list (`_wasm_run.py:125`). Rust passes the list as given.
  - A refused display adds `"displays"` to `truncated` (`_run.py:186`). Rust keeps a separate `displays_truncated`.
- **Why it matters:** design memo stage 2.2 says the Python code each feature replaces "is deleted in the same change". It was not.
- **Fix:** Python sends only what the caller set and leaves the rest unset. Defaults, the turn merge, validation, the catalogue and download all come from the front door.

**H6. The bindings and the command are not clients of the front door.** This is a layer violation against memo §3.1, which says the Python binding "depends on `wasiverse`, not on the engine". (EXECUTED grep, READ)
- **The Python binding** depends on all five crates (`crates/wasiverse-py/Cargo.toml`).
  - It reaches into core, catalog, manifest and wasi-p1 from `lib.rs`, `front.rs`, `front_session.rs`, `convert.rs` and `snapshot.rs`.
  - It keeps three error maps (`front.rs:43-90`, `convert.rs:21-46`, `lib.rs:94-104`).
  - It calls `wasiverse_core::cwd::check_cwd` itself (`lib.rs:277`).
- **The Node binding** depends on core only for `set_warning_sink` (`src/process.rs:215`).
- **The command** goes past the public surface 38 times. Only `cli/output.rs` stays on it.
  - Store resolution is written again: `cli/args.rs:46` against `store.rs:12`.
  - Download is written three times in all: `cli/download.rs`, `Wasiverse::download` (`front_door.rs:326`) and the Python binding's.
  - It has its own determinism preset and its own "no guest binary" message (`run.rs:457`).
- **Missing guard:** no check holds the rule. `tests_wasiverse/test_crate_layers.py` checks only network clients.
- **Fix:**
  1. Give the front door what they reach for:
     - `download` with a folder, a mirror and a CPU profile
     - the default store and cache folders
     - a warning hook
     - `Error::code()` with structured fields
     - a catalogue read from a file
  2. Delete the copies.
  3. Add a test that the bindings' `Cargo.toml` names `wasiverse` alone and that `src/cli` imports only `wasiverse::`.

---

## MEDIUM

**M1. Errors are turned into codes in each binding, partly by string surgery.** (READ)
- Rust has no `Error::code()`.
- Node keeps one map (`crates/wasiverse-node/src/convert.rs:20-43`) and puts the snapshot details in the message as base64 JSON (`:44-56`). It reads them back as `err.reason` and `err.completed`, which `index.d.ts` does not declare.
- Python:
  - Takes the "the session has ended: " prefix off by string (`_process.py:245-268`).
  - Reads a failed snapshot's reason back out of the message text (`_process.py:217-242`).
  - Turns `Prepare{Verify, Guest, Load}` into `NativeArtifactsMissing`.
- **Fix:** a stable code and structured fields in the front door. Both bindings then read those.

**M2. The tool plan in flight is not enough.** (READ)
- `Answer::Ended` (`drive.rs:67-76`) is a public seam that exists "to keep its own words".
- Python uses it, so Python decides each gate and tool outcome itself. It also caps and encodes results (`_tool_host.py:274-335`), so Rust's result cap (`tools/host.rs:475-485`) never runs for Python.
- Python vets schemas first (`tools.py:382`), so Python's wording wins.
- The timeout rule disagrees: Python refuses NaN, inf and ≤ 0 (`tools.py:539-551`); Rust refuses only zero (`tools/mod.rs:236`).
- Node never uses `Answer::Ended`.
- **Fix:** add three things to the plan: remove `Answer::Ended` (or hide it), remove Python's schema vetting, and remove Python's result encoding.

**M3. Responsibilities are smeared inside the front door.** (READ) The modules as built:

| Module | Lines | What it owns |
|---|---|---|
| `front_door.rs` | 671 | `Wasiverse`, `Completed`/`Program`/`Stats`, download, run and wasm start, and `Started`, which lowers a run's options |
| `options.rs` | 574 | The caller's option types, defaults read from core, the tool checks |
| `lower.rs` | 480 | Lowering grants, mounts and the root; `PythonOptions` (import-path checks, the `-c` start code, the flags) |
| `program.rs` | 639 | Resolve, verify and load a program; the entry point; Python's and Perl's libraries; snapshot checks; the catalogue listing |
| `drive.rs` | 683 | `Event`/`Answer`/`Next`, `HostSide`, `Run` |
| `session.rs` | 511 | `Session`, and `make_snapshot` |

What sits in the wrong place:
- `Started::new` (`front_door.rs`) is lowering, and belongs in `lower.rs`.
- The stepping loop is written twice: `Run::step` (`drive.rs:588-633`) and `Session::step` (`session.rs:323-385`).
- The pre-copy cap rule is written twice: `Started::new` and `Session::start`.
- Python-only logic is spread over four files: `lower.rs`, `program.rs:421-523`, `results.rs`, and the `entry.name != "python"` branch at `session.rs:448`.
- `make_snapshot` is split between `front_door.rs` and `session.rs`.
- `Program` is defined in `front_door.rs`, but built in `program.rs:80`.
- The header of `program.rs` is stale. It cites `prepare` and `drive`, which do not exist, and says the Node binding shares the file.

**M4. Node's `session.close()` during `runAsync` leaves the session open.** (READ)
- `crates/wasiverse-node/src/lib.rs:532-541` only cancels when a step is in flight.
- The JS `Session.close` (`index.cjs:551`) never closes it again afterwards.
- Rust's `close` ends the turn and the session (`session.rs:414`).

**M5. The public names for mount sources differ in every library.** (READ) The adapter stays per library for this release, but these names are promises:
- Python: `FileProvider`, `WritableFileProvider`, `HandleFileProvider`, `Stat`, and `Mount(provider=)`.
- Node: `MemorySource`, `PathSource`, `HandleSource`, `PathStat`, `PathListEntry`, and `Mount.source` / `Mount.kind`.
- Rust: `MountSource` and `MountProvider`.
- Memo §2.3 dropped "HandleMount", yet Python's `HandleFileProvider` remains.

**M6. Retired words in public names and in messages.** These are beyond `image_sha256`. (EXECUTED grep, READ)
- **Rust messages:**
  - `error.rs:264` and `program.rs:356` "has no guest binary"; the public variant `PrepareStep::Guest` is at `error.rs:162`.
  - `program.rs:441` "guest path … is reserved".
  - `store.rs:15` "set $WASIVERSE_ARTIFACTS or pass --dir": the command's flag, in the library's text.
  - `store.rs:48` "no guest wasm digest in manifest".
  - `results.rs:108` "needs the runner's door".
  - `tools/host.rs:232` "the door admitted".
  - `tools/schema.rs:252,323` ("guest").
- **Public Rust names and docs:**
  - The `RunOptions.allow_host_door` field (`options.rs:331`), which Python also exposes as `allow_host_door=`.
  - The `wasiverse::tools` module doc, "host door" (`tools/mod.rs:3`).
  - The environment variable `$WASIVERSE_ARTIFACTS`, named in the docs of `Wasiverse::new` and `WasiverseOptions`.
- **Python:**
  - Docstrings of `SnapshotFailed` ("checkpoint"), `Display` and `DeterminismConfig` ("guest").
  - Many in `tools.py` ("guest", "door").
  - Error text at `tools.py:423` and `_tool_schema.py:73,187,240`.
  - Binding names `NativeDoorSession`, `NativeArtifactsMissing` and `native_default_artifacts_dir`.
- **Node:** the `host` option's doc, "The raw host door" (`index.d.ts:226`); `worker.rs:4-5`.
- **The command:** `"has_host_door"` and `"guest_sha256"` in its JSON output (`cli/catalog.rs:115`, `cli/compile.rs:166`); "guest trapped" (`cli/run.rs:563`); the grant spec `<host_dir>:<guest_path>` (`cli/run.rs:112`).

**M7. Size rules are not held for Rust or JS.** (EXECUTED length script)
- 31 Rust functions are over 80 lines. Nothing measures Rust or JS.
  - The 80-line rule is `tests/harness/scan.py:3619` for `src/`, and `tests_wasiverse/test_parity_map.py:263` for `python/wasiverse`.
  - The 1500-line module ceiling is `tests/checks/test_rules.py:171` and `test_parity_map.py:257`. No module breaks it.
- Front door:
  - `tools/host.rs:254` `envelope`, 110 lines
  - `drive.rs:346` `on_request`, 103
  - `lower.rs:331` `check_import_path`, 86
- Python binding: `lib.rs:123` (141 lines), `front.rs:496` (84).
- Core:
  - `session.rs:1026` `prepare_snapshot` (238)
  - `step.rs:709` `start` (235)
  - `session.rs:621` `start_turn_step` (199)
  - nine more
- wasi-p1: ten.
- catalog: `store.rs:190` (109).
- Node: `lib/mounts.cjs:311` and `:223` (91 and 87).
- Core declares `#![deny(unsafe_code)]`, not `forbid`, at `lib.rs:1`. No test pins the unsafe seam.
  - Every `unsafe` today is inside the seam: `cache.rs:187` and `platform/`.
- Platform branches outside a platform module:
  - wasi-p1 `os_fs.rs`, about 20 places, in effect a second platform seam.
  - The host triple is chosen twice: core `lib.rs:444-458` and manifest `lib.rs:394-434`.
  - `bin/wasiverse.cjs:17`.

**M8. Test seams ship in the product.** (READ)
- `native_reset_stats_for_test`, registered with no cfg gate (`crates/wasiverse-py/src/lib.rs:282,319`).
- Node's `Symbol.for("wasiverse.testCatalog")` held in module state (`index.cjs:24,32,753-759`).
- `WASIVERSE_NATIVE_ADDON` loads code from any path the environment names (`index.cjs:37`).
- The public `Wasiverse::allow_unattested_test_manifest` (`front_door.rs:291`).
- Python's `catalogue_override` runs on the production path (`_artifacts.py:395-428`; part of the store-search removal in flight).

**M9. Dead code.** (EXECUTED grep; the stub list I checked myself)
- `_native.pyi` declares seven classes that `lib.rs` no longer registers: `NativeStepMachine`, `NativeTurnFinished`, `NativeTurnStepMachine`, `NativeSession` (with `checkpoint`), `NativeEngine`, `NativeCancelHandle`, `NativePreModule`.
- About 25 functions in `_artifacts.py` that nothing calls (`_found_and_checked`, `_resolve_session_file`, `_verified`, `_host_features`, …), or that only tests call (`artifact_dir`, `artifacts`, `default_run_files`, `entrypoint_for`, and `_types.Artifacts`).
- Also unused:
  - `_validate._import_path_protected_dirs` and `_local_flag`
  - `DeterminismConfig.to_native_dict`
  - `_snapshot.PACKAGE_LINE`
  - `tools._KINDS`
- About 400 lines of a second frame host in `_tool_host.py`, plus `_tool_schema._Validator`.
- `python/wasiverse/cli.py` (331 lines): no script entry; only tests reach it.
- Native methods never called: `NativeWasiverse.manual`, `.store_root`, `NativeRun.is_cancelled`, `NativeDoorSession.is_cancelled`.
- Node:
  - `NativeWasiverse.store_dir` is unused.
  - `PathMountAdapter` is exported and never imported.
  - `index.d.ts:50-51` has a stray comment from the removed `CONCURRENT_STEP`.
  - `Error::ToolError` and `ToolDenied` are never built in `crates/wasiverse/src`; Node's codes for them come only from its own JS classes.
- Tests that still lean on the old shapes:
  - `run_legacy_parity.py` uses `artifacts`, `Artifacts`, `front_call` and the star-shims.
  - `manual_examples.py:226-245` builds its own run from `default_run_files`.
  - `test_catalog_and_manuals.py:160-176` counts calls to `_digest`, which no run path calls any more, so the check proves nothing (INFERRED).
  - About a dozen test files import private modules where the public surface would do: `test_audit_regressions`, `test_runner_and_limits`, `test_download_and_manifest`, `test_first_run`, `test_session_programs`, and others.

**M10. Smaller behaviour gaps.**
- `Wasiverse.run_wasm` and `run_wasm_async` in Python call the module functions, so they ignore the instance's `cache_dir` (`_wasiverse.py`; INFERRED).
- Node answers "step after the end" with code `PROTOCOL` (`lib.rs:320,383`). Rust gives `Invalid` "the run has ended" (`drive.rs:590`).
- Node clamps `fuelUsed` at 2^53-1 (`convert.rs:200-203`).

---

## LOW

- **`context/decisions.md` records four things as done that are not done at this commit** (READ). Fix the record, or the code:
  - `store` named one way: Rust still has `WasiverseOptions.store_dir` (`front_door.rs:121`) and Node `storeDir` (`index.d.ts:62`).
  - `onOutput` in Node: Node still has `onStdout`/`onStderr` (`index.cjs:116-117`).
  - Python's `download` requires program names: it still defaults to `"python"`.
  - The 600 s `make_snapshot` deadline everywhere (H1).
- `serde_json` is a non-optional dependency of the library, but only `src/cli` uses it.
- Public values that are strings where an enum would be firmer:
  - `Completed.trapped`
  - `Session::shutdown_outcome() -> &'static str`
  - `ToolOutcome.outcome` and `op`
  - `SessionEnded{reason: String}`
- Python's empty-`packages` message ("pass packages=True") differs from Rust's ("pass None") (`listing.rs:118`).
- `tools.py:100` `_MAKING` is a module-level `ContextVar`. The check looks only for `threading.*`, so it does not see it.
- "Front door" itself appears in public doc comments in Rust, `index.d.ts:59,414`, and Python module docs. Decide whether it is a public word.

---

## Tables

### Lines per layer
Non-test source, EXECUTED.

| Layer | Lines |
|---|---|
| `wasiverse-wasi-p1/src` | 9,959 |
| `wasiverse-core/src` | 7,833 |
| `wasiverse-catalog/src` + `wasiverse-manifest/src` | 914 + 652 |
| `wasiverse/src`, library | 8,112 |
| `wasiverse/src/cli` | 1,898 |
| `wasiverse-py/src` | 1,888 |
| `python/wasiverse` | 9,256 |
| `wasiverse-node/src` | 1,792 |
| Node JS (`index.cjs`, `lib`, `index.d.ts`, `index.mjs`, `bin`) | 2,243 |
| `wasiverse-tools/src` | 1,139 |

### The Python layer

| File | Lines | What it is for | What it decides |
|---|---|---|---|
| `__init__.py` | 94 | Re-exports | — |
| `__main__.py` | 56 | Runs the native command | — |
| `_artifacts.py` | 677 | Catalogue, cache folder, manual | Parses the catalogue TOML; unknown-program text; the `WASI_PYTHON_*` fallbacks; ~25 dead functions |
| `_door_tools.py` | 231 | Tool descriptors, the record | Runs gate and tool; outcome words (in flight) |
| `_download.py` | 75 | `download` | Default `"python"`, comma lists, "all", reads `$WASIVERSE_ARTIFACTS` |
| `_drive.py` | 242 | The event loop over `NativeRun` | Ctrl-C and cancel bridge |
| `_mounts.py` | 1170 | Mount adapter (stays) | Staging = min(memory, 4 GiB); the file record |
| `_native.pyi` | 206 | Stub | 7 stale classes |
| `_packages.py` | 52 | `packages` | — |
| `_process.py` | 292 | Process state | Pooling by memory (in flight); reaper; error translation by string |
| `_run.py` | 427 | Run options and `Completed` | Python-only refusals; `"displays"` in `truncated` |
| `_runner.py` | 126 | `run`, `run_async`, `stats` | — |
| `_session.py` | 865 | `Session` | Its own phase machine, idle and lifetime, turn-limit merge |
| `_snapshot.py` | 230 | `Snapshot`, `make_snapshot` | 600 s deadline, 16 MiB code cap |
| `_tool_exec.py` | 554 | Tool threads | Caps (in flight) |
| `_tool_host.py` | 894 | Gate and tool work | Outcomes, result cap and encoding; ~400 dead lines |
| `_tool_schema.py` | 787 | Schema vetting | Wording that differs from Rust; a dead validator |
| `_types.py` | 481 | Types, defaults, exceptions | Every default; the determinism defaults |
| `_validate.py` | 526 | Argument checks | Grant, mount, env and import-path rules |
| `_wasiverse.py` | 111 | The `Wasiverse` class | `run_wasm` ignores the instance |
| `_wasm_run.py` | 246 | `run_wasm` | The `"guest.wasm"` default argument |
| `cli.py` | 331 | A second command | Dead in the product |
| `tools.py` | 789 | `tool`, `Tool`, `stubs` | Timeout rule, name rules |

### The Node layer

| File | Lines | What it is for | What it decides |
|---|---|---|---|
| `index.cjs` | 759 | Options, event answers, classes | Deadline 60000 and the +2 ms margin; the gate timeout answers "cancelled" (in flight); the test-catalogue symbol |
| `lib/errors.cjs` | 148 | Error codes, errno map | Decodes the snapshot details from the message |
| `lib/tools.cjs` | 140 | `Tool`, `tool()`, wire form | Timeout check |
| `lib/mounts.cjs` | 448 | Mount adapter (stays) | 64 MiB staging |
| `lib/platform.cjs` | 147 | Native package lookup | — |
| `bin/wasiverse.cjs` | 61 | Command launcher | A platform branch |
| `index.d.ts` | 510 | Types | — |
| `src/options.rs` | 376 | Option conversion | The determinism preset (H2); memory-mount staging |
| `src/lib.rs` | 543 | Native classes | `close` during a step (M4); `PROTOCOL` codes |
| `src/convert.rs` | 203 | Error map | Every code |
| `src/events.rs` | 198 | Events and answers | — |
| `src/process.rs` | 234 | Node state | Warning hook through core |
| `src/worker.rs` | 164 | Worker threads | — |
| `src/snapshots.rs` | 74 | Snapshot | — |

### Names that differ across the libraries
Python / Node / Rust.

| Concept | Python | Node | Rust |
|---|---|---|---|
| Store option | `store` | `storeDir` | `store_dir` (in flight) |
| Compile cache | `cache_dir` (False turns it off) | `cacheDir` + `disableCache` | `cache: Cache` |
| Pooling | none (chosen by memory) | `pooling` | `pooling` |
| Fuel | `fuel` | `fuelLimit` | `fuel_limit` |
| Arguments | `argv` | `args` | `args` (Python's is in flight) |
| Determinism type | `DeterminismConfig` | `DeterminismOptions` (`seedHex`, `virtualClock`, no `advanceOnPollSleep`) | `DeterminismConfig` |
| Mount sources | M5 | M5 | M5 |
| Results | `results=` + `figures=` | none | `results: Results` |
| A refused display | `"displays"` in `truncated` | — | `displays_truncated` |
| Why a session ended | not on the public list | `endedReason` | `ended()` |
| The session's own `/` | `private_root` | absent | `private_root()` |
| Snapshot check | `snapshot.check()` | `snapshot.check()` | `wv.check_snapshot()` |
| Snapshot memory | — | `Snapshot.image` | `image()` |
| `download` returns | `list[dict]`, sync | `Promise<DownloadedFile[]>`, async | `Vec<VerifiedFile>`, sync |
| What `make_snapshot` takes | `code=`, `packages=True` for all | `{code}`, `{packages: null}` for all | `SnapshotFrom::AllPackages` |
| `stats` | a dict with `tool_threads_running` | a struct | a struct |
| Raw-door option | `allow_host_door` on `run_wasm` | absent | `allow_host_door` on `RunOptions` |

Names only one library has:
- Python only: `OutputFeed`, `tools.stubs`, `PROTOCOL` (Rust has it too).
- Rust only: `Run`, `Event`, `Answer`, `Next`, `start`, `start_wasm`.
- Errors beyond the approved eight:
  - Rust: `Invalid`, `Prepare`, `InvalidGrant`, `Store`, `Engine`, `Io`.
  - Node: `INVALID_GRANT`, `DISALLOWED_IMPORT`, `POOL_EXHAUSTED`, `PROTOCOL`, `RUNTIME`, `UNSUPPORTED_PLATFORM`, `NATIVE_PACKAGE_MISSING`.
- Python's `Session(...)` and `Snapshot(native_snapshot)` constructors are public. Node's are private.

### Rust exports: my verdict on each

**Keep:**
- `Wasiverse`, `WasiverseOptions` (rename to `store`), `Cache`, `Completed`, `Program`, `Stats`, `Session`, `Package`
- `Grant`, `Mount`, `MountSource`, `MountProvider`, `Root`
- `RunOptions`, `SessionOptions`, `TurnOptions`
- `OutputChunk`, `OutputStream`, `OutputKeep`, `OnOutput`, `RawHost`, `CancelHandle`, `Entrypoint`
- `Tool`, `ToolCall`, `ToolOutcome`, `ToolRecord`, `Gate`, `tools::{Value, ToolBuilder, PROTOCOL}`
- `Error`, `SnapshotOutput`, `SnapshotFrom` (the owner names it)
- `Run`, `Event`, `Next` (the owner's overnight list)

**Keep, but each needs a change:**

| Name | Verdict |
|---|---|
| `Answer` | Keep, without `Ended` (M2) |
| `DeterminismConfig` | Keep. One preset, and one name across libraries (H2) |
| `EngineError`, `EngineErrorKind` | Keep as an opaque error. `into_core` goes; replace with `Error::code()` |
| `Feature` | Keep: `NotSupported` needs it |
| `SnapshotUse` | Fold into `Feature`, or keep |
| `FileRecord` | Keep, `#[non_exhaustive]` |
| `FsRequest`, `FsReply`, `FsError`, `Errno` | Keep, since the public `MountProvider` needs them. `#[non_exhaustive]`, owned or newtyped |
| `VerifiedFile` | A front-door type, one name with Node's `DownloadedFile` |
| `Snapshot`, `SnapshotOrigin` | Front-door wrappers, renamed fields, own errors (H3, H4) |
| `results::{Display, DisplayData, Results}` | Keep |

**Hide or remove:**

| Name | Verdict |
|---|---|
| `KnownNames` | Hidden. Make `UnknownProgram`'s fields private or drop `listed`; it is only a wording switch |
| `PrepareStep` | Hidden. `Prepare` should become `NotInstalled`, `Store` or `Engine` (the CLI matches on it at `cli/run.rs:446`) |
| `DEFAULT_TOOL_CALLS`, `DEFAULT_TOOL_REQUEST_BYTES` | Hidden: they invite bindings to copy defaults |
| `Catalogue` | Gone as an alias of `CatalogManifest`; an opaque type (H3) |
| `listing` module | Private (H3) |
| `results::MIME_TYPES` | Hidden |
| `internal` | Stays hidden, and shrinks to nothing once H6 is done |
| `allow_unattested_test_manifest` | Hidden, or behind a feature |
| `Completed.peak_memory_bytes` | Hidden, as now; the owner names it |

---

## Question 6: how entangled wasiverse and wasi-python are (READ, EXECUTED grep)

The move is not a mechanical rename. The couplings below need design.

1. **wasiverse's Python program is built from wasi-python's folders.**
   - `scripts/`, `recipes/`, `downloads/` and `build/artifacts`.
   - Used by `wasiverse-ci.yml:97-171` and `wasiverse-release.yml:228-259,344,649-656,2045-2049`.
   - `guests/python/build_layered.sh:25-26,99-102,221-222`.
   - `release/set_key.py:38-41,137-146` imports `scripts/assemble_artifacts.py`, and the cache key is shared with `set-cache.yml`.
2. **Formats and names that cross the two products.**
   - The snapshot magic and the `wasi_python` field (H4).
   - `_artifacts.py:26` matches `recipes/guest/host/tools.py` in the Python program's `MANIFEST` (an `x-host-features`-era check).
   - The `WASI_PYTHON_ARTIFACTS` and `WASI_PYTHON_CACHE` variables, and wasi_python cache folders, in core's grant judge (`platform/posix.rs:104-116`, `windows.rs:63-65`) and in Python (`_artifacts.py:21-24,59,116,147,520`).
   - The `build/artifacts` fallbacks in `_artifacts.py:44,383`, in Rust and Node tests, and in `conformance/programs.py:260`.
3. **wasiverse's tests and release run wasi-python's judge.**
   - `tests_wasiverse/run_legacy_parity.py` imports `tests/harness`, runs `tests/checks/*`, reads `context/progress/accepted.json` and `tests/known_gaps.toml`, and installs a shim `wasi_python` package.
   - `parity_map.toml` is keyed to `accepted.json`.
   - `test_runner_and_limits.py:302-314` imports `wasi_python`.
   - The release's upstream shards use `tests/upstream`.
4. **One uv project serves both.**
   - The root `pyproject.toml` is wasi-python's package.
   - It also holds wasiverse's ruff, mypy and pytest config (`testpaths=["tests"]`), the dev, release-lint and docs groups, and the judge plugin that loads on every pytest run (`:44-55,72-76`).
   - `python/pyproject.toml` is not a workspace member.
5. **`release/` mixes the two.**
   - Shared: `set_key.py`, `build-constraints.txt`, `pypi_readback.py`.
   - wasi-python only: `version.py`, `ci_plan.py`, `precheck.py`, which puts `tests/` on the path.
   - The rest is wasiverse's.
   - `ci_classifier.py` deliberately has no rows for `scripts/` or `recipes/`.
6. **Governance.**
   - wasi-python's `release.yml` runs `ci-status` and `review` on every pull request into `dev`.
   - `tests/checks/test_rules.py:592-762` binds the workflows by name and scans every workflow, `release/`, and `docs/wasiverse` (`scan.py:4914-4921,5178-5185`).
   - One `CHANGELOG`, one news-file mechanism, one `context/`.
   - With plain names, `release.yml` collides with `wasiverse-release.yml`.
7. **Shared `build/` and `downloads/`.** `guests/download.sh:14,57` and `guests/verify_*.py` write into them.

In the other direction, the coupling is weak:
- `src/wasi_python` names nothing of wasiverse.
- `tests/harness/paths.py:92` and `scan.py:3945-3947` assume the README swap already done.
- `ci_plan.py:117-118,158-187` sends `crates/`, `python/` and `tests_wasiverse/` to wasi-python's shards.

Purely mechanical:
- The workflows' paths to `scripts/`.
- The classifier tables and their tests.
- `test_front_pages`'s folder table and `test_program_build_hosts`.
- The recipe paths in `_fixtures`.
- The two mkdocs files and `docs.yml`.

---

## Verdict

**The layering is the one the owner approved. The ruling that each decision is made once is not yet true.**

What holds:
- The crates point the right way.
- There is no `tokio`, `wasmtime-wasi` or network client in core or wasi-p1.
- `pyo3` and `napi` stay in their bindings.
- All `unsafe` is inside the audited seams.
- The front door's loop and events exist.

What does not hold:
- The bindings and the command still reach past the front door into every lower crate.
- Python, at 9,256 lines, is larger than the front door it sits on. It still decides defaults, validation, catalogue lookups, session lifetime, turn-limit merges, download and tool outcomes.
- Several of those copies already disagree with Rust: the `make_snapshot` deadline, determinism, unknown-program text, the `run_wasm` arguments, and the timeout rule.
- The Rust crate's public surface leaks the catalogue's and the engine's own types, and saved snapshots are named after the other product. That would make 0.1.0 a promise that has to break.

The three changes that would move it furthest:
1. **Make the bindings and the command depend on `wasiverse` alone, and enforce it with a test.**
   - The front door gains: download options, store and cache defaults, a warning hook, `Error::code()` with structured fields, and a catalogue read from a file.
   - Then delete the Python binding's download, its three error maps, and the command's copies.
2. **Have Python send only what the caller set.**
   - Delete `_validate`'s copies, `_artifacts`' catalogue, Python's defaults and turn merge, and the dead stub classes.
   - Fold the tool plan's missing pieces in with it: `Answer::Ended`, schema vetting, result encoding.
   - Python is then the types, the callbacks, the mount adapter and `async`.
3. **Settle the Rust public surface before the tag.**
   - Front-door-owned or `#[non_exhaustive]` types throughout.
   - Hide `Catalogue`'s fields, `listing`, `PrepareStep`, `KnownNames` and the default constants.
   - Rename the snapshot origin's fields and its file magic, with a reader for old files.
   - Take the retired words out of every message.

In one line: the crates are layered as approved, but Python, the bindings and the command still make their own decisions, so the front door is one door among several.
