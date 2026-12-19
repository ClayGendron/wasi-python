# 244: A session's life is the front door's

- **Status:** drafted 2026-12-18; all three builds built 2026-12-19 (landing notes below); revised the same day to answer its review before build, `../reviews/244-a-sessions-life-is-the-front-doors-spec-2026-12-18.md` ("Do not build yet"), and again after its second reading ("Build it") with the owner's four rulings; not built.
- **Owner:** Clay Gendron
- **Kind:** **structural**. It adds a process-wide timer: one thread for the process, and the queue of sessions it watches with two flags under the queue's lock. They are fields of the engine's process state (`crates/wasiverse-core/src/process.rs`), the one module the rule allows such state in, and the thread's code is a new engine module beside the epoch ticker's. It is structural all the same, for three reasons: it adds a thread and two locks to the process, it changes how a session's life is decided in three libraries (rubric row R4), and the owner ruled on 2026-12-18 that the idle timer is reviewed before it is built (`../decisions.md`, "The gaps before 0.1.0"). Its second build makes the front door's `Session` safe to share between threads, and its third deletes Python's second session machine and reaper. No `unsafe`, no `tokio`, no `pyo3` or `napi` below the front door. No guest, artifact set or build recipe changes.
- **Depends on:** 238 (landed). It coordinates with 241 (Decision 11 gives the condition a builder checks, and what 244 does if 241 left it undone) and with 239, which renames the origin's `image_sha256` that `_session.py:261` reads; whichever lands second takes the other's name.
- **Research it stands on:** `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`, finding H5 (READ). `../research/2026-12-18-the-night-of-milestones-2-and-3.md`, section 5 (READ). `../decisions.md`, its last two sections (READ). The code of the five layers and the three guests' `checkpoint` exports at `39806903`, cited by file and line below (READ). The review before build (READ). Nothing was executed; a claim that needs a run is marked for the builder.

## Intent

A session has one life, and one place decides it. A **session's life** is its phases, the moves between them, and what each call gets in each phase. Today Python keeps its own copy: its phases, its clock and reaper thread, its refusal of a second turn and of a snapshot before a turn, and its own reasons. Rust and Node use the front door's, which has no timer. So an idle Rust or Node session keeps its memory until a call touches it, while Python frees it on its timer.

After this change the front door decides a session's life for Python, Node and Rust, and one timer of the process frees an idle session's memory at its time. Python keeps the handle, its argument checks, and the plumbing of async turns and tools.

What a caller sees change, besides the owner's four choices below:

- A Rust or Node session idle past its bound is freed on time, with no call.
- A Python turn asked for while another thread closes the session raises `SessionEnded: the session has ended: closed` at once, where it read "session is stopping".
- A close during a turn's step ends the session `closed` with its shutdown skipped, in every library.
- New public names: in Rust, `Session::request_close` and `Error::SessionBusy` (code `SESSION_BUSY`); in Python, the class `SessionBusy`, a subclass of `RuntimeError`; in Node, the code `ERR_WASIVERSE_SESSION_BUSY`. Rust's `Session` methods take `&self`, `ended()` returns `Option<String>` and applies the bounds, and `check()` goes.
- A snapshot before the first turn is refused by the front door as `SnapshotFailed` with plain words, where Rust and Node got "status -1".
- A session ended by its idle time or lifetime skips its program's shutdown in Python too.
- The timer lives in the engine, not in the front door crate the owner's ruling names: the rule on global state allows it only in the engine's process state module. The front door decides; the engine's machine, which the front door owns, keeps the clock.

The owner ruled the four choices on 2026-12-18; they are written under "The owner's choices".

In one line: the front door owns the phases and the words, the engine owns the clock, and the bindings carry calls.

## What the code does today

### Python decides a session's life itself

| Decision | Where | What a caller sees |
|---|---|---|
| Five phases and their moves | `_session.py:42-60`, 282-286 | `SessionEnded("invalid session transition a -> b")`, unreachable |
| The clock, from `process().clock` | `_session.py:267-271`, 384 | nothing directly |
| Expiry: lifetime first, then idle | `_session.py:288-295` | `lifetime`, `idle`, the engine's order (`wasiverse-core/src/session.rs:339-354`) |
| The reaper thread, waking each second, leaving when no session is left | `_process.py:135-163` | `ended == "idle"` with no call |
| The reaper ends a session by `native.close()` and records `skipped` | `_session.py:297-314` | `shutdown_outcome == "skipped"`; the close runs the program's shutdown (below) |
| A turn, or a snapshot, while a turn runs | `_session.py:343-344`, 426 | `RuntimeError: a turn is already running in this session` |
| A call on an ended or closing session | `_session.py:345-346` | `SessionEnded`, with the reason or "session is stopping" |
| A snapshot before a turn of this handle returned | `_session.py:352-353`, flag at 580 | `RuntimeError: snapshot() requires a turn that returned`, a session from a snapshot included |
| `close()` during a turn: set the turn's `_TurnCancel`, cancel, wait unless on the turn's thread | `_session.py:691-718` | returns once the turn ended |
| A forked child's close and finalizer let the native session go unrun | `_session.py:63-71`, 667-679 | nothing runs in the child |
| Every open session closed at interpreter exit | `_process.py:173-195`, 267-271 | the program's shutdown runs at exit |

The binding holds the whole session in a `Mutex` for each call, a step included, and mirrors its status in a second lock written after each call (`crates/wasiverse-py/src/front_session.rs:152-208`). Its reads answer from the mirror (343-349). That is why Python checks its own phase before calling in.

Two findings, confirmed by the review's reading (claims 3 and 4), not by a run:

- **Python's reaper runs the program's shutdown and reports `skipped`.** `native.close()` (`_session.py:309`) reaches `close_with_handler` with the caller's providers (`crates/wasiverse/src/session.rs:468-474`, `wasiverse-core/src/session.rs:522-540`), which runs `shutdown` for an open session. Python then records `skipped` (`_session.py:313`, 319-320).
- **The flaky test** `test_session_multi_turn_async_quit_checkpoint_and_reaper` steps the global clock that the reaper thread also reads (`tests_wasiverse/test_sessions_snapshots_wasm_cli.py:26`, 64-67; `_process.py:148`). If the thread wakes between the step and the test's `reap_sessions()`, it reaps first and the test's call returns 0. INFERRED. The test never restores the clock either.

### The front door and the engine

