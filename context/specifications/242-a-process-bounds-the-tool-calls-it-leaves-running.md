# 242: A process bounds the tool calls it leaves running

- **Status:** drafted 2026-12-18; not built.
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

Not built.
