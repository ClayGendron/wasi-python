# Review of 241 — A gate's wait ends with its tool's time

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** `601a400b` over `7e62c5c5`, on branch `wt/tool-waits`, read whole with `git show`
- **Run:** none. This lands by direct commit to a build branch by the owner's ruling.
- **Re-ran:** `cargo test -p wasiverse --test tools --test process_cap` (at `f571ec1a`) → 23 + 1 passed, exit 0. `pytest tests_wasiverse/test_audit_regressions.py::test_a_close_from_another_thread_ends_a_turns_wait_on_a_tool` five times → 3 passed each time. `run_legacy_parity.py tests/checks/test_v1_4_embedding.py::test_a_gate_that_allows_late_runs_no_tool` → 2 passed, exit 0. `pytest tests_wasiverse/test_parity_map.py` → 3 passed. Box: 25 minutes.

## Acceptance criteria against evidence
1. A Rust gate that answers after its tool's timeout runs no tool and is answered as timed out. **Met.** EXECUTED: `a_blocking_runs_gate_is_answered_at_its_tools_time_limit_and_runs_no_tool` and `a_stepped_runs_gate_that_allows_after_its_tools_time_runs_no_tool` pass. READ: the blocking one has a 30 s run deadline as its backstop, as the criterion asks. "Seen failing first" is INFERRED from the author's report: the old `run_gate` passed `None` as the gate's limit, and `answer` had no `time_spent` branch.
2. The legacy check passes through the parity run and is in its fast slice. **Met.** EXECUTED: both of its parametrisations pass. READ: the only change to `run_legacy_parity.py` is one added line in `FAST_LEGACY_NODES`. The map and its floor are untouched.
3. A close from a second thread ends a turn's wait on a tool with no limit, and the test counts events, not time. **Met for Python.** EXECUTED: three variants, five runs each, are green. READ: the test uses events and a 30 s backstop, and no assertion measures time. "Seen failing first" is not checked. Before the fix, the async variants waited in `asyncio.wait(timeout=None)` and would have hung, not failed. The sync variant was already served by `answer_sync`'s cancel slice. See finding 1 on Node.
4. The gates are green. **Partly checked.** EXECUTED: the files above. NOT RUN by me: the whole workspace, clippy, fmt, 1.97.0, ruff, mypy, `tests/lint` and the conformance suites.

Time arithmetic (READ, `drive.rs:316-332`, `bound.rs` `run` and `on_a_thread`):
- A gate's own time counts against its tool. `call_started` is set when the call is handed out (`drive.rs:418`, `:422`), and is not reset when `answer` admits the tool after the gate. So `tool_time_left` and `run_tool`'s `from` share one budget. Holds.
- With a tool timeout of zero, `tool_time_left` is `Some(0)`. The gate's thread is abandoned at once, and the call is answered as timed out after 0 s. The wait is bounded.
- A gate that takes exactly the tool's time leaves `saturating_sub` at zero. An allow is then answered as timed out and no tool is handed out. An allow with 1 ms left admits the tool, which is abandoned at once. That allow came before the time was spent, so the decision still holds.
- A tool with no timeout leaves the gate bounded only by the run's deadline, its cancel, or `WAIT_CEILING` when a cancel is set. If none is set, the call runs inline and unbounded, as Decision 3 keeps it.
- A deadline nearer than the tool's time: `wait_limit` takes the sooner of the two, less `DEADLINE_MARGIN`, so the margin rule holds. `ended` checks `deadline_near` before the tool's own `until`.
- A cancel during the gate: `ended` checks `cancelled()` first, so the gate is answered as cancelled.
- `run` with no tool limit: `ceiling` is now counted from the call's start, not from now. That ends at most the gate's time sooner, and only for `WAIT_CEILING`'s hour. `Duration::MAX` overflows `checked_add` to `None`, which means no `until`, as before.

Python's `_awaited` (READ): it waits in 10 ms slices with `asyncio.wait`. That sleeps in the selector and does not hold the GIL. It is not a busy loop. With `until` reached, the pause is 0, and the next test returns `answer_timeout`. A done task wins over a cancel seen in the same slice. A close is seen within one slice. The 10 ms wakes when nothing bounds the call match `answer_sync`'s existing slices.

The changed test `a_stepped_run_says_how_long_its_caller_may_wait_on_a_call` (READ): the old test held that the gate had only the deadline (50 to 60 s) and the tool exactly 5 s. The first half is the behaviour this specification reverses. The new test holds that the gate gets 4 to 5 s and the tool gets more than 4 s and no more than the gate. That loses exactness on the tool, which a shared budget cannot keep. In return it gains the order of the gate and the tool. I judge it as strict as the new behaviour allows. Its one timing assumption is that less than a second passes between the hand-out and the read. That is safe on a loaded machine.

