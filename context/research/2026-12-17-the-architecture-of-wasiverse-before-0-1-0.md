# The architecture of wasiverse before 0.1.0

- **Status:** research, 2026-12-17. An assessment at the owner's request ("review wasiverse and the architecture of how it all comes together ... is there any refactoring that should happen?").
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), the session of 2026-12-17 that rewrote the README with the owner.
- **Read at:** `wasiverse-build`, commit `4d74badf`.

Labels: **READ** means read in the code at that commit. **INFERRED** means concluded from what was read.

## The short version

wasiverse has one engine and three front doors. The engine runs a program one step at a time and hands each outside request back to its caller. Python, Node, and Rust each answer those requests with their own code. That is why a feature exists in one library and not in another, and why "the same in every library" has to be built three times.

The main recommendation is one front door, written once in Rust, with Python and Node as thin layers over it. The rest are smaller: a crate that mixes a library with a command, an engine that carries a network client, one set of names for the same things, and a repository whose root still belongs to wasi-python.

## 1. How it fits together today (READ)

Seven crates, with their lines of code:

| Crate | Lines | What it is |
|---|---|---|
| `wasiverse-wasi-p1` | 13,535 | The WASI layer: the file, clock, and random calls a program may make |
| `wasiverse-core` | 11,563 | The engine: runs a program one step at a time, sessions, snapshots, limits, the compile cache |
| `wasiverse` | 6,008 | The Rust library and the `wasiverse` command, in one crate |
| `wasiverse-node` | 5,905 | The Node and Bun library: a native part and a JavaScript part |
| `wasiverse-py` | 2,011 | The native part of the Python wheel |
| `wasiverse-tools` | 734 | Internal build and test binaries. Not the tool protocol. |
| `wasiverse-manifest` | 660 | The catalogue of programs and their pinned hashes |

The Python library adds 10,468 lines of Python under `python/wasiverse/`.

**The engine is a step machine.** A caller starts a run and calls `step`. The step either finishes or returns a request the caller must answer: a file operation on a virtual mount, a tool call, an output flush, a sleep, a clock read, or random bytes (`HostRequest` in `crates/wasiverse-core/src/step.rs`).

**Each library answers those requests itself.**

- **Rust** (`crates/wasiverse/src/program.rs`, near line 496) refuses every tool call and answers every virtual file, clock, and random request with "not supported".
- **Node and Bun** drive the steps from JavaScript (`index.cjs`, 769 lines) and answer file requests in JavaScript (`lib/mounts.cjs`, 462 lines).
- **Python** drives the steps from Python (`_runner.py`, 1,411 lines) and answers file requests (`_mounts.py`, 1,168 lines) and tool calls (`_tool_host.py`, `_tool_schema.py`, `_tool_exec.py`, 2,235 lines together) in Python.

**The Python library does not use the Rust library.** `wasiverse-py` depends on `wasiverse-core`, `wasiverse-manifest`, and `wasiverse-wasi-p1`, and not on `wasiverse`. So Python resolves a program name, finds its files, checks its limits, and manages a session's lifetime in its own code (`_artifacts.py`, `_validate.py`, `_session.py`, `_snapshot.py`, `_packages.py`). The Rust library does the same things again in `program.rs`, `catalog.rs`, `session.rs`, and `listing.rs`. Node uses some of the Rust library and some code of its own.

## 2. The findings

### 2.1 Three front doors (the main one)

Every feature a developer sees is written once per library or is missing from one. The parity table made on 2026-12-17 shows the result: tools in Python only, virtual mounts in Python and Node, snapshot makers in Python only, async turns missing in Rust.

The work the owner has asked for (sessions, forks, and named tools in every library and three languages) would, on today's structure, be written three times and kept in step by hand. The recommendation the tools design already reached for tools alone (one shared protocol implementation, with each library only running the functions) is the right shape for everything.

### 2.2 The Rust crate is a library and a command at once

`crates/wasiverse/src/` holds the library (`front_door.rs`, `program.rs`, `session.rs`, `catalog.rs`, `download.rs`, `error.rs`) beside the command (`main.rs`, `args.rs`, `run.rs`, `listing.rs`, `compile.rs`, `verify.rs`). `run.rs` is the command's `run`, not the library's. A reader cannot tell which file is which from its name.

### 2.3 The engine carries things that are not the engine's

- **A network client.** `wasiverse-core` depends on `ureq` and holds `download.rs` (535 lines). The crate whose job is to keep a program off the network should not link an HTTP client. Downloading belongs with the catalogue.
- **Python's details.** A snapshot's origin records a standard-library hash and a `wasi_python` version, and its file begins `wasi-python snapshot`. The commit of 2026-12-17 added the program's name beside them. The fields should describe any program.

### 2.4 The Rust library exposes the engine and Wasmtime whole

`crates/wasiverse/src/lib.rs` has `pub use wasiverse_core as core`, and the engine has `pub use wasmtime`. Every type of the engine and of Wasmtime is then part of the Rust crate's public surface. A Wasmtime upgrade becomes a breaking change of `wasiverse`.

### 2.5 The Node library exposes its internals

`index.d.ts` exports `StepMachine`, `startWasm`, `startProgram`, `setWarningHandler`, and `resetStatsForTest`. The first three are the layer the library itself is built on. The last is a test hook.

### 2.6 The same thing has different names

