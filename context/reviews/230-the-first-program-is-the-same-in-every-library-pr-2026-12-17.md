# Review of 230 — The first program is the same in every library

- **Date:** 2026-12-17
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `45d3e68..dd65d3b` (six commits, 32 files), read at `586f1b7`, whose seven later commits touch only `context/`; against specification 230, `AGENTS.md`, the constitution and the rubric.
- **Run:** none read: the branch's run had not started for this commit.
- **Re-ran** (EXECUTED, loopback mirror, private `--basetemp`): `cargo fmt --all --check` 0; `cargo clippy --workspace --all-targets -- -D warnings` 0; `cargo test -p wasiverse` 0 (front_door 5); the three pytest files 32 passed, none skipped (`tsc` is on `PATH` here); `programs.test.mjs` 5/5 on Node 22.23.5 and Bun 1.4.4; conformance 21 cases and `PROGRAMS PASS: 9 programs, each through command, python, rust, node, bun`; `tests/lint` 14 passed; `cargo doc -p wasiverse --no-deps` no warning; `--no-default-features --lib` and `--features download` build.
- **Probes:** a counting loopback server and a closed port against Rust, Node and Bun with nothing installed; the command's error lines; five mutations, each restored and checked by SHA-256 (EXECUTED; named below).
- **Box:** 45 minutes; exceeded for the probes.

## Acceptance criteria against evidence
1. Recorded before the move, equal after — met (EXECUTED; READ for the order). `1802145` (parent `45d3e68`, the old command) adds the record; `3be243c` moves the code after it. Nine cases pass; one changed byte of jq's record fails its case. The record holds success paths only; error lines are compared below.
2. Rust download then run prints `3`; not installed → `NotInstalled`, server 0 — met (EXECUTED): `test_the_crate_readmes_rust_example_prints_what_it_says` (server 2 hits) and `test_a_rust_run_of_a_program_not_downloaded_fails_naming_the_download` (0 hits, no store made). Probe: jq and Python exit 3, 0 hits, no store or cache made, with the server and the closed port. Skipping the `installed` check in `prepare_judged` fails `a_program_not_downloaded_is_not_run_and_says_how_to_get_it`.
3. Node and Bun: download, `runAsync`, `run`, eleven fields, `manual("jaq")`, `run("nosuch")` — met (EXECUTED), 5/5 on each runtime. "Seen failing first" is the builder's word.
4. Found by the other three with no request — met (EXECUTED): `test_a_program_one_surface_downloads_is_found_by_the_others_with_no_request[command|python|node|rust]`, each 2 hits then none.
5. `ERR_WASIVERSE_NOT_INSTALLED`, server 0 — met (EXECUTED); my probe adds `startProgram` and Bun: 0 hits, nothing written. Forcing `ERR_WASIVERSE_RUNTIME` in `Engine.startProgram`'s catch fails both the Node test and `test_a_node_run_of_a_program_not_downloaded_throws_not_installed`.
6. Types and the README's example under `tsc --noEmit` — met here (EXECUTED); not a pinned `tsc` (finding 9).
7. `public_api.txt` unchanged — met (EXECUTED: `git diff --stat` empty for it and for `python/`).
8. Conformance per staged guest, skips named — met here (EXECUTED); in CI it passes over no program (finding 1).
9. README check runs the Node and Rust examples — met (EXECUTED): Rust (its example file is the README block), Node and Bun each print `3`.
10. Stays green — met for what I re-ran; the rest is the code owner's run.

## The move, path by path (READ against `45d3e68`'s `run.rs`)
Alias resolution, the read-only check, the guest pick, the pinned load or compile, `prepare_module(has_host_door)`, the grant judge with the store (the engine adds its cache, `wasiverse-core/src/lib.rs:360`), Python's reservation of grants and `cwd`, Perl's mounts, mount order, entry point, `argv0` and the bounded sleep are the same code; "absent" is now `!installed`, its exact negation. Every error line and status is kept, by `report_prepare_error` and `Error`'s `Display`; EXECUTED: pin mismatch 3, missing grant folder 1, reserved grant 1. The first-run download stays in the command; `program.rs` calls none. The grant guard rides on the machine for the whole run. The one change is the stdin order (finding 6).