| What | Where |
|---|---|
| The engine's phases `Open`, `InTurn`, `Stopping`, `Ended` | `wasiverse-core/src/session.rs:57-64` |
| Expiry only on touch, shutdown skipped | 332-356, called at 394 and 630 |
| Idle counts from the open, a turn's end, a snapshot | 296, 849, 503 |
| Freeing: `mark_ended_and_drop` drops the store and instance (the memory, or the pool slot), the grant guard, and one from `sessions_open`; a dropped unended machine does the same | 598-615, 1022-1028 |
| During a turn the store is out of the machine, in the step | 648, 850 |
| **Guest code runs inside the machine's `&mut self`**: `checkpoint` runs the guest's `checkpoint(1)` and `(0)` with a no-op host; `close_with_handler` runs `shutdown` with the caller's providers; a `quit` or a requested close runs `shutdown` inside `finish_turn_step` | 392-507; `crates/wasiverse/src/session.rs:187-196`, 473; `wasiverse-core/src/session.rs:851-859` |
| The machine holds none of the caller's objects; the front door keeps a caller's providers in its own table | review claim 8; `crates/wasiverse/src/lower.rs:63-100` |
| A turn while a turn runs: `Error::Invalid`, "a turn is already running in this session"; a snapshot during a turn: `Error::Invalid`, "a turn is running; snapshot between turns" | `crates/wasiverse/src/session.rs:297-299`, 452-453 |
| `run()` serves an event while it holds the turn's host side mutably; a gate and a tool run inside `HostSide::run_gate` and `run_tool` | 280-285; `crates/wasiverse/src/drive.rs:116-136`, 323-338 |
| A tool's wait polls its bound, the turn's cancel among them, each slice, when the bound has a cancel, a deadline or a limit | `crates/wasiverse/src/tools/bound.rs:106-109`, 151-215 |
| `ended()` pure; `check()` applies the bounds | `crates/wasiverse/src/session.rs:241-253` |

**A snapshot before the first turn is refused by every program, not allowed.** The front door passes it to the engine. Each guest's `checkpoint(1)` returns -1 until a turn has returned (`recipes/reactor_main.c:1204`, `guests/js/c/reactor.c:421`, `guests/perl/recipes/wasi-reactor.c:769`), and the engine answers `SnapshotFailed`, reason `exit`, "cannot snapshot the session: the program could not get ready (status -1)" (`wasiverse-core/src/session.rs:456-468`). A Rust or Node caller gets those words; a Python caller gets Python's plain refusal first. A session started from a snapshot carries the guest's flag in its memory, so the guest allows it; Python refuses it.

The engine's process state (`wasiverse-core/src/process.rs:141-149`) holds the fork check, the counters, `live_dirs` and the warning sink, with the lock order `live_dirs`, `cache`, `ticker` (5-8). Its one thread is the epoch ticker's, per engine, started by a process-id compare-and-swap, holding engines weakly, and never leaving on empty (`wasiverse-core/src/epoch.rs:169-197`). Python's warning sink takes Python's lock (`crates/wasiverse-py/src/lib.rs:50-59`); the engine promises to call it with no lock held (`_process.py:8-9`).

### Node

Node steps a session through `Stepped<Session>` (`crates/wasiverse-node/src/lib.rs:355-505`). Every use applies the bounds first (338-340, 406-408). A call during a step is refused at once: "a turn is already running in this session" for a turn (646-649), "a step is in flight; wait for it" otherwise (401-402). A close during a step is done when the step returns, and `close()` returns at once (373-381, 486-495).

### Tests that hold a session's life today

| Test | After |
|---|---|
| `tests_wasiverse/test_sessions_snapshots_wasm_cli.py:22-70`, its reaper part | a tiny idle time and the end event (Decision 10) |
| `tests_wasiverse/test_session_programs.py:252-272`, bounds by a stepped clock | the rule moves to the engine's tests; Python keeps one end-event test |
| `tests_wasiverse/test_runner_and_limits.py:245-251`, `bounds()` read back | goes with `bounds()` |
| `crates/wasiverse/tests/sessions.rs:704-730`, expiry at the next touch, a 20 ms sleep | the timer frees it; no sleep |
| `crates/wasiverse-node/test/node_bun.test.mjs:1328-1338`, the same in Node; its `before + 1` line races the timer | the end event; that line goes |
| `node_bun.test.mjs:1340-1359`, 1361-1388, 1440 | the words and code of choice 1 |
| legacy checks run on wasiverse: `tests/checks/test_v1_4_sessions.py::test_one_turn_at_a_time` and `test_v1_4_checkpoint.py::test_the_refusals_leave_the_session_as_it_was`, which hold `RuntimeError` with "already running", for a turn and for a snapshot from inside a tool, and "a turn that returned" | kept: a `SessionBusy` is a `RuntimeError`, and the early snapshot's words hold "a turn that returned" |

The docs pages `docs/wasiverse/security.md:67`, `sessions.md:214`, `run-or-session.md:126`, `node.md:259` and `rust.md:310` say that Rust and Node free an idle session at its next touch and Python on a timer.

## Decisions

### The timer

1. **One timer for the process, in the engine's process state.** The queue is a type of its own, `Expiry`: one `Mutex` over a map keyed by (due time, session number) to a `Weak` reference to the session's shared machine, a flag "a thread is running", and the process id that started it; and a `Condvar` that wakes the thread. Its sweep takes the moment to sweep at. `ProcessState` holds one `Expiry`, the only one in the product; a test builds and sweeps its own, so no test sweeps a queue other tests share. The thread's code is `wasiverse-core/src/expiry.rs`. The engine and not the front door crate, because the rule allows process state in that module alone (242 does the same), and the machine already decides expiry. A timer per `Wasiverse` is rejected (a session may outlive its front door), and so is a sweep by calls with no thread (an idle process makes none).
2. **It starts at the first queued session and leaves when none is queued.** Queuing and the thread's leaving both happen under the queue's lock: the thread sees the map empty, clears the flag and returns under the lock, and a queuing call that finds the flag clear, or another process id, sets both and starts a thread. So the two cannot both decide "no thread". A session with no idle time and no lifetime is never queued; by default every session is, since idle defaults to 900 seconds (`crates/wasiverse/src/options.rs:733`).
3. **A forked child never takes the queue's lock.** The parent's thread may have held it at the fork. Every path to the queue first checks `check_not_forked()`, which reads atomics only, and does nothing in a child. A child cannot open a session anyway once the parent made an engine, so nothing in a child is queued or freed.
4. **The thread holds nothing alive and frees outside every lock.** For each entry due, it takes the entry off and releases the queue's lock. It upgrades the `Weak`; a gone session is skipped. It tries the machine's lock without waiting. Under that lock `expire_if_due(now)` either marks the session ended and hands back what it held (the store and instance, the grant guard), or says when it is due. It releases the lock and then drops what it was handed. It never runs guest code or a caller's code, never takes Python's lock, and never drops a JavaScript reference (the machine holds none, review claim 8).
5. **An entry follows its session.** A turn's end and a snapshot move the idle due time later without touching the queue; when the thread reaches an entry due later, it queues it again at the new time. The thread takes off the queue a session it finds in a turn, a snapshot or a close, and the machine records that it is not queued; the end of the turn or snapshot queues it again, under the machine's lock and then the queue's. A session that ends by close, drop, quit, trap or an expiry found by a call takes its entry off at once, under the same order, so a closed session's allocation is not kept until its due time. An expiry by the thread does not dequeue again: the thread took the entry off before it tried the machine. When the try of the machine's lock fails, the entry is queued again one second later, the period of Python's reaper (`_process.py:148`); every call that holds the lock is short (Decision 6).
6. **The lock order, written in `process.rs`:** the front door's turn slot, then a session's machine, then the timer's queue or `live_dirs`. The thread holds the queue's lock alone or a machine's lock alone, never both, and frees with neither. **No lock is held while guest code or a caller's code runs** (Decision 7). A thread that cannot start is reported through the warning sink only after every lock is released: the queuing call returns that fact to its caller, which warns once it has let the machine go. Sessions then still end at their next touch, as today.

