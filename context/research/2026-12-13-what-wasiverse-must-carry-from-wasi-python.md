# What wasiverse must carry from wasi-python

- **Status:** research, 2026-12-13. A parity list at the owner's request, after the ruling that parity means everything today has ([decisions.md](../decisions.md), "The rulings on wasiverse"). It commits the project to nothing; each specification of [the plan](2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md) takes its rows from here.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), session https://claude.ai/code/session_01BD1pVG7dKqZCQVBL77StTW.
- **The question:** what does wasi-python 0.1.8 do, by its recorded public surface and its judge, that the Rust core and the new Python API must do before wasi-python is frozen?
- **Sources:** this repository at `dev` `a85314e`. Everything below is READ from the file named in its section, unless marked INFERRED.

*Parity* here means: for every row, the new API has a way to do the same thing, and the ported check that proves it passes. A row may change its name or shape. It may not disappear.

## The short version

1. The surface is recorded already. `tests/public_api.txt` (406 lines) holds every public name, field, default, option and exit code, and the judge fails when it drifts. The new API gets the same kind of file from its first specification.
2. Six things in it are absent from the 2026-12-11 plan: sessions, images made by the user, the tool protocol above the door, output while a call runs, the results a call displays, and the limits' defaults.
3. Three of them shape the core, so they are decided in the core's specification and not added later: sessions (an instance that outlives a call), images (the host reads and restores a guest's whole memory), and tools (a second thread of control while the guest waits).
4. The judge is the larger half. 283 files under `tests/` (counted below), and every accepted pass in `context/progress/` must have a counterpart.

## 1. One call

From `tests/public_api.txt`, `def run` and `async def run_async`.

| Today | What the core must do |
|---|---|
| `run(argv, …)` returns `Completed`; it raises only for host-side faults | the same split: a guest's end is a value, never an exception |
| `Completed`: `exit_code`, `stdout`, `stderr`, `trapped`, `fuel_used`, `truncated`, `files`, `tools`, `image_sha256`, `value`, `displays` | every field, with `fuel_used` always a number once every call is metered |
| `trapped`: four promised strings (`docs/reference/results-and-errors.md`, "why a program was stopped") | the same four, spelled the same |
| `exit_code` masked to 0 to 255 | the same |
| `stdin`, `env`, `import_path` | the same |
| `cancel` (a `threading.Event`) | a cancel handle; in the step machine, dropping it |
| `run_async` with an `executor`, and `Defaults.async_workers` | an async entry on each host that holds no thread while the guest waits on the host |

## 2. Limits and their defaults

From `tests/public_api.txt`, `dataclass Defaults` and the `default` lines; `docs/reference/defaults-and-limits.md`.

| Limit | Default |
|---|---|
| memory | 1 GiB |
| deadline | 60 s |
| output per stream | 16 MiB, with `output_keep` head or tail and `truncated` naming what was cut |
| fuel | none today; a cap is opt-in |
| file calls | 10,000 |
| tool calls | 1,000 |
| tool request bytes | 16 MiB |
| raw host request bytes | 1 MiB |
| open files | 1,024 |
| session idle, lifetime, shutdown | 900 s, 3,600 s, 5 s |

`defaults()` and `set_defaults()` read and replace them for the process. Constitution §4.15 requires every limit to have a default. With every call metered, whether fuel gets a default cap is decided in the core's specification (INFERRED: the ruling settles metering, not a cap).

## 3. Files

From `tests/public_api.txt` (`Grant`, `Mount`, `FileProvider`, `WritableFileProvider`, `Stat`, `Errno`, `FileRecord`, `FileFault`, `RefusedWrite`); `docs/reference/guest-filesystem.md`.

- **`root`**: none, a private one, or a host folder. Nothing is writable by default: no folder, no `/tmp`, no `HOME` (constitution §4.15).
- **`Grant(host, guest, writable=False)`**: a host folder at a guest path.
- **`Mount(provider, guest, writable=False)`**: a folder served by the embedder's own code. A provider has three methods to read (`stat`, `list`, `read`) and five more to write (`write`, `mkdir`, `remove`, `rmdir`, `rename`), and answers with a value or an `Errno` (21 members).
- **`Completed.files`**: a count of calls by method, the provider's faults, and each refused write with its mount, method, paths, errno and cause.
- **The bounds**: a name of at most 255 bytes, a resolved path and a renamed descendant of at most 4,096 bytes (specification 199), missing interpreter folders protected (197), the runtime's own files never in a writable grant, and the cap on open files answered with `EMFILE` before any provider is asked.

The plan's handle-based protocol is wider than the provider protocol above. The three-method and eight-method providers stay as its simple form.

## 4. Tools

From `tests/public_api.txt`, `module wasi_python.tools`; `docs/reference/tool-protocol.md`.

- **The raw door**: `host=` takes bytes and returns bytes. Its frames are opaque (constitution §4.4).
- **The tool protocol** on top, `PROTOCOL = 1`: `tools=` takes `Tool` objects or plain functions. Each has a name, a description, an input schema derived from its signature, an optional output schema, a timeout, and four hints (`read_only`, `destructive`, `idempotent`, `open_world`).
- **`gate=`**: a function the host calls with each `ToolCall` before the tool runs, which may refuse it.
- **`Completed.tools`**: frames, one `ToolOutcome` per call with one of nine outcome kinds (`protocol`, `unknown_tool`, `invalid_arguments`, `denied`, `tool_error`, `timeout`, `cancelled`, `too_large`, `budget_exceeded`), and counts of unlisted and abandoned calls.
- **`stubs(tools)`**: the guest-side Python a program imports to call them.
- **A tool's timeout** leaves a thread behind when the tool does not return; `stats()` counts them as `tool_threads_running`.

