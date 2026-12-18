# The words of wasiverse

- **Status:** research and a proposal, 2026-12-18. The owner answered the eight choices of section 3.3 the same day; the answers are in `../decisions.md` and differ from the recommendation in two places: choice 1 (American spelling, in names and prose) and choice 8 (names keep `dir`). Where this text and the decisions differ, the decisions hold. No code has changed.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), the session https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh, from two inventories made by fresh sub-agents: every public name in the three libraries and the command, and every word a user reads in the pages, the messages, the help and the manuals.
- **Read at:** `wasiverse-build` at `8121e329`. The renames waiting in specification 239's build are named where they matter.

The owner asked on 2026-12-18 for every public word to be assessed, "what is most true honest to the wording", and for the code to follow a glossary the owner agrees to. This is that assessment. It widens the glossary of 2026-12-17 (`2026-12-17-milestone-2-the-design-of-wasiverse.md`, section 1) from fourteen words to everything a caller types or reads.

## The short version

Most words are right and are used the same way everywhere: program, run, session, turn, grant, mount, tool, gate, snapshot, fuel, store. The work is in three places.

1. **Words we retired are still public.** "Guest" is in 49 places a user reads, "image" in the snapshot's fields and messages, "artifacts" in the store's folder and its environment variable, "door" in an option, "manifest" in a flag, "checkpoint" and "prelude" in a snapshot's origin.
2. **Some names say something untrue.** A snapshot's `snapshot_sha256` is the digest of the program's file. `prelude_fuel` is fuel used, not a limit. `max_tool_calls` also counts requests to list the tools. `trapped` is set for a cancel, which is no trap.
3. **One concept has several words.** The fuel limit has three names in three libraries. What serves a mount is a provider, a source and a handler. A time limit is a deadline for a run and a timeout for a tool.

Part 2 is the glossary proposed. Part 3 lists every name that would change, in three groups: what follows from rules the owner already made, what one word per concept asks for, and eight choices that are the owner's. Part 4 lists what the surveys found that is not a matter of words.

## 1. The test for a word

Four questions were asked of every name.

- **Does it say what the thing is, no more and no less?** A name with a unit or a digest must be checkable. `memory_sha256` passes: hash the bytes `snapshot.memory` returns and you get it. `snapshot_sha256` for that value fails: the saved file is a header and the memory compressed, so hashing the file gives another value.
- **Is it the only word for its concept?** `fuel`, `fuelLimit` and `fuel_limit` are three.
- **Does the word mean only this?** "Host" has six senses today, "call" four, "snapshot" two.
- **Is it the same in the name, the message and the page?** The option is `--manifest` and its help line says "a catalogue file".

A plain word is preferred to a term of art. A term of art stays when it is the platform's own and a reader can look it up (WebAssembly, WASI, fuel, `cwd`, `stdin`, `env`).

## 2. The glossary

One row per concept. "In names" is how the word appears in code, cased for each language.

### The parties and the places

| Word | Meaning | In names | Words it replaces in public text |
|---|---|---|---|
| you, your application | Whoever calls wasiverse. Pages say "you"; reference text says "the caller" | | embedder, host (as a party) |
| host | Everything outside the sandbox: your machine and your application. Never one function, and never wasiverse alone | `host_path`; a program's `host` module | host door, raw host |
| sandbox | The closed space one program runs in | `sandbox_path` | guest (as a place) |
| program | One of the catalogue's programs, such as `python` or `jq`, or a WebAssembly file of your own | `program` | guest, module, binary, runtime, "tool" for a program |
| WebAssembly file | The file a program is compiled to | `wasm`, as in `run_wasm` | module, binary, guest `.wasm` |
| catalogue | The list of programs and the pins of their files | see choice 1 for the spelling | manifest |
| pin | A file's SHA-256 written into the catalogue | | |
| store | The folder where downloaded programs are kept | `store`, `--store`, `WASIVERSE_STORE` | artifacts, set, `--dir` |
| compile cache | The folder of compiled programs | `cache` | module cache, compiled-module cache |
| download | To fetch a program's files into the store and check them against their pins. wasiverse is installed; a program is downloaded | `download` | install (of a program), fetch |
| folder | A directory, in every sentence. "Working directory" is the one fixed phrase, because `cwd` abbreviates it | see choice 8 | directory, dir |

