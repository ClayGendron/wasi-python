# Review of 244 — A session's life is the front door's

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** the specification as drafted, against the code at `39806903`
- **Run:** none; a review of a specification before it is built
- **Re-ran:** nothing. Read only, by instruction: other agents build in this tree. Every claim below is READ or INFERRED.
- **Box:** 45 minutes.

## Claims about today's code

1. Python's five phases and `_transition` (`python/wasiverse/_session.py:42-60`, 282-286) — READ, holds.
2. Python's reaper wakes each second and stops when no session is left (`python/wasiverse/_process.py:135-152`, 154-163, `wait(1.0)` at 148) — READ, holds.
3. Python's reaper runs the program's shutdown and records `skipped` — READ, holds. `_reap_if_expired` calls `native.close()` (`_session.py:309`); the binding calls `Session::close` (`crates/wasiverse-py/src/front_session.rs:315-320`); that calls `close_with_handler` with the caller's providers (`crates/wasiverse/src/session.rs:468-474`), which runs `shutdown` for an open session and applies no bound first (`crates/wasiverse-core/src/session.rs:522-540`). Python then records `skipped` (`_session.py:313`, 319-320). The expiry found at a turn's claim does the same (`_session.py:359-363`).
4. The flaky test steps the global clock that the reaper thread also reads (`tests_wasiverse/test_sessions_snapshots_wasm_cli.py:26`, 64-66; `_process.py:51`, 156) — READ; the race is INFERRED and plausible. The test also never puts the clock back, so later tests in that worker read a frozen clock.
5. The engine finds expiry only on touch, lifetime first, shutdown skipped (`crates/wasiverse-core/src/session.rs:332-356`; called at 394 and 630) — READ, holds.
6. Idle counts from the open, a turn's end and a snapshot (296, 849, 503) — READ, holds.
7. `mark_ended_and_drop` closes inline handles, drops the store, drops the grant guard and lowers `sessions_open` (598-615); `Drop` does the same unended (1022-1028) — READ, holds. The grant guard's drop takes `live_dirs` (`crates/wasiverse-core/src/grants.rs:26-28`).
8. **The machine holds none of the caller's objects** — READ, holds. `SessionMachine` (137-163) holds the engine, the ticker registration, the step slot, a cancel handle, the live store and a grant guard. `StoreState` (`crates/wasiverse-core/src/step.rs:244-256`) holds the WASI state, the door state, the limiter, atomics and an `EpochTicker`. A mount is `Inline(Arc<dyn HandleFs>)` or `Host { mount_id }` (`crates/wasiverse-wasi-p1/src/state.rs:20-25`). Only `MemFs`, `ZipFs` and `HostDirFs` implement `HandleFs`, and the front door puts a caller's provider in its own `ProviderTable` with a `Host` id (`crates/wasiverse/src/lower.rs:63-100`). So dropping a machine on the timer's thread runs no Python or JavaScript destructor. The High I was asked to look for is not there.
9. During a turn the store is outside the machine: `start_turn_step` takes `self.live` into the step future (648) and `finish_turn_step` puts it back (850) — READ. So the timer cannot free a turn's memory without the front door's `turn` slot, and the design rightly leaves turns alone.
10. **The machine runs guest code and the caller's code inside `&mut self`.** `checkpoint` runs `checkpoint(1)`/`(0)` (392-507); `close_with_handler` runs `shutdown` with the front door's `direct(&callbacks)`, which reaches a caller's provider (`crates/wasiverse/src/session.rs:187-196`, 473); a quit's shutdown runs inside `finish_turn_step` (852, 859). The specification does not mention this; Finding 1 turns on it.
11. `ProcessState` holds the fork check, the counters, `live_dirs` and the warning sink; the lock order is `live_dirs`, `cache`, `ticker` (`crates/wasiverse-core/src/process.rs:5-8`, 142-149) — READ, holds.
12. The epoch ticker starts by a pid compare-and-swap, holds its engines weakly, and exits only when its inner state is dropped (`crates/wasiverse-core/src/epoch.rs:169-197`) — READ, holds. It never exits on empty, so 244's start-and-stop is new, not copied.
13. The binding mirrors the status in its own lock, written only after a call, and holds the whole session for each call (`front_session.rs:152-158`, 167, 188-208) — READ, holds. Its `ended()` and `shutdown_outcome()` read the mirror without releasing Python's lock (343-349).
14. Python's warning sink takes Python's lock (`crates/wasiverse-py/src/lib.rs:50-59`); `_process.py:8-9` promises the core calls it with no lock held — READ.
15. Front door: `ended()` pure, `check()` applies bounds (`crates/wasiverse/src/session.rs:241-253`); a second turn and a snapshot during a turn are `Invalid` (297-299, 452-453); close aborts a turn (468-474) — READ, all hold.
16. Node: `touch` applies bounds (`crates/wasiverse-node/src/lib.rs:338-340`, 406-408); the refusals at 401-402 and 646-649; close during a step deferred (373-381, 488-495) — READ, all hold.
17. **"A snapshot before the first turn is allowed" in Rust and Node** (spec lines 58 and 179) — READ, **does not hold in effect**. The front door does not refuse it, but every guest does: `checkpoint(1)` returns -1 when `!turned` (`recipes/reactor_main.c:1204`, `guests/js/c/reactor.c:421`, `guests/perl/recipes/wasi-reactor.c:769`). The engine then answers `SnapshotFailed`, reason `exit`, "the program could not get ready (status -1)" (`crates/wasiverse-core/src/session.rs:456-468`).
18. The default idle bound is 900 seconds (`crates/wasiverse/src/options.rs:733`), so every session is queued by default — READ.
19. The two tests the design rewrites (`crates/wasiverse/tests/sessions.rs:704-730`; `crates/wasiverse-node/test/node_bun.test.mjs:1328-1338`) — READ, hold. The Node test asserts `sessionsOpen == before + 1` right after opening with `idleMs: 1`; with a timer that line flakes.

