# Review of 242 — A process bounds the tool calls it leaves running

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** `f571ec1a` over `601a400b`, on branch `wt/tool-waits`, read whole with `git show`
- **Run:** none. This lands by direct commit to a build branch by the owner's ruling.
- **Re-ran:** `cargo test -p wasiverse --test tools --test process_cap` → 23 + 1 passed, exit 0. `pytest tests_wasiverse/test_tools_results_output.py tests_wasiverse/test_runner_and_limits.py tests_wasiverse/test_crate_layers.py` → 53 passed. The new Python test, run with the test before it, five times → 2 passed each time. `node test/node_bun.test.mjs` → 40/40. `wasiverse.stats()` from the worktree's `.venv` shows `tool_calls_left_running: 0`. Box: 25 minutes.

## Acceptance criteria against evidence
1. A Rust test fills the cap, reads the refusal's words, and sees the count go back to zero. It counts calls and events. **Met.** EXECUTED: `process_cap.rs` passes. It runs in a binary of its own, so no other test shares its count. "Seen failing first" is INFERRED: before the change, `Stats` had no such field.
2. `Stats` shows the count through Rust, Python and Node. **Met.** EXECUTED: the Python stats key, Node's `the_process_counts_the_tool_calls_it_left_running`, and the stats-keys test pass. READ: the new field is in `index.d.ts`, `public_api.txt` and `node.md`.
3. No new `static` or lock outside the process state module. **Met.** EXECUTED: `test_crate_layers.py` passes, and the diff leaves it unchanged. READ: the count is an `AtomicU64` in `wasiverse-core/src/process.rs`'s `AtomicStats`. `Counted` is a per-run `Arc` with no global. `process_stats()` returns a reference to the existing singleton.
4. The gates are green. **Partly checked.** EXECUTED: the files above. NOT RUN by me: the whole workspace, clippy, fmt, 1.97.0, ruff, mypy, `tests/lint` and the conformance suites.

Decision 1, the number 64: EXECUTED `git show 818cddd1`, which deletes `_MAX_ABANDONED_IN_PROCESS = 64` and its admission check. It matches.

Concurrency (READ, `tools/bound.rs:32-96`, `process.rs:70-87`):
- **Counted twice.** No. `left()` runs once per abandoned call: under the slot's lock in `on_a_thread`, or once in `answer` for `Timeout`, `Cancelled` or an abandoned `Ended`.
- **Never taken off.** A tool that panics is handled: `Finished` drops on unwinding and calls `ended()`. Each thread holds a clone of `RunningCalls` through `Finished`, Python's `_Call`, or Node's `pending.then` closure. So `Counted` outlives every counted call that will report its end. A caller that never reports gives the slot back when its last holder drops (finding 4).
- **Taken off twice, or underflow.** `RunningCalls::ended` decrements only from above zero, and it touches the process's count only on success. `take_calls_left_running` saturates at zero. A call's `ended` cannot run before its `left`. Both run under one lock in `on_a_thread` and Python's `_Call.abandon`, and in sequence on Node's and asyncio's loop.
- **The CAS loops.** They end, because each pass either succeeds or reloads a newer value, and they stop at zero. `AcqRel`/`Acquire` is sound, and stronger than a counter needs.
- **Check and increment.** They are not one step (finding 1).
- **`fork`.** A child inherits the count without the threads. READ: `mark_or_check_engine_pid` refuses an engine in a forked child, so no run, and no tool call, starts there. INFERRED harmless.

Structure, the crates rows of the rubric. R2 Safety improves: a process-wide bound on threads left behind is back. R4 Process state holds: the new state lives in `process.rs`, though its test-only reset now touches it (finding 2). R8 Operability improves: `Stats` says how many calls are left. R3, R5 and R6 do not move. R7: `bound.rs` is 339 lines, and no function nears 80. No `unsafe`, `tokio`, `wasmtime-wasi`, `pyo3` or `napi` enters `wasiverse-core`. The Kind line's condition holds, so the specification is not structural.

## Findings, most severe first
1. **Low: the cap is read at admission, so concurrent runs pass it together** (`crates/wasiverse/src/tools/bound.rs:167`). `refusal` reads the count when a call starts. The count grows only when a call is abandoned, later. Failure: with 63 left, 100 runs that each start a call at the same moment all pass. If every call hangs, 163 are left. The bound is 64 plus the calls in flight, one per run or session. The old Python host had the same shape, and the docs' "while 64 are left running, the next call is refused" is accurate. Nothing says the cap is soft, though. Fix: add one clause to the module comment and to `Stats::tool_calls_left_running`: "a call already started when the cap is reached may still be left running, so the count can pass 64 by the calls in flight."
2. **Low: the test-only stats reset now clears state that the cap reads** (`crates/wasiverse-core/src/process.rs:97`, reached from `tests_wasiverse/test_catalog_and_manuals.py:155`). `reset()` stores 0 while runs still hold counted calls. Each later `ended` then takes from a count that other runs' calls have since raised. Failure: in one pytest process, a call left running by an earlier test ends after the reset, and a later test that compares against `before` reads one fewer. Fix: leave `tool_calls_left_running` out of `reset()`, since it is live state and not an observability counter. Say so in a comment.
3. **Low: the new Python test reads `before` without waiting for earlier calls to end** (`tests_wasiverse/test_tools_results_output.py:214`). The test before it releases its call in `finally` and does not wait for the thread to end. If that thread ends between this test's `before` and its `== before + 1`, the assertion fails. Five runs passed, so the window is narrow. It is still timing, not an event. Fix: before the run, wait in a bounded loop until the count stops changing, or better, until the previous test's call has ended (have that test wait for its own count to drop in its `finally`).
4. **Low: a dropped run takes its calls off the count while their threads may still run** (`crates/wasiverse/src/tools/bound.rs:46-53`). The specification did not ask for this. It is reasoned in the type's doc comment, and it stops a careless Rust stepping caller from holding the process's slots forever. But `Stats::tool_calls_left_running` says "that have not ended yet", and a dropped run's calls may not have ended. Python and Node hold their clones until the end, so this affects only a Rust caller that steps by hand. Fix: add to the `Stats` field's doc: "A run or session dropped without saying its calls ended stops counting them." Record the choice in the landing notes.
5. **Low: the command's JSON `stats` lacks the new count** (`crates/wasiverse/src/cli/run.rs:533-541`, `docs/wasiverse/cli.md:100`). It lists the other seven counters. The specification names three libraries, not the command, so this is a gap in parity only. Fix: add `"tool_calls_left_running": st.tool_calls_left_running` and the line in `cli.md`, or say in the landing notes that the command leaves it out and why.