## Structure and safety
R2 and R3 hold: no `unsafe`, no global state, no `napi`, `pyo3` or `tokio` under `wasiverse-core` (`cargo tree`). R7: no function past 80 lines. Not structural. A writable grant cannot reach the store, any computable cache or Node's addon folder; read-only over the store is allowed, as before. `RunOptions::default()` equals the command's defaults; a `None` removes a limit only when the embedder writes it, as Node's `runWasm` already allows. `run_wasm` gets exactly the command's `--wasm`. Node's `download` writes the default store and cache by unique temporary files and renames (INFERRED safe concurrently). Every `Error` has a stable code (`programs.rs:17`); panics cross napi as before (INFERRED). `programs.test.mjs` needs nothing Bun 1.2.14 lacks (READ). `.github/workflows/wasiverse-ci.yml` adds two test lines to `node-binding` (`contents: read`, no other token); nothing it refuses changes.

## Findings, most severe first
1. **Medium: no CI job runs a catalogue program through Rust's or Node's front door** (`.github/workflows/wasiverse-ci.yml`, jobs `node-binding` and `conformance`; `conformance/programs.py:114`; `crates/wasiverse/tests/front_door.rs:94`; READ, and the author's run without guests). The node and conformance jobs build no guest and stage no Python set; the Python job skips every jq case; `jq_installed_from_a_folder_runs_by_name_and_by_alias` returns early and counts as passed; conformance prints `PROGRAMS PASS: 0 programs`. Failure: a later change that breaks `startProgram`'s arguments, Node's library mount for Python or `Wasiverse::run`'s config lands with every required check green. Fix: give the conformance job the Python set as the Python job has it (`needs: python-set` and the `./.github/actions/python-set` step), set a require flag there, and make `run_program_cases` fail when that flag is set and Python is not staged, and print `PROGRAMS SKIPPED` rather than `PASS` when nothing ran; that runs Python's first example through the command, Python, Rust, Node and Bun on every pull request that selects conformance. Evidence that closes it: that job's log naming `python` among the programs run.
2. **Low: no check compares a `Program` field's value with the catalogue** (`crates/wasiverse/src/program.rs:70-82`; EXECUTED). Mapping `has_host_door` from `supports_sessions` left `cargo test -p wasiverse` green; Node's check reads only the keys. Fix: in `front_door.rs`, assert every field of every program against its `CatalogManifest` entry; in `programs.test.mjs`, compare `catalog()` with the command's `catalog --json` (or Python's `catalog()`) field by field.
3. **Low: `installed` does not mean the same in Python** (`crates/wasiverse/src/program.rs:56`; `python/wasiverse/_artifacts.py:426-463`; READ). Rust and Node need every non-`cwasm` file in the store; Python's needs one guest and the library, ignores notices, and for Python also searches a checkout's build folder and the wheel's folder. Failure: a wheel that carries the Python set reports `python` installed in Python and not in Node. Fix: say so in each field's doc, or have Rust and Node test the files a run reads, as Python does.
4. **Low: a Node mount over a program's library fails with an engine message** (`program.rs:296-304`; EXECUTED). `run("python", …, { mounts: { "/usr/local/lib": … } })` throws `ERR_WASIVERSE_RUNTIME` "WASI setup error: Exist". Fix: extend the reservation to `cfg.mounts` beside grants and `cwd`, with the same "reserved for the Python runtime" text.
5. **Low: more public surface than the text names** (`program.rs:30-34`, `:112`, `:181`, `:215`; READ). `prepare_judged`, `drive_module`, `command_reply` and `PreparedProgram`'s public fields (a wasmtime `InstancePre`, the guard) bind the crate's semver to its two callers. `PYTHON_ARGV0` is private, contrary to the report. Fix: `#[doc(hidden)]` on those three functions and a sentence that they serve the command and the Node binding.
6. **Low: the stdin order** (`crates/wasiverse/src/run.rs:461-473`; EXECUTED). An oversize stdin with a grant or `cwd` on `/usr/local/lib` now exits 1 with the reservation line; it exited 2 with the stdin line. Both refuse and run nothing; a script keyed on status 2 sees 1. Answer in writing in the landing notes.
7. **Low: the Rust README's example prints `Debug` on failure** (`crates/wasiverse/README.md`; EXECUTED). With the program absent from the server it printed `Error: Core(Artifact("HTTP fetch failed …"))`. Fix: implement `Debug` for `Error` as its `Display`, or accept it in writing.
8. **Low: `ProgramRunOptions`'s comment says the door's options are left out; the type keeps `host` and `hostDoorEnabled`** (`crates/wasiverse-node/index.d.ts:231-232`; READ). Fix: "a module's options, without `args` and `entrypoint`".
9. **Low: the type check is not pinned** (`tests_wasiverse/test_front_doors.py:155`; READ). Criterion 6 says a pinned TypeScript; any `tsc` passes, and CI has none. Fix: compare `tsc --version` with a pinned version and skip naming the mismatch, or install that version with a lock file in `node-binding`.

