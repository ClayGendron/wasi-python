# 241: A gate's wait ends with its tool's time

- **Status:** drafted 2026-12-18; not built.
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

Not built.
