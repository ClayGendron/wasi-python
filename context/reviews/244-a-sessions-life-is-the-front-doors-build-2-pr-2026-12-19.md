# Review of 244 — A session's life is the front door's (build 2: one table of calls)

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** commit `f299333f` on `wt/session-life`, over build 1 (`a6327aa9`, `159211a9`), against the specification's Decisions 1 to 13, its table of calls, build 2's eight criteria, the owner's four choices, and the second reading of its pre-build review
- **Run:** none yet; the branch has no pull request run. The builder's gates (fmt, clippy `-D warnings`, `cargo test --workspace` 314 passed and 3 ignored, the 1.97.0 check, the Node file 43 of 43 on node and bun) are the builder's report, not seen here
- **Re-ran:** nothing; every line below is READ or INFERRED. Box: 25 minutes, a structural build with concurrency

## Acceptance criteria against evidence

1. A Rust test for every cell of the table — partly met (READ): `crates/wasiverse/tests/session_life.rs` holds the `Open`, parked, stepping, serving, `Stopping` (a close's) and `Ended` columns with a real program, kinds, codes and exact words; the `Snapshotting` column is held by the unit test `the_slot_answers_each_call_as_the_table_says` (`crates/wasiverse/src/session.rs:943`) and the engine tests in `crates/wasiverse-core/tests/long_operations.rs:78` and `:104`, which the second reading's S7 allows since a checkpoint cannot be held on an event; see finding 4.
2. No call waits on the program's or the caller's code — met (READ): `reads_and_calls_answer_at_once_while_a_closes_shutdown_runs_the_callers_code` holds the shutdown on the caller's host function and reads and calls from a second thread answer before the backstop; the engine half of `Snapshotting` is `a_snapshots_begin_puts_the_machine_in_snapshotting_and_reads_answer_from_it`.
3. A close from a second thread and from the working thread — met (READ): parked (`:378`), during a held step (`:249`, the close returns only once the machine is `Ended`, which only the stepping thread's `after_step` can do), `request_close` at once (`:280`), from `on_output` (`:392`), from the caller's code during the session's own close (`:411`).
4. Decision 11 in the front door — met (READ): `a_close_during_runs_serve_of_a_tool_with_no_limit_returns` (`:438`), events only.
5. Node's words and codes, and `close()` during `runAsync` on a tool with no limit — met by the builder's report (Node file 43 of 43), READ in `crates/wasiverse-node/index.cjs` (`eitherSignal`, `_closing`) and `crates/wasiverse-node/test/node_bun.test.mjs:1387`, `:1478`, `:1590`.
6. The conformance case — written, not run (`conformance/sessions.json`, Python pending); the orchestrator's gate.
7. The docs pages — not in this commit; the orchestrator's.
8. The common gates — Rust and Node by the builder's report; `tests_wasiverse`, the wheel, both conformance suites, ruff, mypy and `tests/lint` not run by anyone.

## The table of calls, cell by cell

Every cell matches the table with choices 1, 2 and 4 applied, in kind, code and words, except the one the table does not name: a `step` on a parked turn whose event is not yet answered (finding 1). The early snapshot is `SnapshotFailed`, reason `no turn`, "a snapshot needs a turn that returned: run a turn first" (`session.rs:809`), checked after busy and bounds, and a session from a snapshot goes on to its program (`:653`, test `:195`). `ended` applies the bounds in `Open` only (`session.rs:342`) and gives the reason to come in `Stopping` (`stopping_reason`). `wait_limit` answers from a parked turn alone (`:633`). `running_calls` takes no lock. The timer column is build 1's.

## Findings, most severe first

1. **High. A step before the last event is answered now ends the session** (`crates/wasiverse/src/session.rs:494-512` and `:532-540`). The slot lets a parked turn step, `step` moves the turn out, `step_turn` calls `host.take_reply()`, which refuses with `Invalid` "answer the last event before the next step" (`crates/wasiverse/src/drive.rs:443-446`), and `after_step`'s `Stepped::Failed` arm runs `abort_in_flight_turn("error")`. Before this commit the same refusal returned with the turn kept (`self.turn` untouched), as `crates/wasiverse/tests/stepping.rs:80` still holds for a `Run`. Failure: `s.start("dhello")`, `s.step()` gives the event, a second `s.step()` gives the refusal and the session is ended `error` with its state lost, where it should refuse and leave the turn parked. Fix: under the slot's lock, before the turn leaves `Parked`, refuse when the host still waits for an answer (a `HostSide` read such as `awaiting_answer()`, or call `take_reply` there and carry the reply into the step), so the turn stays parked; add a session test of a step before an answer that then answers and finishes the turn.
2. **Low. A warning could be given with the turn slot held** (`session.rs:430`, `:717`, `:727`, `:734`, `:762`, `:846`). These call `SharedMachine::with`, which emits the timer's start warning itself, while the slot's lock is held; `process.rs` says the warning is given once every lock is let go, and Python's warning sink takes Python's lock. Today none of these moves queues a session (each dequeues or only records), so no warning arises, which is why this is Low. Fix: use `with_warning` there and warn after `drop(slot)`, as `after_step` and `snapshot` do, or say in `process.rs` that only a move back to `Open` can warn.
3. **Low. A close's waiter can return before a dropped turn's store is freed** (`session.rs:523-526`, `:602-605`, `:727-729`). The machine is marked ended, and its waiters woken, before `drop(turn)` frees the store the turn holds; `wait_ended`'s promise that what the session held is freed covers only the machine's own store. Fix: drop the turn before `abort_in_flight_turn` (the slot's lock still orders it), or say in `close`'s doc that the turn's memory goes back as the step's thread lets go.
4. **Low. The front door's `Snapshotting` wiring is held by reading only** (`session.rs:674-690`). A close during a snapshot waiting and then running the shutdown with the caller's providers, and reads in that phase, are tested in the engine and in the slot's table, not through `Session`. S7 accepted that no event can hold a checkpoint, so this needs no new seam; say it in the landing notes.
5. **Low. `until_stepping` bounds its wait by a count of yields** (`crates/wasiverse/tests/session_life.rs:155-164`). A million yields is a duration in disguise; on a loaded runner the stepping thread may not start in time and the test fails for no fault. Fix: loop until `Instant::now()` passes the file's `BACKSTOP`, as `at_once` does.

## The builder's decisions and the changed build 1 test

- A close during a snapshot is recorded and does not cancel the checkpoint: accepted; it is Decision 9's "records the close; the snapshot's end then closes, its shutdown run", and the checkpoint runs with no caller code.
- An event that comes back to a closed session gives `SessionEnded("closed")`: accepted; the table's `Ended` column.
- `request_close` in an open session runs the shutdown on the calling thread: accepted; Decision 9's `Open` cell. In Node this runs the shutdown on JavaScript's thread, as `close()` did before this commit; the pages should not say Node's `close()` never blocks.
- A panic in the caller's code during a shutdown ends the session `stopped`, then the panic goes on (`session.rs:745-768`): accepted; the slot and the machine are left consistent and a waiting close is told.
- Snapshot checks in the order busy, bounds, not-supported, no-turn: accepted; the table says bounds first and is silent on the rest.
- The changed test `expiry.rs::a_waiter_wakes_only_once_the_timer_freed_the_session`: accepted. It still fails for its fault, since `!still_granted` is read by the waiter as it wakes; only the sweep moments moved later, and the bound is a count of sweeps at named moments, not a duration.

## Concurrency, read

The lock order is slot, then machine, then queue or `live_dirs`, and every path keeps it: the slot is taken first and the machine's lock only inside it; no path takes the slot while the machine's lock is held. A step, a serve, a checkpoint and a shutdown each move their work out under the slot's lock and run with neither lock held. Two threads cannot both win the slot: every move out of `Idle` or `Parked` is a `mem::replace` under its lock. A close and a turn cannot deadlock: `close` drops the slot before it waits on the machine's `Condvar`, and a close from the working thread does not wait. `Unwinding` and `shut_down`'s `catch_unwind` leave the slot `Idle` and the machine `Ended` on a panic, which wakes a waiting close. `Session: Send + Sync` is held by `a_session_is_shared_between_threads`, with no `unsafe`; the shared state is the slot's `Mutex`, the machine's `Mutex` and `Condvar`, and `Arc`-shared callbacks that are `Send + Sync` by their types. A session cannot be dropped mid-turn from another thread while borrowed; when the last `Arc` drops after a worker's step (Node), `Drop` runs `request_close` there. Python's binding takes its `inner` lock only to clone the `Arc`, then calls with Python's lock released for every method, reads included (`crates/wasiverse-py/src/front_session.rs:195-222`); `SESSION_BUSY` falls through to `RuntimeError` (`front.rs:90`). Node's session left `Stepped`; no native call holds a lock across a step, and `close()` calls `request_close` and aborts `_closing`, which ends `driveAsync`'s wait.

## Structure (the eight rows)

| row | moves | reason |
|---|---|---|
| R1 Contract | holds | One new error kind with a code in both bindings; failures are promised by kind and code, words tested exactly. `check()` goes, as the specification says |
| R2 Safety | toward Weak until finding 1 | A caller's argument error now ends the session (finding 1); every other refusal leaves the session as it was |
| R3 Layering | holds | The engine splits its long operations into begin and end; the front door decides; the bindings carry calls. No `pyo3` or `napi` below the front door, no `tokio`, no new dependency |
| R4 Process state | holds | What a session does is an enum (`Work`, `SessionPhase::Snapshotting`), each worker a field; `turn_returned` and `close_requested` are facts, not phases. The lock order in `process.rs` names the slot. No global state added |
| R5 Portability | holds | No platform branch |
| R6 Testability | holds | No seam beyond build 1's hidden `wait_ended`; tests drive the public `Session` from threads, with events and backstops |
| R7 Evolvability | holds | Every function under 80 lines; `crates/wasiverse/src/session.rs` 997 lines; no comment names a specification, memo, review or `context/` path; `#![forbid(unsafe_code)]`; nothing newer than 1.97.0 seen |
| R8 Operability | holds, finding 2 | Reasons and outcomes read the same; a timer warning given under the slot is possible only in a move that never queues |

## Constitution checks

- §4 constraints: no guest, artifact set or build recipe change; no `unsafe`; no new dependency; no code file cites the archive.
- §7 never-do list: nothing tripped; the review dispatched no run.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Finding 1 — fixed in `ad17dda5`, with its test.
2. Findings 2, 3 and 5 — fixed in `ad17dda5`; finding 3's panic path is a recorded gap for the landing notes.
3. Finding 4 — answered in writing; the landing notes record it.

## Verdict

Lands, as the second reading below says: finding 1 is fixed with its test, the Lows are fixed or answered, and it waits only on the orchestrator's remaining gates. The first reading's verdict was "Does not land yet: finding 1".

## Second reading (fix commit `ad17dda5`, 2026-12-19)

Read `git show ad17dda5` against the five findings; the docs commits `bd8ce799` and `d0762bdd` between it and `f299333f` change no code. Ran `cargo fmt --all --check` in the worktree (exit 0, EXECUTED); nothing else was run, and the builder's gates (clippy, `cargo test --workspace` 315 passed and 3 ignored, the 1.97.0 check, Node 43 of 43 on node and bun) are its report.

- Finding 1 (High): fixed. `step` now calls the read-only `HostSide::ready_to_step()` while the slot is locked and the turn is still `Parked`, so the refusal returns with nothing moved (`crates/wasiverse/src/session.rs:551-557`, `crates/wasiverse/src/drive.rs`); `take_reply` uses the same check. The test `a_step_before_the_last_event_is_answered_is_refused_and_the_turn_stays_parked` holds the words, an open session, a busy second turn, then the answer, the turn's end and a later turn; the builder reports it seen failing first with `Some("error")`.
- Finding 2 (Low): fixed. `HeldSlot` keeps the timer's warning from every machine use under the slot and gives it in its `Drop` after the slot's guard is let go, and each refusal is built after `drop(slot)`. Building the refusal after the drop reads the machine a moment later, which can only give the same reason or a later one, never a wrong kind.
- Finding 3 (Low): fixed in the four ordinary paths (an event or a failure after a close, a serve after a close, a close of a parked turn), each dropping the turn before `abort_in_flight_turn`. The gap left is a panic in a step or a serve, where `Unwinding` marks the session ended before the unwinding frees the turn. I accept that as a recorded gap: it is only reached on a panic, and the memory goes back as the same unwind goes on, a moment later. The landing notes should name it.
- Finding 4 (Low): answered in writing; the orchestrator records in the landing notes that the slot's table test and the engine's tests hold the front door's `Snapshotting` wiring.
- Finding 5 (Low): fixed; `until_stepping` now stops at the file's `BACKSTOP`.
- The Node page now says that `session.close()` does not wait for a running turn (`d0762bdd`), as the first reading asked.

## Verdict (second reading)

Lands, once the orchestrator's remaining gates pass (the wheel, `tests_wasiverse`, both conformance suites with the new case, ruff, mypy, `tests/lint`) and the landing notes record finding 3's panic-path gap and finding 4's answer.

## Third reading (commit `ee97c5fa` on `wasiverse-build`, 2026-12-19)

Read `git show ee97c5fa` in the main tree; nothing was run, since a full run was going there. The commit changes `snapshot()`'s rule to `ready = slot.turn_returned` (`crates/wasiverse/src/session.rs`), renames and rewrites the Rust test as `a_session_started_from_a_snapshot_needs_its_own_first_turn_too`, aligns Node's `index.d.ts` and table test, adds the conformance steps (refusal, a turn that reads the carried state, then the snapshot), rewords one doc comment, and adds one exception to the messages check in `tests_wasiverse/test_glossary.py`.

- The one rule is right. Choice 2's second sentence rested on a premise the real Python program disproves: a session started from its snapshot answers `checkpoint(1)` with -1, so "goes on to its program" gave exactly the opaque "status -1" the owner's ruling ("the front door refuses it in plain words") removed. One rule is also simpler to state in three libraries, matches what Python's own layer already refuses today, and loses only a snapshot before a forked session's first turn, which its parent's snapshot already is. A program that could allow it loses nothing a caller needs: one turn, then the snapshot. The departure from choice 2's second sentence is the owner's to confirm, as the orchestrator plans; I agree with recording it under the choice and in the landing notes.
- The Rust test was weak before: it held the old rule with a fixture that allows the snapshot, so it never met a real program; the conformance case now holds the real one through Rust, Node and Bun, with Python pending until build 3.
- Low: the exception added to the messages check in `tests_wasiverse/test_glossary.py` is a change to the judge; claim it under the news file's `[claim.judge]` with its reason (the words name `Session::step`, the caller's own call, and the specification's table fixes them).
- `snapshot_memory_sha256` still serves the turn's host setup, so no field is left dead.

## Verdict (third reading)

Lands, once the second full run passes, the news file claims the messages check's exception, and the landing notes record the departure from choice 2's second sentence for the owner to confirm.
