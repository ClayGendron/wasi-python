# Review of 225 — A stored module runs async

- **Date:** 2026-12-16
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `48fcff1` (round 1) and the fix commit `994524e` (round 2) on `claude/gracious-thompson-oz1qg2`, against specification 225, its pre-build review, `AGENTS.md` and this folder's README; the code read in place: `python/wasiverse/_wasm_run.py`, `_runner.py`, `_validate.py`, `_mounts.py`, `_types.py`, and `crates/wasiverse-wasi-p1/src/{state,types}.rs`, `syscalls/path.rs`, `syscalls/fd/lifecycle.rs`.
- **Run:** none; the branch has no pull request run. Nothing dispatched, no `gh`.
- **Box:** 25 minutes (parallel-safe); exceeded for probes.
- **Re-ran:** (EXECUTED) `pytest tests_wasiverse -q` → 117 passed, 2 skipped (built guests absent), exit 0; `mypy --strict python/wasiverse` → 0 issues in 19 files; `ruff check` and `ruff format --check` on `python/` and `tests_wasiverse/` → clean; `pytest tests/lint -q` → 14 passed. Probes in `build/review-225/`: `probe_leaks.py`, `probe_root.py`, `probe_refusal.py`, `probe_unretrieved.py` (under `-X dev`), and `mutants.py`, a pytest plugin that applies one mutation and reruns `test_wasm_run_async.py`.

Labels: EXECUTED, I ran it; READ, I read the file cited; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. Async provider at `/` — met: `test_an_async_provider_at_root_serves_a_stored_module` checks stdout and one read (EXECUTED).
2. Both entries agree — met: the eleven existing `run_wasm` calls go through `run_wasm_both` or `raises_both` with their exception types, `match` texts and assertions kept (READ); `test_each_limit_gives_the_same_result_through_both_entries` covers the five limits (EXECUTED). Nothing weakened; one rerouted check proves less for the async entry (Finding 3).
3. Compile off the loop — met, and the test can fail: the `onloop` mutant fails it (EXECUTED); bytes, `Path` and `str` covered.
4. Bad arguments before any submission — met: six cases, `CountingExecutor.futures == []` (EXECUTED).
5. Cancel of a running guest — met as written; two of its three checks cannot fail (Finding 1). The behaviour holds: a guest reading in a loop had 5 provider calls at `CancelledError` and 5 after fifty more loop turns (EXECUTED, `probe_leaks.py` §4).
6. Cancel during a held compile — met, and the test can fail: the `unshielded` mutant fails both cases (EXECUTED). A cancel landing after the compile finished but before the task resumed raised `CancelledError` with zero machine starts (EXECUTED, §3); a double cancel over a failing compile raised `CancelledError` and asyncio logged no unretrieved exception (EXECUTED, `probe_unretrieved.py`).
7. `OutputFeed` — met (EXECUTED). `follow(task)` also ends on the task, so the test passes with `_end` made a no-op (EXECUTED, `noend` mutant); nothing observable is lost. After a failed compile `follow` ends and no root is left (EXECUTED, §2).
8. Shared cache — met in both orders (EXECUTED).
9. Sync refusal before work — met: empty record, unchanged compiled count, zero `_resolve_run_target` calls (EXECUTED); the `norefuse` mutant fails 16 tests (EXECUTED).
10. What still runs — met, the `Session` case included, which ran with artifacts (EXECUTED).
11. Snapshot and lint — met: one line, `run_wasm`'s with `kw:executor=None` for `kw:cancel=None` (READ); lint passes (EXECUTED); no elapsed-time assertion (READ).

Decisions: 1, 3, 4 and 9 hold (READ). 2 holds: `_drive_async_and_clean_up` is the one cleanup (READ). 5, 7 and 8 hold (EXECUTED above). 6: the lists match the adapters' calls; on a read-only mount `sync` is refused in `lifecycle.rs` and `mkdir`, `unlink`, `rmdir`, `rename` and write opens in `path.rs` before dispatch, and `set_flags` needs a right outside `WRITE_MASK` (READ). `Session` and both snapshot makers never call `_check_sync_providers` (READ). The predicate refuses an async function, a `partial` of one, async static and class methods, `AsyncMock` and an async `__call__`; a `partial` of an async-`__call__` object, a `wraps` sync wrapper, an async generator and a lambda returning a coroutine keep their recorded fault; a `MagicMock` provider runs (EXECUTED, `probe_refusal.py`).