The step machine hands each call to the host as a value, so a tool's timeout and its abandonment become the host driver's to keep (INFERRED).

## 5. Output and results

- **`on_output`** with `OutputChunk` (stream, data, cut) and **`OutputFeed`**, which an async caller follows while the call runs (`docs/how-to/output-while-it-runs.md`).
- **`results=True`** returns the last expression as `Completed.value`, and **`figures=True`** returns matplotlib figures as `Completed.displays`. A `Display` holds data by media type and where in each stream it was shown (`docs/how-to/results.md`).

These two are Python-specific. They belong to the Python guest's layer above the core, not to the core (INFERRED).

## 6. Sessions

From `tests/public_api.txt`, `class Session`; `docs/reference/results-and-errors.md`; `recipes/reactor_main.c:1-30`.

- A `Session` keeps one interpreter alive across turns. The guest exports `turn`, `turn_input` and `shutdown` beside `run`; `run` and `turn` exclude each other in one instance.
- Each turn has its own fuel, deadline, output cap, stdin and output feed.
- It ends by `close`, by its idle bound, by its lifetime, by `exit()` or `os._exit` in a turn, by a trap, or by an error; `Session.ended` says which, and `shutdown_outcome` says how Python's own shutdown went. `SessionEnded` is raised by a turn after the end.
- `stats()` counts `sessions_open`.

A session is an instance that holds a pool slot and a memory between calls. The core's pool sizes, and what an idle session costs, are decided with this in view.

## 7. Images

From `tests/public_api.txt` (`Snapshot`, `SnapshotOrigin`, `make_snapshot`, `make_package_snapshot`, `Session.checkpoint`); `recipes/reactor_main.c:11-19`.

- **The shipped snapshot**: the interpreter started by Wizer at build time. `snapshot=False` runs the plain binary.
- **`make_snapshot(code)`** and **`make_package_snapshot(packages)`**: the guest's `prepare` export runs code once with clocks and entropy pinned; the host reads the instance's whole memory as an image and copies it into later instances.
- **`Session.checkpoint()`**: the same read on a live session, between the guest's `checkpoint(1)` and `checkpoint(0)`.
- **`Snapshot.save`, `load`, `check`**, and `SnapshotOrigin`'s fourteen fields, which tie an image to the binary, the stdlib zip and the version that made it. `SnapshotMismatch` refuses an image on the wrong set.
- **Every start from an image reseeds** `random` and `numpy.random` (`reactor_main.c:722`).

[The 0.2.0 scope memo](2026-11-17-the-scope-of-0-2-0.md) found that a copy-on-write start needs the image baked into a module, which costs a compile, so only the shipped image starts that way and a user's image is copied in (its section 10, "User images are slow to start"). That holds here until a specification changes it.

## 8. The set, the command and the environment

- `artifacts()`, `artifact_dir()` and `Artifacts` say where the set is; `packages()` lists what the set carries without starting a guest.
- `WASI_PYTHON_ARTIFACTS` and `WASI_PYTHON_CACHE` move the set and the cache. The cache is guarded as specification 113 decides.
- `stats()`: `compiled`, `loaded`, `written`, `snapshots_made`, `snapshots_restored`, `sessions_open`, `tool_threads_running`. The judge counts these instead of timing anything (constitution §4.9), so the core must expose the same counts.
- The command `wasi-python run` with sixteen options, four exit codes, and one JSON line as its result (`tests/public_api.txt`, `command`).

## 9. The judge

Counted with `find <folder> -type f \( -name '*.py' -o -name '*.toml' \) | wc -l`.

| Folder | Files | What it holds |
|---|---|---|
| `tests/checks` | 24 | the product's checks, one file per goal: the artifact set, the hostile guest, portable and sealed, each package family, embedding, results, sessions, prepare, checkpoint, the starting image, the end of a call, the public API, the rebuild from pins |
| `tests/unit` | 83 | the runner's units |
| `tests/upstream` | 85 | each package's own suite, its groups and its allowances |
| `tests/jobs` | 51 | the jobs each package must do, matched against native Python |
| `tests/harness` | 37 | the scoreboard, the ratchet, the shards |
| `tests/lint` | 3 | the writing rules |

- `tests/release_shards.toml` packs the release tier into at most 80 shards across three systems.
- `context/progress/accepted.json` is the accepted state. A lost pass is red and no reason clears it (`AGENTS.md`).
- The hostile-guest and escape checks are the proof of the wall. With wasiverse serving every WASI call itself, they are the first checks ported, before any feature (INFERRED).

## Where it stopped

The list is read from the recorded surface and the documentation. It does not read every unit test for behaviour the surface does not name, and it does not cover wasi-perl, whose runner is a copy of this one without sessions, tools or a door (READ, the sub-agent's report in [the check](2026-12-13-the-wasiverse-plan-checked.md)).

## One line

Parity is the 406 recorded lines of public surface and every accepted pass of the judge; sessions, images and tools shape the core and are decided in its first specification.
