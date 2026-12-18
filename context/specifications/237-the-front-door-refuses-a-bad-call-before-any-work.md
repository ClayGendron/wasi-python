# 237: The front door refuses a bad call before any work

- **Status:** landed 2026-12-18 on `wasiverse-build` at `b8c584b`; drafted the same day as the third part of the owner's choice of "Thin Python", its Rust half; the review is `../reviews/237-the-front-door-refuses-a-bad-call-before-any-work-pr-2026-12-18.md`.
- **Owner:** Clay Gendron
- **Kind:** refusals of the front door crate `wasiverse`, some new and some moved earlier, with their tests in Rust and in Node. No Python file changes, because the Python library still makes its own refusals first (238 deletes them). A Python caller sees one change: a `deadline_s` or `lifetime_s`, of a run, a session or a turn, so small it rounds to zero nanoseconds is refused as zero. A Node or Rust caller sees new refusals. Not structural by `AGENTS.md`: no `unsafe`, no `tokio` or `wasmtime-wasi` added to `wasiverse-core` or `wasiverse-wasi-p1`, no `pyo3` or `napi` in `wasiverse-core`, no global state added. No guest, artifact set or build recipe changes.
- **Depends on:** 236.
- **Research it stands on:** `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`, finding H5 (READ). The inventory of 2026-12-18 in this specification's section "What the inventory found" (READ the code of both sides; EXEC through the installed wheel and through the native front door called directly).

## Intent

The owner chose "Refusals and checks": Python's own refusals and its copies of the argument checks move into the Rust front door. This is the half that must come first. Before Python can stop refusing, the front door has to refuse everything Python refuses, and as early as Python does.

Today it does not. Nineteen of Python's refusals have no match in the front door. A Node caller can grant a relative sandbox path, set `memory_bytes` past 4 GiB or pass an env key that holds `=`, and nothing says no. Seven more are refused late: the front door has hashed the guest and the library and loaded or compiled the module before it says the working directory is served by nothing. Four of those come back as a runtime failure in the engine's words ("WASI setup error: Exist") where Python says which argument was wrong.

After this change a call that is wrong in its arguments is refused before the front door reads a file, makes a folder or touches a module, with an error that names the argument, whichever language made the call.

## What the inventory found

The numbers are the inventory's rows. It is not kept in the repository; the rows this change acts on are listed here.

| Row | What Python refuses today | The front door today |
|---|---|---|
| A19 | a grant whose sandbox path is not absolute | accepts it |
| A21 | a grant at `/` | accepts it |
| A22, A23 | a grant or mount path with an empty, `.` or `..` part | "WASI setup error: Perm" at the start, after the module is loaded |
| A25 | an empty host path of a grant, an empty root path | the grant judge's "failed opening host grant ''", after the module is loaded |
| A28 | two grants at one sandbox path | "WASI setup error: Exist", after the module is loaded |
| A29 | a mount at `/` with a root | the same |
| A30 | a mount at a grant's sandbox path | the same |
| A45 | an env key that is empty or holds `=` | accepts it |
| A46 | an env key that starts `_PYTHON_` | accepts it |
| A71 | `memory_bytes` or `max_open_files` of zero | accepts it |
| A72 | `memory_bytes` above 4 GiB | accepts it |
| A75 | a `deadline` or a `lifetime` of zero | accepts it |
| A87 | code for `make_snapshot` above 16 MiB as UTF-8 | accepts it |
| A6 | a NUL in an argument or in an env key or value | accepts it |
| A49 | a working directory that is misspelt or served by nothing, `PWD` in env | refuses in the same words, after the module is loaded |
| A31, A50 | for Python, a grant, a mount or a working directory at or under `/usr/local/lib` | refuses, after the module is loaded |
| A10 | a session of a program without sessions | refuses in the same words, after the options are checked and a private root folder is made |
| A13 | a snapshot given to a program without snapshots | refuses in the same words, after a private root folder is made |

## Decisions

