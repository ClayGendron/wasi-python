# 241: A gate's wait ends with its tool's time

- **Status:** drafted 2026-12-18; built 2026-12-18 and landed on `wasiverse-build`; Node's close during an async turn is a gap that 244's second build closes (Landing notes).
- **Owner:** Clay Gendron
- **Kind:** a fault in the front door's waits on a caller's gate and on a session's close. Not structural. No guest, artifact set or build recipe changes.
- **Depends on:** 238.
- **Research it stands on:** the builder's report of 238 (EXEC: the legacy check `tests/checks/test_v1_4_embedding.py::test_a_gate_that_allows_late_runs_no_tool[timeout]` hangs, its stack waiting on a gate with no limit); `../research/2026-12-18-the-night-of-milestones-2-and-3.md`, section 5 (READ).

## Intent

A tool with a timeout is bounded by it. Its gate is not: the front door gives the tool's timeout to the wait on the tool and no bound to the wait on the gate that decides whether the tool may run. A gate that never answers holds the run forever when the run has no deadline. The same hole lets `Session.close()` from another thread wait forever on a turn's tool when neither the turn nor the tool has a limit.

## Decisions

1. **A gate is bounded as its tool is.** The wait on a gate ends at the sooner of the run's deadline, the session's lifetime and the tool's own timeout, counted from the tool call's start, so a gate and its tool share one budget. A gate that allows after that time runs no tool, and the call is answered as timed out, as the legacy check holds.
2. **A session's close ends a wait.** Closing a session from another thread while a turn waits on a gate or a tool ends that wait: the turn is answered as cancelled or ended, in the words the front door already has for a closed session, and close returns. The call left running is counted as left running. The builder reads how Python's `Session.close()` reaches the front door after 238, fixes the wait where it lives, and reports if the fix cannot be made without the session's phases, which a later specification moves.
3. **No new option.** No default timeout is added to a tool or a gate that has none and whose run has no deadline: an unbounded call stays the caller's choice. Only a named bound is honoured everywhere it applies.

## Design

```
crates/wasiverse/src/drive.rs          the wait on a gate takes the tool's bound
crates/wasiverse/src/tools/bound.rs    one budget for a gate and its tool
crates/wasiverse/src/session.rs        a close ends a turn's wait
tests_wasiverse/run_legacy_parity.py   the legacy check in the fast slice
```

## Scope

In: the front door's waits on a gate and on a tool, a session's close during a turn, and their tests. Out: a default timeout for a tool that has none; the session's phases and idle timer; the process's cap on calls left running (242).

## Acceptance criteria

1. A Rust test with a gate that answers only after its tool's timeout holds that the tool does not run and the call is answered as timed out. Seen failing first: it hangs, so the test is written with the run's own deadline as a backstop and fails on the answer.
2. The legacy check named above passes through the parity run and is in its fast slice.
3. A test closes a session from a second thread while a turn waits on a tool with no limit, and holds that close returns and the turn ends. It counts events, not time. Seen failing first.
4. `tests_wasiverse`, both conformance suites, the Node and Bun test files, `cargo test --workspace`, clippy, fmt, the declared Rust version, `ruff`, `mypy --strict python/wasiverse` and `tests/lint` are green.

## The owner's choices

None open.

## Landing notes

Built 2026-12-18 by a sub-agent (Claude Opus) of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh in a worktree, read by that session, and brought to `wasiverse-build` by cherry-pick; landed by direct commit. No pull request, no news file and no CHANGELOG line, by the owner's ruling of 2026-12-16 for this work.

- **Commits.** `c7920fd9`, the build. `a874fca1`, the merge's fix commit: the doc comment on `Run::wait_limit` and one sentence in `docs/wasiverse/tools.md`.
- **What a caller sees.** A gate times out at its tool's `timeout`, counted from the call's start. Before, it waited until the run's deadline. A gate that allows after that time runs no tool. A gate still running then is left running and uses one of the run's four slots; `tools.md` says so.
- **Close during a turn.** The unbounded wait was in Python's async tool paths. `_awaited` in `python/wasiverse/_door_tools.py` now checks the turn's cancel in slices. `crates/wasiverse/src/session.rs` did not change: Rust's `Session::close` takes `&mut self`, so it cannot run during a turn, and a blocking turn's cancel already ended a tool's wait.
- **Gap, with its closer.** Node's `Session.close()` during `runAsync` still waits forever on a tool with no limit. `close()` only closes the native session, and nothing wakes the turn's wait. Specification 244 as first drafted did not promise it, as the reading of the merge found. Its second build now carries the criterion and names `crates/wasiverse-node/index.cjs` (added 2026-12-18).
- **Seen failing first.** Both Rust tests in `tools.rs` (the blocking gate waited out its backstop; the stepped gate got "the run's deadline is too near"). The two async cases of `test_a_close_from_another_thread_ends_a_turns_wait_on_a_tool`.
- **Not seen failing first.** The sync case of that test, which passed already.
- **Judge changes.** `tools.rs::a_stepped_run_says_how_long_its_caller_may_wait_on_a_call` held that a gate gets the deadline and the tool exactly 5 s. It now holds that they share one 5 s. `tests/checks/test_v1_4_embedding.py::test_a_gate_that_allows_late_runs_no_tool[timeout]` joined the fast slice of the legacy parity run; it hung before this change and passes now.
- **Review.** `../reviews/241-a-gates-wait-ends-with-its-tools-time-pr-2026-12-18.md`: "Lands", three Lows, two fixed in `a874fca1` and one answered here.
- **Gates on the merged tree** at `a874fca1`: fmt, clippy and the 1.97.0 check pass; `cargo test --workspace` 278 passed, 3 ignored; `tests_wasiverse` 876 passed, 289 skipped; conformance 35 cases through Rust, Python, Node and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 16 case runs with 13 skipped as not built here; the Node and Bun test files pass; ruff, `mypy --strict` and `tests/lint` (14) are green; the fast slice of the legacy parity run, 47 passed.
- **CI.** Run 50413385272 on `e31491db` is red: its lint job, and no other but the summary that reads it, failed, because it refused three review files whose paragraphs ran over one line (239's, 242's, and 245's pre-build review). The commit that carries the glossary change puts them on one line each, and its run, 50419614593 on `8a0d8398`, is green.