### What the machine's lock guards

7. **The machine's lock guards moves between phases, and nothing longer.** Each long operation moves the store out of the machine under the lock, into a phase of its own, does its work with no lock, and moves it back under the lock, as a turn already does (`wasiverse-core/src/session.rs:648`, 850):
   - **A turn** holds `InTurn`. Its steps run with no lock.
   - **A snapshot** holds `Snapshotting` while the guest's `checkpoint` runs; the engine's `checkpoint` splits into a begin under the lock and an end under the lock.
   - **A close's shutdown, and a quit's**, hold `Stopping` while the guest's `shutdown` runs. A close's runs with the caller's providers, as today (`crates/wasiverse/src/session.rs:473`). A quit's keeps the engine's no-op host, as today (`session.rs:389`, `wasiverse-core/src/session.rs:830-833`), so no caller sees a change there. `finish_turn_step` no longer runs the shutdown inside itself: it moves the session to `Stopping` and hands the store back, and the thread that finished the turn runs the shutdown with no lock, then ends the session under the lock.
   - **Expiry** never runs guest code; it ends the session under the lock and frees after.

   Meanwhile every other call answers at once from the phase (the table below). Reads of `ended` and `shutdown_outcome` take the machine's lock only for the read. A call never waits on guest code, with one exception: Python's and Rust's `close()` waits on the machine's `Condvar`, holding no lock, for a step or a shutdown in flight to end (Decision 9). Node never waits: it calls `request_close()`, and its calls in `Stopping` are answered at once.
8. **The bindings release Python's lock before any call that may take the machine's lock**, the reads included, and before `close()` waits. Then a shutdown that calls a Python-served mount can always take Python's lock.

### The turn and the close

9. **The turn lives in the front door's turn slot**, an enum under a lock of its own: `None`; `Parked(TurnStepMachine, HostSide)`, between steps while the caller answers an event; `Stepping(ThreadId)`, while a step runs with the turn moved out; `Serving(ThreadId)`, while `run()` answers an event with the caller's callbacks with the turn moved out. `Stopping` records the `ThreadId` of the thread running the shutdown in the same way. Each is a field of the state, not a flag. A step and a serve move the turn out under the slot's lock and back under it, so `run()` holds no lock while a caller's gate or tool runs. A close:
   - of a `Parked` turn ends it at once, as today: the turn is dropped, the session ends `closed`, its shutdown skipped;
   - during `Stepping` or `Serving` cancels the turn's cancel handle and records the close. `close()` waits on the machine's `Condvar`; `request_close()` returns at once. The thread that moves the turn back ends the session `closed`, its shutdown skipped;
   - during `Snapshotting` records the close; the snapshot's end then closes, its shutdown run;
   - in `Open` runs the shutdown under `Stopping`, as Decision 7 says.

   A `close()` from the thread recorded in `Stepping`, `Serving` or `Stopping` acts as `request_close()`: it records the close and returns. The caller's code runs inline on that thread in Rust's `run()` (`on_output`, a provider, the raw host; `crates/wasiverse/src/drive.rs:116-136`) and in a close's shutdown (a provider, a Python-served mount among them), and a close from there must not wait for its own thread.
10. **Tests name a moment, or wait for an event.** The rule is tested in the engine by `SessionMachine::expire_if_due(now)` with a moment the test names, a parked turn included, since a parked turn is an `InTurn` machine. The thread is tested end to end with a real, tiny idle time and a hidden `wasiverse::internal::wait_ended(&Session, backstop)`, which waits on the machine's `Condvar`, applies no bound, and returns `None` at its backstop, which fails the test by name. Python reaches it as `process().wait_session_ended(session, backstop_s)`, Node as a hidden native method returning a promise. A session can reach `Ended` from `Open` only through `mark_ended_and_drop` (`wasiverse-core/src/session.rs:598-605`), so an `idle` reason from `wait_ended` proves the memory went back; no test reads the process-wide `sessions_open`, which other tests move at the same time. No test asserts a duration. There is no other seam.
11. **What 244 takes from 241, as a condition the builder checks first.** A close must end a turn's wait on a gate or a tool. The builder reads two things before starting the second build. First, in the front door: does a session turn's `Bound` carry the turn's cancel handle, so `Bound::on_a_thread` polls it (`tools/bound.rs:106-109`, 151-215), and does `run_gate` use the same bound? Second, in Python: does `close()` set the active turn's `_TurnCancel`, on which Python's own tool and gate waits end (`_session.py:88-107`, 711-712)? If 241 did both, 244 keeps them. If 241 left the front door's part undone, 244's second build adds the cancel to the gate's bound. Python's part 244 keeps in any case: in the third build Python's `close()` holds a reference to the active turn's `_TurnCancel` and sets it before the native close. That is a reference, not a turn slot.

### Expiry and what Python keeps

