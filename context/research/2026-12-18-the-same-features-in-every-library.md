# The same features in every library

- **Status:** research, 2026-12-18. What each library offers after the parity work, the gaps closed, the gaps left with their reasons, and the questions for the owner.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), a sub-agent of the session of 2026-12-18 that ran the night's work on wasiverse; the builder of the `parity` branch.
- **Read at:** `parity`, from commit `dbf2d6f3` (which holds `wasiverse-build` at `28b1273d`) through the Node and command commits after it, named where they matter.

Labels: **EXECUTED** means a check was run and its result read. **READ** means read in the code at that commit. **INFERRED** means concluded from what was read.

## The short version

The front door, the `wasiverse` crate, now decides most of what used to be decided once per library. It bounds tool calls, defaults the staging limit, holds the one determinism preset, gives each error its code, and ends an idle session at its next touch. Node and Bun now have results and figures. Every library's preset gives the same bytes, and a conformance case holds it.

Node now has the library's output callback, errno set, protocol version, counters, folder download, and raw-callback switch, and it refuses an option it does not take. The command names a program's environment and entry point.

What is left is either the owner's to decide (section 8), or work sized here and not built tonight. That work is the mount adapter written in each library, a timer for idle sessions, a zip mount in Node and Python, and the cut of the JavaScript layer.

## 1. What the front door now decides (EXECUTED)

Each row is decided once, in Rust, and every binding reads it.

| Decision | Where | Check |
|---|---|---|
| A call is refused before its gate or tool when the run is cancelled, its deadline is within 20 ms, or four calls are still running | `tools/bound.rs`, `drive.rs` `HostSide` | `tests/tools.rs` `a_stepped_run_with_four_calls_left_running_refuses_the_next_until_one_ends`; Node `an_async_run_leaves_at_most_four_calls_running_and_counts_them_down` |
| How long a binding may wait on a call: `Run::wait_limit`, `Session::wait_limit` | `drive.rs`, `session.rs` | Node `a_run_with_no_deadline_named_waits_the_libraries_sixty_seconds` |
| A call left running is counted and its end reported: `running_calls()` with `count()` and `ended()` | `tools/bound.rs` | `bound.rs` unit checks; Python's four-timeouts check (`818cddd1`) |
| A panicking tool or gate is an internal error at once and holds no slot | `tools/bound.rs` | `a_tool_that_panics_is_answered_as_an_internal_error_at_once_and_holds_no_slot` |
| The staging default: the smaller of the memory limit and 64 MiB; `None` or `null` means that default | `options.rs` `staged_bytes_limit()` | `the_staged_bytes_default_is_the_smaller_of_the_memory_limit_and_64_mib`; Node `bigint_options_hung_onStdout_and_staging_cap` |
| The determinism default (nothing fixed) and the one preset, `DeterminismConfig::deterministic(seed)` | `options.rs` | conformance `determinism_preset` on four hosts |
| Each error's stable code: `Error::code()` | `error.rs` | `an_unknown_name_and_an_empty_download_are_refused_naming_the_catalogue` |
| An idle session ends at its next touch: `Session::check()`, run by every turn and every Node use | `session.rs` | `an_idle_session_ends_at_its_next_touch_and_frees_its_memory` in Rust and Node |
| A snapshot made with the default deadline gets 600 s | `front_door.rs` | `snapshot_deadline` |

The staging limit is host memory. A `max_staged_bytes` the caller names is not bounded by the memory limit. The docs say so in Rust, in `index.d.ts`, and on the Node page.

## 2. The matrix (EXECUTED where a check is named, READ otherwise)

Each cell is the name, and the check that holds it where one exists. "absent" means the library does not offer it.

