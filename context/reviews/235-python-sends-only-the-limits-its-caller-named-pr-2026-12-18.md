# Review of 235 — Python sends only the limits its caller named

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** round one, the uncommitted tree over `d0765dd`. Round two, `ec0c497` (the whole change, round one's fixes in it) and `3e51175` (one check). Round three, `5e11e29` (two checks). Round four, `e683b8e` (the conformance runner), the head I sign. Against specification 235, `AGENTS.md`, this folder's README and H5 of `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`.
- **Run:** none. This work lands by direct commit to `wasiverse-build`, with no pull request, CI run or news file (the owner's rulings in `../decisions.md`, 2026-12-16 and 2026-12-14). No run dispatched, no `gh`.
- **Box:** 25 minutes a round; exceeded for the probes.
- **Re-ran:** (EXECUTED, one worker) on `3e51175`, the seven new or changed checks, `test_parity_map.py` and `tests/lint` → all passed; on `5e11e29`, its two changed checks and `tests/lint` under `ulimit -n 256` → 16 passed; on `e683b8e`, `conformance/run_conformance.py` → exit 0, 33 cases the same across Rust, Python, Node and Bun; `ruff` (with `conformance/`) and `mypy --strict` → clean; my round-one probes again. (READ) `after-235-ulimit.log` → 779 passed, 324 skipped, on `3e51175`; `cargo-test-235.log` → 255 passed, 0 failed, 3 ignored; `clippy-235.log` ends clean. Logs and the installed native module are newer than the last Rust edit.

Labels: EXECUTED, I ran it; READ, I read it; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. `_check_limits({})` is `{}`; named and `None` come back, `fuel=None` omitted — met (EXECUTED).
2. No `DEFAULT_` name in any source file — met (EXECUTED).
3. The front door's defaults are the deleted numbers — met (READ: `options.rs:358-393`, `481-513`; the Rust test passed in the log).
4. `bounds()` answers `(900.0, None)` and `(None, 30.0)` — met (EXECUTED).
5. Omitted limits, `None`, a turn's own limits and the lifetime cap behave as before — met (EXECUTED), for a snapshot-started run and `make_snapshot` too.
6. The staged-bytes bound with no memory limit named — met (EXECUTED).
7. `public_api.txt` unchanged — met (EXECUTED).
8. The binding hands the front door each limit as its caller left it — met (EXECUTED).
9. A session's lifetime ends a turn's wait on a tool — met (EXECUTED: the check; `wait_limit()` inside a tool reads 29.96 with `lifetime_s=30`).
10. Formatters, linters, type checker, suites — met. "Seen failing first" is the author's word (INFERRED).

Paths: every entry's limits go through `_check_limits` and `named` (READ, every call site). Refusals keep their order, types and words but for Decision 6's one (READ; EXECUTED for twelve). The idle and lifetime bounds are set before the phase leaves `OPENING`, and only `OPEN` reads them (READ). Readers of what the change deleted or reshaped, searched in round four over every tracked file outside `context/`: the conformance runner alone (Finding 9).

Round two's Rust (READ): `lifetime_ends_at()` is the moment the engine cuts a turn to (`wasiverse-core/src/session.rs:667-672`), and `Session::start` takes the sooner of it and the turn's own end.

Judge (READ): `3e51175` drops the count of open files at the default, which the host's own limit bounds; no accepted pass is lost. `5e11e29` counts a limit of eight instead, and its lifetime check takes either ending only after holding that the turn did not wait for the tool. `e683b8e` sends the same limits a case named before.

Structure: no mutable, lock, platform branch, `unsafe` or long function added. `native_settled_limits` is a function in the shipped binding that only the judge calls (row R6). It calls production's two functions, adds no branch to them, and the specification names it; I accept it. Not structural. Writing rules hold (EXECUTED: `tests/lint`, a scan of the added lines).

Could not check: the old tree; Windows, macOS.

## Findings, most severe first

1. **High: a session's lifetime no longer bounds a turn's wait on a tool or a gate** (`python/wasiverse/_session.py:547`, where the cut was deleted; `crates/wasiverse/src/session.rs:287-290`, which nothing now cuts). Python's deleted sum did two jobs. It cut the engine's deadline, which the engine also does (`wasiverse-core/src/session.rs:660-665`). It also cut the deadline the front door keeps on the host side, `deadline_at`, because the cut value was what Python sent as the turn's `deadline_s`. That host-side deadline is what `wait_limit()` answers, what refuses a call too near the deadline, and what `_door_tools.py:374` waits by. The engine's cut does not reach it, and its epoch stops only running guest code, not a wait on the host. Failure (EXECUTED): `open_session("python", tools=[slow], lifetime_s=1.0, deadline_s=None)` and a turn that calls `slow`, which sleeps 4 seconds. Sending what the old code sent (the turn's deadline cut to the remaining lifetime) gives `ToolTimeout` to the program at 0.97 s and exit 0. The new code returns after 4.03 s, trapped `deadline`. Inside a tool, `session._native.wait_limit()` reads `None` with `lifetime_s=30, deadline_s=None`, and 59.96 with `lifetime_s=30` and the deadline omitted; the old code gave about 29.96 for both. A tool that never returns now holds such a turn for ever (READ: `_door_tools.py:391-404`, `until is None`), where the lifetime ended the wait. Decision 6 ("the engine alone cuts") and the Kind line ("no … default value or message changes") are wrong on this, and so is H5's note that the two cuts are duplicates. It is a bound loosened, which §4.15 gives to the owner. What closes it: the front door cuts `deadline_at` to the session's remaining lifetime where a turn starts, which also gives Rust and Node the bound they never had, or Python keeps its cut until that is built; and a check that counts, not times: a session with a short lifetime and no deadline, a tool held on an event the test releases after the turn, and the program's output showing `ToolTimeout`.

2. **Medium: the judge no longer holds that an omitted limit becomes the default on the Python path, except for three limits of a run and two bounds of a session** (`crates/wasiverse-py/src/front.rs:678-690`, `front_session.rs:56-70`; `tests_wasiverse/test_runner_and_limits.py:110`). The replaced test held nine numbers in the one function every entry read. The numbers are now held in Rust and the empty dict in Python, but the join is twenty `named(…)` call sites in two functions, and the committed checks pass through five of them: `output_bytes`, `max_host_request_bytes` and `memory_bytes` on a run, `idle_s` and `lifetime_s` on a session. Failure: `max_open_files: get(d, "max_open_files")?` in `session_options`, the form every line had before this change, gives every session no limit on open files, and no check is red. Today's code is right at every site (READ; EXECUTED by `defaults.py`, criterion 5). Evidence that would close it: that probe as a check, one counted assertion per limit for a run and for a session. "Changes to the judge" should then say what holds the join.

3. **Low: the parity map cites the test this change deletes** (`tests_wasiverse/parity_map.toml:151`). The reason for `test_set_defaults_changes_what_run_reads` says the built-in limit "is verified by tests_wasiverse/test_runner_and_limits.py::test_a_call_that_omits_a_limit_gets_the_built_in_one". Nothing checks that a cited node exists, so the suite stays green. Fix text: "…is verified by the front door's own test of its defaults (crates/wasiverse/src/options.rs, mod defaults), by tests_wasiverse/test_runner_and_limits.py::test_a_call_sends_only_the_limits_it_names and by ::test_omitted_output_host_request_and_memory_limits_hold_in_a_run, and that the names are gone by …". It is a change to the judge's data, so "Changes to the judge" names it.

4. **Low: a turn's `deadline_s` too large for a duration is now refused in a session with a lifetime** (`python/wasiverse/_session.py:475`, `crates/wasiverse-py/src/front_session.rs:94`). EXECUTED: `open_session("python", lifetime_s=30)` then `run("print(1)", deadline_s=1e30)` raises `ValueError: deadline_s is too large`; the session stays open. READ: the old code cut 1e30 to the remaining lifetime before sending it, so the turn ran. A session with no lifetime refused it before and after. Fix text for the specification, under Decision 6: "A turn's `deadline_s` past what a duration holds is now refused in every session; a session with a lifetime used to cut it first."

5. **Low: criterion 2 says every module and its check reads three** (`tests_wasiverse/test_runner_and_limits.py:145`). Fix text: `for info in pkgutil.iter_modules(wasiverse.__path__): module = importlib.import_module(f"wasiverse.{info.name}")`, skipping `_native`.

6. **Low: three sentences of the specification** (`../specifications/235-python-sends-only-the-limits-its-caller-named.md:54`, `:22`, `:65`). Criterion 1: "`None` comes back as `None`, except `fuel`, which Decision 3 sends as an omission." Decision 6 is rewritten with Finding 1's fix. "Changes to the judge" gains the parity map line of Finding 3.

7. **Low (round two): the lifetime check passes only inside the front door's 20 ms margin, and one Python check is all that holds the cut** (`tests_wasiverse/test_audit_regressions.py:329`; `crates/wasiverse/src/tools/bound.rs:22`; `crates/wasiverse/src/session.rs:287-296`). The wait ends 20 ms before the lifetime. The check asserts the program then caught `ToolTimeout` and printed it, which it must do before the engine stops it at the lifetime. Failure: a host whose thread wakes more than 20 ms late gives `('deadline', b'')`, and the check is red with the bound intact. EXECUTED here: 30 of 30 on an idle machine, 30 of 30 under eight busy loops on four cores. Not run on Windows or macOS. Fix text, if a leg ever shows it: have the tool set an event after `release.wait(20)` returns, and assert that event is not set when `sess.run` returns, with either `ToolTimeout` printed or `trapped == "deadline"`; the turn came back while the tool was still held, which the code before the fix cannot do. The cut lives in the Rust front door and changes what a Rust or Node session does; a test in `crates/wasiverse/tests/sessions.rs` would hold it where it lives.

8. **Low (round two): no check lets a program meet the open-files limit through Python** (`tests_wasiverse/test_runner_and_limits.py:207`). `3e51175` is right to drop the count at the default: under `ulimit -n 256` the host refuses first. The read-back still holds the number the front door is handed, omitted, `None` and a value, for a run and a session (EXECUTED). What a program is let do is held only below, by the system-call crate's own test, and was held nowhere in Python before this change either. Fix text, host-independent: `run(…, max_open_files=8)` and a session opened with it each print `refused\n8\n` (EXECUTED for a run in round one).

9. **Medium (round four; the author found it, this review missed it): the conformance runner read the limits object this change deleted** (`conformance/run_conformance.py:263`). `_run_python_tools_case` called `dataclasses.replace(call.limits, tool_calls=…)`; `call.limits` is now a dict. Failure: CI's conformance job stops on its first tool case with `AttributeError: 'dict' object has no attribute 'tool_calls'`. `tests_wasiverse` does not run that script, so neither the suite nor my rounds saw it. My round-one search for readers of the deleted names read `python/` and `tests_wasiverse/` for the attribute and the rest of the tree only for the class's name, which the script never writes. Fixed in `e683b8e`: a limit the case names is added to the dict, `null` included, and one it omits is the front door's, as before (READ). One case names `max_tool_calls` and one `max_tool_request_bytes`; the others omit both, and all 33 agree across the four hosts (EXECUTED), which also shows Python's omitted tool limits equal Rust's and Node's.

## Constitution checks
- §4 constraints: §4.15 holds for every default, and Decision 6's cut tightens a bound for Rust and Node. §4.9 holds: the new checks assert equality and counts. §4.5 and §4.10 hold. §4.14: this review committed and pushed nothing.
- §7 never-do list: none tripped.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Finding 1 — fixed in `ec0c497`. Confirmed EXECUTED: the round-one case gives `ToolTimeout` at 0.98 s.
2. Finding 2 — fixed in `ec0c497`: the read-back check and the counted check. Confirmed EXECUTED.
3. Finding 3 — fixed in `ec0c497`. Confirmed READ; the map's check passes.
4. Finding 4 — answered in writing, under Decision 6. Confirmed READ.
5. Findings 5 and 6 — fixed in `ec0c497`. Confirmed EXECUTED and READ.
6. Finding 7 — fixed in `5e11e29` by the fix text. Confirmed READ and EXECUTED. The Rust test is not written; answered in writing, for the landing notes.
7. Finding 8 — fixed in `5e11e29`. Confirmed EXECUTED.
8. Finding 9 — fixed in `e683b8e`. Confirmed READ and EXECUTED.

## Verdict
Lands: on `e683b8e` the High and both Mediums are fixed and confirmed by execution, and every Low is fixed or answered in writing.
