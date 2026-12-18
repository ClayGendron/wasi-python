# 235: Python sends only the limits its caller named

- **Status:** landed 2026-12-18 on `wasiverse-build` at `e683b8e`; drafted and built the same day from the owner's choice of "Thin Python"; the review is `../reviews/235-python-sends-only-the-limits-its-caller-named-pr-2026-12-18.md`.
- **Owner:** Clay Gendron
- **Kind:** the inside of the Python library `wasiverse` and of its binding crate `wasiverse-py`, and one cut the front door now makes for every language (Decision 6). No public name, signature or default value changes, so `tests_wasiverse/public_api.txt` is unchanged. Two things a caller can see do change, and Decision 6 names both. Not structural by `AGENTS.md`: no `unsafe`, no `tokio` or `wasmtime-wasi` added to `wasiverse-core` or `wasiverse-wasi-p1`, no `pyo3` in `wasiverse-core`, no global state. No guest, artifact set or build recipe changes, so no second review before the build.
- **Depends on:** the front door as built on the night of 2026-12-17 (`../research/2026-12-18-the-night-of-milestones-2-and-3.md`).
- **Research it stands on:** `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`, finding H5, its first two points (READ: the code; EXECUTED: the checks below). The owner's ruling "One Rust front door" (`../decisions.md`, 2026-12-17), and the owner's choice of this work on 2026-12-18 ("Thin Python").

## Intent

A limit has one home. The numbers a call gets when it names no limit are written once, in the Rust front door, and the rule that settles a turn's limits from the session's is applied once, there. The Python library carries what its caller said and nothing else.

A **named** limit is one the caller passed, `None` included. `None` lifts a limit. A limit the caller did not pass is **omitted**.

## Decisions

1. **Python sends a limit only when its caller named it.** `_validate._check_limits` returns a dict of the named limits, each checked for its type and sign, under the names the binding reads (`memory_bytes`, `deadline_s`, `fuel`, `output_bytes`, `max_file_calls`, `max_tool_calls`, `max_host_request_bytes`, `max_tool_request_bytes`, `max_open_files`). An omitted limit is not in the dict. The dataclass `_CheckedLimits` and the eleven `DEFAULT_*` numbers in `_types.py` are deleted. Why: Python filled in every default itself, so the front door's defaults never applied on the Python path; the two sets of numbers agreed only because someone kept them equal by hand.
2. **The binding starts from the front door's own options.** `run_options` builds on `RunOptions::default()` and `session_options` on `SessionOptions::default()`. A key the dict lacks keeps the default; a key that holds `None` sets the limit to none; a value sets it. Before this, the binding read an absent key as "no limit", which was safe only while Python always sent every key.
3. **`fuel=None` is sent as an omission.** `run`, `run_async`, `run_wasm`, `open_session` and `make_snapshot` have always taken `fuel=None` to mean "no budget", and that is also what the front door gives a call that omits it. The signature stays, so `public_api.txt` stays. If the front door's default ever became a number, `fuel=None` would then mean that number, and a way to lift it would be the owner's to add. A turn's `fuel` already tells the two apart.
4. **A session's idle, lifetime and shutdown bounds are sent the same way.** The front door settles them. Python's own idle timer still needs the first two, so the native session answers `bounds()` with the idle and lifetime bounds the front door opened it with, in seconds.
5. **A turn sends only the limits it names, and the front door settles the rest from the session's.** `Session._resolve_turn_limits` and the three stored session defaults are deleted. The binding passes an omitted limit as "the session's", `None` as "none for this turn", and a value as that value, which is what `TurnOptions` was built to take and Python never used.
6. **The front door cuts a turn to the session's remaining lifetime, in both places a turn waits.** Python did this sum on its own clock before each turn and sent the result as the turn's deadline. That one number did two jobs. It stopped the program, which the engine also does on every turn (`wasiverse-core/src/session.rs`, where a turn starts). It also stopped a wait on a gate or a tool, because the front door keeps a second deadline on the host's side for those waits, and the engine's cut does not reach it. Python can no longer do the sum, since it needs the turn's settled deadline. So the engine answers `lifetime_ends_at()`, and `Session::start` in the front door takes the sooner of the turn's own deadline and that moment. Two things change for a caller. A Rust or Node session with a lifetime now stops a wait on a tool at the lifetime, where it used to wait for the tool; that is the bound Python always had. And a turn's `deadline_s` past what a duration holds is now refused in every Python session, where a session with a lifetime used to cut it first and run the turn.
7. **The bytes Python's served mounts may hold together come from the same dict.** `native_staged_bytes_limit` takes the named limits and returns what the front door decides from them, so a call that omits `memory_bytes` gets the bound that follows from the front door's memory limit.