| Feature | Python | Node and Bun | Rust | The command |
|---|---|---|---|---|
| Run a program by name | `run` | `run`, `runAsync` | `Wasiverse::run` | `wasiverse run` |
| Run a module of your own | `run_wasm` | `runWasm` | `run_wasm` | absent |
| Store option | `store` | `store` | `store` (`6113f6ed`) | `--dir` |
| Download from a folder | `download(..., from_dir)` | `download(names, { fromDir })` (`fdf694a5`) | `download_from` (`a_program_downloads_from_a_folder_of_the_releases_files`) | `download --from` |
| Results and figures | `results=`, `figures=` | `results`, `figures` (`results_are_python_s_and_figures_come_with_them`, sessions `python-results-a-value-and-a-display-cut-to-the-room`) | `results: Results` | absent |
| A display cut or refused | `"displays"` in `truncated` | `displaysTruncated` | `displays_truncated` | absent |
| Tools, gate, record | yes | yes | yes | absent |
| Calls left running, four at most | front door | front door | front door | absent |
| Tool protocol version | `PROTOCOL` | `PROTOCOL`, checked against the native one | `tools::PROTOCOL` | absent |
| Determinism fields | `DeterminismConfig` (its default differs, see section 4) | `determinism` with the library's field names (`deterministic_replay_produces_identical_bytes_and_fuel`) | `DeterminismConfig` | `--seed`, `--virtual-clock`, built from the preset |
| Determinism preset | `DeterminismConfig.deterministic` (differs, see section 4); `_native.deterministic_preset` | `deterministic(seed)` | `DeterminismConfig::deterministic` | the same preset |
| Staging limit | per mount `max_bytes` (Python agent's) | `maxStagedBytes` | `max_staged_bytes` | absent |
| Raw callback for a module of your own | `allow_host_door` on `run_wasm` | `allowHostDoor` on `runWasm` | `allow_host_door` | absent |
| Idle session end | a reaper thread, and at a touch through the binding | at a touch (Node check) | `Session::check`, at a turn | absent |
| Error code | its own map | `ERR_WASIVERSE_` plus `Error::code()` | `Error::code()` | absent |
| A failed snapshot's details | parsed from the message (Python agent's) | `err.reason`, `err.completed` with `exitCode` and `trapped`, declared | `SnapshotFailed { reason, output }` | absent |
| Counters | `stats()` with `tool_threads_running` | `stats()` with `toolThreadsRunning` | `Stats.tool_threads_running` (`the_counters_include_the_tool_threads_running`) | absent |
| Output as it comes | `on_output` | `onOutput(chunk)` with `stream`, `data`, `cut` (`5391556f`) | `on_output` | absent |
| A zip mount | absent | absent | `MountSource::Zip` | absent |
| A stat's kind | `Stat(kind=)`, `"file"` or `"dir"` | `PathStat.kind`, the same values | `FileStat.file_type` (an engine type) | absent |
| Errno type | `Errno`, 21 names, `EOPNOTSUPP` read as `ENOTSUP` | `Errno`, the same 21 with `EBADF` and `ELOOP`, which Node's own adapter and file calls give, and the same alias; any other is `EIO` | `Errno` | absent |
| Unknown option keys | refused | refused by name | a type error | refused |
| The program's environment | `env=` | `env` | `env` | `--env KEY=VALUE`, repeatable; nothing of the command's own (`950aacf5`) |
| A module's entry point | `entrypoint=` | `entrypoint` | `entrypoint` | `--entrypoint` (`950aacf5`) |

## 3. Gaps closed on `parity` (EXECUTED)

- `store` is the store option's name in all three libraries.
- Rust has `download_from` and `Stats.tool_threads_running`. A snapshot made with the default deadline gets 600 s.
- The review findings H1 to L6 and N2 to N7 are fixed, each with a check seen failing first. The reviewer signed `01116051`.
- Node and Bun have results and figures, with `Display` and `displaysTruncated`.
- One determinism preset, in the front door. The command, Node, and the Python binding take it from there.
- `Error::code()` exists, and Node's code map is now one line that reads it.
- A step after a run ended is `INVALID` "the run has ended" in Node as in Rust.
- An idle session ends at its next touch in Rust and Node, and its memory goes back then.
- Node lost `WASIVERSE_NATIVE_ADDON` (no check or script used it), the unused `store_dir` getter, the `PathMountAdapter` export, and the stray `CONCURRENT_STEP` comment. The `host` option is called a raw callback.
- The front door's messages under `tools/` and the four named elsewhere no longer say frame budget, guest binary, guest digest, or door. The protocol's own diagnostics keep "frame", since `tool-protocol.md` defines it.

## 4. Gaps left, with reasons

