# 238: Python refuses only what it cannot send

- **Status:** drafted 2026-12-18 as the third part of the owner's choice of "Thin Python", its Python half; not built.
- **Owner:** Clay Gendron
- **Kind:** deletions in the Python library `python/wasiverse/`, one method and one deletion in the binding crate `wasiverse-py`, and rewritten Python tests. A Python caller sees changes, each ruled on by the owner on 2026-12-18 and listed under "What a caller sees". Not structural by `AGENTS.md`: no module-level state, no platform branch, no `unsafe`, nothing added to the crates below the front door. No guest, artifact set or build recipe changes.
- **Depends on:** 237.
- **Research it stands on:** `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`, finding H5 (READ). The inventory of 2026-12-18 that 237 summarises (READ and EXEC).

## Intent

The Python library decides nothing about a call that the front door decides. After 237 the front door refuses every bad argument Python refuses, and as early. So Python's copies go. What stays in Python is what it cannot send: a value of the wrong type or shape, which the binding could not hand to the front door at all.

The rule in one line: Python checks that an argument is the kind of thing the option takes, and the front door checks whether its value is allowed.

## Decisions

1. **Python keeps the refusals of type and shape.** A program that is not a `str`, arguments that are not strings, a grant that is not a `Grant`, an env that is not a mapping of strings, a callback that is not callable or is `async` where it cannot be awaited, a limit that is not a number, a provider that lacks a method, text that is not valid UTF-8. Each is a `TypeError` (or the `ValueError` it is today for text that cannot be encoded) raised before the native call. Python also keeps what the front door's types cannot hold: a negative count, seconds that are negative or not finite, an `output_keep` that is neither value, figures without results, code and packages together.
2. **Python makes no refusal from the catalogue.** `canonical_program_name`, `session_program`, `has_snapshots`, `programs_with` and the unknown-program helper leave `_artifacts.py`, and `refuse_what_python_alone_has` leaves `_run.py`. An unknown name, a program without sessions, a program without snapshots, and an option only Python takes are the front door's refusals. No Python file decides whether a program "is Python": the literal list in `_run.py` and the canonical name in `_session.py` go with the reservation they served.
3. **`manual` asks the front door.** The binding's front door gains `manual(name)`, over `Wasiverse::manual`, and an unknown name is the front door's error with its list of names and aliases. Python keeps the check that the name is a `str`.
4. **Python makes no refusal of a value the front door refuses.** Deleted from `_validate.py`, `_types.py`, `_run.py`, `_session.py`, `_snapshot.py`, `_wasm_run.py` and `_download.py`:
   - sandbox paths: not absolute, `/`, a bad part, `/usr/local/lib`, a duplicate grant, a mount at a grant's path, a mount at `/` beside a root, a duplicate mount; an empty host path of a grant or root;
   - `import_path`: every rule past "an iterable of `str`";
   - env keys that are empty, hold `=` or start `_PYTHON_`; a NUL in an argument, in env or in `cwd`;
   - `cwd`: its spelling, `PWD`, what serves it, and the library folder. The binding's `native_check_cwd` is deleted with its only caller;
   - a gate without tools, tools beside a raw host, a duplicate tool name, results beside a raw host, the argv flags `-Xhost-results` and `-Xhost-local-imports`, `local_imports` for another program;
   - limits: zero or over-large `memory_bytes`, zero `max_open_files`, a zero `deadline_s`, `idle_s` or `lifetime_s`;
   - `make_snapshot` code above 16 MiB; an empty `entrypoint`; an empty list of names to download (the binding's copy of that refusal goes too).
5. **The order is Python's types, then the front door's order.** Every type and shape check of a call runs first, in the order the code has today. Then the front door refuses in the one order 237 gave it, the program first. A call with a wrongly typed option and an unknown program is refused for the type. A call with a bad value and an unknown program is refused for the program.
6. **An `OutputFeed` is claimed last.** A feed serves one call, and Python claims it after its own checks. A call the front door then refuses has used the feed, as a call that fails at its start has. The docstring that says otherwise is corrected.
7. **Left in Python, each for a later part.**
   - An empty program name stays a `TypeError` with the message that shows the call's shape. The owner was not asked about it.
   - `tool()` vets a tool's name, timeout and schema when the tool is made, in Python's words. The front door vets the same at the call. Moving it needs a binding call at `tool()` time and is its own part.
   - The session's phases: a turn while a turn runs (`RuntimeError`), a snapshot before the first turn, the ended and expired states, the idle timer.
   - A NUL in a turn's code, in a package name and in a host path, which the front door does not refuse.
   - The catalogue Python parses for `catalog()`'s stand-in in tests (`catalogue_override`), and `resolve_cache_dir`.

## What a caller sees

Ruled by the owner on 2026-12-18 (`../decisions.md`, "Thin Python, its third part").

| Change | Before | After |
|---|---|---|
| a gate without tools | `TypeError: gate= requires tools=` | `ValueError: gate requires tools` |
| tools beside a raw host | `TypeError: tools= and host= cannot be passed together` | `ValueError: tools and host cannot be passed together` |
| results beside a raw host | `TypeError`, the same words | `ValueError` |
| a mount or `import_path` entry that is not absolute, or has a bad part | `…: sandbox path must be absolute; got 'a'`, `…: invalid sandbox path '…'` | `…: sandbox_path must be absolute, got 'a'`, `import_path[0]: must be absolute, got 'lib'`, `…: invalid path '…'` |
| the same for a grant, a grant at `/`, an empty host path | Python's words | the front door's (237's landing notes list them) |
| two grants or two mounts at one path, a mount at a grant's path | `…: duplicate sandbox path '/a'`, `… collides with a Grant` | `…: '/a' is already granted by grants[0]`, `… is already mounted by mounts[0]` |
| `import_path` served only by a root | `… is served by root, which is writable; …` | `…: no grant serves it` |
| `/usr/local/lib` for Python | `…: '/usr/local/lib/x' is reserved for the runtime (/usr/local/lib)` | `mounting the library of 'python' failed: sandbox path '/usr/local/lib/x' is reserved for Python's library (/usr/local/lib)` |
| `/usr/local/lib` in `make_snapshot` of `js` or `perl` | refused | allowed |
| `-Xhost-results` in the arguments of another program | refused | allowed |
| `import_path=` or `results=` for an alias | names the alias (`'jaq'`) | names the program (`'jq'`) |
| env keys, NUL | Python's words | the front door's |
| a zero limit, `memory_bytes` above 4 GiB | `memory_bytes must be > 0; got 0`, `idle_s must be > 0; got 0.0` | `memory_bytes must be positive, or None for no bound`, `idle must be positive, or None for no bound` |
| no names to download | `programs must specify at least one program name or 'all'` | the front door's `name a program; the catalogue holds …` |
| a bad value and an unknown program together | the value's refusal (a run); the program's (a session) | the program's, in both |

Every row is a `ValueError` or a subclass of it after the change, as before, except the first three.

## Design

```
python/wasiverse/_artifacts.py     no lookups for refusals; manual asks the front door
python/wasiverse/_validate.py      types and shapes only
python/wasiverse/_types.py         a limit is a number that is not negative, and finite
python/wasiverse/_run.py, _session.py, _snapshot.py, _wasm_run.py, _download.py
                                   no refusal of a value; no "is this Python"
python/wasiverse/_native.pyi       manual added, native_check_cwd gone
crates/wasiverse-py/src/front.rs   manual
crates/wasiverse-py/src/lib.rs     native_check_cwd gone; the download's empty-list refusal gone
tests_wasiverse/                   the tests that held Python's words, types and order, rewritten
conformance/                       two refusals every host makes alike
docs/wasiverse/                    any page that quotes a changed message or type
```

## Scope

In: the files above. Out: the front door's own refusals and their words (237); `tool()`'s vetting; the session's phases and idle timer; the Node binding; the command.

## The judge changes, and why

Rewriting a test is a change to the judge, and each one here has the same reason: the refusal it held was Python's copy, the copy is deleted, and the owner ruled that the front door's type, words and order stand. No test is deleted, and none is loosened: a test that held exact words holds the front door's exact words, and a test that held "nothing was loaded" still holds it by the counters. The inventory names these, and the builder lists each test it changed with its reason in the landing notes:

- "the program is the first thing checked" for a session with a wrongly typed limit (`test_session_programs.py`): the type is Python's and comes first, so the test takes a bad value in place of a bad type.
- the two tests that give a hollow `Snapshot` to another program: they take a real one, since the refusal is made past the binding.
- `test_cwd.py`'s tests that spy on Python's own call into the native module: the front door now makes the refusal, so they hold the counters and the words.
- the tests of the reserved folder's words, of `_PYTHON_` env keys, of a duplicate grant's `ValueError`, and of the 4 GiB ceiling: the front door's words.
- an empty `entrypoint` in `run_wasm_async`: refused by the front door, on the executor.

## Acceptance criteria

1. A test reads every `*.py` under `python/wasiverse/` and holds that the names of Decision 2 are gone and that no file compares a program's name to `"python"`. Seen failing first.
2. For each row of "What a caller sees", a Python test holds the type and the words after the change. Seen failing first against the wheel built before the Python change.
3. A test holds Decision 5 for a run and for a session: a wrong type with an unknown program is the type's `TypeError`; a bad value with an unknown program is `UnknownProgram`.
4. The tests that hold "refused before any work" by the counters `compiled` and `loaded` pass for every refusal they held before.
5. `manual("nosuch")` raises `UnknownProgram` listing every name and alias, and no file is opened.
6. `tests_wasiverse/public_api.txt` changes by nothing, or only by what Decision 3 adds to a private module.
7. The conformance runner holds two refusals through Rust, Python, Node and Bun (a grant whose sandbox path is not absolute, and two grants at one path), and both suites pass.
8. `tests_wasiverse` passes. The landing notes give its counts beside 237's and name every test that changed.
9. The legacy parity run's map (`tests_wasiverse/parity_map.toml`) names each legacy check that now differs, with its reason.
10. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` under Rust 1.100.0; `ruff check`, `ruff format --check`, `mypy --strict python/wasiverse` and `pytest tests/lint` stay green.

## The owner's choices

None open. The three rulings of 2026-12-18 are in `../decisions.md`. Decision 7's first item (an empty program name) is left as it is and was not asked.

## Landing notes

Not built.