### A run and how it ends

| Word | Meaning | In names | Words it replaces |
|---|---|---|---|
| run | One execution of a program from its start to its end | `run` | call, execution |
| turn | One piece of code run in a session | `session.run(code)` | call, step |
| `Completed` | What a finished run or turn left: how it ended and what it wrote | `Completed` | result (kept for `results=`) |
| exit code | The status a program gave when it ended by itself | `exit_code` | |
| stopped | A run that did not end by itself: wasiverse ended it at a limit, at a cancel, or at the program's own fault | see choice 4 | trapped (for a limit or a cancel) |
| trap | A WebAssembly fault of the program's own, one way of being stopped | a value of the stop reason | |
| limit | A maximum wasiverse holds a run to | see choice 2 | budget, bound, cap, ceiling |
| fuel | The count of WebAssembly instructions a run may use | `fuel` | instruction budget, compute limit |
| time limit | How long a run, a turn or a tool call may take | see choice 3 | deadline, wall-clock limit |
| truncated | Output cut at its limit | `truncated` | cut |
| cancel | Your request to stop a run or a turn | each language's own way | abort, interrupt |

### Files

| Word | Meaning | In names | Words it replaces |
|---|---|---|---|
| grant | A folder on your machine that a run may use, at a sandbox path | `Grant`, `grants` | host grant, guest grant |
| mount | A folder whose files come from memory, a zip or your code | `Mount`, `mounts` | virtual mount |
| source | What serves a mount's files | `Mount.source` | provider (as the field) |
| provider | Your code that serves a mount's files | `FileProvider`, `HandleFileProvider` | source, handlers (for your code) |
| root | The folder a program sees as `/` | `root` | scratch |
| host path, sandbox path | A path on your machine; a path the program sees | `host_path`, `sandbox_path` | guest path |
| working directory | The folder a program starts in | `cwd` | working folder |

### What a program may ask of you

| Word | Meaning | In names | Words it replaces |
|---|---|---|---|
| host call | One request a program sends out of the sandbox: bytes out, bytes back. Tools and results travel in host calls | see choice 5 | door, host door, raw request, frame |
| tool | A named function of your application that a program may call | `Tool`, `tools` | host function |
| gate | Your function that sees each tool call first and may deny it | `gate` | |
| tool call | One call of one tool | `ToolCall` | |
| tool request | Anything a program sends to the tool protocol: a call, or a request to list the tools | `max_tool_requests` | frame, tool call (for the count) |
| deny, refuse | Your gate or your tool denies a call. wasiverse refuses a request it will not carry out | `ToolDenied` | see choice 7 |
| value, display | The value of a turn's last expression, and anything the program displayed | `value`, `displays` | |

### Sessions and snapshots

| Word | Meaning | In names | Words it replaces |
|---|---|---|---|
| session | One program kept running across turns | `Session`, `open_session` | interpreter (as the definition; it is true of three programs, not of the word) |
| ended | A session that takes no more turns, with a reason | `ended_reason` | closed, expired |
| shutdown | The program's own cleanup when its session is closed | `shutdown_*` | |
| snapshot | A session's memory, saved, with the record of where it came from | `Snapshot` | image, checkpoint |
| memory | A snapshot's bytes: the program's memory as it was | `memory`, `memory_bytes`, `memory_sha256` | image |
| origin | The record of where a snapshot came from | `SnapshotOrigin` | |
| code | What `make_snapshot` runs to make a snapshot | `code` | prelude, setup |
| library | The files a program needs beside its WebAssembly file, in one zip. Always "the program's library"; wasiverse's own are "the wasiverse library for Python" and so on | `library_sha256` | stdlib zip, set |
| package | A Python package inside the `python` program. wasiverse's own is "the wasiverse package" | `packages` | |

