# Review of 244, Build 1: the engine's timer and the shared machine

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** commit `a6327aa9` on `wt/session-life` (Build 1 of 244 only), against the specification and the Second reading of its pre-build review
- **Run:** none yet; the commit is not pushed and has no pull request run. The orchestrator runs the remaining gates after this review.
- **Re-ran:** nothing. Another full run held the machine, and no finding below depends on a run. Every line is READ or INFERRED.
- **Box:** 20 minutes, as briefed; the whole diff was read, the Node binding's test file only at the changed test.

## Acceptance criteria against evidence

1. Engine tests of `expire_if_due` at named moments — met (READ): `crates/wasiverse-core/tests/expiry.rs` holds idle with `Skipped`, lifetime first, a parked `InTurn` machine `Off`, and idle from a turn's end and a snapshot. Seen failing first per the builder; not re-checked.
2. Sweeps of the test's own `Expiry` — met (READ): all four cases, each on its own `Expiry::manual()`, so no test sweeps the process's queue.
3. Another process's queue starts no thread and takes no lock — met (READ): `expiry.rs:248-270` holds the lock and has every public path return from another thread under a backstop that fails by name. Not seen failing first, but without the pid compare `queue` would block until the backstop, so it would fail.
4. One-millisecond idle ends `idle` through `wait_ended` before its backstop — met (READ): `crates/wasiverse/tests/sessions.rs`, `an_idle_session_ends_at_its_idle_time_with_no_call_and_skips_its_shutdown`. The result depends on the timer, and the clock only on the backstop.
5. No caller code runs at expiry — met as a guard (READ). `mark_ended` runs `close_all_inline_handles` under the lock, but every `MountBackend::Inline` is the engine's own (`lower.rs:82-89`, `program.rs:549-651`, `wasiverse-core/src/lib.rs:381`), and `open_session`'s handler is borrowed for the open alone, so the store holds no caller object.
6. The Node test awaits the end event and loses `before + 1` — met (READ), with Low 3 below on the line it kept.
7. The lock order and the warning — met (READ): `process.rs:6-18` writes it; `SharedMachine::with` warns after dropping the machine's guard. The Python binding's `inner` may still be held, but it is taken with Python's lock released, so the sink cannot deadlock (INFERRED).
8. The common gates — partly met: the builder's Rust and Node gates; the rest are the orchestrator's, not yet run.

What I checked beyond the criteria, for the brief's order of risk:

- Deadlock (READ): `look_at` holds no queue lock, its try-lock guard ends with its match arm, so `queue()` runs with no machine lock; callers go machine then queue. No cycle, and the thread never blocks on a machine.
- Lost wake-up (READ): insert, notify, the wait's computation and the exit are all under the queue's lock; none is lost.
- Empty queue: the thread clears `running` and returns, no spin (READ); at exit it ends with the process.
- The named race (READ): at most one stale `Weak` entry per session, dropped at its due time; harmless and bounded.
- Fork (READ): every `Expiry` path compares the pid first, lock-free; no `Drop`. INFERRED edge: a Rust `Session` dropped in a child takes its machine's lock, which the parent's timer may have held at the fork; that drop already ran a shutdown in the child before, Python forgets, Node does not fork.
- Expiry (READ): `sessions_open` falls once under the lock (`counted_open`); the grant guard moves once into `Released`; `ended_reason()` applies no bound.

## Findings, most severe first

No High and no Medium.