**For the Python agent.** These are in `python/wasiverse/`, which this branch does not edit.
- `DeterminismConfig()` defaults `advance_on_poll_sleep=True`. Rust's default is false.
- `DeterminismConfig.deterministic` leaves `canonicalize_nans` false. The front door's preset sets it true. `_native.deterministic_preset(seed)` returns the front door's preset as a dict of the dataclass's fields. On an ARM Mac the conformance case passes for Python, because a division there already makes the canonical NaN. On x86 it will not pass until Python takes the preset. **INFERRED**
- The per-mount `max_bytes` should become a run and session option, `max_staged_bytes`.
- The session-ended reason and a failed snapshot's details should be read from the error's fields, not its message.
- `results` keeps `"displays"` in `truncated`. Rust and Node name it `displays_truncated`.
- A fuel limit on a turn of a session opened without fuel is enforced by the front door. Python's refusal of it is a leftover.
- Python's `_tool_host.py` is deleted (`7d40fea6`), so the front door's tool messages are the only ones.

**Node, built after the first draft of this memo.** `download(names, { fromDir })`, `stats().toolThreadsRunning`, `PROTOCOL`, and `allowHostDoor` (`fdf694a5`). A stat's `kind`, as Python names it (`fdf694a5`). `onOutput` in place of `onStdout` and `onStderr`, which are refused by their old names (`5391556f`). `Errno` with Python's closed set, and unknown option keys refused by name.

**Open, not fixed tonight.**
- A session past its idle bound reads differently by order. `close()` first gives `closed` as the reason, and reading `endedReason` first (a touch) gives `idle`. The bound is applied at the next use of either kind, and which use comes first is the caller's. One rule should name the reason, likely `idle` whenever the bound had passed.
- Rust and Node refuse an idle bound of zero. Python's `idle_s=0` should be refused the same way, which is the Python agent's change.
- A Node close during a step ends the session as `error`, `cancelled`, or `closed`, by whichever comes first of the step's own end, the interrupt, and the close. The check accepts the three and names why.

**Node, left.** A zip mount. Python has none either, so it is a gap in both, against Rust's `MountSource::Zip`.

**The command, built.** `--env KEY=VALUE` and `--entrypoint`, with a check that a variable of the command's own environment does not reach the program, and their rows on the command's page.

**The JavaScript cut, not started.** The owner ruled that a half-done cut is worse than none. The layer is now 1,739 lines: `index.cjs` 841, `lib/mounts.cjs` 438, `lib/errors.cjs` 162, `lib/tools.cjs` 151, `lib/platform.cjs` 147. It was 1,627 before tonight. It grew by results, `deterministic`, `Errno`, the key lists, and `onOutput`. The plan, file by file:
- `index.cjs` keeps the promises, `AbortSignal`, calling the caller's functions (`serveSync`, `serveAsync`, `race`, `driveSync`, `driveAsync`), and the classes that shape results. It loses `checkGrants`, `checkArgs`, `checkName`, `normalizeU64Opt` calls, and the key lists, which the native options reader can hold if it is given the caller's object less its functions. About 150 lines.
- `lib/errors.cjs` keeps the code-to-class mapping and `addDetail`. `normalizeU64Opt` and `assertNoBigInt` move to native, which reads a `BigInt` passed as text already. About 50 lines.
- `lib/tools.cjs` keeps `Tool`, `ToolError`, `ToolDenied`, and the wire form, which must see JavaScript values. The schema check is already native. About 10 lines.
- `lib/mounts.cjs` is the mount adapter, which stays per library for this release (section 5).
- `lib/platform.cjs` picks the platform package before the native addon can load. It must be JavaScript.
- The estimate is 200 to 250 lines removed, two to three hours with the checks, and no change to what a caller sees.

**Error codes.** The owner ruled that `Prepare` at the `Verify` and `Guest` steps (a file missing, or one that does not match its pins) gives `NOT_INSTALLED`, and `Prepare` at `Load` stays `RUNTIME`. The Python agent makes that change in `Error::code()`, and Node follows through its one-line map.

**Kept on purpose.** Node's `Symbol.for("wasiverse.testCatalog")`. The Node page's examples call the module's own `run`, which uses the default front door. On a machine whose built programs differ from their pins, the page check must point that default front door at the catalogue pinned to the built files. No public option reaches the default front door, so the key stays. It is a symbol, not enumerable, and not in the types.

**Node's snapshot details still travel in the message.** The native layer cannot attach fields to a napi error without the environment at every call site. It puts the details after the code as base64 JSON, and JavaScript moves them to `err.reason` and `err.completed`. The fields are now declared. The front door gives them as data. Only the hop from Rust to JavaScript is text.

## 5. Two pieces of shared logic still written per library