12. **What expiry does.** Between turns, the session ends `idle` or `lifetime`, lifetime first, its shutdown skipped (choice 3), and the store, the pool slot, the grant registration and the count go back at once. The private root folder stays until the handle is dropped, as today. In a turn, a snapshot or a close, the timer does nothing; the lifetime ends a turn as today, through the turn's deadline and the cut on its waits. A parked turn whose caller never answers keeps its memory until the caller answers, closes or drops the session. A tool call left running is neither waited for nor stopped; the session's count of calls left running stays readable, and 242's count is unchanged. The handle used afterwards: a turn, a step, an answer and a snapshot get "the session has ended: idle" (`SessionEnded` in Python, `ERR_WASIVERSE_SESSION_ENDED` in Node, `Error::SessionEnded` in Rust); `close()` does nothing more; `ended` reads `idle` and `shutdown_outcome` reads `skipped`.
13. **What Python keeps.** The `Session` handle and `open_session`; every argument check; the async turn and its executor; the output feed; `_TurnCancel`, the reference of Decision 11, and the tool loop; the forked child's `forget()` and the finalizer; and the exit hook that closes every open session, with its weak set of handles (`_process.py:48`, 173-195), since only Python sees its interpreter exit and a close needs the handle's callbacks. Python's tool loop thread is closed at `close()`, at finalization, and at the first call that finds the session ended. A turn whose `cancel` is already set: Python returns `cancelled` without starting it (`_session.py:600-622`). That branch stays. The binding makes a fresh native cancel for each turn (`crates/wasiverse-py/src/front_session.rs:215`) and never sees Python's `threading.Event`, so the front door cannot answer it.

## Design

```
crates/wasiverse-core/src/process.rs   the queue, its two flags and Condvar in ProcessState; the lock order
crates/wasiverse-core/src/expiry.rs    new: the thread, the sweep, queue and dequeue, the pid check
crates/wasiverse-core/src/session.rs   SharedMachine (Mutex + Condvar); expire_if_due, due_at, the queue key;
                                       Snapshotting; checkpoint and the shutdown split into begin and end
crates/wasiverse/src/session.rs        the turn slot; &self; the table of calls; close, request_close
crates/wasiverse/src/error.rs          Error::SessionBusy, code SESSION_BUSY
crates/wasiverse/src/internal.rs       wait_ended (hidden)
crates/wasiverse-py/src/front_session.rs   no session Mutex, no mirror, no bounds(); the lock released first
crates/wasiverse-node/src/lib.rs       a session leaves Stepped; close calls request_close; wait_ended
python/wasiverse/_session.py, _process.py, _native.pyi
tests_wasiverse/, crates/*/tests, crates/wasiverse-node/test/, conformance/sessions.json, tests_wasiverse/parity_map.toml
docs/wasiverse/security.md, sessions.md, run-or-session.md, node.md, rust.md
```

The table of calls. "Bounds first" ends a session past its idle time or lifetime, then answers as `Ended`. "Busy" is `Error::SessionBusy` (`SessionBusy` in Python, `ERR_WASIVERSE_SESSION_BUSY` in Node); "Ended" is `SessionEnded` with the reason, or with the reason to come in `Stopping`. Every cell answers at once, except the close's waits named, which a close from the working thread skips (Decision 9).

| Call | `Open` | `InTurn`, parked | `InTurn`, stepping or serving | `Snapshotting` | `Stopping` | `Ended` |
|---|---|---|---|---|---|---|
| a turn | bounds first; `InTurn` | Busy: "a turn is already running in this session" | the same | Busy: "a snapshot is being made in this session" | Ended | Ended |
| `step` | `Invalid`: "no turn is running in this session" | steps | Busy: "a step is in flight; wait for it" | `Invalid`: no turn | Ended | Ended |
| `answer` | `Invalid`: no turn | answers | Busy: "a step is in flight; wait for it" | `Invalid`: no turn | Ended | Ended |
| `snapshot` | bounds first; before a turn returned, in a session not started from a snapshot, `SnapshotFailed` (choice 2); else `Snapshotting` | Busy: "a turn is already running in this session" | the same | Busy: "a snapshot is being made in this session" | Ended | Ended |
| `close` | `Stopping`, shutdown, `Ended("closed")` | `Ended("closed")` at once, shutdown skipped | cancel; waits, or `request_close` returns; `closed`, skipped | waits, or returns; then closes | waits, or returns | nothing |
| `ended` | bounds first; `None` or the reason | `None` | `None` | `None` | the reason to come | the reason |
| `shutdown_outcome` | `None` | `None` | `None` | `None` | `None` | the outcome |
| `wait_limit` | `None` | the parked event's limit | `None` | `None` | `None` | `None` |
| `running_calls` | the count | the count | the count | the count | the count | the count |
| the timer | if due: `Ended("idle"/"lifetime")`, freed | entry off | entry off | entry off | entry off | entry off |

A turn's own end is the engine's, unchanged in its reasons: `quit` or `exit` ends the session after its shutdown (now run under `Stopping`); a trap ends it with no shutdown (`wasiverse-core/src/session.rs:857-881`).

Size, estimated: about 400 to 450 lines added under `crates/` (the timer and queue 150, the machine's share, phases and split operations 100, the front door's slot, table and close 170, the seam 20), about 100 removed from the bindings, and about 250 removed from Python (`_session.py` from 791 to about 580).

### The builds

Each lands green alone and can be handed to a builder with its own criteria.

**Build 1: the engine's timer and the shared machine.** The engine's queue, thread and `expire_if_due`; the machine shared as `SharedMachine`; the front door's `Session` keeps `&mut self` and holds the shared machine; `ended()` returns `Option<String>`; `internal::wait_ended`. The long operations still run under the machine's lock in this build, which is safe: only the timer contends, by a try, and no binding reads through that lock yet. It fixes the fault for Rust and Node. Python keeps its reaper, which ends a session the timer freed within a second, since the binding's mirror changes only after a call.