## Structure

| row | moves | reason |
|---|---|---|
| R1 Contract | Adequate, holds | One table of refusals in one place is a gain. New public names (`request_close`, `ended() -> Option<String>`, `check()` gone) are not listed as surface changes. |
| R2 Safety | Weak as drafted | The timer runs no caller code (claim 8), but the machine's lock is held across guest and caller code (Finding 1). |
| R3 Layering | Strong, holds | Thread and queue in the engine, no `pyo3`/`napi` below the front door. |
| R4 Process state | Adequate | The queue is a `ProcessState` field and the lock order is written. The front door's "stepping" and "parked" states, and a snapshot in progress, are not in the table (Finding 3); the pid tag must not become a static in `expiry.rs` (Finding 8). |
| R5 Portability | Strong, unchanged | Nothing platform-specific added. |
| R6 Testability | Adequate | Seams on the engine and the process object; one more than needed ships in the product (Finding 9). |
| R7 Evolvability | Adequate | About 250 lines leave Python. Build 1 is too large for one structural review (Finding 10). |
| R8 Operability | Weak as drafted | A warning at a thread-spawn failure is emitted under a lock and can deadlock Python (Finding 5). |

## Findings, most severe first

1. **High. The machine's lock is held across guest code and the caller's code, and calls now wait on it** (Decisions 3, 7, 8 and 10; the table's `Stopping` column). The design shares the machine as `Arc<Mutex<…>>` but leaves `checkpoint`, `close` and a quit's shutdown running inside it (claim 10). It also deletes the binding's status mirror and makes `ended` take that lock. Failure in Python: thread A calls `close()`. The binding releases Python's lock and takes the machine's. The program's shutdown opens a file on a Python-served mount, so `PythonMount::serve` waits for Python's lock. Thread B holds Python's lock and reads `session.ended`. Today that reads the mirror. After 244 it waits for the machine's lock. Neither moves. Failure in Node: a worker thread finishes a turn that called `quit()` and runs the shutdown under the machine's lock for up to `shutdown_s`. JavaScript reads `endedReason` and its thread blocks. The table's "waits for the close" cells block it too. Decision 10 says that thread must not block. **Fix:** the machine's lock guards only moves between phases, never guest code or a caller's call. A snapshot and a shutdown move the store out, as a turn does, under a phase of their own (`Snapshotting`, `Stopping`), and put it back under the lock. `ended` and the phase are read at once. Every binding method that may take the lock releases Python's lock first. Node's calls in `Stopping` are refused at once, not waited.

2. **Medium. Choice 2 stands on a false claim** (Decision 7's table, the owner's choice 2, spec line 58). Every guest refuses a checkpoint before a turn returned (claim 17). Rust and Node callers do not get a snapshot today. They get `SnapshotFailed` with "status -1". If the owner picks "allowed everywhere", Python callers get those words too, in place of today's plain refusal. A session started from a snapshot is different: the guest's `turned` flag comes with the image, so it can be snapshotted before its own first turn. Python's flag refuses that today. **Fix:** put the choice to the owner again with these facts. My recommendation: the front door refuses a snapshot of a session that has not finished a turn and did not start from a snapshot, as `Invalid`, "a snapshot needs a turn that returned: run a turn first". This holds in every library, with the type choice 1 gives. A session from a snapshot passes to the guest.

3. **Medium. The `&self` conversion leaves out where the turn lives** (Decision 7, Decision 10). `run()` serves an event while it holds `&mut HostSide` (`crates/wasiverse/src/session.rs:282-283`). If the new turn slot's lock is held there, a close from another thread waits on a tool with no limit, which is the fault 241 fixes. The decision also says the front door detects "the stepping thread". Events are answered between steps, so a parked turn needs no such detection. A close only needs to wait for a step actually in flight. **Fix:** write the turn slot as an enum in the table: `None`, `Parked(TurnStepMachine, HostSide)`, `Stepping`. A step moves the turn out of the slot and back. A close of a `Parked` turn ends it at once, as today. A close during `Stepping` cancels it and waits on the machine's `Condvar`. `run()` holds no lock while it serves an event. Drop the thread-identity rule.

4. **Medium. What 244 takes from 241 is not in 241's text** (Depends on; Decision 10). 241 Decision 2 says its builder "reports if the fix cannot be made without the session's phases, which a later specification moves". 241 may hand this back to 244. 241 may also fix it inside the Python turn slot that 244's build 2 deletes. Python's tool and gate waits end on `_TurnCancel`, a Python event (`_session.py:88-107`, 711-712). The front door's cancel does not reach them. **Fix:** say that Python's `close()` keeps a reference to the active turn's `_TurnCancel` and sets it before it calls the native close. That is a reference, not a turn slot, so criterion 9 must allow it. Say what 244 does if 241 lands without the fix: with Finding 3's `Parked` rule, the front door's close no longer waits on a caller's tool.

5. **Medium. The spawn-failure warning can deadlock Python** (Decision 2 with Decision 5). The thread is started at the first queued session, and the turn's end queues while holding the machine's lock. If the spawn fails there, the warning runs Python's sink, which waits for Python's lock while the machine's lock is held. A thread that holds Python's lock and reads `ended` waits for the machine's lock. **Fix:** say that the warning is given after both locks are released, as `_process.py:8-9` promises.

6. **Low. Build 1's claim about Python is false** (The builds, item 1). A session the timer ended does not read `idle` through `_session.py:401-403`, because the binding's mirror changes only after a call. Python's own reaper still ends it within a second, so the build stays green. Correct the sentence.

7. **Low. Two sessions can share a due time** (Decision 1). The key "a map from each session's due time" collides, for example when two busy sessions are both put back at `now + 1 s`. Key the queue by (due time, session number), as Decision 3 says.

8. **Low. Ended sessions stay queued** (Decision 5). A closed or dropped session keeps its entry until it is due, up to 900 seconds by default (claim 18). The `Weak` keeps the machine's allocation until then. Take the entry off at close and at drop, under machine then queue, which the order allows. Otherwise say why the leftover is acceptable.

9. **Low. The thread's start and stop, and the fork, need writing down** (Decisions 1-2). Keep the "running" flag and the pid tag as `ProcessState` fields under the queue's lock, so that a thread leaving on an empty queue and a session being queued cannot both decide "no thread". Say that no path takes the queue's lock in a forked child, since the parent's thread may have held it at the fork. When the timer finds `Stopping` it drops the entry ("skipped" is unclear).

10. **Low. One seam too many** (Decision 9; review finding M8). `expire_if_due(now)` on the engine covers criteria 1, 2 and 5, the parked turn included, because a parked turn is an `InTurn` machine. The bindings then need only `wait_ended`. Python's reap check opens a second session with a tiny idle time and waits for the end event. Drop `internal::expire_as_if_after` and `process().expire_session_as_if_after`. Criterion 3 needs a queue with another pid, so make it a unit test inside the module.

11. **Low. Criteria gaps.** Nothing checks "no caller code on the timer's thread". Add a test that opens a session with a provider, a gate and a tool that each count calls, lets the timer end it, and holds zero calls and `skipped`. Criterion 4 compares the process-wide `sessions_open` while `cargo test` runs tests in parallel threads, so it will flake. Read the session's own state instead (ended, store gone), or run the test alone. Criterion 11 and the Node test at line 1330 have the same race.

12. **Low. Caller-visible changes decided without the owner.** A Python turn during another thread's close now waits, where today it raises `SessionEnded("session is stopping")` at once (Finding 1 removes the wait). `request_close` is a new public name. The thread lives in the engine, though the owner's ruling says "in the front door". The rule on global state requires the engine, so say so. List these under the Intent.

13. **Low. Choice 3's reason is incomplete.** The shutdown could run on the timer's thread with the engine's no-op host and touch no caller code. The stronger reason for skipping is that guest code on the one timer thread would hold up every other session's expiry for up to `shutdown_s`. Add it, and name this option as rejected.

## Constitution checks
- §4: no guest, artifact set or recipe change; no `unsafe`, no `tokio`; `Mutex`, `Condvar`, `Weak` and `try_lock` are far older than Rust 1.97.0. Global state stays in `process.rs` if Finding 9 holds.
- §5.6: this is the pre-build review a structural specification needs.

## The owner's choices
1. ValueError, the front door's words: agree. It follows the 238 ruling.
2. Re-ask (Finding 2). The recommendation rests on a false claim.
3. Skip the shutdown: agree, with Finding 13's reason. Python's reaper does run it today (claim 3), so this is a real loss for Python callers and belongs in the CHANGELOG.
4. A read applies the bounds: agree on what the caller sees. Build it so a read never waits on guest code (Finding 1).

## The builds
Each listed build can land green. The order is better split: (1) the engine's timer and the shared machine, with the front door still `&mut self`; this is the small structural piece and fixes the Rust and Node fault. (2) `&self`, the table, `close`/`request_close` and Node's copy going. (3) Python's copy going.

First reading's verdict: do not build yet, for Findings 1 to 5.

## Second reading (the revised specification, same day)

Read whole against the code at `6082a359` (whose code under `crates/` and `python/` is that of `39806903`). Nothing was run.

**The first reading's findings.** Finding 1 is closed by Decisions 7 and 8. Finding 2 is closed by the corrected section and choice 2. Finding 3 is closed by Decision 9's slot, with one gap (S1 below). Finding 4 is closed by Decision 11. Finding 5 is closed by Decision 6. All the Lows are answered in the text.

**The three places the designer differs.**
- *`Serving`: the designer is right, and I withdraw my view.* `run()` borrows the `HostSide` mutably while it serves (`crates/wasiverse/src/session.rs:282-283`), so a close cannot drop the turn. A close can still end a gate or a tool. A session's `HostSide` always has the engine's cancel (`session.rs:351`), so `Bound::run` always uses a thread, and that thread polls the cancel every slice (`crates/wasiverse/src/tools/bound.rs:159-161`, 196-215). Cancel and wait therefore ends a tool with no limit. The exception is the caller's code that `serve` runs inline on `run()`'s own thread: the raw host, a provider and `on_output` (`crates/wasiverse/src/drive.rs:116-136`). See S1.
- *The snapshot-during-turn words.* "a turn is already running in this session" is plainer than the old words, and the owner left the words open. Agreed.
- *Build 1 keeps the long operations under the lock.* Agreed, I checked it. In build 1 the front door keeps `&mut self`, so only one caller thread is ever inside a session. Python reaches a session through the binding's `inner` lock, with Python's lock released (`crates/wasiverse-py/src/front_session.rs:188-208`), and its reads use the mirror's own lock (343-349). So a shutdown that calls a Python-served mount can take Python's lock, as it does today. Node's JavaScript thread takes the machine's lock only outside a step (`crates/wasiverse-node/src/lib.rs:400-413`), and then only the timer can hold it, briefly. The timer only tries the lock. I found no deadlock and no block in build 1.

**The four points the designer is unsure of.**
1. *Can tool and gate serving leave the slot cleanly?* A builder can settle it. `serve` needs only the cloned `Callbacks` and `&mut HostSide` (`session.rs:277-283`), and the `HostSide` owns its providers, tools, bound and cancel (`drive.rs:197-215`). The builder checks that no other `Session` method reads the `HostSide` while it is out: `wait_limit` does (`session.rs:444-446`). See S5.
2. *Do `checkpoint` and the shutdown split without touching the step slot's locking?* A builder can settle it. Both already take the store out of the machine before running guest code (`wasiverse-core/src/session.rs:431`, 547), and their futures borrow only copied values and a clone of the step slot (430-438, 554-558). The builder checks that the work between begin and end touches no field of `self`: `cancel.clear()`, the fuel and the deadline are read at begin. The step slot's own `Mutex` is a different lock and stays as it is.
3. *The turn with its cancel already set.* A builder can settle it, with one fact fixed now. The binding makes a fresh native cancel for each turn (`front_session.rs:215`) and never sees Python's `threading.Event`, so the front door cannot answer `cancelled` for it. Python's branch stays unless the binding is changed to cancel the native handle before `start`. See S6.
4. *A caller's callback that closes its own session from inside its step.* The specification must settle this before build 2 (S1).

**New findings.**

- **S1. Medium. A Rust callback that closes its own session waits forever** (Decision 9, last paragraph). In Rust's `run()`, `on_output`, a provider and the raw host run inline on the thread that serves, and a provider also runs inline in a close's shutdown. Failure: an `on_output` that calls `session.close()` once it sees some text finds `Serving`, cancels, and waits on the `Condvar` for its own thread. Telling callers to use `request_close()` in a doc is a trap on a natural pattern. The same happens to a Python mount served during its session's own close shutdown, which today hangs on `_closed_event` too. *Fix:* `Stepping`, `Serving` and `Stopping` record the `ThreadId` of the thread doing the work, as a field of the state and not a flag. A `close()` from that thread acts as `request_close()`. Build 2's criterion 3 adds this case. This takes back my first reading's "drop the thread-identity rule": I was wrong for inline callbacks.
- **S2. Medium. Build 1's criterion 2 sweeps a queue other tests share.** A sweep with a named moment on `process()`'s queue would expire the sessions of every other test in the same test binary, since `cargo test` runs tests as threads of one process. *Fix:* make the queue a type (`Expiry`) that `ProcessState` holds one of. Criteria 2 and 3 build their own value and sweep it with named moments. Only the end-to-end test of criterion 4 uses the process's queue.
- **S3. Low. Python's class is not written in the body.** Name each place: spec line 208 says "Python raises it as `RuntimeError`, as today" and should say `SessionBusy`, a subclass of `RuntimeError`; line 20 says "the error of choice 1 if the owner takes it" and should say it was taken; build 3 must add `SessionBusy` to `python/wasiverse/__init__.py`, `_types.py`, `translate_native_error` in `_process.py`, the binding's `error_to_py` (`crates/wasiverse-py/src/front.rs:40-85`) and `tests/public_api.txt`, with a criterion. Build 2 should say that until then `SESSION_BUSY` falls through to plain `RuntimeError` (`front.rs:84`). Lines 36, 38 and 84 describe today and are right.
- **S4. Low. A quit's shutdown would gain the caller's providers.** Today the front door finishes a turn with the no-op host (`session.rs:389`, `wasiverse-core/src/session.rs:830-833`), so a quit's shutdown cannot reach a served mount. Decision 7 runs it "with the caller's providers". *Fix:* list this under the Intent's caller-visible changes, or keep the no-op host for a quit.
- **S5. Low. The table has no rows for `wait_limit`, `running_calls` or `shutdown_outcome`.** `wait_limit` reads the `HostSide`, which is out of the slot in `Stepping` and `Serving`. *Fix:* add the rows. `wait_limit` gives `None` when no turn is parked, and the other two answer at once in every phase.
- **S6. Low. Decision 13 leaves a fact open that the code already settles** (point 3 above). *Fix:* write that Python's branch stays in build 3, or that the binding cancels the native handle before `start`, with a test that the turn returns `cancelled`, runs no code and leaves the session open.
- **S7. Low. Two criteria cannot be seen failing for the right reason.** Build 1's criterion 5 (zero callback calls) passes today, because expiry at a touch also runs nothing. Call it a guard, not "seen failing first". Build 2's criterion 2 cannot hold a snapshot's guest code on an event, because the checkpoint runs with the no-op host. Hold the shutdown half with a held provider, and test `Snapshotting` in the engine: begin puts the machine in that phase, and reads answer from the phase.
- **S8. Low. One wording conflict.** Decisions 4 and 6 say the thread never holds both locks. Decision 5 says expiry "takes its entry off at once" under machine then queue. The thread already took the entry off before it tried the machine. Say that expiry by the thread does not dequeue again.
- **S9. Low. A `SessionBusy` for "a snapshot needs a turn that returned" reads oddly.** Nothing is busy. It is the owner's type choice, so it is a note only. The words are what the owner ruled.

None of S1 to S9 touches build 1 except S2 and S8, which are text in its criteria and decisions.

## Disposition of the second reading (filled in by the author)

- S1. Written in: `Stepping`, `Serving` and `Stopping` record the working thread, and a `close()` from that thread acts as `request_close()` (Decision 9). Build 2's close criterion holds a close from an `on_output` callback and from a provider during the session's own close.
- S2. Written in: the queue is a type of its own, `Expiry`; build 1's criteria 2 and 3 build and sweep their own.
- S3. Written in, with one correction: the list of public names is `tests_wasiverse/public_api.txt`; `tests/public_api.txt` is the older library's. Build 3 has the criterion, and build 2 says the code shows as a plain `RuntimeError` in Python until then.
- S4. Answered the second way: a quit's shutdown keeps the engine's no-op host, so no caller sees a change (Decision 7).
- S5 to S8. Written in as the fix texts say.
- S9. Taken further than a note: the early snapshot is the front door's snapshot-failed error with the reason `no turn` and the plain words, refused before the program is called, so `SessionBusy` means only that a turn is running. The owner's ruling on the words stands; the type is the agent's choice, recorded in `../decisions.md`.

## Verdict
Build it: build 1 may start once S2 and S8 are fixed in the text. Build 2 waits for S1 in Decision 9. S3 to S7 are write-ins for the builds they name.
