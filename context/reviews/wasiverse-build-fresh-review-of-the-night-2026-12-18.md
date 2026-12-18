# wasiverse-build: a fresh review of the night's later commits, 2026-12-18

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of the session of 2026-12-17 to 18 that built milestone 2; not the author of any commit it read. Two parallel forks of the reviewer read items 4 to 6.
- **Reviewed:** commits on `wasiverse-build` and its two side branches between `543f814b` and `a7a29a19`, with `c545f67c` and `2fa595bf`, for correctness and security. Structure was reviewed separately (`../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`).
- **Run:** none dispatched. Two probes were run in scratch copies outside the repository.
- **What happened next:** the High and the Mediums were given to the authors the same hour. The session's morning account says which were fixed.

Labels: each finding carries **EXECUTED**, **READ**, or **INFERRED**, as the reviewer uses them below. The scratch paths it names were on the reviewing machine and are not kept.

## The reviewer's report

Verdict: no sandbox escape and no slot leak or double count found, but one High and four Medium correctness findings should be fixed before this lands: a synchronous Python tool under an async run is sometimes answered `timeout` though it finished, a display too large for the copy cap is silently lost when tools are on, a hostile program can make `run()` raise with one wide integer, and Node's unknown-option refusal misses `download` and the constructor.

Lines are at `2e90834d` unless said otherwise. The files named in H1, M1, M2, and L1 to L5 are unchanged from there to `a7a29a19`. Items 4, 5, and 6 were read by two parallel forks of this reviewer. I spot-checked M3 by reading and did not re-verify the rest of their findings; each is marked "(fork)".

## High

**H1. `818cddd1`: a synchronous tool in an async run is answered `timeout` after it finished.** `python/wasiverse/_door_tools.py:465` and `:481`. **EXECUTED.**
- What goes wrong: in `_threaded`, the tool's thread wakes the event loop at line 465 from inside `body`, before `_Call.start` sets `call.filled` at line 259. If the loop resumes first, `call.filled.wait(0)` is false at line 481, so `call.abandon(run, "answer_timeout")` runs. It finds the call neither finished nor filled, answers the program `timeout`, and drops the value.
- It happens with `wait_limit()` of `None` too, where no timeout should be possible.
- Probe: the real `_door_tools.py` from `2e90834d` with a stub run object, a tool `def quick(): return 1`, `answer_async` called 3000 times while two other Python threads spin. Result: 15 of 3000 answered `timeout` with no limit, and 14 of 3000 with a 30 s limit. With no other thread busy, 0 of 20000. The probe is at `/private/tmp/claude-501/-Users-claygendron-Git-Repos-wasi-python/4f611efd-f53a-48de-8424-065978a43c52/scratchpad/review-late/probe1/probe_busy.py`.
- Why it matters: the tool ran and its side effects happened, yet the program reads `timeout` and the record says abandoned. A program that retries runs a non-idempotent tool twice. Any host with busy threads (a thread pool, several runs at once) will see it.
- The slot count stays right: `left()` and `ended()` each happen once (the probe counted 15 `ended()` calls for 15 timeouts).
- Smallest fix: at line 481, treat a done `filled` future as filled: `if filled.done() or call.filled.wait(0) or not call.abandon(...)`. The blocking `call.filled.wait()` that follows is then a wait of a few bytecodes. **EXECUTED**: the same probe against a scratch copy with that one line changed gave 0 of 3000 with no limit and 0 of 3000 with a 30 s limit (`.../review-late/probe2/`).
- No test covers a quick synchronous tool under `run_async` with contention.

## Medium

**M1. `6e1964da`: with tools and results both on, a display larger than the copy cap is lost, and the host is not told.** `crates/wasiverse/src/drive.rs:466-476`, `crates/wasiverse/src/tools/host.rs:226-245`, `recipes/guest/host/display.py:150-154`. **READ.**
- Sequence: `run("python", ..., tools=[t], results=True, output_bytes=1000)`, and the cell's value is a 2 MB string. The frame is over `max(6*1000+1024, 1 MiB)`, so the engine sends `ToolCallOversize`. The tool host answers `too_large` with no `"room"`.
- The sender in the sandbox reads `answer.get("room")`, gets `None`, sets `_stopped = True`, and returns. The value is not kept, nothing is printed, and every later display of that cell is dropped.
- On the host, `kept.cut` is never set on this path, so `displays_truncated` is false. The tool record gains a `too_large` outcome for a frame that was a display, and one of `max_tool_calls` is spent.
- Before this commit the results host answered this frame with `"room"`, the sender sent the text again cut to fit, and it was kept with `truncated` set. So this is a regression for displays, traded for the tool-frame fix.
- The new test (`tests_wasiverse/test_tools_results_output.py:408`) sends only tool frames. No test sends an oversize display with tools on.
- Smallest fix: on that branch, when results are on, set `kept.cut` and add `"room"` to the tool host's answer. A tool client ignores the extra key, and the display sender retries with its text.