Scope and rules: no `cwd`; nothing in scope missing; the docs say what the Design lists and name no number (READ). No module-level mutable (new names are tuples), no platform branch, no private API; no function past 80 lines in the changed files and `_runner.py` at 1,304 lines (EXECUTED, AST scan); no added comment names a specification, review or `context/` path (EXECUTED, grep).

## Findings, most severe first

1. **Low: criterion 5's test cannot fail on what it checks after the cancel** (`tests_wasiverse/test_wasm_run_async.py:150-175`). `cat_module(spin_after=True)` makes no file call after it prints. `run_wasm_async` opens no session and runs no tool thread. So "no call after the cancel", `sessions_open == 0` and `tool_threads_running == 0` all hold whether or not the guest stops (INFERRED from `_stored_modules.py:124-160` and READ). The guarantee does hold, both by structure and in a probe: a provider is called only from the drive coroutine on the loop, which has exited when `CancelledError` reaches the caller (READ, `_runner.py:758-815`), and a looping guest's calls stopped at the cancel (EXECUTED). Failure: an implementation that left the drive running as a detached task would keep this test green. Fix text: drive a guest that opens and reads in a loop, like `loop_cat` in `build/review-225/probe_leaks.py`, cancel after the first output, and compare the provider's record after a few more loop turns.
2. **Low: a reused `OutputFeed` leaves a private root on disk, and the reuse is found only after the compile** (`python/wasiverse/_runner.py:1112-1115`, `_wasm_run.py:144-160`). `_start_prepared_run` claims the feed after `_prepare_filesystem_layout` has made the private root, so `_claim`'s `TypeError` skips every cleanup. Failure (EXECUTED, `probe_root.py`): two `run_wasm_async(..., on_output=feed, root=True)` calls with one feed made two roots, cleaned one, and left `/tmp/wasiverse-root-*` behind. The second call compiled before it refused (READ, `_wasm_run.py:206-223`). The same order exists for `run_async` since 218 (READ), so this is old, but the new entry makes it reachable from a new place. Fix text: claim the feed before the layout is prepared, for example by moving `_claim()` ahead of `_prepare_filesystem_layout` in the callers or by catching the exception in `_start_prepared_run` and cleaning the private root. For the twin, claiming in `_check_wasm_call` would also refuse a reused feed on the calling thread.
3. **Low: one rerouted check runs the async entry on a root that the sync entry already made** (`tests_wasiverse/test_grants_and_mounts.py:550-552`). `run_wasm_both(minimal_wasm, root=sibling_root)` creates `sibling_root` in its sync run first, so `assert sibling_root.is_dir()` cannot show that `run_wasm_async` creates a missing root (READ). Nothing was weakened for `run_wasm`. Fix text: give the async entry its own missing path, for example `run_wasm_through_async(minimal_wasm, root=sib_parent / "sibling_missing_root_async")`, and assert that it is a directory afterwards.
4. **Low: Mount's method names now live in two modules** (`python/wasiverse/_validate.py:34-35`, `_mounts.py:32-33`). `_MOUNT_READ_METHODS` and `_MOUNT_WRITE_METHODS` repeat `_mounts._READ_METHODS` and `_WRITE_METHODS`, and the handle lists repeat the names that `_HandleMountAdapter._invoke_op` calls (READ). A method added to the dispatcher and not to the list would escape the refusal without anything failing. Fix text: keep one tuple per kind next to the adapter that calls those methods and import it into `_validate.py`, or answer in writing that the two are meant to stay apart.

## Constitution checks