## 3. Every name that would change

### 3.1 What follows from rules already made

Each of these uses a word the owner retired on 2026-12-17, or is one of the three names the owner agreed to on 2026-12-18. They are applied as listed unless the owner objects.

| Today | Becomes | Where | Why |
|---|---|---|---|
| `image_sha256` on the origin | `memory_sha256` | Rust, Python, Node, the snapshot file | Agreed. It is the SHA-256 of the memory |
| `image_bytes` (`snapshot_bytes` in 239's build) | `memory_bytes` | the same | Agreed. It is the memory's length, not the file's |
| `snapshot_sha256` on the origin | `wasm_sha256` | the same | Agreed. It is the SHA-256 of the WebAssembly file the session ran |
| `parent_sha256` | `parent_memory_sha256` | the same | It is the parent's `memory_sha256` |
| `Completed.image_sha256` | `snapshot_memory_sha256` | Rust, Python, Node | It is the `memory_sha256` of the snapshot the run started from |
| `stdlib_zip_sha256` | `library_sha256` | the same | Perl's library is no standard library zip. The messages already say "library" |
| `guest_paths` | `sandbox_paths` | the same | Ruled 2026-12-18 |
| `prelude`, `prelude_sha256` | `code`, `code_sha256` | the same | "Prelude" is not a word of ours. The parameter is `code` |
| `prelude_fuel` | `code_fuel_used` | the same | It is fuel used, beside `fuel_used` |
| `kind`, with `"checkpoint"` and `"prelude"` | `made_from`, with `"session"` and `"code"` | the same | "Checkpoint" left the surface |
| `engine_version` | `wasiverse_version` | the same | It is wasiverse's own version. The crates share one |
| `allow_host_door`, `allowHostDoor` | see choice 5 | Rust, Python, Node | "Door" left the surface |
| `--manifest` | `--catalogue` | the command | Its own help line calls it a catalogue file |
| `--dir` | `--store` | the command | The libraries say `store` |
| `WASIVERSE_ARTIFACTS`, the folder `wasiverse/artifacts` | `WASIVERSE_STORE`, `wasiverse/store` | every library | "Artifacts" left the surface |
| `WASI_PYTHON_CACHE` | not read | the engine, Python | Another product's variable |
| `guest_sha256` | `wasm_sha256` | `compile --json` | "Guest" left the surface |
| `has_host_door`, `supports_sessions`, `supports_snapshots` | `tools`, `sessions`, `snapshots` | `catalog --json` | They are `Program`'s fields under other names |
| "guest", "image", "set", "embedder", "front door", "virtual mount", "budget", "bound", `.wpsnap` | the glossary's words | messages, doc comments, the manuals and the pages; "guest" alone is in 49 places | Retired words a user still reads |
| "call" for a run or a turn | "run", "turn" | pages, manuals, six messages | "Call" keeps three senses: a tool call, a file call, a host call |
| "another step is already in flight" | the turn's words | Node's messages | A caller of `runAsync` never asked for a step |

### 3.2 What one word per concept asks for

Each of these is one concept with two or more names today. The first column is the name proposed for every library.

| Becomes | Today | Why this one |
|---|---|---|
| `ended_reason` | `ended` (Rust, Python), `endedReason` (Node) | It holds a reason or nothing. `ended` reads as yes or no |
| `Mount.source` | `provider` (Python), `source` (Rust, Node) | Two of three, and a zip or a dict is no provider |
| `FileProvider`, `HandleFileProvider` for your code | Python has both. Node says `PathSource`, `HandleSource`. Rust says `MountProvider` | Python's pair says what each serves by |
| `DownloadedFile` | `VerifiedFile` (Rust), `DownloadedFile` (Node), a plain dict (Python) | It is what `download` returns |
| `Determinism` | `DeterminismConfig` (Rust, Python), `DeterminismOptions` (Node) | The option is `determinism` |
| `max_tool_requests`, `ToolRecord.requests` | `max_tool_calls`, `ToolRecord.frames` | It counts list requests too. It pairs with `max_tool_request_bytes` |
| `truncated` on `OutputChunk` | `cut` | `Completed` and `Display` say `truncated` for the same fact |
| `completed` on a failed snapshot's error | `output` (Rust), `completed` (Python, Node) | Two of three |
| `snapshot_starts` in the counters | `snapshots_restored` | "Restored" is used nowhere else. The pages say "start from" |
| `loaded_from_cache`, `written_to_cache` in the counters | `loaded`, `written` | The names do not say what was loaded or written |
| `tool_calls_running` in the counters | `tool_threads_running` | It is named for its mechanism. Specification 242 changes this counter |
| `PROTOCOL_VERSION` | `PROTOCOL` | It is a version number, and Node also has an error code named `PROTOCOL` |
| `remove` in every provider | `remove` by path, `unlink` by handle | One word for one act |
| the command's `--deterministic <seed>` | `--seed`, `--virtual-clock` | The libraries have one preset, `deterministic(seed)` |
| the command's `--grant-writable` | `--grant-rw` | The field is `writable` |

Left as they are, each for a reason:

- **`root`.** It is the folder a program sees as `/`, and the name says so. "Scratch" would say less.
- **`cancel` in Python and Rust, `signal` in Node.** Each is its language's own way, as the owner ruled for option names.
- **`fuel`.** It is Wasmtime's own word and the pages define it once.
- **`results` and `figures`.** `Completed` stops being called "the result" in prose, which leaves "results" one meaning.
- **`Program.tools`.** It is true when a program can call tools. The same import carries results and host calls, and a page says so.
- **`SnapshotFrom`.** It names what a snapshot is made from, and it matches `made_from`.

### 3.3 The owner's eight choices

Each has a recommendation, first.

1. **The spelling of two words.** Prose says "catalogue" and "licence". Names are split: the type `Catalogue` and the field `licence`, but the function `catalog()`, the subcommand `wasiverse catalog` and the crate `wasiverse-catalog`.
   - *British in every name (recommended).* `catalogue()`, `wasiverse catalogue`. It matches every page and message already written, and the rest of the prose is British ("cancelled", "licence").
   - *American in every name and in prose, for these two words.* `Catalog`, `catalog()`, `license`. It is what Cargo, npm and PyPI spell their own fields, and what most callers will type first.
2. **How a limit is named.** Today three are bare (`memory_bytes`, `output_bytes`, `fuel` or `fuel_limit`) and six say `max_`.
   - *`max_` on every count and size (recommended).* `max_memory_bytes`, `max_output_bytes`, `max_fuel`. One pattern, and a limit can no longer be read as a size. It also keeps the origin's `memory_bytes`, a size, apart from the limit.
   - *Leave the bare names, and make fuel `fuel_limit` in Python.* Fewer changes. `memory_bytes` then means a limit on a run and a size on an origin.
3. **The word for a time limit.** A run has `deadline_s`, a tool has `timeout_s`, and the pages say "time limit".
   - *`timeout` everywhere (recommended).* `timeout_s` for a run, a turn and a tool; `idle_timeout_s` and `shutdown_timeout_s` for a session; the stop reason `"timeout"`. A deadline is a moment, and these are all lengths of time.
   - *`deadline` for a run and a turn, `timeout` for a tool, as today.*
4. **The field that says why a run was stopped.** `trapped` holds `"cancelled"`, `"deadline"` and `"out of fuel"` as well as real traps. A cancel and a time limit are interrupts from outside, not faults of the program, and the pages' own sentence is "`trapped` is set only when the program was stopped".
   - *`stopped` (recommended).* True of every value it holds. It is the main result's field and is in every example, so it is the largest visible change here.
   - *`trapped` stays*, with the glossary defining a trap as any stop.
5. **The one function that answers a program's raw requests.** The glossary of 2026-12-17 called it a "raw callback". Its option is `host`, its type `RawHost`, and beside it sit `allow_host_door` and `max_host_request_bytes`. "Host" then means a function as well as a place.
   - *Name the thing a host call (recommended).* The option is `on_host_call`, as `on_output` is. `allow_host_door` becomes `allow_host_call`, `max_host_request_bytes` becomes `max_host_call_bytes`, and Rust's `RawHost`, `Event::Raw` and `Answer::Raw` become `OnHostCall` and `HostCall`.
   - *Keep `host`, and rename only the door:* `allow_host_import`.
6. **A program that is in the store.** `Program.installed` and the error `NotInstalled`, whose own message reads "python is not downloaded". The install page says "Installing wasiverse does not install its programs".
   - *`downloaded` and `NotDownloaded` (recommended).* One verb for programs, another for wasiverse. It sits beside `DownloadFailed`.
   - *`installed` and `NotInstalled` stay.*
7. **The verb for a gate that says no.** The names say "denied" (`ToolDenied`, the outcome `"denied"`, the protocol's kind). Every sentence says "refused".
   - *The gate denies; wasiverse refuses (recommended).* Two actors, two verbs. Only sentences change, and the tool protocol and the programs' own `ToolDenied` stay.
   - *"Refuse" for both.* `ToolRefused`, and the protocol's kind changes, which means building every program again.
8. **Folder or dir in names.** Prose says "folder" 229 times to 24. Rust's variants already say `Folder`. Python and Node say `cache_dir`, `from_dir`, and a stat's kind is `"dir"`.
   - *`folder` in names too (recommended).* `cache_folder`, `from_folder`, `"folder"`. `cwd` stays, as the platform's own name.
   - *Keep `dir` as the short form in names.*

## 4. What the surveys found that is not a word

Each is a fault or a gap, and each needs its own small change.

- A snapshot made from code for a program other than Python records that it came from a session, and its code is lost from the origin. READ by the inventory; not run.
- The counter of snapshots made is said to count a snapshot a caller builds from bytes. READ by the inventory; not run.
- A snapshot too large for a run's memory limit is refused as a mismatch. It matches; the limit is too small.
- `download()` raises `NotInstalled` when the network fails. Specification 243 closes it.
- Python says "the session has ended: session is opening" of a session that is alive. Specification 244 closes it.
- Python's `Completed` has no `displays_truncated`, Python has no `max_staged_bytes`, and Node's session-ended error has no `reason`.
- `ToolDenied` is a kind of `ToolError` in Python and not in Node.
- `python/wasiverse/cli.py` is an older command with its own flags, importable and unlisted.
- A cancel, a disk failure and a turn already running all carry the code `INVALID` in places. `SessionBusy` takes the last.

Three things live inside the programs or the release, so a change means building programs again or regenerating pins. Each waits for the build of the programs before 0.1.0.

- Perl's module `Host::Door`, the programs' own `ToolBudgetExceeded`, and the protocol's kind `budget_exceeded`.
- The catalogue's file role `snapshot` for `python-snapshot.wasm`, a program file with Python already started. A user cannot hold it as a `Snapshot`.
- The crates' names. `wasiverse-manifest` holds the catalogue, and `wasiverse-catalog` holds the store and the download.

## 5. How it would be applied

After 239 to 242 are merged, as one specification with the glossary as its table, built in four parts that each land green: the snapshot's origin and `Completed`; the options and limits; the store, the catalogue and the command; the messages, the pages and the manuals. Each part changes the three libraries, the conformance cases and the pages together, and a test holds that no retired word is left in a public name or a message.

## One-line version

Keep the fourteen words, add about twenty, rename what still says guest, image, door, artifacts or prelude, and give each of eight contested concepts the one word that is true of everything it holds.