| Thing | Python | Node and Bun | Rust |
|---|---|---|---|
| The entry point | module functions | `Engine` class and module functions | `Wasiverse` struct |
| A finished run | `Completed` | `RunResult`, `TurnResult` | `Completed` |
| Open a session | `Session("python")` | `openSession("python")` | `wv.open_session("python", ..)` |
| A folder grant | `Grant` | `HostGrantSpec` | `HostGrant` |
| A turn with options | `session.run(code, fuel=..)` | `session.run(code, {..})` | `session.run_with(code, ..)` |

The owner has ruled that option names follow each language's style. These are different: they are different nouns and verbs for one concept.

Inside the project the words also drift. A program is a "program" in the README and a "guest" in the folder `guests/`, the page `docs/wasiverse/guests.md`, and the public types. The place programs are kept is the "store", the "artifacts", and the "set". A saved session is a "snapshot", a "checkpoint", and an "image".

### 2.7 Python is two things in the code

Python is one of nine catalogue programs, and it is also a "Python set" (`Artifacts`, `artifact_dir()`, `artifacts()`, `artifacts=`), which is how wasi-python found its files. The code branches on it: `_resolve_python_target` and `_resolve_other_target`, "is for the Python program alone". What is special about Python should be flags on its catalogue entry (sessions, snapshots, a package listing, results), not a second way of finding files.

### 2.8 The repository's root still belongs to wasi-python

| At the root | Whose |
|---|---|
| `src/wasi_python/`, `pyproject.toml`, `tests/` (791 files), `CHANGELOG.md`, `wasi-python/` | wasi-python |
| `scripts/`, `recipes/` | The build of the Python program, which wasiverse ships |
| `python/`, `crates/`, `guests/`, `tests_wasiverse/`, `docs/wasiverse/`, `manifests/`, `conformance/` | wasiverse |

wasiverse's own tests and docs sit in folders named as the exception (`tests_wasiverse/`, `docs/wasiverse/`). The Python program's build is spread over `scripts/`, `recipes/`, and `guests/python/`.

`tests_wasiverse/run_legacy_parity.py` (761 lines) and `parity_map.toml` (715 lines) run wasi-python's own checks against wasiverse through a shim. The owner has ruled twice that wasiverse need not match wasi-python. Each API change on 2026-12-17 needed entries in that map.

### 2.9 What is in good shape

- The WASI layer and the engine are separate crates with clear jobs, with no async runtime and almost no unsafe code.
- The step machine is a sound core. It lets Python and Node answer a request with async code without the engine knowing about either.
- A conformance harness already exists (`conformance/`): 21 cases run through Rust, Python, Node, and Bun and compared byte for byte. It is the right tool for holding the libraries together, and it is small.
- The manifest holds what each program can do (`supports_sessions`, `supports_snapshots`, `has_host_door`) as data.

## 3. What I recommend

### 3.1 One front door

Move what a developer-facing feature needs into the Rust library, once:

- finding a program by name, its files, and its pins
- the limits and their defaults
- sessions, their idle and lifetime bounds, and snapshots
- the tool protocol: parsing a request, checking arguments, budgets, the call record
- virtual mounts that the library can serve itself (memory and zip)
- the loop that answers the engine's requests

The loop stays a step machine at the library's edge, one level higher than today's. The Rust library answers what it can alone. It hands the binding only the few things that need the caller's own code: run this tool with these checked arguments, ask the gate, serve this file operation from a caller's provider, deliver this output. Python and Node then keep their own async styles, and each is a thin layer: types, callbacks, and the idioms of the language such as `@tool` and `with`.

**What it buys.** A feature built once is in every library. The parity table stops being a list of work. Python's 10,468 lines shrink to the part that is about Python.

**What it costs.** It is a rewrite of the Python library's inside, which is the most tested part of the project. The Python test suite (582 passing checks on 2026-12-17) stays as the judge and must stay green without edits to what it asserts.

### 3.2 Smaller structural changes

1. Split the Rust crate's library from its command inside the crate: `src/cli/` for the command's files. `cargo install wasiverse` keeps working.
2. Move downloading out of the engine, to sit with the catalogue.
3. Stop re-exporting the engine and Wasmtime from the Rust library. Re-export the named types a caller needs.
4. Hide the Node library's internals.
5. Rename the internal `wasiverse-tools` crate, which frees the name for the tool protocol.
6. Make Python one catalogue program with flags, and retire the "Python set" from the public API.

### 3.3 One set of names

One glossary, used in code, docs, and every library: program, store, grant, mount, limit, fuel, tool, gate, session, turn, snapshot. "Guest" leaves the public surface, including `guests/` and the docs page's address. The entry object, the result type, and the session verb get one name each, cased for the language.

### 3.4 The repository

Decide whether wasi-python is still built from this repository after 0.1.0. If not, its package, its parity shim, and its own tests leave the root, wasiverse's tests and docs take the plain names (`tests/`, `docs/`), and the Python program's build gathers in one place beside the other programs.

## 4. The order I would do it in

1. The names and the public surface of each library, on paper, agreed with the owner. Everything else builds toward it.
2. The one front door, built under the existing Python tests, with the conformance harness grown to cover each feature in all four hosts.
3. Sessions, forks, and tools for JavaScript and Perl inside the programs, in parallel with step 2, since that work is in `guests/` and does not touch the libraries.
4. The repository layout last, as one mechanical move, when no feature branch is open.

## One-line version

One engine, one front door in Rust, thin Python and Node layers, one set of names, and a repository whose root is wasiverse's.