1. **Low: the thread wakes a waiter before it frees** (`crates/wasiverse-core/src/expiry.rs:229-231`). `shared.changed.notify_all()` runs before `drop(released)`, so `wait_ended` can return `idle` while the store, the pool slot and the grant registration are still held, though Decision 10 says that reason proves the memory went back. Failure: a test that waits for the end and then opens a session granting the same writable folder, or counts pool slots, can see the old session's hold for a moment. Fix: swap the two lines, `drop(released)` then `notify_all()`. A plain `ended_reason()` read can still fall in the window, which Decision 4's free-outside-the-lock accepts; say so in the `Released` doc comment.
2. **Low: a panic in the thread leaves `running` set for good** (`crates/wasiverse-core/src/expiry.rs:191-212`). If `look_at` panics (a store's drop, `close_all_inline_handles`), the thread dies with `running == true` and no later `queue()` starts another, so every session then ends only at its next use, with no warning. Fix: in `run`, hold a small guard whose `Drop` takes the queue's lock and clears `running` (and, when panicking, emits the same warning as a failed start after unlocking).
3. **Low: the Node idle test still reads the process-wide `sessionsOpen`, now across an `await`** (`crates/wasiverse-node/test/node_bun.test.mjs:1365`, `1370`). Decision 10 says no test reads that counter; with the `await`, the event loop may finalize an earlier test's unreferenced session in between and move it. Fix: drop the `sessionsOpen` assert; `waitEnded` returning `idle` carries the fact.
4. **Low: dropping a `SharedMachine` leaves its entry until its due time** (`crates/wasiverse-core/tests/expiry.rs:184-194` holds it). Decision 5 says a session that ends by a drop takes its entry off at once; here the `Weak` keeps the `SharedSession` allocation (not the store) for up to the idle time. The front door's `Session::drop` closes first, so no caller sees it. Fix: `impl Drop for SharedSession` that calls `self.expiry.dequeue(self.number)` (pid-checked, no machine lock), and change the test to expect `len() == 0` at once; or write in Decision 5 that only the front door's drop dequeues at once.
5. **Low: test seams are in the engine crate's public documentation** (`crates/wasiverse-core/src/expiry.rs:95`, `156-188`; `SharedMachine::queued_on` in `crates/wasiverse-core/src/session.rs`). `Expiry::manual`, `sweep`, `due_of`, `len` and `queued_on` are `pub` and documented, as `EpochTicker::manual` already is, so this follows precedent and is not a leak into a product surface (the front door's `internal` module is `#[doc(hidden)]`, and `waitEnded` is not in `index.d.ts`). Fix: `#[doc(hidden)]` on those five, or answer in writing that the engine crate's API is not a product surface.
6. **Low: the front door's touch path lost its test** (`crates/wasiverse/tests/sessions.rs`, the replaced `an_idle_session_ends_at_its_next_touch…`). The old test held that `check()` ends a session past its bound at once, which is the fallback when the timer cannot start and what Node's `check()` call relies on. Build 2 removes `check()` for a read that applies the bounds, so this is rightly gone if Build 2 tests that read; answer in writing that Build 2's table test carries it.

Structure, row by row (the change is **structural**; one line each):

- R1 Contract — Adequate: `ended_reason()` returns `Option<String>` as Build 1 names; `EndWatch` and `end_watch` are beyond the specification's seam list but sit in the hidden `internal` module and serve the Node seam Decision 10 names.
- R2 Safety — Strong: the timer runs no guest or caller code, frees outside every lock, and only tries a machine.
- R3 Layering — Strong: the timer is in the engine; the front door holds a `SharedMachine`; no `pyo3`, `napi` or `tokio` enters `wasiverse-core`.
- R4 Process state — Adequate: the one process-wide queue is a field of `ProcessState`; the thread and its two fields (`running`, `thread_pid`) live under the queue's lock; the lock order is written. The machine gains a `queued` flag beside its phase enum; it records queue membership, not a phase, and Decision 5 names it, so it is not a lifecycle flag in the rubric's sense.
- R5 Portability — Strong: no platform branch; `current_pid` comes from the platform module.
- R6 Testability — Adequate: the queue is a value a test builds (`Expiry::manual()`), the end is an event, no test asserts a duration; the `manual` flag is a branch only tests take, as `EpochTicker::manual` is (Low 5).
- R7 Evolvability — Adequate: `expiry.rs` is 271 lines, every new function is well under 80 lines, comments give reasons in words; `wasiverse-core/src/session.rs` grows to 1,549 lines, already the largest module, and Build 2's split will grow it again.
- R8 Operability — Adequate: a failed start warns once per queuing call with no lock held; a dead thread is silent (Low 2).

The rules (READ): no `unsafe` (`#![forbid(unsafe_code)]` on the new module and test), no new `static`, no code file names a specification, memo, review, finding or `context/` path; every API used (`first_key_value`, `is_some_and`, `try_from_secs_f64`, let-else) is older than Rust 1.97.0.

## Constitution checks