## Design

```
python/wasiverse/_validate.py    _check_limits: the named limits, checked, as a dict
python/wasiverse/_run.py         options(): spreads that dict into what the binding reads
python/wasiverse/_session.py     _session_bounds, _turn_limits: the named ones only
crates/wasiverse-py/src/front.rs named(): absent keeps the default, None lifts, a value sets
crates/wasiverse-py/src/front_session.rs   turn_limit(): absent is the session's; bounds();
                                 native_settled_limits(): what the front door is handed
crates/wasiverse/src/session.rs  start(): a turn's waits end at the session's lifetime
crates/wasiverse-core/src/session.rs       lifetime_ends_at()
crates/wasiverse/src/options.rs  the numbers, and the test that holds them
```

A limit crosses the binding in one of three states. The binding reads the state from the dict's shape, so Python has no number to keep equal to Rust's.

## What stays in Python, and why

Each is a later specification. None is made worse here.

- **The session's phases and its idle timer.** The owner's recorded default (2026-12-18) leaves the timer in Python until a front-door timer is designed; that change is structural.
- **The refusals Python makes from the catalogue it reads** (an unknown program, a program with no sessions or no snapshots, an option only Python has). The front door makes each with the same words. Two tests hold that the program is refused before any other argument is looked at, and one hands in a `Snapshot` with nothing inside it; moving these refusals changes what those tests can claim, so it goes with the argument checks, in one change.
- **The copies of the front door's argument checks** (sandbox paths, the folder reserved for Python's library, `gate=` and `tools=`, `import_path`, `cwd`).
- **The 4 GiB ceiling on `memory_bytes`**, which the front door does not check.
- **The binding's use of the engine, manifest and system-call crates.**

## Scope

In: `python/wasiverse/_validate.py`, `_types.py`, `_run.py`, `_session.py`, `_wasm_run.py`, `_snapshot.py`, `_native.pyi`; `crates/wasiverse-py/src/front.rs`, `front_session.rs`, `lib.rs`; one test module in `crates/wasiverse/src/options.rs`; Decision 6's cut in `crates/wasiverse/src/session.rs` and its one accessor in `crates/wasiverse-core/src/session.rs`; `conformance/run_conformance.py`, whose tool cases read the deleted `_CheckedLimits` and now add their named limits to the dict; the checks named below. Out: everything under "What stays in Python"; Node, the command and the Rust crate's public surface.

## Acceptance criteria