**M2. `818cddd1`: one wide integer argument makes the host's `run()` raise.** `crates/wasiverse-py/src/front_tools.rs:93`, `crates/wasiverse-py/src/front.rs:343-353`. **READ** (the CPython limit itself **EXECUTED**: `int('9'*5000)` raises `ValueError` on 3.12).
- Sequence: a tool with an `integer` parameter and no bounds, such as `def add(a: int, b: int)`. The program sends `{"v":1,"id":1,"op":"call","tool":"add","args":{"a":<5000 digits>,"b":1}}`. The schema check passes (`schema.rs:516` accepts `BigInt`). `value_to_py` calls `int(text)`, which raises past 4300 digits.
- The error leaves `NativeRun.step` after the run was put back with its event unanswered. `drive_sync` raises to the caller. The host gets an exception where it should get a `Completed`, and a session ends with reason `error`.
- The program harms only its own run, but hostile input should produce an answer, not a host exception.
- Smallest fix: when `call_to_py` fails, answer the call `Answer::Ended { kind: "invalid_arguments", .. }` and step on. Or refuse an integer wider than a fixed digit count in `call_frame`.

**M3. `6737e5aa` (on `parity` only, lines at `c545f67c`): `download` and the `Wasiverse` constructor still take any option.** `crates/wasiverse-node/index.cjs:680-691` and `:638-645`. **EXECUTED** (fork, JavaScript layer with a stub addon); I confirmed it by reading.
- `download(["jq"], { fromdir: "/mirror" })` reaches native `download(names, null)`, the network path, when the caller asked for a folder.
- `new Wasiverse({ storeDir: "/my/store" })` is accepted and uses the default store.
- The commit message says an option a call does not take is refused by name. Only run, session, and turn options are checked.
- Smallest fix: run `checkKeys` on both with `{fromDir}` and `{store, cacheDir, disableCache, pooling}`.

## Low

**L1. Session: a turn with results on and no output limit keeps the previous turn's copy cap.** `crates/wasiverse/src/session.rs:308-311`. **READ.** The cap lives in one atomic for the whole session (`wasiverse-core/src/session.rs:503`). `start` sets it only when `pre_copy_cap` gives `Some`. Sequence: turn 1 with `output_bytes: Some(Some(10))` sets 1084; turn 2 with `Some(None)` gets `None` and sets nothing; a 5000-byte display in turn 2 is `ToolCallOversize`, `ResultHost::admit` returns `None`, and the display fails. The logic predates tonight; `6e1964da` and `519a1e4f` carried it. Fix: store the session's own limit and set the cap at every turn start.

**L2. `drive.rs:567-623`: an answer is accepted while the tool event the gate allowed has not been handed out.** **READ.** Sequence for a Rust caller stepping by hand: `step` gives `Gate`; `answer(Gate(Ok(true)))` sets `next_event` and `waiting = Tool`; `answer(Timeout)` is accepted and counts a slot; `step` then hands out the stale `Event::Tool`, and the caller runs a tool whose call was already answered. Python always steps first. Fix: refuse an answer while `next_event` is set.

**L3. `818cddd1`: `timeout_s` that passes Python's check can panic in the binding.** `crates/wasiverse-py/src/front_tools.rs:67`, `python/wasiverse/tools.py:546`. **READ.** `@tool(timeout_s=1e20)` is finite and above 0, and `Duration::from_secs_f64(1e20)` panics, which Python sees as `PanicException`. Fix: `Duration::try_from_secs_f64` and a `ValueError`. The same holds for `deadline_s`, `idle_s`, and `lifetime_s` in `front.rs:611` and `front_session.rs:48`, which predate tonight.

**L4. `818cddd1`: `Session.close()` from another thread waits on an async turn's tool.** `_door_tools.py:433` and `:477`. **READ.** `answer_async` and `_threaded` wait with `asyncio.wait(..., timeout=limit)` and never look at the turn's cancel. With `deadline_s=None` and a tool with no `timeout_s`, `limit` is `None` and `close()` blocks in `wait_turn.wait()` until the tool returns. The sync path polls `_is_cancelled()` every 10 ms. Fix: race the wait against the cancel.

**L5. `818cddd1`: a call thread can hang at shutdown of the tool loop and never report ended.** `_door_tools.py:186-198`, `:223`. **INFERRED.** An abandoned synchronous tool that returns an awaitable while `_serve` is running the loop down can have its task created after the `all_tasks` snapshot; the loop closes with the task pending and `future.result()` never returns. The window is narrow. For a run of its own it leaks one daemon thread; a session's loop closes only with the session.