## Constitution checks
- §4: no patch, input, artifact or guest changes; no code file, page or README names a number, `context/` path or "experimental" (READ; lint tier).
- §7: nothing tripped. No news file or CHANGELOG edit, by the owner's ruling of 2026-12-16.

## Disposition (filled in by the author, then confirmed by the reviewer)
All code fixes are in `7edc5e7`. Each check below was seen failing first, as noted (EXECUTED).

1. **Fixed.**
   - **The conformance job.** `conformance` in `wasiverse-ci.yml` now needs `python-set` and takes the set through `./.github/actions/python-set`, as `python-binding` does. `python-set` now also runs when `conformance` is selected. The job sets `WASIVERSE_REQUIRE_PROGRAM_CASES=1`.
   - **The require variable.** Under it, `conformance/programs.py` fails when the Python set is not staged ("…the Python set is not staged under build/artifacts") or a surface is absent.
   - **The summary line.** With nothing run it prints `PROGRAMS SKIPPED: no program ran; …`; with some run it prints `PROGRAMS PASS: N programs (…)`, plus how many were skipped.
   - **The Rust tests.** `jq_installed_from_a_folder_runs_by_name_and_by_alias` is now `#[ignore]`d, and it panics where `build/guests/jq.wasm.zst` is absent. The new `python_from_the_staged_set_runs_by_name` is also `#[ignore]`d. It hard-links the set under `build/artifacts` into a store and runs `print(6 * 7)` through `Wasiverse::run`. `rust-core` runs it in release on all three systems with `--ignored`.
   - **The checks:**
     - `tests_wasiverse/test_conformance_programs.py`, three tests, red against the previous `programs.py`;
     - `test_ci_python_set.py`, whose consumers now include `conformance` and whose set-job condition includes `conformance`; both checks are red against the previous workflow;
     - conformance itself. With `build/guests`, `build/artifacts` and the addon moved aside, it printed the SKIPPED line, and with the variable set it failed naming Python.
   - **Which job runs what.** On every pull request that selects conformance, the `conformance` job runs Python's first example through the command, Python, Node, Bun and Rust; the other programs skip there, by name. `rust-core` also runs Python through the Rust front door.
   - **Cost (INFERRED):**
     - `conformance`: about 6 to 9 more minutes. That is the wait for and check of the set, a debug build of the command and `run_program` with no cargo cache, and one cold compile of the Python guest.
     - `rust-core`: about 2 to 4 more minutes per system for the release build of the `front_door` test. Here it took 4.5 minutes at `-j 2` to build and 0.3 s to run.
2. **Fixed.**
   - Rust: `the_catalogue_lists_every_program_by_tier_with_its_fields` compares nine fields of every program with its `CatalogManifest` entry, and checks `installed` is false.
   - Node: `catalog_has_eleven_fields_and_manual_answers_to_an_alias` compares every entry with the manifest, read line by line in the test.
   - The reviewer's mutation (`has_host_door` taken from `supports_sessions`) turned both red ("js" differs, `true` vs `false`); restored.
3. **Answered.** Python keeps its own runner in this change (Decision 7). Its `installed` follows where that runner finds files: a checkout's build folder and the wheel's own folder, as well as the store.
   - `docs/wasiverse/python.md` now says so in one sentence where `catalog()` is described.
   - Moving Python onto `program::prepare` is a later specification, and it closes this.