1. Engine tests of `expire_if_due` at named moments: idle ends `idle`, shutdown `Skipped`; lifetime wins when both are due; `InTurn` is never expired, a parked turn included; idle counts from a turn's end and a snapshot. Seen failing first.
2. Engine tests that build their own `Expiry` and sweep it at named moments: a held machine lock is skipped and queued again; a dropped handle's entry is skipped; an ended session's entry is gone at once; two sessions due at one moment both end. Seen failing first.
3. A unit test in `expiry.rs` on its own `Expiry`: one whose process id is not this one starts no thread and takes no lock.
4. A Rust test opens a session with an idle time of one millisecond, makes no call, and `wait_ended` returns `idle` before its backstop. Seen failing first: today the backstop is reached.
5. A Rust test opens a session with a mount provider, a gate and a tool that each count their calls from after the open, lets the timer end it, and holds zero calls and `skipped`. A guard: it passes today, since expiry at a touch runs nothing either.
6. The Node test at `node_bun.test.mjs:1328` awaits the end event in place of its wait, and loses its `before + 1` line.
7. The lock order is written in `process.rs`, and the warning of a failed start is given with no lock held (review).
8. The common gates: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` under the declared Rust version, `tests_wasiverse`, both conformance suites, the Node and Bun test files, `ruff`, `mypy --strict python/wasiverse` and `pytest tests/lint`.

**Build 2: one table of calls.** The turn slot; `&self`; `Snapshotting` and the split `checkpoint` and shutdown; the table and its errors (choices 1, 2 and 4); `close` and `request_close`; the binding releases Python's lock first; Node's session leaves `Stepped`; the docs pages. Python's own checks still run first, so a Python caller sees almost no change yet; where `SESSION_BUSY` reaches Python, the binding's `error_to_py` lets it fall through to plain `RuntimeError` (`crates/wasiverse-py/src/front.rs:84`) until build 3.

1. A Rust test for every cell of the table: the error kind or code, and the exact words. Seen failing first.
2. A test holds that no call waits on the program's or the caller's code: a second thread reads `ended` and asks for a turn while a close's shutdown calls a provider the test holds, and both answer at once. Seen failing first: today the read waits. An engine test holds `Snapshotting`: the checkpoint's begin puts the machine in that phase, and reads answer from it.
3. A close from a second thread: of a parked turn, returns at once; during a step held on its guest code, `close()` returns once the step returned; `request_close()` returns at once. A close from an `on_output` callback inside `run()`, and from a provider during the session's own close, returns at once. Each ends `closed`.
4. Decision 11's condition holds in the front door: a close during `run()`'s serve of a tool with no limit returns. Events, not time.
5. Node's tests hold the words and codes of the table, and none of its calls blocks in `Stopping`.
   - Added 2026-12-18 after the reading of 241's merge: a Node test holds that `close()` during `runAsync`, while the turn waits on a tool with no limit, returns, and the turn's promise settles. `crates/wasiverse-node/index.cjs`, whose `driveAsync` waits on the tool's promise with no limit, joins this build's files. This is the closer of the gap 241's landing notes record.
6. `conformance/sessions.json` gains a case for a snapshot before the first turn, with choice 2's result, through Rust, Python, Node and Bun.
7. The five docs pages say that every library frees an idle session at its idle time.
8. The common gates.

**Build 3: Python's copy goes.** `_session.py` and `_process.py` lose the phases, clock, turn slot and reaper; Python's `close()` keeps the `_TurnCancel` reference; the binding loses its session lock and mirror; the Python tests move to the end event.

1. A test reads `_session.py` and `_process.py` and holds that no phase enum, clock read, turn slot or reaper thread is left; the `_TurnCancel` reference is allowed. Seen failing first.
2. `SessionBusy`, a subclass of `RuntimeError`, is in `python/wasiverse/_types.py`, exported by `__init__.py`, made by `translate_native_error` in `_process.py` and by the binding's `error_to_py` (`crates/wasiverse-py/src/front.rs:40-85`) from its own native class, and listed in `tests_wasiverse/public_api.txt`. A test holds that a second turn raises it with "a turn is already running in this session". Seen failing first.
3. Python tests hold the choices' types and words, and after expiry `SessionEnded` "the session has ended: idle", `ended == "idle"`, `shutdown_outcome == "skipped"`, through `process().wait_session_ended`.
4. A Python close from another thread during a tool with no limit returns, and the tool's wait ends on its `_TurnCancel`.
5. `test_session_multi_turn_async_quit_checkpoint_and_reaper` passes in the full `tests_wasiverse` run under eight workers.
6. The legacy parity map names each legacy check that differs, with its reason; the landing notes state the floor.
7. The common gates.

## Scope

In: a session's phases, its idle and lifetime expiry, the timer, the table of calls, the close across threads, the three libraries' session code and tests, and the five docs pages. Out: a run's life (`Run` keeps Node's `Stepped`); 241's bound on a gate; 242's cap; a timeout for a parked turn; removing the private root at expiry.

## Acceptance criteria

Each build's own list above is its acceptance. The specification is accepted when all three lists hold on the last build's head, and the CHANGELOG names every change the Intent lists and the choices' outcomes.

## The owner's choices

The recommendation is first in each.

1. **A turn or a snapshot asked for while a turn runs** is a refusal about the session's state, not about an argument.
   - *An error of its own (recommended).* The front door gains `Error::SessionBusy { message }`, code `SESSION_BUSY`. Python raises it as `SessionBusy`, a subclass of `RuntimeError`, so no legacy check is mapped out; Node throws `ERR_WASIVERSE_SESSION_BUSY` where it threw `ERR_WASIVERSE_INVALID`. A snapshot during a turn takes the turn's words, "a turn is already running in this session", which the legacy check from inside a tool holds; Rust and Node lose "a turn is running; snapshot between turns".
   - *The present invalid-argument error.* `Error::Invalid`, `ValueError` in Python, `ERR_WASIVERSE_INVALID` in Node; `test_one_turn_at_a_time` and part of `test_the_refusals_leave_the_session_as_it_was` are mapped out.

   Ruling, 2026-12-18: "Whatever is best, no legacy check needs to be maintained, we are pre-release." The agent took the error of its own, and gave Python a class for it, `SessionBusy`, a subclass of `RuntimeError`, as `SessionEnded`, `SnapshotFailed`, and `NotInstalled` are. A caller can catch the one case in every library, and code that catches `RuntimeError` still does. It is one new public name in Python.
2. **A snapshot before the session's first turn has returned.** No program allows it today: Rust and Node callers get `SnapshotFailed`, "the program could not get ready (status -1)"; Python callers get Python's refusal, which also refuses a session started from a snapshot, though its program would allow it.
   - *The front door refuses it (recommended).* A session that has not finished a turn and did not start from a snapshot is refused by the front door, before it calls the program, in every library, with "a snapshot needs a turn that returned: run a turn first". A session from a snapshot goes on to its program. The legacy check's "a turn that returned" holds.
   - *The program refuses it.* Every library gets `SnapshotFailed` with "status -1"; the legacy check is mapped out.

   Ruling, 2026-12-18: the front door refuses it in plain words.

   Found in build 2, 2026-12-19: the premise that a program would allow a snapshot of a session from a snapshot before its own first turn is false for the Python program, which answers "status -1" there too. The built rule is one rule: a session that has not finished a turn of its own is refused in the plain words, whatever it started from. It departs from the second sentence of the recommended option above (build 2's landing notes).

   Ruling, 2026-12-19: keep the one rule.

   The agent chose `Error::SnapshotFailed { reason: "no turn", message: "a snapshot needs a turn that returned: run a turn first", output: None }` (`crates/wasiverse/src/error.rs:34-38`), which reads "snapshot failed (no turn): a snapshot needs a turn that returned: run a turn first": Rust and Node callers already get `SnapshotFailed` for this case, Python's `SnapshotFailed` is a `RuntimeError`, the legacy check's "a turn that returned" holds, and `SessionBusy` keeps one meaning, a session doing something else.
3. **A session ended by its idle time or lifetime.**
   - *Its program's shutdown is skipped, in every library (recommended).* It is the engine's rule today. The shutdown could run on the timer's thread with the engine's no-op host and touch no caller code, but guest code on the one timer thread would hold up every other session's expiry for up to `shutdown_s`. A Python caller loses the shutdown its reaper runs today: code that flushes at exit does not run for an idle session. Closing a session keeps its shutdown. The CHANGELOG says so.
   - *The shutdown runs, with the no-op host, on the timer's thread.* Rejected for the reason above.

   Ruling, 2026-12-18: skip it.
4. **Reading `ended`.**
   - *A read applies the bounds, in every library (recommended).* Node does so today. It reads at once and never waits on guest code (Decision 7). Rust's `check()` goes.
   - *A read changes nothing.* `ended` may lag the bound by the timer's next look, and Node's getter changes instead.

   Ruling, 2026-12-18: a read applies the bounds.

## Landing notes

Build 1 of three is built; builds 2 and 3 are not.

### Build 1: the engine's timer and the shared machine

Built 2026-12-19 by an Opus builder in a worktree, from the tree the glossary had renamed, and brought to the branch by cherry-pick.

- **What landed.** The engine has one timer thread for the process (`crates/wasiverse-core/src/expiry.rs`): a queue of the open sessions by the moment each is due, held in the engine's process state. At that moment it ends the session `idle` or `lifetime`, skips its shutdown, and frees its memory with no lock held. A session in a turn is never ended by it. The machine is shared (`SharedMachine`) between its caller and the timer, which only tries the machine's lock. The front door's `Session` keeps `&mut self`; its `ended_reason()` returns `Option<String>`; `internal::wait_ended` waits for the end. This fixes the fault for Rust and Node: an idle session no longer keeps its memory until touched. Python keeps its own reaper until build 3.
- **The lock order** is written in `process.rs`: the front door's own lock for a session, then the machine, then the queue or the registry of live folders (never nested), then the cache, then the ticker, and last the small count of ends not yet freed.
- **Beyond the specification's words.** `internal::EndWatch` and `end_watch()`, which let Node wait for an end without holding its own lock on the session, and a hidden `NativeSession.waitEnded(ms)` that Node's test awaits; it is not in `index.d.ts`. `Expiry::manual()` gives a test a queue of its own that starts no thread, as `EpochTicker::manual` does. The warning of a failed start has the category `session`.
- **A narrow race, harmless.** If the timer finds a session not yet due and a close lands before the timer queues it again, one stale entry stays until its due time, when the sweep finds the session ended and drops it. It follows from the rule that the thread never holds both locks.
- **Seen failing first.** The engine tests of criteria 1 and 2 (they did not compile: no `expire_if_due`, `due_at`, `SharedMachine`, or timer module). Criterion 4's Rust test, with the thread switched off: `left: None, right: Some("idle")` at its backstop. The review's three new tests, each with its fix taken out. **Not seen failing first:** criterion 3's unit test of another process's queue, written with the module; Node's test of criterion 6.
- **Tests changed.** The Rust test that ended an idle session at its next touch, with a 20 ms sleep, is replaced by criterion 4's test, which waits for the end with no call. Node's idle test awaits the end in place of its wait and no longer reads the process-wide `sessionsOpen`. Six assertions on `ended_reason()` gained `.as_deref()` for the new return type.
- **Review.** `../reviews/244-a-sessions-life-is-the-front-doors-pr-2026-12-19.md`, read against the structural rubric: "Lands", six Lows. Four fixed in the second commit: a waiter is woken only once the timer has freed the session, by a count of ends not yet freed (swapping the two lines was not enough); a timer thread that panics clears its running flag and warns, so the next session starts one again; Node's test reads no process-wide count; a dropped session's entry leaves the queue at once. One answered: the new test seams are public as `EpochTicker::manual` is. One answered here: `check()` has no test of its own until build 2's table of calls, whose test holds every cell.
- **Gates.** On the branch with both commits, in one run from the top: fmt, clippy, and the 1.97.0 check pass; `cargo test --workspace` 295 passed, 3 ignored; `tests_wasiverse` 883 passed, 289 skipped; conformance 35 cases through Rust, Python, Node, and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 16 case runs with 13 skipped as not built here; Node's and Bun's three test files pass; ruff, ruff format, `mypy --strict python/wasiverse`, and `tests/lint` (14) pass; the adapter's fast slice 47 passed. Four pages' sentences about an idle session were made true after that run (Node's, Rust's, the sessions page, and the run-or-session page), and the page tests and the writing rules were run again.
- **CI.** Run 50424992280 on `157b2e46` is red in one job: on macOS, `a_waiter_wakes_only_once_the_timer_freed_the_session` swept once at the due moment, and the timer, which only tries the session's lock, found the waiter holding it for a look and queued the session again, so the sweep ended nothing (`left: 0, right: 1`). The test's own race, not the product's: build 2 sweeps at later moments until one ends the session. Every other job of that run is green.

### Build 2: one table of calls

Built 2026-12-19 by an Opus builder in the same worktree, in two commits (the build, then its review's fixes), brought to the branch by cherry-pick above the glossary's second pass, with one more commit of the orchestrator's after the full check.

- **What landed.** The front door's `Session` is `Send + Sync` and every method takes `&self`. A turn slot under the session's own lock says what the session is doing (idle, a parked turn, a step in flight, a snapshot, a shutdown), and every call reads its answer from one table (`crates/wasiverse/src/session.rs`): the error kind, the code, and the words of the specification's table. `Error::SessionBusy { message }`, code `SESSION_BUSY`, is new, with "a turn is already running in this session", "a snapshot is being made in this session", and "a step is in flight; wait for it". `Session::request_close()` is new and returns at once; `close()` from another thread waits only for a step that is running to return; `check()` is gone, and `ended_reason()` applies the bounds and gives the reason to come while a shutdown runs. No call waits on the program's or the caller's code: the long operations (a turn's step, a snapshot's checkpoint, a close's shutdown) run with the machine's lock let go, through the engine's new `SessionPhase::Snapshotting`, `begin_checkpoint` and `end_checkpoint`, `begin_close` and `end_shutdown`, and `return_turn`.
- **Node.** `ERR_WASIVERSE_SESSION_BUSY` is in `index.d.ts` and `lib/errors.cjs`. A session no longer goes through the addon's `Stepped` wrapper (a run still does). `session.close()` does not wait for a running turn; a turn that was waiting on a gate or a tool then rejects with `ERR_WASIVERSE_SESSION_ENDED`, "the session has ended: closed". This closes the gap 241's landing notes recorded.
- **Python** sees almost no change yet, as the specification says: its own checks run first. The binding reads `ended()` and `shutdown_outcome()` and waits in `close()` with Python's lock released. `SESSION_BUSY` reaches Python as a plain `RuntimeError` until build 3.
- **A departure from choice 2, confirmed by the owner on 2026-12-19 ("keep one rule").** The specification says a session started from a snapshot "goes on to its program" when asked for a snapshot before its own first turn, on the premise that its program would allow it. The new session case, run with the real Python program, showed the premise false: the program answers "the program could not get ready (status -1)", the words the ruling took out. The built rule is one rule: a session that has not finished a turn of its own is refused before its program is asked, with "a snapshot needs a turn that returned: run a turn first", whatever it started from. Python's own layer already refused both cases. The cost is a snapshot of a session from a snapshot before its first turn, which would equal its parent. The builder's Rust test had held the old rule only with a test program that allows it; it is `a_session_started_from_a_snapshot_needs_its_own_first_turn_too` now, seen failing first on the old rule.
- **The builder's decisions the specification did not settle**, each accepted by the review. A close during a snapshot is recorded and takes effect when the checkpoint returns; it does not cancel the checkpoint. An event that returns to a session closed meanwhile gives `SessionEnded`, "closed". In an open session `request_close()` runs the shutdown on the calling thread. A panic in the caller's code during a shutdown ends the session with outcome `stopped` and then goes on. A snapshot's checks run in this order: busy, the bounds, not supported, no turn.
- **Seen failing first.** The table's tests and the tests of criteria 2 to 4 (they did not compile against `&mut self`, or waited where they now answer); the review's test of a second step before the last event is answered, which ended the session `error` (`left: Some("error"), right: None`); the one-rule test above. The conformance case of criterion 6 was first run in the orchestrator's full check, where it failed as described above.
- **Tests changed.** Build 1's `a_waiter_wakes_only_once_the_timer_freed_the_session` sweeps at later moments until one ends the session, with a bound (the race the red macOS job of build 1's run showed). `until_stepping` in `session_life.rs` stops at the file's backstop, not after a million yields. Node's table test follows the one rule. New files: `crates/wasiverse-core/tests/long_operations.rs`, `crates/wasiverse/tests/session_life.rs`, `crates/wasiverse-node/test/fixtures/session_life.wat`.
- **Criteria.** 1 to 5 hold by the Rust and Node tests named above. 6: `conformance/sessions.json` has `python-a-snapshot-needs-a-turn-that-returned`, which passes through Rust, Node, and Bun and is marked pending for Python until build 3. 7: the Rust and Node pages list `SESSION_BUSY` and say what a close from another thread does, and the security page says a timer ends an idle session in every library.
- **Review.** `../reviews/244-a-sessions-life-is-the-front-doors-build-2-pr-2026-12-19.md`, three readings. The first: "Does not land yet", one High (a second `step()` before the last event was answered ended the session as `error`, where the turn must stay parked) and four Lows. The second, of the fix commit: "Lands"; the High is fixed with its test, the timer's warning is given only after the slot's lock is let go, the turn's memory is dropped before the session is marked ended in the four ordinary paths, and the backstop replaces the yield count. The third, of the one-rule commit: "Lands", the one rule is right, and the owner confirms the departure. Answered here: the front door's `Snapshotting` wiring has no test of its own through a real checkpoint held open; the slot's table test holds every cell of that phase and the engine's tests hold the phase itself. A recorded gap: when a step or a serve panics, the session is marked ended a moment before that same unwind frees the turn's memory. The third reading's Low asks that the new exception in the messages check be claimed as a judge change; this branch carries no news file, and 245's landing notes name it under its judge changes.
- **Gates.** On the branch's head with every commit named here, in one run from the top: fmt, clippy, and the 1.97.0 check pass; `cargo test --workspace` 315 passed, 3 ignored; `tests_wasiverse` 893 passed, 289 skipped; conformance 35 cases through Rust, Python, Node, and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 19 case runs with 1 pending (the new case through Python, until build 3) and 13 skipped as not built here; Node's and Bun's three test files pass; ruff, ruff format, `mypy --strict python/wasiverse`, and `tests/lint` (14) pass; the adapter's fast slice 47 passed. An earlier run from the top, before the one-rule commit, passed everything but the sessions suite, which failed on the new case as told above.
- **CI.** Run 50432191856 on `2f45d1b9` is green, the macOS job among them; it covers builds 1 and 2.

### Build 3: Python's copy goes

Built 2026-12-19 by an Opus builder in the main tree, with the review's fixes by the orchestrator.

- **What landed.** `python/wasiverse/_session.py` (801 lines to about 650) lost its phase enum and table of moves, its session lock, both clocks, the turn slot, and the expiry check; `_process.py` lost the reaper thread and `reap_sessions`. Python asks the native session for everything. What stays is Decision 13's list: the handle, every argument check, the async turn and its executor, the output feed, `_TurnCancel` and the reference a close sets before and after the native close, the tool loop (closed at close, at finalization, and at the first call that finds the session ended), the forked child's `forget()`, the finalizer, the exit hook with its weak set, and the branch that returns `cancelled` for a turn whose `cancel` is already set.
- **`SessionBusy`**, a subclass of `RuntimeError`, is in `_types.py`, `__init__.py`, `_native.pyi`, and `tests_wasiverse/public_api.txt`, made by `translate_native_error` and by the binding's `error_to_py` from a native class of its own. Its message has no prefix.
- **The binding.** The session mutex is gone: the pyo3 class holds the shared `Session` and one flag, and `forget()` leaks one clone so a forked child never drops the parent's session. `wait_ended(backstop_s)` waits for a session's end over `internal::end_watch` with Python's lock released, and `process().wait_session_ended` is how a test waits. `bounds()` is removed: nothing read it but one test, and the settled limits already carry the same values. The per-turn cancel slot stays; it holds the handle Ctrl-C and the caller's event reach.
- **The pages.** The Python page lists `SessionBusy` and says what a timer, a busy session, and a close do; the page of failures has its row; the sessions page says an idle end does not run the program's shutdown.
- **Decisions the specification did not settle.** A Python turn that raises (an error in the caller's callback) is ended by a close, and the session ends `closed`. After a close, the handle lets go of the native session, so the private root goes, and keeps the last reason and outcome. `process().clock` stays as the clock the tool waits read; no session code reads it. `run()` with `cancel` already set looks only at whether the session has ended, so during another thread's turn it answers `cancelled` where it raised before.
- **One reason for a cancelled turn**, added after the review. A task cancelled while its turn waited on a tool, a gate, or an async file provider ended the session `closed`, and one cancelled while the program ran ended it `cancelled`: the reason turned on the moment. Now the waiting call is answered cancelled (a file call gets `ECANCELED`), the program is stepped until it has stopped, and the turn and the session end `cancelled` either way (`_stop_cancelled` in `_drive.py`). Ctrl-C already did this. A run goes through the same code and ends the same way.
- **Seen failing first.** Criterion 1's test (it listed the leftover names). `SessionBusy`'s two tests (`AttributeError`). The snapshot rule's test (Python's old words). The idle and lifetime tests (no `wait_session_ended`). The review's test of a refused second turn (`'out of fuel' == 'cancelled'`). The two tests of a cancelled task (`'closed' == 'cancelled'`). **Not seen failing first:** criterion 4 is held by the older `test_a_close_from_another_thread_ends_a_turns_wait_on_a_tool`, which the builder saw fail by taking the `_TurnCancel` set out of `close()`; the Ctrl-C test passed from the start.
- **Tests changed.** `test_session_multi_turn_async_quit_checkpoint_and_reaper` and `test_a_session_has_no_lifetime_unless_one_is_given` wait for the end event of a session with a 1 ms limit, where they moved a fake clock and called the reaper. `test_a_session_reads_its_idle_and_lifetime_bounds_from_the_front_door` went with `bounds()`; `test_the_binding_gives_the_front_door_each_limit_as_its_caller_left_it` holds the same values. `test_session_mid_turn_close_waits_for_turn_before_releasing_root` is `..._returns_and_the_root_goes_once_the_turn_lets_go`: by the table a close of a parked turn returns at once, and the test still holds that the root stays while the turn holds the session and goes after. The conformance case `python-a-snapshot-needs-a-turn-that-returned` lost its Python pending mark and passes through all four.
- **Judge changes, and the floor.** `tests_wasiverse/parity_map.toml` maps out three more of wasi_python's checks, and `test_parity_map.py`'s floor goes from 489 to 486. `test_one_turn_at_a_time`: the tool's fault text names the class, "SessionBusy: a turn is already running in this session", where the check holds that it starts with "RuntimeError"; choice 1 expected no check to be mapped out, and `pytest.raises(RuntimeError)` does still hold. `test_close_on_the_turns_own_thread`: a close from the turn's own callback ends the session at once and the turn raises `SessionEnded`, "closed", where wasi_python let the turn run on to a cancelled result. `test_ctrl_c_during_a_turn`: the session ends `cancelled` where wasi_python named it `error`. Three older rows' reasons now point at the end event, not at an injected clock. The adapter's fast slice passes 47 of 47; of the fuller slices the builder ran, `legacy-v14-core` passed 48 of 64 before these rows and `legacy-v12-hostile` 124 of 146, with no failure about sessions among those it read (it had no baseline from before the build, and judged the others older by their cause).
- **Criteria.** 1: `test_python_keeps_no_session_life_of_its_own`, a list of the old names; a renamed flag would pass it, and the tests of the answers are what hold that Python does not decide. 2 and 3: `tests_wasiverse/test_session_life.py`. 4: the older test named above. 5: the named test passed in a full run under eight workers (900 passed, 289 skipped, before the review's four tests). 6: the rows and the floor above. 7: the gates below.
- **Review.** `../reviews/244-a-sessions-life-is-the-front-doors-build-3-pr-2026-12-19.md`, against the structural rubric. First reading: "Does not land yet", one High, one Medium, five Lows. The High: the binding wrote a new turn's cancel into its slot before the front door answered, so a refused second turn left Ctrl-C and the caller's event pointing at a handle no turn had; it is written only once the turn began. The Medium is the one reason above. Lows fixed: the tool loop and the finalizer are taken into a local before they are used, a dead method is gone, and the pages say a snapshot being made is busy too. Lows answered here: these notes; criterion 1's test. Second reading: "Lands", with three Lows that need no round. A host call or a file call that comes after the cancel stops `_stop_cancelled`, and the close that follows ends that narrow case `closed`. A cancelled task now waits for a free worker of the caller's executor before it raises. The Ctrl-C test's child has a timeout now.
- **Gaps recorded.** A cancel bridge that outlives its turn by more than the second its join waits could cancel the next turn; it is older than this build. A forked child that reads a session before closing it takes a lock the parent's timer may have held at the fork; older too, from build 1. This branch carries no CHANGELOG and no news file, so the acceptance's CHANGELOG line waits for the path to `dev`.
- **Gates.** On the tree with every change named here, in one run from the top: fmt, clippy, and the 1.97.0 check pass; `cargo test --workspace` 315 passed, 3 ignored; `tests_wasiverse` 904 passed, 289 skipped; conformance 35 cases through Rust, Python, Node, and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 20 case runs, none pending, 13 skipped as not built here; Node's and Bun's three test files pass; ruff, ruff format, `mypy --strict python/wasiverse`, and `tests/lint` (14) pass; the adapter's fast slice 47 passed. One line was added after that run, a timeout on the Ctrl-C test's child, and its file was run again, 12 passed.
- **CI.** Run 50437530323 on `98da0fe9` is green in every job, and so is run 50442551285 on `1f368b9b`, the commit that wrote this line.
- **Cleared.** The worktrees of 239 to 244 and their local branches were removed on 2026-12-19, once the green runs covered them and the owner had agreed to drop the older untracked drafts of their review files; `download-failed` was clean and went first.