**L6. `818cddd1`: the per-process cap on tool calls left running is gone.** `crates/wasiverse/src/tools/bound.rs:18`. **READ.** Each run may leave four threads, and nothing bounds the sum across runs. A tool whose duration depends on its arguments lets hostile programs across many runs grow the host's thread count. The commit message says the cap was removed on purpose; I list it so the choice is seen.

**L22 (mine, found last). `818cddd1`: `make_snapshot(deadline_s=60)` now runs for up to 600 s.** `crates/wasiverse/src/front_door.rs:543-548`, `python/wasiverse/_snapshot.py:171`, `python/wasiverse/_validate.py:480`. **READ.** The front door replaces the deadline with 600 s whenever it equals the session default of 60 s, since it cannot tell "left alone" from "asked for 60". Before this commit Python had its own 600 s default and an explicit 60 meant 60. Now an unset value resolves to 60 in Python and an explicit 60 is the same value, so both become 600. Fix: pass no `deadline_s` key when it is unset, and have the front door apply 600 s only to an absent deadline.

**L7 to L15 (fork, item 4, lines at `c545f67c` unless said).**
- L7. `6737e5aa`: `runWasm` accepts `snapshot` and ignores it (`index.cjs:134-138`, `:701-706`). **EXECUTED** (fork). Fix: drop `"snapshot"` from `KEYS.run` and `KEYS.session`.
- L8. `6737e5aa`: `lib/errors.cjs:113-144` dropped `EBADF` and `ELOOP`, and `lib/mounts.cjs:127` still throws `EBADF`, which now reads as `EIO` and a fault. **EXECUTED** (fork). The test at `test/node_bun.test.mjs:314-325` asserts only the exit code.
- L9. `d35cc813`: `a_close_during_a_step_closes_after_it_and_nothing_waits_on_the_step` (`test/node_bun.test.mjs:1247-1252` at `d35cc813`) was weakened from three exact assertions to "null or any string" and "may throw anything". **READ** (fork). The commit message does not say so.
- L10. `fdf694a5`: the folder download test covers only failure (`test/node_bun.test.mjs:1207-1212`); it would pass if `fromDir` were dropped. **READ** (fork).
- L11. `fdf694a5`: `fromDir: ""` is accepted and means the working directory (`index.cjs:684-685`, `wasiverse-catalog/src/download.rs:150`). Files are still checked against pins. **READ** (fork).
- L12. `fdf694a5`: a mount handler that returns `fileType` or an unknown `kind` is read as a regular file with no error (`lib/mounts.cjs:60, 78, 138, 248, 336`). **READ** (fork).
- L13. Predates tonight and limits `d35cc813`: a turn the JavaScript layer abandons after a thrown answer leaves `turn` set, so `check` skips and `idleMs` never frees the session (`index.cjs:609-618`, `session.rs:233-238`). **READ** (fork).
- L14. `d35cc813`: the Rust test named for freed memory asserts nothing about it (`crates/wasiverse/tests/sessions.rs:610-623`). **READ** (fork).
- L15. `5391556f`, `6737e5aa`: no Node test sees `cut: true` or `stream: "stderr"`; the unknown-key test covers a run and a session, not a turn or `makeSnapshot`. **READ** (fork).

**L16 to L21 (fork, items 5 and 6).**
- L16. A caller's catalogue can name a file outside the store with an absolute or `..` `local_path` (`wasiverse-catalog/src/store.rs:74-80`, `wasiverse-manifest/src/lib.rs:210-229` at `a7a29a19`). It predates tonight; `cae3467b` made `Catalogue::from_toml_str` public. The catalogue is the host's own input and files are hashed. **READ** (fork).
- L17. `03273ac2` weakened `test_installed_reads_presence_only`: its remaining audit hook cannot see the Rust file opens (`tests_wasiverse/test_catalog_and_manuals.py:152-176`). **READ** (fork).
- L18. `03273ac2` says a full pool raises `PoolExhausted`, and no test raises it. **READ** (fork).
- L19. `950aacf5`: the usage text says the program sees only the variables named, but the front door adds `HOME`, `TMPDIR`, `PYTHONTZPATH`, and `PWD` for Python (`program.rs:511-519`). No host variable leaks. The test covers `--wasm` only. **READ** (fork).
- L20. `2fa595bf`: no Python or Node test reads `engine_version`; the comment at `wasiverse-core/src/snapshot.rs:28-31` is stale. **READ** (fork).
- L21. `cae3467b`: `StoreError::source()` skips a level, so a chain printer shows the reason twice. **READ** (fork).

## Checked and found sound