1. **A refusal that needs only the call comes before any work.** A *pure* refusal is one the front door can make from the call's options and the catalogue entry the name resolves to. Every pure refusal is made before the front door reads a file of the store, makes a folder, builds an engine, loads or compiles a module, or walks a host path. This holds for `start`, `start_wasm`, a session's opening and `make_snapshot`. A refusal that needs the store (a program that is not installed, a set whose MANIFEST does not name local imports, a zip a mount names) or the host's file system (the grant judge) stays where it is, after every pure one.
2. **The program comes first.** The order of the pure refusals is one order for a run and a session: the name the catalogue does not hold; then what the program lacks (sessions, at a session's opening; snapshots, when the call starts from one); then the options only Python has; then the rest. The builder fixes the order of the rest, writes it in one doc comment, and gives it in the landing notes. `make_snapshot` keeps the order it has between its package listing and its snapshots. A run of a catalogue program refuses the two options that are a module's alone (`entrypoint`, `allow_host_door`) after all of these.
3. **Grants and mounts are checked together, by sandbox path.** The front door refuses, as an invalid argument and in words that name the entry (`grants[1]`, `mounts[0]`): a grant whose sandbox path is not absolute; a grant at `/`, which is the root's; a grant or a mount with an empty, `.` or `..` part; two grants at one sandbox path; a mount at a grant's sandbox path; a mount at `/` when the call has a root; an empty host path of a grant, and an empty path of a root. Nested sandbox paths stay allowed, as `test_which_grants_may_share_a_path` holds for Python. The words follow the ones the front door already has for a mount and for `import_path` (for one, `mounts[1]: '/a' is already mounted by mounts[0]`), and no existing message of the front door changes in this specification.
4. **The working directory is checked at the top.** The engine's own check of `cwd` (its spelling, `PWD` in env, and whether the call's root, a grant or a mount serves it) runs among the pure refusals, with the same words. The engine checks again at the start, as it does today.
5. **Python's library folder is refused at the top.** For the Python program, a grant, a mount or a working directory at or under `/usr/local/lib` is refused among the pure refusals, in the words it has today. It stays Python's alone: a module of the caller's own, and `js` and `perl`, may be granted that path.
6. **Env keys.** An env key that is empty or holds `=` cannot be a key of an environment, and is refused. A key that starts `_PYTHON_` is refused: those names steer CPython's start, and a module of the caller's own may be a CPython. Both hold for every entry, as they do in Python today.
7. **A NUL cannot be passed.** An argument, an env key or an env value that holds a NUL is refused. The guest reads each as a string that ends at its first NUL.
8. **Limits that cannot hold.** `memory_bytes` of zero or above 4 GiB (4,294,967,296, the most a 32-bit module can address), `max_open_files` of zero, and a `deadline` or a `lifetime` of zero are refused, for a run, a session and a turn. A lifted limit (`None`) and a `shutdown` of zero stay allowed. If a test of the front door or of the Node binding passes one of these zeros on purpose, the builder stops and reports it, and does not rewrite the test.
9. **`make_snapshot` bounds its code.** Code above 16 MiB as UTF-8 is refused, as Python refuses it.
10. **The errors.** Each new refusal is the front door's invalid-argument error or its invalid-grant error, whichever the nearest existing refusal uses, so that Python raises `ValueError` and Node gives the matching code. None is a runtime failure.
11. **Left as they are.** The words of every refusal the front door makes today. The refusals a binding makes because the front door's types cannot hold the value (a negative count, seconds that are not finite, an `output_keep` that is neither value, figures without results, code and packages together). A snapshot of a session before its first turn, which Python refuses and the front door allows: that belongs to the session's phases. The scope of the argv flag for results, which the front door refuses for Python alone.

## Design

```
crates/wasiverse/src/lower.rs         the pure refusals, in one place and one order
crates/wasiverse/src/program.rs       the library folder's refusal and the snapshot's, callable before the store is read
crates/wasiverse/src/session.rs       a session's opening and make_snapshot call them first
crates/wasiverse/src/front_door.rs    start and start_wasm call them first
crates/wasiverse/src/options.rs       the limits that cannot hold
crates/wasiverse/tests/               each refusal: its code, its words, and no work done
crates/wasiverse-node/test/           the refusals reach a Node caller with their codes
conformance/cases.json                two refusals every host must make (if the runner's shape allows)
docs/wasiverse/                       a sentence where a page lists what a grant or a limit may be, if one does
```

