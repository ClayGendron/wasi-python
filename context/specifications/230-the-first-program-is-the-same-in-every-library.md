# 230: The first program is the same in every library

- **Status:** drafted 2026-12-17 on `claude/gracious-thompson-oz1qg2`; not yet reviewed.
- **Owner:** Clay Gendron
- **Kind:** the public API of the Node package and of the crate `wasiverse`: both gain the catalogue, downloads and runs by name. The CLI's code that turns a catalogue name into a run moves from its `run.rs` into the crate's library, so the CLI, Rust and Node share it. No change to `wasiverse-core`'s behaviour, to Python's public API, to any guest, or to the release workflow. Not structural: no `unsafe`, no `tokio`, `wasmtime-wasi`, `pyo3` or `napi` in the core, no new global state.
- **Depends on:** specification 229 (the crate `wasiverse`, `$WASIVERSE_BASE_URL`, `--from`, the README check). Specifications 220 and 224 as built.
- **Research it stands on:** `../research/2026-12-17-how-wasiverse-installs-everywhere.md`, section 3, the parity table (READ: the public API files and the source; EXECUTED: the Node package's exports, and that the CLI and Python share one store).

## Decisions

1. **One piece of code turns a catalogue name into a run.** The crate `wasiverse` gains `program::prepare(store, name, &mut RunConfig) -> PreparedProgram`: it resolves an alias, finds and checks the files, chooses the entry point (snapshot, reactor or command) and mounts a program's library zip, as the CLI's `run_catalog_program` and `attach_program_stdlib` do today. The CLI calls it in their place. Why: today the logic lives in the CLI and again in Python's runner, and Node has none; a third copy would drift. Turned down: a copy in the Node binding, and putting it in `wasiverse-core`, which stays the engine and knows no catalogue layout beyond the store.
2. **Rust gains a small front door.** `wasiverse::Wasiverse` holds a store and an engine: `Wasiverse::new()` (the default store, cache and `$WASIVERSE_BASE_URL`), `download(&[&str])`, `run(program, args, RunOptions) -> Completed`, `run_wasm(bytes, args, RunOptions)`, `catalog() -> Vec<Program>` with `installed`, and `manual(name)`. Everything below stays reachable through `wasiverse::core`. Why: a Rust user's first program should not need the step machine. Turned down: documenting the core's step machine as the first program.
3. **Node gains the same four.** `download(names, options)`, `run(program, args, options)` and `runAsync(…)`, `catalog()` and `manual(name)`, exported from `index.cjs` and `index.mjs` and typed in `index.d.ts`. `run` takes the options `runWasm` takes, grants, mounts, `cwd`, limits and the host door among them, and returns the same `RunResult`. A missing program throws `ERR_WASIVERSE_NOT_INSTALLED`, whose message names `wasiverse download <program>`. Node reads and writes the same store and cache as the CLI and Python. Why: the Node user today must carry `jq.wasm` by hand (EXECUTED).
4. **Names follow each language; meanings do not change.** `run`, `download`, `catalog`, `manual` in all three; `run_async` in Python, `runAsync` in Node; options in each language's case (`deadline_s` and `deadlineMs` as today). A program's fields are the same set everywhere: `name`, `aliases`, `tier`, `version`, `licence`, `description`, `exec_model`, `installed`.
5. **The first example is five lines in spirit in each README, and runs.** Each downloads jq, runs `[1,2] | add` with `-n`, and prints `3`. The README check of specification 229 gains the Node and Rust examples, against the loopback server.
6. **One output, whichever surface runs it.** The cross-host conformance suite gains a case per catalogue program that runs one manual example through Python, Node, Rust and the CLI and compares exit code, standard output and standard error byte for byte.
7. **What stays Python's alone, for now.** Sessions and snapshots of catalogue programs in Node and Rust, the tool protocol in Node and Rust, `packages()` in the libraries, Python's `local_imports`, `import_path` and `results`. Each is a later specification, numbered when the owner asks for it. Python keeps its own runner in this change; moving it onto Decision 1's code is a later specification, because its runner carries the tool protocol and the import prelude.

## Intent

A developer in Node, Rust or Python writes the same first program: download a catalogue program, run it by name, read its output.

## Design

```
crates/wasiverse/src/program.rs   prepare(store, name, &mut RunConfig) -> PreparedProgram   (moved from cli/run.rs)
crates/wasiverse/src/lib.rs       Wasiverse { new, download, run, run_wasm, catalog, manual }; pub use wasiverse_core as core
crates/wasiverse-node             napi: download, prepareProgram, catalog, manual  ->  index.cjs: download, run, runAsync, catalog, manual
conformance/                      one case per catalogue program across the four surfaces
```

| Operation | Python | Node and Bun | Rust (`wasiverse`) | CLI |
|---|---|---|---|---|
| Run a catalogue program by name | has | gains `run`, `runAsync` | gains `Wasiverse::run` | has |
| Download | has | gains `download` | gains `Wasiverse::download` | has |
| Catalogue, manual | has | gains both | gains both | has |
| Sessions, snapshots of catalogue programs | has | later | later | by design: no |
| Tools | has | later | later | by design: no |

## Scope

In scope: the crate's `program` module and `Wasiverse`; the CLI on that module; the Node functions, types and errors; the three READMEs' first examples; the conformance cases; `docs/wasiverse/node.md` and a new Rust section in `docs/wasiverse/index.md`.

Out of scope: everything Decision 7 names; Python's runner; the release workflow.

## Acceptance criteria

1. The CLI's `run --program` for every catalogue program gives the same bytes before and after the move; a check runs each program's first manual example both ways on this branch's parent and head.
2. `Wasiverse::new()?.download(&["jq"])` against the loopback server, then `run("jq", &["-n", "[1,2]|add"], Default::default())`, returns exit 0 and `3\n`; a Rust test holds it.
3. In Node and in Bun, `await download(["jq"])` then `await runAsync("jq", ["-n", "[1,2]|add"])` and the synchronous `run` return exit 0 and `3\n`; `catalog()` lists jq as installed; `manual("jaq")` returns jq's manual; `run("nosuch")` throws with the catalogue's names. Seen failing first: the functions do not exist today.
4. A program downloaded by any one of the CLI, Python, Node and Rust is found by the other three with no request; a check downloads through each and runs through the others.
5. `run` of a program not downloaded throws `ERR_WASIVERSE_NOT_INSTALLED` naming `wasiverse download jq`, and makes no request.
6. `index.d.ts` types the five functions, and a type check of the README's example passes with `tsc --noEmit`.
7. The conformance cases of Decision 6 pass for every catalogue program whose guest is staged, and each skip names its guest.
8. The README check runs the Node and Rust first examples and they print `3`.
9. `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings`, the Node and Bun tests, `uv run --no-sync pytest tests_wasiverse -q` and the lint tier stay green.

## The owner's choices

1. **Where the front door lives in Rust.** (a) In the crate `wasiverse`, beside the command, so `cargo add wasiverse` gives it (recommended); (b) in a crate of its own, with `wasiverse` the command alone.

## Landing notes

Not landed.