4. **Fixed.**
   - A grant, a mount or the working directory at or under `/usr/local/lib` now gets one refusal, at the same step: `PrepareStep::Reserved`, with the same message.
   - The command prints the same line as before, with exit 1. Node raises `ERR_WASIVERSE_INVALID_GRANT`.
   - Checks: `program::tests::a_python_run_refuses_cwd_and_a_mount_where_it_refuses_a_grant` (Rust), and `a_mount_over_pythons_library_is_refused_as_a_grant_there_is` (Node and Bun).
   - Seen red: dropping the mounts from the check failed the Rust test. Node failed with exactly the reviewer's `ERR_WASIVERSE_RUNTIME` "WASI setup error: Exist".
5. **Fixed.**
   - `prepare_judged`, `drive_module`, `command_reply` and `PreparedProgram`'s fields are `#[doc(hidden)]`. Each says it serves the crate's own command and bindings and may change in any release.
   - `prepare` carries the full description itself. `RUSTDOCFLAGS="-D warnings" cargo doc -p wasiverse --no-deps` is clean.
   - `PYTHON_ARGV0` is private, as the review says; the author's report was wrong there.
   - No check: documentation only.
6. **Answered.** With an oversize standard input and a reserved grant together, the command now names the grant (exit 1) where it named the input (exit 2). Both refuse before anything runs.
7. **Fixed.**
   - `Error` has a hand-written `Debug`: its `Display` message, then the variant's name in brackets.
   - The README's `main` therefore prints, for example, `Error: jq is not downloaded; run 'wasiverse download jq' first [NotInstalled]`.
   - The check `a_program_not_downloaded_is_not_run_and_says_how_to_get_it` holds that line. Seen red with the derived `Debug`, which printed `NotInstalled { program: "jq" }`.
8. **Fixed.** `ProgramRunOptions`'s comment now says it holds a module's options without `args` and `entrypoint`, and that the host door's `host` and `hostDoorEnabled` are among them. No check: a comment.
9. **Fixed.**
   - **The pins.** `node-binding` fetches `typescript` 6.0.2, `@types/node` 26.1.2 and `undici-types` 8.3.0 from the npm registry. Each is held to the SHA-256 written beside its URL, and unpacked under `build/typescript/node_modules`. The unpacked trees equal the ones that ran here (`diff -r`).
   - **The run.** The job sets `WASIVERSE_TSC` to that `tsc`, sets `WASIVERSE_REQUIRE_TYPESCRIPT=1`, and runs the type check.
   - **The check.** Given `WASIVERSE_TSC`, it uses only that. It compares `tsc --version` and `@types/node`'s version with the pins, and under the variable a skip is a failure. `test_the_workflow_installs_the_typescript_the_check_pins` holds the workflow to the test's pins.
   - Seen red: the workflow check failed against the previous workflow, and with `WASIVERSE_TSC` pointing nowhere under the variable the type check failed.