## Constitution checks
- §4 constraints: there is no new dependency, `unsafe`, static or lock outside `process.rs`. Code comments name no specification. The public names are added in all three libraries' snapshots and pages. The page sentences keep the writing rules.
- §7 never-do list: nothing tripped. No existing test was weakened. The stats-keys tests in Node and Python gained a key and lost none.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Fixed in the merge's fix commit: the module comment in `tools/bound.rs` and the doc comment on `Stats::tool_calls_left_running` say the count can pass 64 by the calls in flight.
2. Fixed in the same commit: `reset()` leaves the count, with a comment that says why.
3. Fixed in the same commit: the test reads its starting count once no tool thread is running. A call's thread takes the call off the count before it takes itself off the thread count, so no earlier call can end after that read.
4. Fixed in the same commit for the doc: the field's comment says a dropped run stops counting its calls. The choice is recorded in the landing notes.
5. Answered in the landing notes, not changed: the glossary's specification renames the counters and rewrites the command's `stats` block, its page and the recorded sample together, and the count joins there.

## Verdict
Lands: the process's count lives in its state module, cannot underflow or double-count in any path I read, and holds 64 as the old host did, with five Lows left for the landing notes or a later commit.

## Reading of the merge (`a874fca1`)

Reader: an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author of any of the five commits.

- EXECUTED: `git show 38539c21` against `f571ec1a`, with hunk headers and `index` lines dropped. Identical.
- READ: 239's changes in the same files (`front_door.rs`, `index.d.ts`, `node_bun.test.mjs`, `node.md`, `public_api.txt`) are snapshot renames. Neither side uses a name the other changed.
- READ: `a874fca1` whole, `python/wasiverse/_door_tools.py` (`_Call.start`, `_ToolLoop`, `answer_async`, `_threaded`), and every caller of the reset (`git grep`: only `test_catalog_and_manuals.py:155`, which asserts `compiled` and `loaded` alone).
- EXECUTED: `tests_wasiverse/test_tools_results_output.py` five times: 17 passed each time, about 7.5 s each. `cargo test -p wasiverse --test process_cap --test tools`: 1 and 23 passed. `cargo test -p wasiverse-core --lib`: 10 passed. `test_runner_and_limits.py`: passed.

Findings:
1. Closed. The module comment and the field's doc say the count can pass 64 by the calls in flight.
2. Closed. `reset()` leaves the count. No test relied on the zero.
3. Closed for threaded calls. `_Call.start`'s thread calls `ended()` under its lock before `adjust_tool_threads(-1)`, so a thread count of zero means no thread-run call can still take itself off. An async tool left running by `answer_async` is a task on the caller's loop, not a thread, so it is not counted. That holds here because the suite's async tests use `asyncio.run`, which drains its tasks before it returns, and no loop runs across tests (INFERRED). The disposition's "no earlier call can end after that read" is true only with that condition.
4. Closed. The field's doc says a dropped run stops counting its calls.
5. Accepted as answered. The glossary's specification rewrites the command's `stats` block.

New findings:

6. **Low: the reset still zeroes two live gauges, and the new wait reads one of them** (`crates/wasiverse-core/src/process.rs:97-98`). `sessions_open` and `tool_threads_running` count live things, as the calls left running do. The new comment calls them counters that only observe. If a tool thread is alive at the reset, the thread count goes to zero, and its later `-1` saturates. The count then reads low while another thread runs. The wait at `tests_wasiverse/test_tools_results_output.py:216` can then pass too soon. Fix: leave both gauges out of `reset()`, for the same reason as the calls left running.
7. **Low: the wait gives up without a word** (`tests_wasiverse/test_tools_results_output.py:216-219`). If the thread count never reaches zero in 30 s (for example a session's tool loop still alive), the test reads `before` anyway and the old race returns. Fix: after the loop, `assert wasiverse.stats()["tool_threads_running"] == 0`, so the test fails by name.

I corrected one line in the landing notes: the review's count is four Lows fixed in `a874fca1` and one answered, not three and two.

Lands: the pick carries the reviewed change and the fix commit closes findings 1 to 4; two new Lows are left for the author.

## Disposition of the reading of the merge (filled in by the author)
- New Low 1 (`reset()` still zeroes `sessions_open` and `tool_threads_running`) and new Low 2 (the test's wait can give up in silence) are fixed in the next code change on this branch, the glossary's renames, whose reviewer reads both. Neither changes what a caller sees: the first is a test-only function, and the second is a test.