## Findings, most severe first
1. **Low: Node's `close()` during `runAsync` still waits forever on a tool with no limit, and no file records it** (`crates/wasiverse-node/index.cjs:519-544`, `:637`). READ: `close()` calls only `this._native.close()`, and `driveAsync` awaits `serveAsync` with `stepper.waitMs`, which is null with no bounds. Nothing wakes it. Decision 2 says "from another thread", and in Node a close comes from the same thread. The Design names only `session.rs` and Python, and criterion 3 asks for "a test", so I read the criteria as met. The gap is the same fault for a Node embedder, though, and the builder reported it only in chat. The Design's `session.rs` line was not changed, which is right: Rust's `close` takes `&mut`, and `TurnOptions.cancel` already ends a Rust turn's wait. The landing notes should say so too. Fix: in the landing notes, record the Node gap with its closer (a later specification, or the session phases one), and say why `session.rs` did not change.
2. **Low: a slow gate now spends a run's four slots** (`crates/wasiverse/src/drive.rs:352-362`). A gate held past its tool's timeout is abandoned and counted as left running. Four such gates make the run refuse every later call, and they now count against the process's 64 too. This follows Decision 1, but `docs/wasiverse/tools.md` says only that the call is answered as timed out. Failure: an embedder whose gate asks a person, with a tool timeout of 5 s, finds the run refusing calls after four slow answers. Fix: add one sentence to `tools.md`'s timeout paragraph: "A gate still running then is left running, and counts as one of the four."
3. **Low: `Run::wait_limit`'s public rustdoc still describes the old rule** (`crates/wasiverse/src/drive.rs:760-762`). It says "the tool's own limit or the run's deadline, whichever comes first". The limit is now what is left of the tool's limit, which the gate and the tool share from the call's start. `Session::wait_limit` (`session.rs:442`) points to it. Failure: a Rust caller who steps a run by hand reads that its gate has only the deadline, and that its tool gets the full limit after a slow gate. Fix: "…before answering [`Answer::Timeout`]: what is left of the tool's own limit, which its gate and the tool share from the call's start, or the run's deadline, whichever comes first."

## Constitution checks
- §4 constraints: there is no new `unsafe`, static, lock or dependency. Code comments name no specification. `answer` in `drive.rs` is 79 lines, under the 80-line ceiling, with no room left. Python `_door_tools.py` adds no module-level state. The tests count events. Not structural, which is right.
- §7 never-do list: nothing tripped. The parity map and floor are untouched. One legacy node was added to the fast slice, as the specification asks.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Answered in the landing notes: the Node gap is recorded with its closer, specification 244's second build, and the notes say why `session.rs` did not change.
2. Fixed in the merge's fix commit: `docs/wasiverse/tools.md` says a gate still running is left running and counts as one of the four.
3. Fixed in the same commit: the doc comment on `Run::wait_limit` says the gate and the tool share what is left of the tool's limit.

## Verdict
Lands: a gate and its tool share the tool's time in every path I read, and a Python close ends an unbounded wait, with the Node gap and two doc sentences left as Lows.

## Reading of the merge (`a874fca1`)

Reader: an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author of any of the five commits.

- EXECUTED: `git show c7920fd9` against `601a400b`, with hunk headers and `index` lines dropped. Identical.
- READ: 239 does not touch `drive.rs`, `bound.rs` or `_door_tools.py`. No overlap.
- READ: `a874fca1`'s doc comment on `Run::wait_limit` (`drive.rs:761-764`) and the sentence in `docs/wasiverse/tools.md:232`.
- READ: `context/specifications/244-a-sessions-life-is-the-front-doors.md` whole, for the Node gap.
- EXECUTED: `cargo test -p wasiverse --test tools` 23 passed, `--test process_cap` 1 passed; `test_audit_regressions.py::test_a_close_from_another_thread_ends_a_turns_wait_on_a_tool` 3 passed.

Findings:
1. Still open, as a gap. The answer names 244's second build as the closer. 244 does not promise it. Its Decision 11 and build 2 criterion 4 hold a close during Rust's `run()`, and build 3 criterion 4 holds Python. Its Node criteria hold the table's words and that no call blocks in `Stopping`. Its file list does not name `crates/wasiverse-node/index.cjs`, where `driveAsync` awaits the tool's promise with `waitMs` null. Moving Node's session out of `Stepped` does not wake that await. I corrected the landing notes and the Status line to say the closer is still to be named. Fix: add a criterion to 244's second build ("a Node close during `runAsync`'s wait on a tool with no limit ends that wait"), with `index.cjs` in its file list, or open a specification of its own. The fault predates 241, so it does not hold this specification back.
2. Closed. The sentence says a gate still running is left running and counts as one of the four.
3. Closed. The rustdoc now says the gate and the tool share what is left of the tool's limit.

No new finding in code.

Lands: the pick carries the reviewed change and the two doc fixes close their findings; the Node gap is recorded honestly but still needs its closer written into 244 or a specification of its own.

## Disposition of the reading of the merge (filled in by the author)
1. Fixed in `context/` alone: specification 244's second build now carries a criterion for a Node `close()` during `runAsync` on a tool with no limit, and names `crates/wasiverse-node/index.cjs`. The landing notes name it as the closer.