## Second round
Read: `git diff 323ca53..353453a`, that is the author's fix commit `7edc5e7`, the Disposition `31f7ad2`, and the code owner's `353453a` (the tests' cache folder made 0700, with its check). The code owner's commit in the same round does not trouble the record: it touches two test files, I read it before signing, and this file is the branch's last commit after it.

Re-ran (EXECUTED, loopback mirror, private `--basetemp`): `cargo fmt --all --check` 0; `cargo test -p wasiverse` 0 (front_door 4 passed, 2 ignored); `cargo test --release -p wasiverse --test front_door -- --ignored` 2 passed; `RUSTDOCFLAGS="-D warnings" cargo doc -p wasiverse --no-deps` 0; `programs.test.mjs` 6/6 on Node 22.23.5 and Bun 1.4.4; `test_conformance_programs.py`, `test_first_examples.py`, `test_front_doors.py`, `test_ci_python_set.py` 38 passed; the lint tier 14 passed. The command, after the fix: a grant on `/usr/local/lib`, a `cwd` under it, and the same grant with an oversize stdin each exit 1 with the round-one line. My round-one mutation (`has_host_door` from `supports_sessions`) now fails `the_catalogue_lists_every_program_by_tier_with_its_fields`. Not re-run: conformance (the cost the code owner gave) and the whole of `tests_wasiverse`.

1. Closed. `conformance` now needs `python-set`, takes it through the composite action, and sets `WASIVERSE_REQUIRE_PROGRAM_CASES=1`, so Python's first example runs through Python, Node, Bun, the command and Rust on every pull request that selects it; a missing set or surface fails, naming it (READ; `required_missing` EXECUTED by its checks). `rust-core` runs `python_from_the_staged_set_runs_by_name` through `Wasiverse::run` on Linux, macOS and Windows, and it asserts its files rather than skipping. One way it can still pass over nothing remains (finding 10). The Node mount check skips in `node-binding`, which stages no set; the Python-through-Node run is held by `conformance` (finding 11).
2. Closed (EXECUTED above; Node's check compares every entry with the manifest, READ).
3. Answered, and the answer stands: Python keeps its own runner by Decision 7, and `docs/wasiverse/python.md` now says where its `installed` differs.
4. Closed. `PrepareStep::Reserved` refuses a grant, a mount or `cwd` at or under `/usr/local/lib`, checked after the grants are judged and before the library is attached, as the old refusal was; the command's line and exit 1 are unchanged (EXECUTED); Node raises `ERR_WASIVERSE_INVALID_GRANT` (EXECUTED here).
5. Closed (READ): the three functions and `PreparedProgram`'s fields are `#[doc(hidden)]`, and `prepare` carries the whole description.
6. Answered, and the answer stands.
7. Closed. `Debug` is the message and the variant's name; `source()` is unchanged; no code in the repository formats this `Error` with `{:?}` (READ). A caller loses the derived field dump (`known`, the `PrepareStep`, the core error's variant) from `{:?}` and keeps them by matching; that is a fair price for a `main` that prints a sentence.
8. Closed (READ).
9. Closed (READ; the code owner fetched and checked the tarballs). `tsc` is pinned by version, `@types/node` by its `package.json`, a skip fails under the require variable, and the workflow is held to the pins.

Workflow (READ; each is a change to what runs). `python-set`'s `if:` adds `conformance`, and `conformance` now waits for that job. `node-binding` gains `setup-uv` and `uv sync --group dev`, as the other Python jobs do; the root project is pure Python, so nothing compiles. The heredoc's terminator lands at column 0 once YAML strips the block's indent. `--strip-components=1` takes off `package/` and also the `node/` folder that `@types` tarballs use. Its one new host is `registry.npmjs.org`, and each tarball is held to its SHA-256. I see nothing that fails on a first run. `contents: read` is unchanged and no job gains a token. On Windows the Rust test's hard link from `D:` to the temporary folder on `C:` fails and falls back to a copy; macOS links or copies the same way; the release compile of Python there is the one `python_snapshot_e2e` already does (INFERRED).

The shared cache on a runner that is not root (INFERRED from `wasiverse-core/src/platform/posix.rs:632-636` and `:550-554`). Python's engine sets `allow_system_cache`, but a file is written 0644 only when the effective user is root; on a runner it is 0600 and owned by the runner. The command, the Rust example and Node then read it as `private_ok`: the same owner, nothing for group or others, and one link. The folder is 0700 now that `command_env` makes it so. The key matched here, since the command refused the very file Python wrote. So the comment in `_surfaces` holds for a runner, and Python, built in release, compiles once. On a root container it holds only for the surfaces that allow the system cache.

10. **Low: `rust-core`'s `--ignored` line passes when its filter names no test** (`.github/workflows/wasiverse-ci.yml:212`; EXECUTED: a misspelt filter printed `0 passed … 6 filtered out`, exit 0). Failure: renaming `python_from_the_staged_set_runs_by_name` drops the only Rust front-door run of a catalogue program from CI in silence. Fix: add `--exact` and fail the step unless the output says `1 passed`, or add a check, beside `test_ci_python_set.py`'s, that the name in the workflow is a test in `crates/wasiverse/tests/front_door.rs`.
11. **Low: Node's code for a reserved path is checked only where the Python set is staged** (`crates/wasiverse-node/test/programs.test.mjs`, `a_mount_over_pythons_library_is_refused_as_a_grant_there_is`; READ). `node-binding` stages no set, so it reports a skip there. The refusal itself is held in CI by the Rust unit check; only the mapping to `ERR_WASIVERSE_INVALID_GRANT` is not. Fix: answer in writing, or run that test in `conformance`, which has the set.

## Verdict
Lands: finding 1 is closed by the `conformance` and `rust-core` runs; 3 and 6 are answered; 10 and 11 are Lows to answer in writing or fix later.
