# 242: A process bounds the tool calls it leaves running

- **Status:** drafted 2026-12-18; built 2026-12-18 and landed on `wasiverse-build`. Not structural: the count lives in the engine's process state module.
- **Owner:** Clay Gendron
- **Kind:** a bound in the front door's tool host. It adds one count to the process's state. It is **not** structural only if that count lives in the engine's process state module, where the process's other counts live; if the builder finds it cannot, it stops and reports, and the specification is reviewed as structural before any code.
- **Depends on:** 241.
- **Research it stands on:** `../research/2026-12-18-the-night-of-milestones-2-and-3.md`, section 5 (READ); `../decisions.md`, the overnight defaults: "The per-process cap on tool calls left running is gone with the Python tool host; each run or session allows four."

## Intent

A tool call past its timeout is answered and left running, since a thread cannot be stopped. Each run or session allows four such calls. Nothing bounds the sum, so a process with many runs can leave many threads behind. The Python tool host had a cap for the process, and it went when the tool host moved to Rust.

## Decisions

1. **One cap for the process.** The front door counts the tool calls left running across every run and session of the process, and holds the count to a cap. The number is the one the Python tool host had (the builder reads it from the history, `git log -S`, and reports it); if none can be found, 32.
2. **At the cap, the rule a run already has applies.** What a run does today when its own four are used (the builder reads it in `crates/wasiverse/src/tools/bound.rs`) is what any run does when the process's cap is used, with a message that says the process's cap was reached.
3. **The count is readable.** `Stats` gives the calls left running now, so a caller and a test can see it.
4. **A caller may raise or lower it** only if the per-run number is already a caller's option; then the process's cap is an option of the front door's making, beside it. Otherwise it is a constant.

## Design

```
crates/wasiverse-core/src/process.rs   the count of calls left running, beside the process's other counts
crates/wasiverse/src/tools/bound.rs    the cap, read where a run's own four are read
crates/wasiverse/src/front_door.rs     Stats gives the count
crates/wasiverse-py, crates/wasiverse-node   the count in their stats
```

## Scope

In: the tool host's bound, the process's count, `Stats` in the three libraries, and their tests. Out: the per-run number; a gate's wait (241); the session's phases.

## Acceptance criteria

1. A Rust test starts runs whose tools never return until released, past the cap, and holds the refusal's words at the cap and that the count returns to zero when the tools are released. It counts calls and events, not time. Seen failing first.
2. `Stats` shows the count, through Rust, Python and Node.
3. No new `static` or lock outside the process state module (`tests_wasiverse/test_crate_layers.py` or the rules check that holds it passes unchanged).
4. `tests_wasiverse`, both conformance suites, the Node and Bun test files, `cargo test --workspace`, clippy, fmt, the declared Rust version, `ruff`, `mypy --strict python/wasiverse` and `tests/lint` are green.

## The owner's choices

None open. The cap's number is a default the owner may change.

## Landing notes

Built 2026-12-18 by a sub-agent (Claude Opus) of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh in a worktree, read by that session, and brought to `wasiverse-build` by cherry-pick; landed by direct commit. No pull request, no news file and no CHANGELOG line, by the owner's ruling of 2026-12-16 for this work.

- **Commits.** `38539c21`, the build. `a874fca1`, the merge's fix commit: the test-only reset leaves the count alone, the Python test waits for earlier calls, and three doc comments say what the count is.
- **The number is 64.** It is the old Python host's `_MAX_ABANDONED_IN_PROCESS = 64` (commit `818cddd1`), with its message: "{name} timed out: 64 earlier tool calls are still running in this process".
- **Where it lives.** `tool_calls_left_running` in `crates/wasiverse-core/src/process.rs`, beside the process's other counts. No new static and no new lock. `Stats` shows it in Rust, Python and Node.
- **The cap is read as a call starts.** A call already started when the count reaches 64 may still be left running, so the count can pass 64 by the calls in flight, one for each run or session. The old Python host had the same shape. The module comment and the field's doc comment say so.
- **A dropped run stops counting its calls.** The specification did not ask for this. A Rust caller that steps a run by hand and never says a call ended would otherwise hold the process's slots after its run is gone. Python and Node say when each call ends, so only such a Rust caller sees it. The field's doc comment says so.
- **The test-only reset.** `reset()` zeroed the count while runs still held counted calls. It now leaves it, since the bound reads it.
- **Gap, with its closer.** The command's JSON `stats` does not show the count. The glossary's specification renames the counters and rewrites that block, the page and the recorded sample together; the count joins it there.
- **Seen failing first.** `crates/wasiverse/tests/process_cap.rs`: the 65th call was handed out.
- **Not seen failing first.** Python's and Node's tests of the count, whose key did not exist.
- **Judge changes.** `tests_wasiverse/public_api.txt` and Node's key list gain the count. `test_the_process_counts_the_tool_calls_it_left_running` now reads its starting count once no tool thread is running; it read it at once before, and an earlier test's call could end in between.
- **Review.** `../reviews/242-a-process-bounds-the-tool-calls-it-leaves-running-pr-2026-12-18.md`: "Lands", five Lows, four fixed in `a874fca1` (the fourth, a dropped run's calls, also recorded here) and one, the command's `stats`, answered here.
- **Gates on the merged tree** at `a874fca1`: fmt, clippy and the 1.97.0 check pass; `cargo test --workspace` 278 passed, 3 ignored; `tests_wasiverse` 876 passed, 289 skipped; conformance 35 cases through Rust, Python, Node and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 16 case runs with 13 skipped as not built here; the Node and Bun test files pass; ruff, `mypy --strict` and `tests/lint` (14) are green; the fast slice of the legacy parity run, 47 passed.
- **CI.** Run 50413385272 on `e31491db` is red: its lint job, and no other but the summary that reads it, failed, because it refused three review files whose paragraphs ran over one line (239's, 242's, and 245's pre-build review). The commit that carries the glossary change puts them on one line each, and its run, 50419614593 on `8a0d8398`, is green.