- **Slot counting (item 1).** `_Call.abandon` and the thread's end share one lock, so `left()` always comes before `ended()`, and each happens once per call (`_door_tools.py:254-281`). The async path adds one done callback per timed-out task (`:441`). `Answer::Timeout`, `Cancelled`, and `Ended` are accepted only while a gate or tool waits; any other pairing is refused before a slot is counted (`drive.rs:586-618`). A refused fifth call counts no slot. The Rust `Finished` guard and `on_a_thread` agree under the slot mutex (`bound.rs:88-216`). Python threads touch only the `Arc` counter after the session is gone. `tests_wasiverse/test_sessions_snapshots_wasm_cli.py:381` checks the fifth-call refusal, and the new test checks the release.
- **Item 2.** A copied frame is counted once, by the tool host or the results host, never both. A tool frame over 1 MiB or past the byte budget is refused by `ToolHost::admit` whether copied or not. `admit_uncopied` restores the byte budget it took.
- **Item 3.** All four hosts build the preset from `DeterminismConfig::deterministic` and an empty config from the derived default (tick 0, all false). The command's `--seed` alone keeps host clocks and `--virtual-clock` alone keeps the host's random source, both with sorted listings, fixed file details, and canonical NaNs. Every `Error` variant has a code; `Store`, `Io`, and `Prepare` steps other than `Reserved` fall to `RUNTIME`.
- **`28b1273d`.** The compare-and-swap loop equals the `fetch_update` it replaced and cannot go below zero. **`dd227dc4`**: both callers guard the range (fork).
- **`8ffa690f`.** The listing verifies the standard-library zip against its pin before opening it; a run still verifies the program file and the library (fork).
- **`03273ac2`.** A named store is read alone; the environment is read only for the default store (fork).
- **`2fa595bf`.** One reader, bounded first line, no panic on a hostile file (fork).
- **`d35cc813`.** `Session::check` runs only between turns and frees the store, the grant guard, and the open count (fork).

## Questions

1. Node: keys inside `determinism` are not checked, and a `determinism` that is not an object is silently the default (`index.cjs:94`, `crates/wasiverse-node/src/options.rs:238`). Should `{ sortReadDir: true }` be refused as other unknown keys now are?
2. With results on and `output_bytes=None`, `ResultHost::pre_copy_cap` is `None` and the engine's cap falls to `max_host_request_bytes`. Python passes `limits.host_request_bytes` straight through (`front.rs:617`). If that is `None`, is there any bound on a frame's copy before the tool host's 1 MiB check?
3. A gate left running after `Answer::Timeout` reads "timed out after N s" with the tool's own limit, which the gate never had (`host.rs:591-598`). Intended?
4. Since `03273ac2`, a network failure during `download` raises `wasiverse.NotInstalled` (`python/wasiverse/_download.py:62-76`). Is that the intended class? (fork)
5. `Session::close` on a session past its idle bound runs the program's shutdown and reports `closed`, while reading `endedReason` first gives `idle` with shutdown skipped. Is the order dependence intended? (fork)
6. Rust accepts `idle: Some(Duration::ZERO)`; Node refuses `idleMs: 0`. Should Rust refuse it? (fork)

## Coverage

- **Read in full by me:** `python/wasiverse/_door_tools.py`, `_drive.py`; `crates/wasiverse/src/tools/bound.rs`, `tools/host.rs`, `drive.rs`; `crates/wasiverse-py/src/front_tools.rs`, `front_session.rs`, `front.rs` from line 225; the Rust diff and test of `6e1964da`; `results.rs` lines 100-420; `DeterminismConfig` and `Error::code`; the tests `818cddd1` added to `test_sessions_snapshots_wasm_cli.py`.
- **Skimmed by me:** `python/wasiverse/_session.py` (turn start, finish, close); `session.rs` (open and `start`); `cli/run.rs` and Node `options.rs` (determinism only); `index.cjs` (determinism, `download`, constructor); `recipes/guest/host/display.py` (`_send`); `python/wasiverse/tools.py` (`_timeout`).
- **Read by the forks:** see their coverage in M3, L7 to L21. Fork findings were not re-verified except M3.
- **Not reached:** `_run.py`, `_mounts.py`, `_snapshot.py`, and `_wasm_run.py` changes in `818cddd1`; `tests_wasiverse/test_grants_and_mounts.py` additions; `tools/json.rs` and `tools/schema.rs` beyond greps; `front.rs` lines 1-224; Node's `lib/tools.cjs`, `src/worker.rs`, `process.rs`, `snapshots.rs`; `download.rs` internals; the docs changes; commit `a7a29a19` itself.
- **Executed:** two Python probes of the real `_door_tools.py` in a scratch copy. Nothing was built, and no real program or session was run.