1. `_check_limits({})` is `{}`; a named limit comes back checked under its own name; `None` comes back as `None`, except `fuel`, which Decision 3 sends as an omission. Seen failing first against the old code, which returned every default.
2. No source file of the Python library holds a name that begins `DEFAULT_`; the check reads every one. Seen failing first.
3. `RunOptions::default()` and `SessionOptions::default()` hold the numbers the deleted Python check held: 1 GiB of memory, 60 seconds, no fuel budget, 16 MiB of output, 10,000 file calls, 1,024 open files, 1 MiB raw requests, 1,000 tool calls, 16 MiB of tool requests; idle 900 seconds, no lifetime, shutdown 5 seconds. A Rust test holds them.
4. A session opened with no bounds answers `bounds() == (900.0, None)`; one opened with `idle_s=None, lifetime_s=30` answers `(None, 30.0)`. Seen failing first: the method did not exist.
5. The checks of what a call gets when it omits a limit, of `None` lifting one, of a turn's own limits and of the lifetime cap pass with no change to what they assert: `test_omitted_output_host_request_and_memory_limits_hold_in_a_run`, `test_session_turn_none_overrides_and_lifetime_cap`, `test_a_second_large_file_in_a_served_mount_is_refused` and the rest of `tests_wasiverse`.
6. `test_the_staged_bytes_bound_is_the_front_doors` also holds the bound for a call that names no memory limit.
7. `public_api.txt` is unchanged.
8. For a run and for a session, the binding hands the front door each limit as its caller left it: the front door's number when omitted, none for `None`, the value for a value. `native_settled_limits` reads this back from the options the binding builds, and `test_the_binding_gives_the_front_door_each_limit_as_its_caller_left_it` holds all twelve, one at a time. Seen failing first: the function did not exist. `test_omitted_file_and_tool_limits_hold_in_a_run_and_in_a_session` holds the same for file calls, tool calls and a session's output by counting what a program is let do. It leaves open files to the first check: how many files a program reaches also depends on how many the host lets one process hold, which a runner or a Mac sets below 1,024. A limit of eight open files, named by the caller, is held by count in a run and in a session.
9. A tool still running when a session's lifetime runs out is given up on there, with no deadline on the session or the turn: `test_a_sessions_lifetime_ends_a_turns_wait_on_a_tool` holds that the turn comes back while the tool still waits. Seen failing first, against this change before Decision 6 was built: the turn came back only when the tool did, trapped on its deadline with nothing printed. The check does not ask that the program print `ToolTimeout`, which it has 20 milliseconds to do before the lifetime stops it; either ending passes.
10. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` under Rust 1.100.0; `ruff check`, `ruff format --check`, `mypy --strict python/wasiverse`, `pytest tests_wasiverse` and `pytest tests/lint` stay green.

## Changes to the judge

One check is replaced, with this reason. `test_a_call_that_omits_a_limit_gets_the_built_in_one` asserted that Python's own check returned the nine default numbers and that three Python constants held the session's bounds. Those numbers are no longer Python's. The Rust test of criterion 3 holds the same numbers where they now live, `test_a_call_sends_only_the_limits_it_names` holds that Python sends nothing it was not given, and `test_omitted_output_host_request_and_memory_limits_hold_in_a_run`, unchanged, holds that a real run still gets the output, request and memory limits. The first review found that this left the join unheld: twelve numbers once sat in the one function every entry read, and after the change the join was twenty reads in the binding with five of them checked. Criterion 8's two checks hold it now.

One line of the judge's data changes with it. `tests_wasiverse/parity_map.toml` gave the replaced test as the reason one of wasi-python's checks has no twin here; it now names the checks that hold the same thing.

## The owner's choices

None open. Decision 3 names one that would open if the front door's default fuel budget ever stopped being none.

## Landing notes

Built 2026-12-18 by an agent (Claude), session https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh, by direct commit to `wasiverse-build`. No pull request, no news file and no CHANGELOG line, by the owner's ruling of 2026-12-16 for this work.

- **Commits.** `ec0c497` (the change, with the first round's fixes), `3e51175` and `5e11e29` (two checks made independent of the host), `e683b8e` (the conformance runner).
- **The review.** `../reviews/235-python-sends-only-the-limits-its-caller-named-pr-2026-12-18.md`, by a fresh sub-agent, four rounds, "Lands" on `e683b8e`. Round one found a High: Python's deleted lifetime sum had also ended a turn's wait on a tool, and nothing did any more. Decision 6 is its fix, in the front door. It also found a Medium, that no check held the join; criterion 8 closes it. The author found a second Medium while walking CI's jobs: the conformance runner read the deleted limits object.
- **Runs on this machine** (Linux, Rust 1.100.0, the Python set of CI run 50310911765, a wheel built from the tree): `tests_wasiverse` 779 passed, 324 skipped, 0 failed, also under `ulimit -n 1024`; the unchanged tree gave 769 passed and 4 failed for reasons of this container, with the same 324 skipped, which are the programs not built here. `cargo test --workspace` 255 passed; clippy and fmt clean; the published crates check under Rust 1.97.0; the conformance suite (33 cases across Rust, Python, Node and Bun, and the 16 session case runs), the Node and Bun test files, and the Rust job's release-mode Python tests pass.
- **CI.** Run 50349223960 on `75c8eeb`: green in every job that ran, Linux, macOS and Windows among them; the guest build is skipped when no guest changes.
- **Not run on this machine.** Windows, macOS, and every check that needs a program other than Python.
- **Not built.** A Rust test of Decision 6's cut in `crates/wasiverse/tests/sessions.rs`: the guests it needs are not built in this container, and a test that was never run is not committed. One Python check holds the cut.
- **Not shrunk.** The list of the binding's uses of the crates below the front door, in `tests_wasiverse/test_crate_layers.py`, is unchanged; it is the next part.