**The mount adapter.** A mount the caller serves (Python's providers, Node's path and handle sources) is adapted in each library: open, stat, read whole, write back on close, and the staging count. Moving it into the front door needs a path-provider trait and, for stepped runs, path events with a small state machine for each open (stat, then read, then write back on close). That is about 500 lines of Rust with checks. It would remove about 330 lines of JavaScript and Python's own adapter. Three to four hours. The owner kept it per library for this release.

**A timer for idle sessions.** Today a session idle past its bound ends at its next touch, its close, or its drop, in every library. Python also ends it on a reaper thread. A timer in the front door needs each session's machine behind an `Arc<Mutex>`, a registry of weak handles in the `Wasiverse`, and one reaper thread per `Wasiverse`, started when the first session opens and stopped on drop. The reaper would use `try_lock`, so it never waits on a turn. That is 250 to 350 lines of Rust with checks. It is structural (a new thread and shared mutable state outside the process state module), so it needs a review before it is built. It would let Python delete its reaper. What it buys is memory freed with no call at all. In Rust and Node, a drop or a close already does that.

## 6. Names across the libraries, brought up to date (READ)

| Concept | Python | Node | Rust |
|---|---|---|---|
| Store option | `store` | `store` | `store` |
| Compile cache | `cache_dir` (False turns it off) | `cacheDir` and `disableCache` | `cache: Cache` |
| Pooling | none (chosen by memory) | `pooling` | `pooling` |
| Fuel | `fuel` | `fuelLimit` | `fuel_limit` |
| Arguments | `argv` | `args` | `args` |
| Determinism | `DeterminismConfig` | `DeterminismOptions` with the library's field names, `deterministic(seed)` | `DeterminismConfig`, `deterministic(seed)` |
| Results | `results=`, `figures=` | `results`, `figures` | `results: Results` |
| A display cut or refused | `"displays"` in `truncated` | `displaysTruncated` | `displays_truncated` |
| Why a session ended | `ended` (not on the public list) | `endedReason` | `ended()`, `check()` |
| The session's own `/` | `private_root` | absent | `private_root()` |
| Snapshot check | `snapshot.check()` | `snapshot.check()` | `wv.check_snapshot(&snapshot)` |
| Staged bytes | `max_bytes` per mount | `maxStagedBytes` | `max_staged_bytes` |
| Raw callback | `allow_host_door` on `run_wasm` | `allowHostDoor` on `runWasm` | `allow_host_door` |
| Error code | its exception classes | `err.code` | `Error::code()` |
| Output callback | `on_output` | `onOutput` | `on_output` |
| File errors from a mount | `Errno` | `Errno` | `Errno` |

**An open naming question for the owner: the mount sources.** The adapter stays per library for this release, but its names are promises.
- Python: `FileProvider`, `WritableFileProvider`, `HandleFileProvider`, and `Stat`.
- Node: `MemorySource`, `PathSource`, `HandleSource`, and `PathStat`.
- Rust: `MountSource` and `MountProvider`.

One set of words would let a page describe all three at once. A rename now is cheap. After 0.1.0 it breaks callers.

## 7. Design choices, not gaps

- `fuel`, `fuelLimit`, and `fuel_limit`, and every other difference the README's tables show, are the owner's choice.
- Rust keeps `wv.check_snapshot(&snapshot)`. `Snapshot` is the engine's type and a check needs a store.
- Each library writes units in its own idiom: seconds in Python, milliseconds in Node, `Duration` in Rust.
- The tool protocol's diagnostics keep the word "frame".

## 8. For the owner

- **`stubs`** is Python's alone. It writes each tool as a Python `def` with its signature and docstring, for a prompt. Building it in the front door means one generator for each target language's stub syntax. Python's and JavaScript's would be about 150 lines of Rust each.
- **`OutputFeed`** is Python's alone. It is an iterator over a run's output while the run goes on. Node's equivalent would be an async iterator over `onOutput`, about 80 lines of JavaScript. Rust's would be a channel receiver, about 60 lines.
- **The command has no sessions, snapshots, or tools.** Each is a front-door feature with no command form yet. Sessions need a line protocol on standard input, and tools need a way to name a host command per tool. That is a design question first, then a few hundred lines.
- **`Completed` has no peak memory in Python and Node.** Rust's `Completed` carries `peak_memory_bytes`, and Python's binding reads it, but neither surface shows it. Adding it is a field in each.
- **The mount-source names**, above.