- §4 constraints: the upstream-patch rule, pinned inputs and artifacts are untouched; "tests count operations, never wall-clock" holds, since the two timer tests use time only as a backstop that fails by name; "code speaks for itself" holds on the diff.
- §7 never-do list: nothing tripped; the judge's files, allowances and `context/progress/` are untouched.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Notify before free — fixed in `159211a9`, more fully than suggested: a count of unfreed timer ends, raised under the machine's lock and lowered after the free, which `wait_ended` waits on. Confirmed.
2. Panic leaves `running` set — fixed in `159211a9` with the `Running` guard and its unit test. Confirmed.
3. Node test reads `sessionsOpen` — fixed in `159211a9`. Confirmed.
4. Dropped `SharedMachine` keeps its entry — fixed in `159211a9` by `Drop for SharedSession`, and the test now expects the entry gone at once. Confirmed.
5. Public test seams in the engine crate — answered: they match `EpochTicker::manual`. Accepted.
6. The touch path's lost test — answered: Build 2's table of calls tests every cell, and the landing notes say so. Accepted.

## Second reading

Read `git show 159211a9` whole on top of `a6327aa9`, against the six Lows. Nothing was run; every line is READ.

- The new lock, `releasing` (`crates/wasiverse-core/src/session.rs`, `SharedSession`), fits the written order. `expire` takes it under the machine's lock (machine, then count). `free` takes it with no other lock. `wait_ended` releases the machine's guard before it waits on the count, because `wait_for` returns its guard. No path takes another lock while it holds the count, so it cannot form a cycle. `process.rs:13-14` says it is taken last.
- The fix is right where a plain swap was not. The count rises under the machine's lock before that lock is let go, so a waiter that sees the timer's end always sees a count above zero until the free. An end by a call's `check_bounds` frees inside the lock and leaves the count at zero. A panic between `expire` and `free` would leave the count raised, and the waiter would return `None` at its backstop, which fails a test by name: acceptable.
- A plain `ended_reason()` can still read `idle` before the free; the `Released` doc comment now says so. Decision 10 makes its claim of `wait_ended`, which now holds it, so the read's window does not break Decision 10. Decision 4 accepts that window by freeing outside the lock.
- `Running` (`expiry.rs`) is declared before `run`'s queue guard, so the guard drops first as the thread unwinds and `Running` takes the queue's lock alone. It tolerates a poisoned lock and warns after the temporary guard is gone. Its test drives the guard on a manual queue and holds the flag cleared.
- `Drop for SharedSession` takes only the queue's lock, after the pid check. No path holds the queue's lock when a last strong `Arc` drops: under the queue's lock the queue only moves `Weak`s, and the timer drops its upgraded `Arc` at the end of `look_at`, with no lock held.
- `a_waiter_wakes_only_once_the_timer_freed_the_session` reads the process's `live_dirs`, but for its own temporary folder alone, so other tests cannot move it. Under the old order it is a probabilistic catch, which the builder saw fail 3 runs of 3. Under the new code it passes by construction, and it cannot pass wrongly.
- No new finding. The rules hold on the commit: no `unsafe`, no `static`, no archive names in code, and no API newer than Rust 1.97.0.

## Third reading

I read the gates in `build/logs/verify-rename.out`, one run from the top on `74164419` and `137635a1`, which have the same content as `a6327aa9` and `159211a9`. Every step is OK: `cargo test --workspace` 295 passed, `tests_wasiverse` 883 passed and 289 skipped, conformance 35 cases, sessions 16 runs, the Node and Bun files, ruff, its format check, mypy, `tests/lint` 14, and the adapter's fast slice 47. That closes criterion 8.

I read the four staged sentences in `docs/wasiverse/node.md`, `rust.md`, `sessions.md` and `run-or-session.md`. Each is true after Build 1. The engine's timer ends a session at its idle limit (and, in Node and Rust, at its lifetime) with no call, and it frees the memory as it does. Python's reaper ends the session within a second and agrees.

The sentences are plain and keep the writing rules: no colon in prose, no em dash, and no list that needs a serial comma. Rust's page no longer names `session.check()`. That fits, because Build 2 removes it.

## Verdict

Lands: the six Lows are fixed or answered, the second reading found nothing new, and every remaining gate is green on the same content.
