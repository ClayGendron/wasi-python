# 230: The first program is the same in every library

- **Status:** drafted 2026-12-17; reviewed before the build on 2026-12-17 (`../reviews/229-wasiverse-installs-the-way-each-world-expects-spec-2026-12-17.md`, findings 10, 11 and 19); revised to it. Built and reviewed 2026-12-17 on pull request 151's branch (`../reviews/230-the-first-program-is-the-same-in-every-library-pr-2026-12-17.md`, two rounds, "Lands"); not yet merged.
- **Owner:** Clay Gendron
- **Kind:** the public API of the Node package and of the crate `wasiverse`. The command's code that turns a catalogue name into a run moves into the crate's library, so the command, Rust and Node share it. Python's public API does not change. Not structural by `AGENTS.md`: no `unsafe`, nothing in `wasiverse-core`'s dependencies, no global state; Node's download runs on a napi `AsyncTask`, not a runtime. No guest, artifact set or build recipe changes, so no second review before the build.
- **Depends on:** specification 229 (the crate `wasiverse` and its features, `$WASIVERSE_BASE_URL`, the README check). 220 and 224 as built.
- **Research it stands on:** `../research/2026-12-17-how-wasiverse-installs-everywhere.md`, section 3 (READ: the public APIs; EXECUTED: Node's exports, the shared store).

## Decisions

1. **One piece of code turns a catalogue name into a run.** The crate `wasiverse` gains the module `program`:
   - `prepare(engine: &SandboxEngine, store: &ArtifactStore, name: &str, grants: &[HostGrant], cfg: &mut RunConfig) -> Result<PreparedProgram, Error>`. It resolves an alias; checks the files read-only; loads or compiles the guest with its pin; prepares the module with the entry's `has_host_door`; judges the grants with the store's folder in the judge's context; refuses a grant over a path the program's library zip uses; mounts that zip; sets the entry point and `argv0` (`/usr/local/bin/python.wasm` for Python) in `cfg`; and adds the grant mounts. `PreparedProgram` holds `entry: ProgramEntry`, `pre: InstancePre<StoreState>` and the `ActiveGrantGuard`, which must live until the run ends.
   - `drive(engine: &SandboxEngine, prepared: PreparedProgram, cfg: RunConfig, host: impl FnMut(u64, HostRequest) -> HostReply) -> Result<RunOutput, Error>`, moved from the command's `run_with_real_sleep`. `drive` answers `Sleep` itself, bounded by the run's deadline and the machine's cancel handle, both made inside it, and passes every other request to `host`. The command and `Wasiverse::run` both pass the command's replies for the rest as `host`.
   - `Error` is the crate's one error type: `NotInstalled { program }` (its message names `wasiverse download <program>`), `UnknownProgram { name, known }`, and `Core(CoreError)`.
   - The command calls both in place of `run_catalog_program` and `attach_program_stdlib`. Why: the logic lives in the command and again in Python's runner, and Node has none; a third copy would drift. Turned down: a copy in the Node binding, and putting catalogue policy in `wasiverse-core`, which stays the engine.
2. **Rust gains a small front door.** `wasiverse::Wasiverse` holds a store and an engine. `Wasiverse::new() -> Result<Self, Error>` reads the default store, the cache and `$WASIVERSE_BASE_URL`. `download(&self, names: &[&str]) -> Result<Vec<VerifiedFile>, Error>`, where an empty list is an error. `run(&self, program: &str, args: &[&str], opts: RunOptions) -> Result<Completed, Error>`, which never downloads. `run_wasm(&self, wasm: &[u8], args: &[&str], opts: RunOptions)`. `catalog(&self) -> Vec<Program>`. `manual(name: &str) -> Option<&'static str>`. `RunOptions` holds env, standard input, grants, `cwd` and the limits; `Completed` holds the exit code, the trap, both outputs and the fuel used. The core stays reachable as `wasiverse::core`. The library uses `default-features = false` plus what it needs, so a user can turn off `download` and `cranelift`.
3. **Node gains the same.** The addon gains `download(names)`, run on a napi `AsyncTask`, returning a promise of the files; `catalog()`; `manual(name)`; and `startProgram(name, payload)`, which calls `program::prepare` and returns the same native step machine `runWasm`'s path returns today, so the existing JavaScript drivers (`driveSyncMachine`, `driveAsyncMachine`) run it with grants, mounts, `cwd`, limits and the host door. `index.cjs`, `index.mjs` and `index.d.ts` export `download`, `run`, `runAsync`, `catalog` and `manual`. A missing program throws `ERR_WASIVERSE_NOT_INSTALLED` and makes no request.
4. **Each language keeps its own order; the meanings match.** Python stays as it is in `tests_wasiverse/public_api.txt`: `run(argv, *, program="python")`, because its default program is Python and its first argument is the guest's argument list. Node and Rust take the program first, `run("jq", args)`, because they have no default program. A `Program` has the same eleven fields everywhere: `name`, `aliases`, `tier`, `version`, `licence`, `description`, `exec_model`, `has_host_door`, `supports_sessions`, `supports_snapshots`, `installed`, each in its language's case. `download` with no names fetches the Python set in Python (as today; about 294 MiB), is an error in Node and Rust, and lists the catalogue with exit 2 in the command.
5. **Each README's first example shows its real call and runs.** Python: `wasiverse.download("jq")` then `wasiverse.run(["-n", "[1,2]|add"], program="jq")`. Node: `await download(["jq"])` then `await runAsync("jq", ["-n", "[1,2]|add"])`. Rust: `let wv = Wasiverse::new()?; wv.download(&["jq"])?; wv.run("jq", &["-n", "[1,2]|add"], RunOptions::default())?`. Each prints `3`. 229's README check gains the Node and Rust examples.
6. **One output, whichever surface runs it.** The cross-host conformance suite gains a case per catalogue program running one manual example through Python, Node, Rust and the command, comparing exit code and both outputs byte for byte.
7. **What stays Python's, for now.** Sessions and snapshots of catalogue programs in Node and Rust, the tool protocol there, `packages()` in the libraries, and Python's `local_imports`, `import_path` and `results`. Python keeps its own runner in this change, because it carries the tool protocol and the import prelude. Each is a later specification.

## Intent

A developer in Node, Rust or Python writes the same first program: download a catalogue program, run it by name, read its output.

## Design

```
crates/wasiverse/src/program.rs  prepare(engine, store, name, grants, &mut cfg) -> PreparedProgram;  drive(engine, prepared, cfg, host)
crates/wasiverse/src/lib.rs      Wasiverse { new, download, run, run_wasm, catalog, manual }; Error; pub use wasiverse_core as core
crates/wasiverse/src/main.rs     the command, now calling program::prepare and program::drive
crates/wasiverse-node            napi: download (AsyncTask), catalog, manual, startProgram -> index.cjs: download, run, runAsync, catalog, manual
conformance/                     one case per catalogue program across the four surfaces
```

| Operation | Python (unchanged) | Node and Bun | Rust (`wasiverse`) | Command |
|---|---|---|---|---|
| Run by name | `run(argv, program=)`, `run_async` | gains `run`, `runAsync` | gains `Wasiverse::run` | `run <program>` |
| Download | `download(programs="python")` | gains `download` | gains `Wasiverse::download` | `download` |
| Catalogue, manual | `catalog()`, `manual()` | gain both | gain both | `catalog`, `manual` |
| Sessions, snapshots of catalogue programs | `Session`, `make_snapshot` | later | later | by design: no |
| Tools | `tools` | later | later | by design: no |

## Scope

In scope: `program`, `Wasiverse` and `Error`; the command on them; the Node functions, types and error code; the three READMEs' first examples; the conformance cases; `docs/wasiverse/node.md` and a Rust section in `docs/wasiverse/index.md`. Out: Decision 7's list; Python's API and runner; the release workflow.

## Build order

1. The `program` module and the command on it (one builder; first, after 229's step 1).
2. After 1, in parallel: `Wasiverse` and the Rust README; the Node functions and the Node README.
3. After 2: the conformance cases.

Every criterion runs on this machine with no release run.

## Acceptance criteria

1. Before the move, the command's output for each catalogue program's first manual example is recorded once as expected files; after it, the command's output equals them byte for byte.
2. Against the loopback server, `Wasiverse::new()?.download(&["jq"])`, then `run("jq", &["-n", "[1,2]|add"], RunOptions::default())`, returns exit 0 and `3\n`. With jq absent, `run` returns `Error::NotInstalled` and the server counts 0.
3. In Node and in Bun, `await download(["jq"])` then `await runAsync("jq", …)` and the synchronous `run` return exit 0 and `3\n`; `catalog()` lists jq as installed with eleven fields; `manual("jaq")` returns jq's manual; `run("nosuch")` throws naming the catalogue. Seen failing first: the functions do not exist today.
4. A program downloaded by any one of the command, Python, Node and Rust is found by the other three with no request.
5. `run` of a program not downloaded throws `ERR_WASIVERSE_NOT_INSTALLED` naming `wasiverse download jq`, and the server counts 0.
6. `index.d.ts` types the five functions; a type check of the README's example passes with `tsc --noEmit` from a pinned TypeScript, or skips naming it where TypeScript is absent.
7. `public_api.txt` is unchanged.
8. The conformance cases pass for every staged guest; each skip names its guest.
9. The README check runs the Node and Rust examples and they print `3`.
10. `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings`, the Node and Bun tests, `uv run --no-sync pytest tests_wasiverse -q` and the lint tier stay green.

## The owner's choices

None open. Where the front door lives (the crate `wasiverse`) follows 229's Decision 1, the code's owner's ruling on the review's findings 1 and 7.

## Landing notes

Built 2026-12-17 by an agent (Claude Opus 5.5), a sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4, in the main tree on pull request 151's branch. Reviewed by a fresh sub-agent of the same session, not the author. The code owner (the session itself) read the diff and re-ran the checks below. No news file and no CHANGELOG line, by the owner's ruling of 2026-12-16.

- **Commits.** The build: `1802145` (the command's output for each program's first example, recorded before the move), `3be243c` (the run of a catalogue program moves into `wasiverse::program`), `e51c27c` (Rust's front door), `144f4b6` (Node's `download`, `run`, `runAsync`, `catalog`, `manual`), `ea7767d` (the pages and READMEs), `dd65d3b` (conformance runs each program's first example on every surface). The fix round: `7edc5e7` (the author's), `353453a` (the code owner's, below). The review file's last commit is `d89a160`.
- **Departures from the text, as built.** `Error` has a fourth variant, `Prepare { program, step, reason }`, so the command keeps its lines and exit codes; it is `#[non_exhaustive]`, and its `Debug` form is its message with the variant's name in brackets, so a `main` that returns it prints a sentence. `PrepareStep::Reserved` is the one refusal of a grant, a mount or a working directory at or under Python's library path (`ERR_WASIVERSE_INVALID_GRANT` in Node). `prepare_judged`, `drive_module`, `command_reply` and `PreparedProgram`'s fields are public for the command and the Node binding and hidden from the documentation. `Wasiverse::from_parts(store, engine)` is added; `download(&[])` is an unknown program. Node gained `ERR_WASIVERSE_UNKNOWN_PROGRAM`, and `Engine` gained `startProgram`, `run` and `runAsync`. The library always turns on `os-fs`.
- **Two behaviours a user can meet.** The command reads standard input after it prepares the run, so an oversize input together with a reserved grant now names the grant (exit 1) where it named the input (exit 2); both refuse before anything runs. Python keeps its own runner (Decision 7), so its `installed` can be true where Node's and Rust's say false: it also finds files in a checkout's build folder and in the wheel's own folder. `docs/wasiverse/python.md` says so. Moving Python onto `program::prepare` is a later specification.
- **The review.** Round one: does not land yet, one Medium and eight Lows. The Medium: no pull-request job ran a catalogue program through the Rust or the Node front door, and conformance printed `PROGRAMS PASS: 0 programs`. The fix: the `conformance` job takes the Python set built from the tree and requires Python's first example on all five surfaces (`WASIVERSE_REQUIRE_PROGRAM_CASES=1`); with nothing run the line reads `PROGRAMS SKIPPED`; `rust-core` runs `python_from_the_staged_set_runs_by_name` in release on its three systems; every field of every catalogue entry is held to the manifest in Rust and in Node; the TypeScript check runs in `node-binding` under TypeScript 6.0.2 and `@types/node` 26.1.2, each tarball held to a SHA-256. Round two: lands, with two new Lows.
- **Round two's Lows, answered.** 10 (the `rust-core` line `cargo test … -- --ignored python_from_the_staged_set_runs_by_name` passes when its filter matches no test, so a renamed test would drop the run silently) and 11 (Node's `ERR_WASIVERSE_INVALID_GRANT` case runs only where the Python set is staged, and `node-binding` stages none). Both are closed in 231's change, which already edits this workflow and holds its checks: a check that the name in the workflow is a test in `front_door.rs`, and `programs.test.mjs` run in the `conformance` job, where the set is staged. Until then the refusal is held in CI by the Rust unit test, and the mapping by the run here.
- **What the code owner found and fixed (`353453a`).** Run as CI sees the tree (no built guests, a cold cache, the require variable), conformance passed but took 20 minutes: the helper that names the tests' cache made its folder with the default mode, the command and the bindings refuse a cache folder that is not 0700, and every surface compiled Python in memory, the two built for debugging at about 9 minutes each. With the folder 0700 the same run took 11 minutes here. The rest is this container's, which runs as root: the Python library allows a system cache, so as root it writes cache files 0644, and the command refuses those and compiles once more. On a runner that is not root, Python writes the file 0600 once and the other four surfaces load it (INFERRED from `crates/wasiverse-core/src/platform/posix.rs`; the reviewer read the same; not run). Worth a later look: as root, a cache the Python library filled is refused by the command, which then replaces it.
- **Runs on this machine** (the code owner's, on `7edc5e7` and again where `353453a` touches, with a loopback `WASIVERSE_BASE_URL` and a `--basetemp` outside the repository): `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` exit 0; `cargo test --release -p wasiverse --test front_door -- --ignored` 2 passed; `WASIVERSE_REQUIRE_TREE_PYTHON_SET=1 pytest tests_wasiverse -q -n 2` 663 passed, 17 skipped (16 PowerShell, 1 other); ruff check and format clean; `tests/lint` 14 passed; Node 22 and Bun 1.4.4: 13/13, 6/6, 6/6; conformance with everything staged, 21 cases and nine programs on five surfaces; conformance as CI sees it, 21 cases and `PROGRAMS PASS: 1 programs (python), each through python, node, bun, command, rust; 8 skipped`. The three npm tarballs were fetched once: their SHA-256 are the workflow's pins, and the type check gave 2 passed with `wasiverse` unimportable, as in that job.
- **Not run anywhere.** `python_from_the_staged_set_runs_by_name` on macOS and Windows (its first run is CI's); conformance as a user who is not root; CI's Bun is 1.2.14 and this machine's 1.4.4.
- **CI.** Run 50088525567 on `586f1b7`, the push that carried the six build commits: green. Run 50112132760 on `131a589`, the push that carried the fix round, `353453a` and these notes: green in all thirteen jobs. There the conformance job took about nine minutes (about seven before it ran the programs through every front door), which is one shared compile of Python and not one per front door; the Windows leg of the Rust job took about twelve minutes (about six and a half before).
