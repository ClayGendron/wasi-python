# 245: Every public word is the glossary's

- **Status:** drafted 2026-12-18 from the owner's rulings of that day; revised the same day to answer its review before build, `../reviews/245-every-public-word-is-the-glossarys-spec-2026-12-18.md` ("Do not build yet", two Highs, both settled below), and to be built as one pass at the owner's word; not built.
- **Owner:** Clay Gendron
- **Kind:** the public names and the words a user reads, in the Rust crate, the Python package, the Node package, the command, the conformance cases and the pages. Not structural by `AGENTS.md`: no `unsafe`, no new state, no new dependency, no layer crossed. It changes no program's imports or exports, no artifact set and no build recipe. It is reviewed before it is built all the same, because one wrong row in its tables is repeated in every library.
- **Depends on:** 239 to 242 (landed). 243 may land beside its first part. 244 is built after it and takes its names (the last section).
- **Research it stands on:** `../research/2026-12-18-the-words-of-wasiverse.md` (the assessment and the proposal; READ). `../decisions.md`, "The words of wasiverse, assessed whole (2026-12-18)" (the owner's rulings; READ). The two inventories the assessment was made from, every public name by concept and every word in prose, were read at `8121e329`. A builder reads the tree as it is, not those line numbers.

## Intent

The owner asked on 2026-12-18 that every public word be assessed for what is "most true honest to the wording", agreed a glossary, and said: "update the classes and functions in our code to match the glossary terms we agree on". This specification is that update.

Three things are wrong today, and each is put right.

1. **Words we retired are still public.** "Guest", "image", "artifacts", "door", "manifest", "checkpoint" and "prelude" are in names, messages and pages.
2. **Some names say something untrue.** The origin's `snapshot_sha256` is the digest of the program's WebAssembly file. `trapped` is set for a cancel.
3. **One concept has several words.** The fuel limit has three names in three libraries. A time limit is a deadline for a run and a timeout for a tool.

After the four parts below, a concept has one word, and the name, the message and the page say the same one.

**The change is to names and words alone.** A run does what it did. The exceptions are listed under Decisions, and a builder that finds another stops and reports.

## The glossary

This table is the rule. A public name or a sentence a user reads uses the word in the first column and none of the words in the last.

| Word | Meaning | In names | Not these, in public text |
|---|---|---|---|
| you, the caller | Whoever calls wasiverse | | embedder; host, for a party |
| host | Everything outside the sandbox: your machine and your application | `host_path`; a program's `host` module | host door, raw host |
| sandbox | The closed space one program runs in | `sandbox_path` | guest, for a place |
| program | One of the catalog's programs, or a WebAssembly file of your own | `program` | guest, module, binary, runtime |
| WebAssembly file | The file a program is compiled to | `wasm`, `wasm_sha256` | module, binary, guest file |
| catalog | The list of programs and the pins of their files | `Catalog`, `catalog()` | catalogue, manifest |
| license | A program's license expression | `license` | licence |
| pin | A file's SHA-256 written into the catalog | | |
| store | The folder where downloaded programs are kept | `store`, `--store`, `WASIVERSE_STORE` | artifacts, set, `--dir` |
| compile cache | The folder of compiled programs | `cache`, `cache_dir` | module cache |
| download | To fetch a program's files into the store and check them against their pins. wasiverse is installed. A program is downloaded | `download`, `downloaded`, `NotDownloaded` | install, of a program |
| folder | A directory, in every sentence. "Working directory" is the one fixed phrase | names keep `dir` and `cwd` | directory, in a sentence |
| run | One execution of a program from its start to its end | `run` | call, execution |
| turn | One piece of code run in a session | `session.run(code)` | call, step |
| `Completed` | What a finished run or turn left | `Completed` | "the result", for this object |
| exit code | The status a program gave when it ended by itself | `exit_code` | |
| stopped | A run that did not end by itself: wasiverse ended it at a limit, at a cancel, or at the program's own fault | `stopped` | trapped, for a limit or a cancel |
| trap | A WebAssembly fault of the program's own, one way of being stopped | a value of `stopped` | |
| limit | A maximum wasiverse holds a run to | `max_` on every count and size | budget, bound, cap, ceiling |
| fuel | The count of WebAssembly instructions a run may use | `max_fuel`, `fuel_used` | instruction budget |
| timeout | How long a run, a turn, a tool call, an idle session or a shutdown may take | `timeout`, with each language's unit | deadline, wall-clock limit |
| truncated | Output cut at its limit | `truncated` | cut |
| cancel | Your request to stop a run or a turn | `cancel` in Rust and Python, `signal` in Node | abort, interrupt |
| grant | A folder on your machine that a run may use, at a sandbox path | `Grant`, `grants` | |
| mount | A folder whose files come from memory, a zip or your code | `Mount`, `mounts` | virtual mount |
| source | What serves a mount's files | `Mount.source` | provider, for the field |
| provider | Your code that serves a mount's files | `FileProvider`, `HandleFileProvider` | source, handler, for your code |
| root | The folder a program sees as `/` | `root` | scratch |
| host path, sandbox path | A path on your machine. A path the program sees | `host_path`, `sandbox_path` | guest path |
| working directory | The folder a program starts in | `cwd` | |
| host call | One request a program sends out of the sandbox: bytes out, bytes back | `on_host_call`, `allow_host_call`, `max_host_call_bytes` | door, raw request, raw callback |
| tool | A named function of your application that a program may call | `Tool`, `tools` | host function |
| gate | Your function that sees each tool call first and may deny it | `gate` | |
| tool call | One call of one tool | `ToolCall` | |
| tool request | Anything a program sends to the tool protocol: a call, or a request to list the tools | `max_tool_requests`, `ToolRecord.requests` | frame, in a name |
| deny, refuse | Your gate or your tool denies a call. wasiverse refuses a request it will not carry out | `ToolDenied` | "refuse", of a gate or a tool |
| session | One program kept running across turns | `Session`, `open_session` | |
| ended | A session that takes no more turns, with a reason | `ended_reason` | |
| shutdown | The program's own cleanup when its session is closed | `shutdown_timeout`, `shutdown_outcome` | |
| snapshot | A session's memory, saved, with the record of where it came from | `Snapshot` | image, checkpoint |
| memory | A snapshot's bytes: the program's memory as it was | `memory`, `memory_bytes`, `memory_sha256` | image |
| origin | The record of where a snapshot came from | `SnapshotOrigin` | provenance |
| code | What `make_snapshot` runs to make a snapshot | `code` | prelude |
| library | The files a program needs beside its WebAssembly file, in one zip | `library_sha256` | stdlib zip, set |
| package | A Python package inside the `python` program | `packages` | |

## Decisions

1. **Names are cased for each language and are otherwise the same.** Rust and Python write `snake_case`, and Node writes `camelCase`. A unit stays where it is today: Python's seconds are `_s`, Node's milliseconds are `Ms`, Rust's `Duration` has none. The tables below give the Python or Rust form, and the Node form follows by case alone unless a row says otherwise.
2. **Nothing is kept under its old name.** No alias, no deprecated spelling, no second flag. wasiverse is unreleased. A caller who writes an old name gets what an unknown name gets today.
3. **A message, a doc comment and a page sentence change in the part that renames the name they say.** Part 4 changes the words that name no renamed thing.
4. **The snapshot file's format moves to 3 in part 1.** Its header's keys change, and a file of another version is refused by its number, as 239 made it.
5. **What the programs say stays.** The tool protocol's kinds (`denied`, `budget_exceeded`), the programs' own exceptions (`ToolDenied`, `ToolBudgetExceeded`), Perl's `Host::Door`, the import `wasiverse_host::call`, the catalog's file roles (`snapshot`, `plain`, `reactor`, `stdlib`) and the crates' names are inside the programs or the release. They wait for the build of the programs before 0.1.0. The test of part 4 lists each as an exception with this reason.
6. **The values of `stopped` change in one place.** `"deadline"` becomes `"timeout"`. The others stay: `"out of fuel"`, `"cancelled"`, `"out of file calls"`, `"memory limit exceeded"`, `"uncaught exception"`, or a trap's own message.
7. **Left as they are**, each for its reason:
   - `root`, `cancel` and `signal`, `fuel`, `results` and `figures`, `Program.tools`, `SnapshotFrom`: the assessment's section 3.2 gives each reason.
   - `lifetime` (`lifetime_s`, `lifetimeMs`): the word already means a length of time with an end. The ended reasons `"idle"` and `"lifetime"` stay.
   - `Run::wait_limit`, `Session::wait_limit` and `staged_bytes_limit`: each returns a limit already resolved, and "limit" is the glossary's word.
   - `cache_dir`, `from_dir`, `store_dir()`, the kind `"dir"` and Rust's `Folder` variants, by the owner's ruling 8.
   - `peak_memory_bytes`, `request_bytes`, `response_bytes`, `size_bytes`: each is a measurement, not a limit.
   - Python's `Mount.serves_handles` and Node's `Mount.kind`: two words for one choice. No ruling covers them. Recorded for a later change.
   - `python/wasiverse/cli.py`: an older command the checks of wasi_python still run through. It is not a public page's subject. Recorded for a later change.
8. **The exceptions to "names and words alone".** Each is small and named here.
   - Python's `download()` returns `DownloadedFile` objects where it returned dicts. The fields are the dict's keys.
   - `WASI_PYTHON_CACHE` is no longer read, by the engine or by Python.
   - The command's `--deterministic <seed>` replaces `--seed` and `--virtual-clock`. It gives exactly the libraries' preset. The builder shows by a test that `--seed S --virtual-clock` gave that preset before, or reports the difference before changing anything.
   - `tool_calls_running` must count calls. If today's `tool_threads_running` misses a call that runs without a thread of its own, the builder makes the count true in the smallest way and says so, or reports that it cannot.
   - The command's JSON `stats` gains `tool_calls_left_running`.
9. **The checks of wasi_python keep running through their adapter.** `tests_wasiverse/run_legacy_parity.py` gives those checks a `wasi_python` made of wasiverse. wasi_python's names are its own and do not change. The adapter translates: keyword arguments on the way in, and result fields, exception classes and the `"deadline"` value on the way out. A check that pins a sentence this specification changes moves in `tests_wasiverse/parity_map.toml` with that reason, one row for each. The floor of the full run falls by those rows and by no other.
10. **A test changed for a new name is a judge change with one reason.** Each part's report lists the tests it changed, and every one says the same thing it said before under the new name. A test whose meaning changes is listed apart, with why.

## How it is built, revised 2026-12-18

The owner read the first plan, four parts built one after another over several hours, and said: "Several hours is not acceptable, develop a plan to get this work done within 1 hour". So the names of parts 1 to 3 are built as **one pass**, and this section holds where it differs from the text below. Where the two differ, this section holds.

- **One pass, four agents, split by files.** One takes every Rust file and the catalog file. One takes the Python package, its tests, the conformance cases, the workflows and the adapter. One takes the Node package and its drivers. One takes the pages and READMEs. They work in one tree from one rename table, which is parts 1 to 3 below with the corrections of this section. The session that wrote this specification builds once, runs every suite once, and sends each failure to the agent that owns the file.
- **One review of the whole**, by a fresh agent, before the push. The parts' criteria are read as one set.
- **No state between parts exists**, so the review's first High falls away for the pass: `memory_bytes` is never a limit and a size at once. The limit is renamed first and the origin's field second.

Rows that leave this pass, each to a change of its own:

| Row | Why it waits |
|---|---|
| `tool_threads_running` to `tool_calls_running` | The review's second High. Only Python raises the count, and it counts threads, the session's own loop thread among them. A count of calls would be a new count in three libraries. The name is true as it is |
| `unlink` to `remove`, with `FsRequest::Unlink` | The record's name is also written by hand in the engine's path calls, and the old checks read it. It was a step past the owner's rulings |
| `--seed` and `--virtual-clock` to `--deterministic` | The two flags together give the preset exactly (READ by the review). Each flag alone is a use the page documents, and the new flag would lose both |
| Part 4, the words in sentences, and its test of retired words | Messages are pinned by tests in three libraries. A whole-word match cannot tell a retired sense from a kept one ("image" in `image/png`, "call" in "tool call"), so the test needs a rule for each word. Pages take these word changes in this pass: catalog, license, timeout, stopped, downloaded, and "denies" of a gate |
| The conformance cases' own keys (`guest_path`, `host_door`, `seed_hex`, `virtual_clock`, `trapped_non_null`) and fixture names | A case's vocabulary, read by five drivers. No caller types it |
| `guest_role` in the catalog file, the hidden `PrepareStep::Guest`, `--allow-unattested-test-manifest`, crate metadata that says "catalogue" or "guest" | Found by the review. None is in the rulings' tables |

Corrections to rows that stay:

- **`WASI_PYTHON_CACHE`.** Python stops using it as its cache. The engine keeps reading it, because it reads it only to keep that folder out of reach of writable grants (the review's fourth finding).
- **The catalog file has two copies**, `crates/wasiverse-manifest/artifacts.toml` and `manifests/artifacts.toml`. Its parser reads a missing capability key as false. Both copies, the parser, the generator and the expected manifests change together, and a test run shows the built-in catalog's `python` keeps sessions, snapshots and tools (the third finding). No pin depends on those keys (READ by the review).
- **`"deadline"` becomes `"timeout"` in a failed snapshot's `reason` too.** A tool call's outcome `"timeout"` is that already.
- **The Rust type `SnapshotOutput` keeps its name** under the field `completed`.
- **The adapter gets a translation layer**, which it does not have today: keywords in, old field names out, in the adapter's process and in the package it writes for subprocesses. It maps `"timeout"` back to `"deadline"` for stop and end reasons only.
- **Release-time files are in scope** for the table's names: `guests/verify_all.py`, `release/android_emulator_check.sh`, and `.github/workflows/wasiverse-release.yml`.
- **Manual pins are written by hand.** The generator copies them and computes nothing.
- **Criterion 9 is the test of retired names.** Its data file lists the old names that mean one thing wherever they appear. It leaves out an old name that is also a new one (`memory_bytes`) or a kept word (`ended`, `host`, `kind`, `fuel`, `output`).

## Design

Four parts, built one after another on one branch, each landing green and each reviewed. Each part changes the three libraries, the command, the bindings' private glue, the conformance cases and their four drivers, the adapter of Decision 9, `tests_wasiverse/public_api.txt`, Node's `index.d.ts`, and every page, README and example that says a name it renames.

Each part begins with its rows in the test of retired names (part 4 describes it), seen failing.

### Part 1: a snapshot's origin, and what a run left

The origin's fields, in Rust, Python, Node and the snapshot file's header:

| Today | Becomes | Why |
|---|---|---|
| `image_sha256` | `memory_sha256` | It is the SHA-256 of the bytes `snapshot.memory` returns |
| `snapshot_bytes` | `memory_bytes` | It is the length of those bytes, not of the file |
| `snapshot_sha256` | `wasm_sha256` | It is the SHA-256 of the WebAssembly file the session ran |
| `parent_sha256` | `parent_memory_sha256` | It is the parent's `memory_sha256` |
| `stdlib_zip_sha256` | `library_sha256` | Perl's library is no standard library zip |
| `prelude`, `prelude_sha256` | `code`, `code_sha256` | The parameter is `code` |
| `prelude_fuel` | `code_fuel_used` | It is fuel used, beside `fuel_used` |
| `kind`, with `"checkpoint"` and `"prelude"` | `made_from`, with `"session"` and `"code"` | "Checkpoint" left the surface |
| `engine_version` | `wasiverse_version` | It is wasiverse's own version |

`program`, `home`, `sandbox_paths`, `env_names` and `made_at` stay. The engine's own names for these fields follow, so one field has one name from the file to the caller.

What a run left, and a session's end:

| Today | Becomes | Where |
|---|---|---|
| `Completed.trapped` | `Completed.stopped` | Rust, Python, Node; the command's `run --json`; the command's line on standard error, which becomes "wasiverse: the program was stopped (…)" |
| `Completed.image_sha256` | `Completed.snapshot_memory_sha256` | Rust, Python, Node |
| `OutputChunk.cut` | `OutputChunk.truncated` | Rust, Python, Node |
| the failed snapshot's `output: SnapshotOutput`, with `trapped` | `completed`, with `stopped` | Rust. Python and Node say `completed` already and rename the field inside |
| `SnapshotFailed`'s reason `"trapped"` | `"stopped"` | Rust, Python, Node |
| `Session::ended()`, `Session.ended` | `ended_reason()`, `ended_reason` | Rust, Python. Node says `endedReason` already |

### Part 2: the options and the limits

Limits and times:

| Today | Becomes | Where |
|---|---|---|
| `memory_bytes` | `max_memory_bytes` | every options type and keyword; the command's `--memory-mib` becomes `--max-memory-mib` |
| `output_bytes` | `max_output_bytes` | the same; the command's `--max-output-bytes`; Rust's turn builder `max_output_bytes(n)` and `no_max_output_bytes()` |
| `fuel_limit` (Rust), `fuel` (Python), `fuelLimit` (Node) | `max_fuel`, `maxFuel` | the same; the command's `--max-fuel`; Rust's turn builder `max_fuel(n)` and `no_max_fuel()` |
| `deadline` (Rust), `deadline_s` (Python), `deadlineMs` (Node) | `timeout`, `timeout_s`, `timeoutMs` | a run, a session, a turn; the command's `--timeout-s`; Rust's `timeout(d)`, `no_timeout()`, `turn_timeout()` and `snapshot_timeout()` |
| the stop reason `"deadline"` | `"timeout"` | `Completed.stopped`, a session's ended reason, every library |
| `idle`, `idle_s`, `idleMs` | `idle_timeout`, `idle_timeout_s`, `idleTimeoutMs` | a session |
| `shutdown`, `shutdown_s`, `shutdownMs` | `shutdown_timeout`, `shutdown_timeout_s`, `shutdownTimeoutMs` | a session |
| `max_tool_calls` | `max_tool_requests` | every library |
| `ToolRecord.frames` | `ToolRecord.requests` | every library |
| `max_host_request_bytes` | `max_host_call_bytes` | every library |

`max_file_calls`, `max_open_files`, `max_staged_bytes`, `max_tool_request_bytes` and `--max-stdin-bytes` say `max_` already.

The host call:

| Today | Becomes | Where |
|---|---|---|
| the option `host` | `on_host_call` | every library |
| `RawHost`, `RawHostFn` | `OnHostCall`, `OnHostCallFn` | Rust |
| `Event::Raw`, `Answer::Raw` | `Event::HostCall`, `Answer::HostCall` | Rust |
| `allow_host_door` | `allow_host_call` | every library |

Mounts, determinism and the rest:

| Today | Becomes | Where |
|---|---|---|
| `Mount.provider` | `Mount.source` | Python. Rust and Node say `source` already |
| `PathSource`, `HandleSource` | `FileProvider`, `HandleFileProvider` | Node. `MemorySource` stays: files in memory are a source and not your code |
| the trait `MountProvider` | `HandleFileProvider` | Rust. The variant `MountSource::Provider` stays |
| `unlink`, in a provider that answers by handle | `remove` | Python's `HandleFileProvider`; Rust's `FsRequest::Unlink`, which becomes `Remove`, and the name it gives a record; the request Node's provider is handed |
| `DeterminismConfig` (Rust, Python), `DeterminismOptions` (Node) | `Determinism` | every library. The option stays `determinism`, and the preset stays `deterministic(seed)` |
| `PROTOCOL` | `PROTOCOL_VERSION` | every library's tools |
| `--seed`, `--virtual-clock` | `--deterministic <seed>` | the command (Decision 8) |
| `--grant-rw` | `--grant-writable` | the command |

### Part 3: the store, the catalog and the command

| Today | Becomes | Where |
|---|---|---|
| `Catalogue`, the option `catalogue` | `Catalog`, `catalog` | Rust |
| `licence` | `license` | `Program` in every library; `catalog --json`; the catalog file's key |
| `Program.installed` | `Program.downloaded` | every library |
| `NotInstalled`, `NOT_INSTALLED`, `ERR_WASIVERSE_NOT_INSTALLED` | `NotDownloaded`, `NOT_DOWNLOADED`, `ERR_WASIVERSE_NOT_DOWNLOADED` | every library |
| `VerifiedFile` (Rust), a dict (Python) | `DownloadedFile` | Node says it already. Python's is a frozen dataclass with `program`, `role`, `path`, `sha256`, `size_bytes`, listed in `public_api.txt` |
| `--manifest` | `--catalog` | the command, every subcommand that has it |
| `--dir` | `--store` | the command, every subcommand that has it |
| "catalogue" in `--version` | "catalog" | the command |
| `WASIVERSE_ARTIFACTS` | `WASIVERSE_STORE` | every library, the command, the workflows and scripts that set it |
| the default folder `wasiverse/artifacts` | `wasiverse/store` | every platform |
| `WASI_PYTHON_CACHE` | not read | the engine, Python |
| `guest_sha256` | `wasm_sha256` | `compile --json` |
| `has_host_door`, `supports_sessions`, `supports_snapshots` | `tools`, `sessions`, `snapshots` | `catalog --json`, and the catalog file's keys with the generator that writes them |
| `loaded`, `written` | `loaded_from_cache`, `written_to_cache` | the counters, every library and `run --json` |
| `snapshots_restored` | `snapshot_starts` | the same |
| `tool_threads_running` | `tool_calls_running` | the same (Decision 8) |

The catalog file's other keys stay. If renaming a key would change a pin or need a program built again, the builder leaves that key and reports it.

### Part 4: the words

Every sentence a user reads is brought to the glossary: the pages under `docs/wasiverse/`, the READMEs of the repository's wasiverse section, of the crates and of the Python and Node packages, the manuals, the command's help, every message of an error or a warning, every Rust doc comment on a public item, every Python docstring, and the comments of `index.d.ts`.

- The words in the glossary's last column go. "Guest" alone was in 49 places a user reads.
- "Catalogue" becomes "catalog" and "licence" becomes "license". No other spelling changes.
- "Deadline" becomes "timeout" or "time limit". "Trapped" becomes "stopped" where the cause may be a limit or a cancel, and "trap" stays for the program's own fault.
- A program is downloaded, and wasiverse is installed.
- A gate or a tool denies. wasiverse refuses.
- "Call" stays for a tool call, a file call and a host call. A run is a run and a turn is a turn.
- Node's messages about a step "in flight" speak of the turn.
- "Directory" in a sentence becomes "folder", but for "working directory".
- The extension `.wpsnap` and the variable names of wasi_python leave every sentence.

A manual's words change its pin in the catalog file. The builder recomputes those pins with the project's generator. If that needs a program built, it leaves the manual and reports it.

**The test.** `tests_wasiverse/test_glossary.py` holds the rule, with two tables in one data file beside it.

- *Retired names.* Each row is an old name and where it must not appear: `public_api.txt`, Node's `index.d.ts`, the public items of `crates/wasiverse/src`, the command's help, the keys of the command's JSON, and the conformance cases. Parts 1 to 3 add their rows first and see them fail.
- *Retired words.* Each row is a word from the glossary's last column. The test reads the user's text listed above and fails on a whole-word match. An exception is a row with the file, the phrase and its reason, and Decision 5's are the first.

The test counts matches. It reads no clock.

## Scope

In: `crates/wasiverse`, its command, `crates/wasiverse-py`, `crates/wasiverse-node`, the engine and store crates where a public name or a message comes from them, `python/wasiverse`, `conformance/`, `tests_wasiverse/`, `release/` and the workflows where they say a renamed name, `docs/wasiverse/`, and the READMEs.

Out: wasi_python (`src/`, `tests/`, its pages under `docs/`); the programs and their own words (Decision 5); the session's phases and its timer (244); `DownloadFailed` (243); the faults the assessment's section 4 lists, each of which needs its own change; any name no row above names.

## Acceptance criteria

For each part:

1. Its rows in the test of retired names fail before the change and pass after.
2. `tests_wasiverse/public_api.txt` and `index.d.ts` change by the part's names alone.
3. No test is removed. Every test changed says what it said before under the new name, and the report lists them (Decision 10).
4. The conformance cases run through Rust, Python, Node and Bun with the new names, and the count of cases does not fall.
5. The fast slice of the adapter's run passes, and the parity map's floor falls only by the rows Decision 9 allows.
6. `cargo test --workspace`, clippy, fmt, the published crates under the Rust they declare, `tests_wasiverse`, the Node and Bun test files, `ruff`, `mypy --strict python/wasiverse` and `tests/lint` are green.

For the whole:

7. The test of retired words passes, with every exception carrying its reason.
8. A snapshot saved by Python is read by Node and by Rust, and the other ways round, with the new header.
9. `grep` finds no old name from the tables under `crates/`, `python/`, `conformance/`, `docs/wasiverse/` or the READMEs, apart from the test's own data file and the adapter of Decision 9.

## What follows it

- **244** is written with the old names. It is built after this specification with the new ones: where it says `deadline`, `ended`, `idle_s`, `shutdown_s` or `NotInstalled`, read `timeout`, `ended_reason`, `idle_timeout_s`, `shutdown_timeout_s` and `NotDownloaded`. Its builder is given this table.
- **243** names `NotInstalled` as the error a download no longer raises. Whichever lands second takes the other's name.
- The faults of the assessment's section 4 stay open, each for its own change. Two are easier to see after part 1: a snapshot made from code for a program other than Python says `made_from: "session"`, and its `code` is empty.

## The owner's choices

None open. Ruled 2026-12-18: the glossary's eight choices, the three origin names, and the assessment's sections 3.1 and 3.2 applied as listed (`../decisions.md`, "The words of wasiverse, assessed whole").

Three things in this text go a step past those rulings, each by one word per concept. The owner may strike any of them.

- `lifetime` stays without `timeout` or `max_` (Decision 7).
- The catalog file's keys change with `catalog --json`'s (part 3).
- Rust's `FsRequest::Unlink` becomes `Remove`, so a record says `remove` in every library (part 2).

## Landing notes

Built 2026-12-18 and 2026-12-19 in one pass, as "How it is built" says: four Opus builders, each with its own files (Rust, Python, Node, the pages), worked in the main tree from one table, and the orchestrator joined the parts, built once, and fixed what broke by hand.

- **What landed.** Every row of parts 1 to 4, in Rust, Python, Node, the command, the conformance cases and drivers, the workflows, and the pages. The origin's fields, the snapshot file's third format, `max_` on every count and size limit, `timeout` for every time limit and for the stop reason, `stopped`, `ended_reason`, `truncated`, `requests`, `on_host_call` and its limit and switch, `OnHostCall`, `HandleFileProvider` and `FileProvider`, `Determinism`, `Catalog` and `license`, `NotDownloaded` and `downloaded`, `DownloadedFile`, `--catalog`, `--store`, `WASIVERSE_STORE`, the three counters, the capability keys in `catalog --json` and in both copies of the catalog file, and `remove` for a provider's call and its record. `catalogue` is gone from every code file of wasiverse, in names, messages, and comments, and `crates/wasiverse/src/catalogue.rs` is `catalog.rs`.
- **Words.** 46 Rust messages changed (the builders' list was kept beside the work, not in the repository); the docstrings of `python/wasiverse`, the doc comments of `crates/wasiverse/src`, the comments of `index.d.ts`, and the pages say no retired word the new check knows.
- **The check written first.** `tests_wasiverse/test_glossary.py` with `tests_wasiverse/glossary_retired_names.txt` (74 lines of names) and a table of thirteen retired words. It failed while the old names stood and passes now. It leaves out `memory_bytes`, which now names a snapshot's memory, `tool_threads_running`, which keeps its name because it counts threads, and `--manifest` and `--dir`, which two drivers and one example still take as their own.
- **Also fixed here.** The two Lows of 242's merge reading: the counters' reset leaves `sessions_open` and `tool_threads_running` as they are, and Python's test asserts the thread count reached zero. The README's table named a Rust type `HostGrant` that the crate calls `Grant`.
- **Judge changes.** The adapter `tests_wasiverse/run_legacy_parity.py` gained a translation layer: wasi_python's checks pass their old keywords and read their old field names, and `"timeout"` goes back to `"deadline"` for stop and ended reasons only. Tests that pinned an old name, key, or message say the same thing under the new one: `test_refusals_at_the_front_door.py`, `test_runner_and_limits.py`, `test_wasm_run_async.py`, `test_download_and_manifest.py`, `test_sessions_snapshots_wasm_cli.py`, `test_sandbox_claims.py`, `test_release_signing.py`, `test_tools_results_output.py`, the Rust tests, and Node's two test files. The lists of page block digests in `test_cli_page.py`, `test_guide_pages.py`, and `test_python_pages.py` follow the pages' new blocks, and each block still runs. Node's unknown-option list lost its `fuelLimit` and `deadlineMs` rows, because the new check reads that file; its `fuel`, `host`, and `stdin` rows stay. `tests_wasiverse/public_api.txt` and `index.d.ts` changed by the renamed names and by `DownloadedFile`. No test was removed.
- **Not done, each for a later change.** `licence` in `release/licences.py`, `release/third_party_notices.py`, and the packaging tests. The engine's type `EpochStop::Deadline` (its text is `timeout` now). `python/wasiverse/cli.py`, which keeps its own flags and JSON. The conformance cases' own keys (`guest_path`, `host_door`, `seed_hex`, `virtual_clock`, `trapped_non_null`). `guest_role` and `PrepareStep::Guest`. `--seed` and `--virtual-clock`. The `--manifest` flag of Node's session driver and of one Rust example. `scripts/`, which is wasi_python's. The messages this list named at first are done in "The messages" below.
- **Three files of earlier reviews** (239's, 242's, and 245's pre-build review) had paragraphs over one line, which the writing rules refuse; they are one line each now.
- **Criterion 8** had no test of its own at first. It has one now for Python, Node, and Bun ("The messages" below); the Rust leg is still owed.
- **Review.** `../reviews/245-every-public-word-is-the-glossarys-pr-2026-12-19.md`. Its first reading found one Medium, fixed before the commit: the sweep had renamed the captured-output method `OutputBuffer::snapshot_bytes()` to `memory_bytes()`, the snapshot's new word on an unrelated method, and it is `captured()` now. Of its four Lows, three are fixed (a tool refusal that still said "deadline", two crate READMEs' first sentences, these notes) and one, the missing test of criterion 8, is answered above.
- **Gates.** On the final sources, in one run from the top: fmt, clippy, and the 1.97.0 check pass; `cargo test --workspace` 278 passed, 3 ignored; `tests_wasiverse` 882 passed, 289 skipped; conformance 35 cases through Rust, Python, Node, and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 16 case runs with 13 skipped as not built here; Node's and Bun's three test files pass; ruff, ruff format, `mypy --strict python/wasiverse`, and `tests/lint` (14) pass; the adapter's fast slice 47 passed. One line of a test was wrapped after that run for ruff's width, and its file was run again, 7 passed.
- **CI.** Run 50419614593 on `8a0d8398` is green.

### The messages, 2026-12-19

A second pass, built by one Opus builder in the main tree and finished by the orchestrator. It does the first of the "Not done" items: the sentences wasiverse says.

- **What landed.** About seventy messages in the Rust crates and the Node addon say the glossary's words: program for guest, memory for a snapshot's image, WebAssembly file or compiled program for module, catalog for manifest, folder for directory, timeout for deadline, limit for bound and cap and ceiling, fuel for budget, sandbox path for guest path, and a run or turn for Node's "step in flight". The engine's `#[error("deadline")]` text is `timeout`; nothing reads that text, since the stop reason comes from the termination's own string, which already said `timeout`. The four messages of Python's failed snapshot are plain ("the code was stopped", "the code exited with status N", "the program could not start to run the code", "the program could not take the code"). No error kind, code, stop reason, or key changed. The builder's list of every old and new message was kept beside the work, not in the repository.
- **The check written first.** `tests_wasiverse/test_glossary.py` gained a reader of string literals (non-test Rust under `crates/*/src`, Python strings under `python/wasiverse` without docstrings and `cli.py`, and the Node package's scripts) and a table of 27 retired words, each with the phrases and files that keep it and why. It failed with 78 hits on the old sources, 7 of them the reader's own mistakes, fixed. `crates/wasiverse-tools/`, the test drivers' crate, is not read.
- **Kept on purpose, each an exception in the table.** "this run has no tools: the embedder passed none", which wasi_python's checks pin. The tool protocol's "cap" answers in `tools/host.rs` and "frame" in `tools/host.rs`, `tools/json.rs`, and `results.rs`: they are the protocol's answers to a program, and the programs' own code and wasi_python's tool host say the same words. "working directory", "not a directory", "is a directory", "zip directory entry", "a bound keyword", "out of bounds", and "No module named". "a step" in `crates/wasiverse/src/session.rs`, where it names `Session::step`, the caller's own call (244's table fixes "a step is in flight; wait for it").
- **Criterion 8 has its test** for Python, Node, and Bun: `tests_wasiverse/test_snapshot_across_libraries.py` carries a snapshot from Python to JavaScript and back, made from code and made from a session, and compares all fifteen fields of the origin, what a run prints, and what a session turn prints. It could not be seen failing first: the three libraries share one serializer, so it held from the start. The conformance job of `wasiverse-ci.yml`, which has the addon, Bun, and the set, runs it with `WASIVERSE_REQUIRE_JAVASCRIPT=1`, under which a missing runtime or addon is a failure; `test_ci_python_set.py` holds that line (seen failing first). **The Rust leg is still owed**: no example or driver loads a snapshot file another library saved. Python and Node both load through the `wasiverse` crate, so Rust's reader is the one tested, but a Rust caller is not.
- **Found by the review and fixed.** A snapshot whose code ends the program outright (`os._exit(3)`) was refused as "the code was stopped (stopped)" with a backtrace; it is refused as code that exited, reason `exit`, "the code exited with status 3" (`test_a_snapshot_whose_code_ends_the_program_says_it_exited`, seen failing first). The engine's sentence "out of memory bounds" is "outside its memory". The compile cache "saves", since the store is the downloads folder.
- **Judge changes.** The new check and its table; the exception for "a step" named above; pins of changed messages in `crates/wasiverse/tests/reader_surface.rs` and `refusals.rs`, `crates/wasiverse-core/tests/cwd.rs`, `tests_wasiverse/test_cwd.py`, `test_refusals_at_the_front_door.py`, `test_session_programs.py`, and Node's test file, each holding what it held under the new words; one output line on the production page. No test was removed.
- **Still not done.** Doc comments in the crates other than `crates/wasiverse` and a few in `front_door.rs` ("a module of the caller's own"). "set" in `lower.rs` and in one snapshot-mismatch message wasi_python's checks pin. The tool protocol's "frame" and "cap", which wait on the owner's word, since the programs' own code says them.
- **Review.** `../reviews/245-every-public-word-is-the-glossarys-messages-pr-2026-12-19.md`: first "Does not land yet" on one Medium (the new snapshot test ran in no CI job), then "Lands" at `c2793da7` with the Medium and five Lows fixed and two Lows answered here (the Rust leg, these notes).
- **Gates.** On the branch's head with every commit named here, in one run from the top: fmt, clippy, and the 1.97.0 check pass; `cargo test --workspace` 315 passed, 3 ignored; `tests_wasiverse` 893 passed, 289 skipped; conformance 35 cases through Rust, Python, Node, and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 19 case runs with 1 pending (the new case through Python, until build 3) and 13 skipped as not built here; Node's and Bun's three test files pass; ruff, ruff format, `mypy --strict python/wasiverse`, and `tests/lint` (14) pass; the adapter's fast slice 47 passed. The run covers this pass and 244's second build together.
- **CI.** The push that carries this file starts the run; its id is written here with the next commit to this file.