- §4.4: holds; `host=` keeps 053's synchronous check in both entries (EXECUTED, criterion 4).
- §4.9, §4.10: hold; tests count futures, calls and compiles; Finding 1 names the vacuous checks.
- §4.13, §4.15: hold; no dependency; limits through the same `_check_limits` (READ).
- §5.6: no pre-build review was required; not structural (above).
- §7: nothing tripped; no judge file or `context/progress/` edited (READ). Trailer `Claude Opus 5.5` (READ).

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Finding 1 — fixed in `994524e`: criterion 5's test now drives `cat_module(repeat=True)`, which opens and reads in a loop. It takes the provider's record when `CancelledError` reaches the caller and then runs a second guest to twenty file calls on the same loop and pool, so a guest left running fails it; under the mutation that left the drive detached, it went red with 11 more reads.
2. Finding 2 — fixed in `994524e`: `_validate._claim_output_feed` claims the feed on the calling thread, after every other argument check and before anything is resolved, compiled, laid out or scheduled, in `_check_wasm_call` and `_validate_and_prepare_run`. `_start_prepared_run` no longer claims, a call that fails after claiming ends its feed (`_runner._ending_feed_on_failure`), and `Session.run_async` claims in `_start_turn_machine` as before. New checks: `test_a_reused_output_feed_is_refused_before_any_work[run_wasm_async, run_async]` (no work for a test-owned executor, no `wasiverse-root-*` under a `tmp_path` set as `tempfile.tempdir`) and `test_a_failed_call_ends_the_feed_it_claimed`.
3. Finding 3 — fixed in `994524e`: the async entry runs on its own missing `sibling_missing_root_async`, which the test asserts does not exist before and is a directory after.
4. Finding 4 — fixed in `994524e`: the Mount names (`_READ_METHODS`, `_WRITE_METHODS`) and the new `_HANDLE_READ_METHODS` and `_HANDLE_WRITE_METHODS` are defined once in `_mounts.py`, next to the adapters that call them. `_validate.py` imports them (no import cycle), and its copies are gone.

Reviewer, round 2: dispositions 1 to 4 confirmed (below).

## Round 2

- **Reviewed:** `git show 994524e` whole, and every path that takes an `OutputFeed`: `_validate_and_prepare_run` (`run_async`), `_check_wasm_call` and `_run_wasm_async_impl` (`run_wasm_async`), `_session.py:735-737` (`Session.run_async`, unchanged), and the two callers of `_start_prepared_run`.
- **Re-ran:** (EXECUTED) `pytest tests_wasiverse -q` → 121 passed, 1 skipped, exit 0 (the skip count differs from the builder's because guests were appearing under `build/guests/` meanwhile; a later rerun failed only `test_embedded_catalog_resolves`, on a SHA-256 mismatch of a `wasiverse-utils.wasm` being rebuilt by other work at 22:06, a test this change does not touch); `mypy --strict` → 0 issues; `ruff check`, `ruff format --check` → clean; `tests/lint` → 14 passed. Mutants (`build/review-225/mutants.py`): `detach` (the drive left running as a shielded detached task) turns the criterion-5 test red, reproducing the builder's report; `lateclaim` (the round-1 order, claim inside `_start_prepared_run`) turns both cases of `test_a_reused_output_feed_is_refused_before_any_work` red; `noendfail` (`_ending_feed_on_failure` a no-op) turns `test_a_failed_call_ends_the_feed_it_claimed` red. Each new or reworked test can fail.

The feed (READ): it is claimed once per call, on the calling thread, after every argument check. A reused feed raises from the claim, outside the `with`, so a call never ends a feed another call owns. The `with` covers only the work before the run starts. The drive, which feeds the feed, runs after the `with` has closed, and the one helper ends the feed when the run ends. `_start_machine_or_cleanup` may also end it on a failed start; `_end` is idempotent. The sync entries refuse an `OutputFeed` in `_check_on_output`, so no sync path claims. `Session.run_async` still claims in its own turn start. No feed is left unclaimed, claimed twice or ended mid-run.

Behaviour change (INFERRED, accepted): a call that fails after the claim now uses its feed up and ends it. That covers missing artifacts, a compile error, a refused grant and a cancel during the compile. Before, a failure before the start left the feed unused and `follow` ended only on the task. A feed serves one call, as `_claim`'s message says, and a retry makes a new feed. Nothing documented changes.

Method tuples (READ): defined once in `_mounts.py`, beside the adapters, and imported into `_validate.py`. `_mounts.py` imports only `_types`, so there is no cycle.

The builder's residual (READ): between `_prepare_filesystem_layout` and `start_step_machine`, `_build_door_router` and `_build_run_config` contain no `raise` and read only checked values. The round-1 trigger, the late claim, is gone. No input to either entry reaches that window. It is a note for later, not a gap the specification should have closed. One trivial window remains: `process().get_executor()` runs after the claim and outside the `with` in `_run_wasm_async_impl`, and it raises only if a thread pool cannot be built.

No new finding.

## Verdict

Lands: all four round-1 Lows are closed in `994524e`; each fix is tested by a check that a mutation turns red, the feed is claimed once and ended once on every path, and no new finding stands.