The check of "no work" is the process's counters and the store. A pure refusal must be the answer even from a store that holds no file of the program: a bad working directory for `python` is refused as a bad working directory on a machine where Python is not installed. The counters `loaded` and `compiled` do not move across a refused call.

## Scope

In: the front door crate's refusals and their order; tests of the crate; tests of the Node binding; the conformance cases if they fit; a docs sentence if a page needs one. Out: every file under `python/` and `crates/wasiverse-py/`; the Python tests, which must pass unchanged; the words of existing refusals; the Node binding's own source, unless a new error code needs a line there; the session's phases and idle timer; the command's layering.

## Acceptance criteria

1. For each row of the table above, a Rust test calls the front door and holds the error's code and its words. Seen failing first: before the change the call is accepted, or the error is a runtime failure, or the counters move.
2. For rows A49, A31, A50, A10 and A13, and for one row of Decision 3, a test holds that the refusal is made from a store that has no file of the program, where the answer before the change is "not installed" or a later failure.
3. A test holds the order of Decision 2: a call with an unknown name and a bad option is refused for the name; a session of a program without sessions and with a bad option is refused for the sessions.
4. Nested sandbox paths, a read-only grant of the store, and a mount beside a grant are still accepted: the existing tests of the crate pass unchanged, and any that changed is named in the landing notes with its reason.
5. A Node test holds three of the new refusals with their codes (a relative grant, two grants at one path, `memoryBytes` above 4 GiB).
6. `tests_wasiverse` passes with no test changed and the counts 236 landed with (779 passed and 324 skipped with no Node addon in the tree; 814 and 289 with it).
7. The conformance runner and the session conformance suite pass through Rust, Python, Node and Bun.
8. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` under Rust 1.100.0; the published crates build under the Rust they declare; `ruff check`, `ruff format --check`, `mypy --strict python/wasiverse` and `pytest tests/lint` stay green.

## The owner's choices

None open for this half. The owner chose "Refusals and checks" on 2026-12-18 (`../decisions.md`, the section of that day on Thin Python). The next half, 238, deletes Python's refusals, and there a Python caller sees changes. The owner ruled on them the same day, in the same section: the front door's exception types, the front door's words, and the front door's narrower rules stand.

## Landing notes

Built 2026-12-18 by a sub-agent (Claude Opus) of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh, which wrote this specification, read the diff and made the review's three code fixes; landed by direct commit to `wasiverse-build`. No pull request, no news file and no CHANGELOG line, by the owner's ruling of 2026-12-16 for this work.

- **Commit.** `b8c584b`, the build and the review round's fixes in one. The review read it as `899114f`, the same tree; only the trailer was rewritten, to name the builder's model beside the session's.
- **The order of the pure refusals** (Decision 2), as the doc comment on `refuse_program_call` in `crates/wasiverse/src/lower.rs` gives it:
  1. a name the catalogue does not hold;
  2. what the program lacks: sessions, for a session; snapshots, for a snapshot of it or a start from one;
  3. the options only Python takes, and Python's own flags among the arguments (the `import_path` rules among them);
  4. tools and the gate, then results beside a raw host;
  5. limits: memory of zero, memory above 4 GiB, open files of zero, a deadline of zero, an idle time of zero, a lifetime of zero; then snapshot code above 16 MiB;
  6. a NUL in an argument;
  7. env: a key with a NUL, a key that is empty or holds `=`, a key that starts `_PYTHON_`, a value with a NUL;
  8. the root's path, then each grant (absolute, not `/`, no bad part, not a duplicate, a host path that is not empty), then each mount (absolute, no bad part, a zip that is not writable, not `/` beside a root, not at a grant's path, not a duplicate);
  9. the working directory: its spelling, `PWD` in env, and what serves it;
  10. for Python, a grant, a mount or a working directory at or under `/usr/local/lib`.

  A run then refuses `entrypoint` and `allow_host_door`, which are a module's alone. A module of the caller's own takes steps 4 to 9 after its own four refusals. `make_snapshot` from packages checks the listing and the package names, then steps 1 to 10, then reads the packages. A turn checks its own deadline. After all of these come the refusals that need the store (local imports the set does not name, a zip a mount names, a program that is not installed) and the grant judge.
- **The new words.** `grants[0]: sandbox_path must be absolute, got 'lib'`; `grants[0]: '/' is reserved for root`; `grants[0]: invalid path '/a/../b'` and the same for `mounts[0]`; `grants[1]: '/data' is already granted by grants[0]`; `mounts[1]: '/data' is already granted by grants[0]`; `mounts[0]: a mount at '/' serves the whole filesystem and cannot be combined with a root` (238 changed `file system` to `filesystem`, the word a legacy check holds); `grants[0]: the host path is empty` and `root: the path is empty`; `invalid env key 'A=B'`; `env key '_PYTHON_X' is reserved: a name that begins with _PYTHON_ steers CPython's start`; `env: a key must not contain a NUL character`; `env['A'] must not contain a NUL character`; `args[1] must not contain a NUL character`; `memory_bytes must be positive, or None for no bound` and the same for `max_open_files`, `deadline` and `lifetime`; `memory_bytes cannot exceed 4 GiB (4294967296)`; `code must be at most 16,777,216 bytes as UTF-8`. The two empty host paths are the invalid-grant error, as the grant judge's refusal of them was. The rest are the invalid-argument error.
- **Seen failing first.** Each test of `crates/wasiverse/tests/refusals.rs` was run before its code. The calls were accepted, or failed as "WASI setup error: Exist" or "Perm", or as a failure to compile, or answered "not installed", or read a mount's zip first. The check of a module-only option after an unknown name answered INVALID before the review's fix.
- **No work, how it is held.** The tests call the front door over a store that holds no file of the program (the built-in catalogue over an empty folder; a stand-in catalogue whose `quiet` and `bare` have no file) and over bytes that are not WebAssembly, where any later step answers "not installed" or fails to compile. No test reads the process's counters, which every test of the binary shares. The reviewer read them through the wheel across refused calls against an installed Python: `loaded` and `compiled` did not move.
- **The review.** `../reviews/237-the-front-door-refuses-a-bad-call-before-any-work-pr-2026-12-18.md`, by a fresh sub-agent on Claude Opus. No High, no Medium, seven Lows: three fixed in code (the two module-only refusals moved after the name, the empty root path given the invalid-grant code, the session limit rows run against a program with no file in the store), four written in here and in the Kind line.
- **What a Python caller sees.** One thing: seconds so small they round to zero nanoseconds (`deadline_s=1e-12`, `lifetime_s=1e-12`, of a run, a session or a turn) are refused as zero, where the run used to stop at its deadline at once.
- **What a Node or Rust caller sees.** The new refusals above. The early check of a working directory does not count Python's home, `/tmp/.home-wasiverse`, as serving one. The late check does, so a Node or Rust caller can no longer start in it; Python never could.
- **What a user of the command sees.** The `wasiverse` command refuses a grant at `/`, which it accepted before, and it has no flag for a root. It also refuses an env key that starts `_PYTHON_` and the other path rules.
- **Two refusals changed places among themselves.** The `import_path` rules now come before the refusal of local imports a set does not name, which reads the store. A session of a program without sessions is refused for that before its tools, results and idle time are checked.
- **Runs on this machine** (Linux, Rust 1.100.0, a wheel and a Node addon built from the tree): `cargo test --workspace` 270 passed, 3 ignored; clippy and fmt clean; the published crates check under Rust 1.97.0; `tests_wasiverse` 814 passed and 289 skipped with no test changed, the counts of 236 with the addon in the tree; the conformance runner (33 cases through Rust, Python, Node and Bun; Python's programs) and the session suite (16 case runs, 13 skipped for programs not built here) pass; the Node and Bun test files pass (`node_bun` 38 of 38); `ruff`, `mypy --strict python/wasiverse` and `tests/lint` are green; the page tests 119 passed, 23 skipped.
- **Not run here.** Windows, macOS, the `js` and `perl` programs (not built on this machine), the tests of the crate marked ignored.
- **CI.** Run 50373141778 on `e59969f`: green in every job that ran, Linux, macOS and Windows among them; the guest build is skipped when no guest changes.
- **Not done.** No conformance case was added: the Rust and Node drivers count a call as refused only on the invalid-grant code, and the new path refusals are invalid arguments. 238 changes the drivers and adds two cases. `docs/wasiverse/node.md`'s table of limits does not give the 4 GiB ceiling.
