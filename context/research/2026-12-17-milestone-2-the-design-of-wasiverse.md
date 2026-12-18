# Milestone 2: the design of wasiverse

- **Status:** a proposal, 2026-12-17. The owner approved choices 1 to 4 of section 2.6 the same day, each as proposed (`context/decisions.md`). Choices 5 to 7 stand at the proposed defaults until the owner says otherwise. Building waits on the owner's word.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), the session of 2026-12-17 that rewrote the README with the owner.
- **Stands on:** [the architecture of wasiverse before 0.1.0](2026-12-17-the-architecture-of-wasiverse-before-0-1-0.md).

Labels: what this memo says of the code as it stood (the "Today" columns, the crates' present names) is **READ** at commit `4d74badf`. The names, layers, layout, and order of work are a proposal, **INFERRED** from that reading and the owner's rulings. Nothing here was EXECUTED.

## The short version

The owner ruled three things on 2026-12-17. One Rust front door, with Python and Node as thin layers. wasi-python moves to a side folder and can be released on its own. Each concept gets one name in every library.

This memo proposes the names, each library's public surface, the crates, the repository's layout, and the order of work. Section 2 is the part the owner approves first. Everything else builds toward it.

## 1. The words

One word for one thing, in code, docs, and every library.

| Word | Meaning | Words it replaces |
|---|---|---|
| program | One of the catalogue's WebAssembly programs, such as `python` or `jq` | guest |
| catalogue | The list of programs and their pinned hashes | manifest, in public text |
| store | The folder where downloaded programs are kept | artifacts, artifact dir, set |
| run | One execution of a program, from start to exit | call |
| grant | A folder on your machine that a program may use | host grant |
| mount | A folder served by your code or from memory | virtual mount |
| limit | Time, fuel, memory, output, file calls, open files | budget |
| fuel | The count of WebAssembly instructions a run may use | |
| tool | A named function of your application that a program may call | |
| gate | Your function that sees each tool call first and may refuse it | |
| raw callback | One function that receives a program's bytes and returns bytes | host door, door |
| session | One interpreter kept alive across calls | |
| turn | One piece of code run in a session | |
| snapshot | A session's memory, saved | checkpoint, image |

"Guest", "door", "image", and "artifacts" stay as internal words inside the engine where they already are. They leave every public name, option, error message, and docs page.

## 2. The public surface

The same nouns and verbs in each library, cased for the language. Option names keep each language's style, as the owner ruled (`deadline_s`, `deadlineMs`, `deadline`).

### 2.1 The entry point

| | Python | Node and Bun | Rust |
|---|---|---|---|
| The common case | functions on the module | functions on the module | methods on a value |
| A custom store or cache | `wasiverse.Wasiverse(store=..)` | `new Wasiverse({ store })` | `Wasiverse::from_parts(..)` |

One name, `Wasiverse`, for the object that holds a store and a compile cache. Python and Node also offer every verb as a module function that uses a default one. Rust has no hidden default, as is usual there: `let wv = Wasiverse::new()?`.

Node's `Engine` becomes `Wasiverse`. Python gains the class and loses the per-call `artifacts=` and `cache_dir=` options, which move onto it.

### 2.2 The verbs

| Verb | Python | Node and Bun | Rust |
|---|---|---|---|
| Fetch programs | `download(programs)` | `download(programs)` | `wv.download(&[..])` |
| Run a program | `run(program, args, **options)` | `run(program, args, options)` | `wv.run(program, &args, RunOptions)` |
| The same, without blocking | `run_async(..)` | `runAsync(..)` | see 2.6 |
| Run your own WebAssembly file | `run_wasm(wasm, args, ..)` | `runWasm(..)` | `wv.run_wasm(..)` |
| Open a session | `open_session(program, **options)` | `openSession(program, options)` | `wv.open_session(program, SessionOptions)` |
| Run a turn | `session.run(code, **options)` | `session.run(code, options)` | `session.run(code, TurnOptions)` |
| Save a session's memory | `session.snapshot()` | `session.snapshot()` | `session.snapshot()` |
| End a session | `session.close()` | `session.close()` | `session.close()` |
| Start from a snapshot | `open_session(program, snapshot=s)` | `openSession(program, { snapshot })` | `SessionOptions { snapshot, .. }` |
| Keep a snapshot | `s.save(path)`, `Snapshot.load(path)` | the same | the same |
| Make a snapshot from code | `make_snapshot(program, code, ..)` | `makeSnapshot(..)` | `wv.make_snapshot(..)` |
| List a program's packages | `packages(program)` | `packages(program)` | `wv.packages(program)` |
| List the programs | `catalog()` | `catalog()` | `wv.catalog()` |
| Read a program's manual | `manual(name)` | `manual(name)` | `wv.manual(name)` |
| Read the counters | `stats()` | `stats()` | `wv.stats()` |

Four changes from today that a reader of the README would see:

1. **`open_session` everywhere.** Python's `Session("python")` becomes `wasiverse.open_session("python")`. It still works with `with`. `Session` stays as the type's name.
2. **`snapshot()` replaces `checkpoint()`.** One word for the thing and the act. The README's "take a checkpoint" becomes "take a snapshot".
3. **`make_snapshot` takes the program first** and `make_package_snapshot` folds into it as `make_snapshot("python", packages=[..])`.
4. **Rust's `run_with` goes.** A turn takes its options, as a run does.

### 2.3 The types

| Thing | Name in every library | Today |
|---|---|---|
| A finished run or turn | `Completed` | Node has `RunResult` and `TurnResult` |
| A folder grant | `Grant` | Node has `HostGrantSpec`, Rust has `HostGrant` |
| A grant's two paths | `host_path`, `sandbox_path` | Python has `host`, `guest`; Node has `hostPath`, `guestPath` |
| A mount | `Mount` | Python and Node also have `HandleMount` |
| A catalogue entry | `Program` | |
| A package | `Package` | |
| A session | `Session` | |
| A snapshot and where it came from | `Snapshot`, `SnapshotOrigin` | |
| A tool and one call of it | `Tool`, `ToolCall` | Python only |
| The record of tool calls | `ToolRecord`, `ToolOutcome` | Python only |
| A piece of streamed output | `OutputChunk` | |

`Program`'s fields become what a caller asks about: `name`, `aliases`, `version`, `licence`, `description`, `installed`, and four yes-or-no fields, `sessions`, `snapshots`, `tools`, and `packages`. `tier`, `exec_model`, and `has_host_door` leave the public type.

### 2.4 The errors

One set, with the same names and the same messages.

| Error | When |
|---|---|
| `UnknownProgram` | The name is not in the catalogue |
| `NotInstalled` | The program is in the catalogue and not in the store |
| `NotSupported` | The program has no sessions, snapshots, tools, or package listing |
| `SessionEnded` | A call on a session that is closed, idle too long, or past its lifetime |
| `SnapshotMismatch` | A snapshot given to another program, or to a changed file |
| `SnapshotFailed` | A snapshot could not be made |
| `ToolError`, `ToolDenied` | A tool failed, or the gate refused the call |

Python's `ArtifactsMissing` becomes `NotInstalled`. Node's `ERR_WASIVERSE_NOT_OFFERED` becomes `NOT_SUPPORTED`. A wrong argument stays each language's own error (`TypeError` and `ValueError`, a `TypeError` in Node, `Error::Invalid` in Rust).

### 2.5 What leaves the public surface

- **Python:** `Artifacts`, `artifacts()`, `artifact_dir()`, `artifacts=`, `ArtifactsMissing`, and the `snapshot=True` and `snapshot=False` switch. The fast-start Python file becomes how Python starts, with no option.
- **Node:** `StepMachine`, `startWasm`, `startProgram`, `resetStatsForTest`, `setWarningHandler`, and the by-bytes `openSession`.
- **Rust:** the re-export of the whole engine and of Wasmtime. The crate re-exports the named types above.

### 2.6 Choices that are the owner's

1. **The entry object's name.** `Wasiverse` is proposed. `Engine` is Node's name today. `Sandbox` reads well and could be mistaken for one running program.
2. **`open_session` or a constructor.** `open_session` is proposed for one verb everywhere. The other way keeps `wasiverse.Session("python")` in Python, as the README has it, and uses `new Session("python")` in Node.
3. **`snapshot` or `checkpoint`.** `snapshot` is proposed. The README uses both today.
4. **`Completed` or `RunResult`.** `Completed` is proposed. Two of the three libraries use it.
5. **Async in Rust.** Proposed: the Rust crate stays blocking, with a cancel handle, and takes no async runtime. A caller wraps a call in its own runtime's blocking task. The other way adds a feature flag and an async runtime to the crate.
6. **The grant's field names.** `host_path` and `sandbox_path` are proposed.
7. **`root=`.** It gives a program a private scratch folder as its `/`. It needs a plainer name, perhaps `scratch=True`. Not yet studied.

## 3. The layers

```
your application
      |
Python layer        Node layer          (types, callbacks, @tool, with)
      |                 |
wasiverse-python    wasiverse-node      (bindings: no logic of their own)
      \                 /
           wasiverse                    (the front door, and the command)
           /        \
wasiverse-catalog    wasiverse-core     (programs and pins)   (the engine)
                          |
                    wasiverse-wasi      (the system calls a program may make)
```

### 3.1 The crates

| Crate | Today | Change |
|---|---|---|
| `wasiverse-wasi` | `wasiverse-wasi-p1` | Renamed. No other change. |
| `wasiverse-core` | the same | Loses the download code and its network client. A snapshot's origin describes any program. |
| `wasiverse-catalog` | `wasiverse-manifest`, plus the engine's `download.rs` and `artifacts.rs` | The catalogue, the pins, the store, downloading, and verifying, in one place |
| `wasiverse` | the same | The one front door. The command's files move to `src/cli/`. |
| `wasiverse-python` | `wasiverse-py` | Depends on `wasiverse`, not on the engine |
| `wasiverse-node` | the same | Depends on `wasiverse` alone |
| `wasiverse-dev` | `wasiverse-tools` | Renamed. Internal build and test binaries. |

The owner chose a shared crate for the tool protocol. With one front door, the protocol is a module of it, `wasiverse::tools`, and every library already depends on that crate. It is written once, which is what the choice was for. A separate crate would add nothing.

### 3.2 The front door's loop

The engine hands back eight kinds of request. The front door answers the ones it can alone: memory and zip mounts, output it is collecting, clocks, random bytes, and a tool call's parsing, argument checks, and budgets.

It hands a library only what needs the caller's code, as a short list of events:

| Event | The library does |
|---|---|
| Call a tool | Run the function with arguments that are already checked, and return its value |
| Ask the gate | Call the gate, and return yes or no |
| A raw request | Call the raw callback with the bytes |
| A file operation | Serve it from the caller's own mount provider |
| Output | Deliver the chunk, when the caller asked for streaming |

A library that only wants the blocking form calls `run` with callbacks. A library with an event loop steps through the events itself, as Python and Node step through the engine today. Both async styles keep working.

## 4. The repository

```
crates/              the seven crates
python/              the Python layer of the wheel
programs/            how each of the nine programs is built
tests/               wasiverse's tests
conformance/         the cases every library must answer alike
docs/                wasiverse's pages
release/             how a release is made
wasi-python/         wasi-python, whole: its package, tests, docs, and changelog
```

- `guests/`, `scripts/`, and `recipes/` gather under `programs/`. wasi-python ships the same Python program, and its build reads it from there.
- `tests_wasiverse/` becomes `tests/`. `docs/wasiverse/` becomes `docs/`. `docs/wasiverse/guests.md` becomes `docs/programs.md`, which changes that page's address.
- wasi-python's `src/`, `tests/`, `pyproject.toml`, `CHANGELOG.md`, and docs move under `wasi-python/`. The package suites that test the Python program itself (`tests/upstream/`) stay with the program, since both products rely on them.
- The shim that runs wasi-python's checks against wasiverse is retired, after its checks that still say something true of wasiverse are written as wasiverse's own.

## 5. The order of work

Each stage ends green, is reviewed by a fresh agent, and is merged before the next begins.

| Stage | What | Proof it is done |
|---|---|---|
| 2.0 | The names in section 2, approved | The owner's word |
| 2.1 | `wasiverse-catalog` out of the engine. The front door's loop and events. The Rust library on the approved surface. The command under `src/cli/`. | Rust tests. The command behaves as before. |
| 2.2 | Python onto the front door, one feature at a time: runs, grants and limits, mounts, sessions and snapshots, tools. The Python code each one replaces is deleted in the same change. | Python's checks pass with no change to what they assert, apart from the approved renames |
| 2.3 | Node onto the front door. Its internals leave the public surface. | Node and Bun tests |
| 2.4 | Tools in the front door, then in Rust and Node. Python's tools move last, after a test shows the same bytes for the same requests. | The differential test |
| 2.5 | Inside the programs: sessions, snapshots, and tools for JavaScript and Perl. The ripgrep build fix. Runs beside 2.1 to 2.4, since it touches other files. | Each program's own suite, built on macOS and on Linux |
| 2.6 | Every README example as a conformance case, in each library and each language it claims | The harness, in CI, on the release's own files |
| 2.7 | The repository layout, as one mechanical move | Every check passes from the new paths |

Stages 2.1 to 2.4 change the same files and run one after another. Stage 2.5 runs beside them.

## 6. Risks

- **The Python rewrite.** It is the most tested code in the project. Each feature moves alone, and the old Python code is deleted only when its checks pass on the new path.
- **Async and the Python lock.** The front door's loop must let Python release its lock while a program runs and take it again for a callback. The engine's bindings do this today. The stage starts with a small proof of a tool called from an async Python function.
- **Scope.** This is a larger change than the feature list of this morning. The gain is that every later feature is built once.

## One-line version

Agree the names, build one front door in Rust, move Python and Node onto it a feature at a time, build the JavaScript and Perl work beside it, and move the folders last.
