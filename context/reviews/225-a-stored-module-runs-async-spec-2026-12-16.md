# Review of 225 — A stored module runs async (before it is built)

- **Date:** 2026-12-16
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHCgwxD28BML2GbrPY; not the author
- **Reviewed:** `context/specifications/225-a-stored-module-runs-async.md` as drafted at `47396e9` on `wasiverse-build` (1,062 words), against `AGENTS.md`, `context/README.md`, `context/reviews/README.md`, `context/constitution.md`, `context/decisions.md` (2026-12-16), specifications 053 and 218, the memo `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md` (section 4) and its evidence (`p1_surface_and_utils`, `p3_errors_async_cancel`), and the code: `python/wasiverse/_wasm_run.py`, `_runner.py`, `_mounts.py`, `_validate.py`, `_types.py`, `_process.py`, `_session.py`, `crates/wasiverse-py/src/engine.rs` and `convert.rs`, `crates/wasiverse-core/src/cache.rs` and `lib.rs`, `tests_wasiverse/public_api.txt` and the `run_wasm` tests.
- **Run:** none (a review before build; nothing dispatched, no `gh`).
- **Box:** 25 minutes for a parallel-safe specification; exceeded to run the probes below.
- **Re-ran:** probes under `build/review-225/` (git-ignored) with the wheel installed from `47396e9`, each `uv run --no-sync python <script>`, all exit 0 (EXECUTED): `probe1.py` (async `host=`, where the entrypoint is checked, argument types, the refusal predicate, the cache across engines, two threads compiling the same bytes); `probe2.py` (a task cancelled while a compile runs on an executor); `probe3.py` (a read-only mount whose provider has an async write half); `probe4.py` (can a test patch the native compile); `probe5.py` (a `Session` over an async provider, through `run_async` and `run`); `scan_spec.py` (`scan.spec_shape_errors` → `[]`, `scan.open_question_hits` → `[]`); `grep -iwF -f` of `context/embedders.txt`'s names over the specification → no hit.

Labels: EXECUTED, run here by the probes above; READ, read in the file cited; INFERRED, reasoned from the two.

## Acceptance criteria against evidence

1. Async provider at `/` reads and prints a file — testable and sufficient for decisions 1 and 3's provider half (INFERRED; `_call_async` awaits an awaitable answer, `_mounts.py:270-289`, READ).
2. Every existing `run_wasm` check through both entries — partly met: the existing checks (13 calls across four files, READ) cover exit codes, the import refusal, `allow_host_door`, `memory_bytes`, `root` and `determinism`, not `fuel`, `deadline_s`, `output_bytes`, `max_file_calls` or `max_open_files`; those checks must be written, and the criterion says "existing" (Finding 11).
3. A spy records the compile's thread — writable: `_wasm_run._prepare_wasm_target` and `_load_wasm_bytes` are module functions a test can wrap; the native method cannot be patched on an engine instance, only on its class (EXECUTED, `probe4.py`) (Finding 12).
4. A bad argument raises before the executor gets work — not met as written: an unknown `entrypoint` is any string other than `command` and `reactor`, taken as an export name (`convert.rs:290-294`, READ), and is known only after the module is compiled (EXECUTED, `probe1.py`: `entrypoint="bogus"` raised `missing required guest export` after the compiled count rose by 1) (Finding 2).
5. Cancel leaves no session and no tool thread, and the provider record grows by nothing — testable, but cannot fail for a compile thread left running: `stats()` counts tool threads and sessions, not executor workers, and a call without `tools=` has no tool thread (EXECUTED, `probe2.py`) (Finding 3).
6. A second run through the other entry compiles nothing — testable when both calls use one engine; it fails across engines (EXECUTED, `probe1.py`) (Finding 9).
7. Sync calls refuse an async method; a plain method returning an awaitable keeps its fault — the `run_wasm` half is testable; the `run` half's "`stats()` shows nothing compiled" cannot catch a misplaced check, since a catalogue program is loaded or reused, never compiled in the process (`_process.py:173-199`, READ) (Finding 6).
8. A `Session` over an async provider through `Session.run_async` works as today — met today (EXECUTED, `probe5.py`: exit 0, `b'abc\n'`, one read recorded); it needs a new check, since none in `tests_wasiverse/` mounts an async provider in a session (READ).
9. The snapshot shows `run_wasm_async`; `tests/lint` passes; no elapsed-time assertion — testable.

No criterion pins decision 9 (output while the call runs, `OutputFeed`), decision 5's behaviour when the cancel arrives during the compile, or decision 3's `host=` (Findings 1, 3, 5).

## Findings, most severe first

1. **High: decision 3's async `host=` is false against the code and contradicts specification 053** (`225:13`, `225:43`; `_validate.py:341-349`; `_runner.py:957`; `_wasm_run.py:78`). Every one-shot entry, `run_async` included, passes `host=` through `_check_sync_host`, which raises "raw host= callback must be synchronous; use tools= for async handlers"; specification 053 made that refusal and put async door work on `tools=`, which `run_wasm` does not take. EXECUTED (`probe1.py`): `run_wasm(..., host=async_fn)` and `run_async(..., host=async_fn)` both raise that `TypeError`. A builder who follows decision 3 must either loosen the refusal for one entry, so the twin and `run_async` differ, or find the decision unbuildable mid-build. The out-of-scope item "a refusal of an async `host=` in a sync call" describes a refusal that already exists in all four entries. Smallest change: decision 3 reads "Providers may be sync or async, as with `run_async`. `host=` stays synchronous and is refused by the same check `run_async` uses; async work through the door goes through `tools=`, which neither `run_wasm` entry takes."; delete the out-of-scope item; add to criterion 2 that `run_wasm_async(..., host=<async def>)` raises `TypeError` before the executor gets work.

2. **High: criterion 4 cannot be met for "an unknown `entrypoint`", and three checks it needs sit inside the step decision 4 moves to the executor** (`225:50`, `225:33`; `_wasm_run.py:24-27,46-48`; `convert.rs:290-294`). An entrypoint names an export; whether it exists is known only once the module is compiled (EXECUTED, `probe1.py`). The obvious way to make the criterion pass, a list of accepted names, would refuse the named exports `run_wasm` accepts today. Today nothing in Python checks `entrypoint` at all, `wasm`'s type is checked by `os.fspath` inside `_load_wasm_bytes`, and `allow_host_door`'s type inside `_prepare_wasm_target` (EXECUTED, `probe1.py`: `wasm=5` and `allow_host_door=1` raise `TypeError` from those functions); moved to the executor as drafted, each would raise after scheduling. A path that does not exist raises `FileNotFoundError` from the read, which is on the executor by decision 4. Smallest change: the Design names the calling-thread checks: `argv`, `entrypoint` a non-empty `str`, `wasm` bytes-like or a path-like (`os.fspath` succeeds), `allow_host_door` a `bool`, `host` synchronous, mounts, limits, `on_output`; it says a missing file and a missing export raise from the executor's work; criterion 4 names "a wrong type for `argv`, a non-`str` `entrypoint`, `wasm=5`, `allow_host_door=1`" and drops "an unknown `entrypoint`".

3. **Medium: decision 5 does not say what a cancel during the compile does, and criterion 5 cannot see a thread left behind** (`225:15`, `225:51`). Awaiting `loop.run_in_executor` and cancelling the task raises `CancelledError` at once while the compile goes on in the worker; a Cranelift compile cannot be stopped. EXECUTED (`probe2.py`): `CancelledError` was raised with the compile unfinished, `stats()` showed `tool_threads_running 0` and `sessions_open 0`, and the compile finished after, raising `compiled` by 1. So "leaves no thread behind" is false for the plain design, and the criterion passes anyway. Specification 218, decision 7, chose to wait for the in-flight executor slice (`_drain_in_flight`, `_runner.py:688-697`). "No provider method is called after the cancellation completes" is achievable: providers run only in machine steps, on the loop (INFERRED, `_runner.py:700-745`). Smallest change: decision 5 adds "A cancel during the compile waits for it to finish, shielded as the run's own slices are, starts no machine, and then raises `CancelledError`."; criterion 5 adds a case that cancels while a test-owned executor holds the compile on a `threading.Event`, then counts: every future that executor was given is done when `CancelledError` reaches the caller, and `_runner._start_prepared_run` was called zero times.

4. **Medium: decision 6 does not say which methods it checks or by what test, and as worded it refuses runs that complete today** (`225:16`, `225:35`). "For each method name of the protocol the provider implements" covers a read-only mount whose provider also has an async write half, which the run never calls. EXECUTED (`probe3.py`): such a run through `run_wasm` exits 0 with `b'cba\n'` and no fault. `inspect.iscoroutinefunction` misses an object whose `__call__` is `async def`; the repository already has `_types._is_async_callable` (`_types.py:445-448`), which the `host=` and `on_output` checks use and which catches it (EXECUTED, `probe1.py`: bound `async def`, `staticmethod`, `functools.partial` of one, and an async `__call__` object are caught; a sync wrapper made with `functools.wraps`, an async generator method and a lambda returning a coroutine are not, and keep decision 7's recorded fault). wasi-python's own refusal checked only the methods the mount's `writable` flag reaches (`src/wasi_python/_places.py:254-263`, READ). Decision 6's reason ("every file call of such a run is certain to fail") holds only when every reachable method is async; for a mixed provider, every call to that one method fails. No existing check breaks: the `bad answer: coroutine` checks pass a lambda returning a coroutine (`tests/checks/test_v1_2_hostile_guest.py:1955,3048`, READ), which decision 7 keeps. Smallest change: decision 6 reads "for a `Mount`, the methods `_check_mounts` requires of it (`stat`, `list`, `read`, and the write half when `writable`); for a `HandleMount`, the fourteen methods of `HandleFileProvider` (those that change files only when `writable`, as the native side reaches them); optional handle methods are not checked; the test is `_is_async_callable`"; its reason reads "every call of that method is certain to fail"; the Kind line adds "a sync run over such a provider that completes today, because it never calls the async method, now raises".

5. **Medium: decisions 2 and 9 name no shared code after the target is ready, and no criterion pins decision 9** (`225:12`, `225:19`, `225:33`). "The path `run_async` takes" is not a function: `_run_async_impl` (`_runner.py:1180-1207`) calls `_validate_and_prepare_run`, which resolves a catalogue program, then drives and cleans up in one `try`/`finally` (machine close, router close, `OutputFeed._end`, private root). `_run_wasm_impl` already repeats the sync cleanup without the feed line. The twin would be the fourth copy, and the first that must remember `_end` and pass `asynchronous=True` to `_check_on_output` (`_validate.py:251-261`), or an `OutputFeed` is refused as on `run_wasm`. Smallest change: decision 2 names one helper, taken out of `_run_async_impl`, that drives a started run asynchronously and cleans up, called by `run_async` and by the twin; a criterion: "`run_wasm_async` with an `OutputFeed`: the chunks `follow` yields join to `Completed.stdout`, and `follow` ends".

6. **Medium: criterion 7 cannot show the refusal in `run` runs before any work** (`225:53`). A catalogue program is loaded from the cache or reused from `_pre_modules`, so `compiled` stays unchanged whether the check runs first or after `_resolve_run_target`; the check must also sit in `_validate_and_prepare_run`, shared with `run_async`, gated on `asynchronous=False`. Smallest change: criterion 7 counts calls to `_runner._resolve_run_target` (zero) for `run`, keeps the compiled count for `run_wasm` with bytes not run before, and says "unchanged" for both, since `stats()` is process-wide.

7. **Low: the intent promises more than decision 6 delivers.** `Session.run`, `make_snapshot` and `make_package_snapshot` are sync calls with `mounts=` and the same certain failure (EXECUTED, `probe5.py`: `Session.run` exit 1, `[Errno 29]`, fault `bad answer: coroutine`). Leaving `Session` alone is defensible, since one session serves both drivers, but a per-turn refusal in `Session.run` is the same check. Fix text: the intent's second sentence reads "a caller who passes an async provider to `run` or `run_wasm` is told so at once"; Out of scope names `Session.run`, `make_snapshot` and `make_package_snapshot` with that reason.

8. **Low: decision 4 is stricter than its words can make it, and stricter than `run_async`.** The native `prepare_arbitrary_wasm` copies the bytes and hashes them with SHA-256 while it holds the GIL (`engine.rs:118-129`, READ), so the loop's thread stalls for that much even when the call runs on the executor; `run_async` itself resolves and loads its program on the loop (`_runner.py:1184`, `936-975`, READ). A bytes-like `wasm` copied on the executor can be changed by another task before the worker starts (INFERRED). Fix text: decision 4 adds "A bytes-like module is copied on the calling thread, so the module run is the one passed. The native step still hashes the bytes under the GIL."

9. **Low: the compiled-module cache is per engine** (`225:18`; `lib.rs:60,108`; `_process.py:118-171`). `memory_bytes` above 1 GiB and `canonicalize_nans` each pick another engine with its own cache. EXECUTED (`probe1.py`): a second same-engine run compiled 0; the same bytes with `memory_bytes=2 GiB` compiled 1, and with `canonicalize_nans=True` compiled 1. Fix text: decision 8 ends "when both calls give the same `memory_bytes` class and `determinism`"; criterion 6 says so.

10. **Low: the out-of-scope shared compile is safe, and the specification can say why.** The cache's lock is not held across the compile, and an entry is inserted once (`cache.rs:612-660`, READ). EXECUTED (`probe1.py`): two threads preparing the same new bytes at once compiled twice with no error, and a third call compiled 0. Fix text: the out-of-scope item adds "two such calls each compile; the cache keeps one".

11. **Low: criterion 2 calls new checks existing.** Fix text: "Each existing `run_wasm` check, and one new check for each of `fuel`, `deadline_s`, `output_bytes`, `max_file_calls` and `max_open_files`, runs through both entries and gives equal `exit_code`, `stdout`, `stderr`, `trapped` and `fuel_used`."

12. **Low: criterion 3 should name its seam.** Fix text: "A wrapper around `_wasm_run._prepare_wasm_target` and `_wasm_run._load_wasm_bytes` records `threading.get_ident()`; it never equals the loop's thread."

13. **Low: the Kind line does not give the snapshot line** (`context/README.md`, the rule for a change to a public API snapshot). Fix text: the Kind line quotes the `async def run_wasm_async(...)` line it adds to `tests_wasiverse/public_api.txt`, with `executor=None` in `cancel=None`'s place.

## Constitution checks

- §4.4 (two channels): holds; the door and `allow_host_door` are unchanged, and Finding 1 keeps 053's refusal of an async raw `host=`.
- §4.5 (embedder-neutral): holds; no name from `context/embedders.txt` (EXECUTED).
- §4.9 (tests count): holds; every criterion counts calls, threads or bytes; Finding 3's case holds the compile on an `Event`, not a sleep.
- §4.10 (claims carry evidence): gap; decision 3's "as with `run_async`" is unlabelled and false (Finding 1).
- §4.13 (tooling): holds; no dependency added.
- §4.15 (safe by default): holds; decision 2 takes `run_wasm`'s limits and defaults unchanged.
- §5.2 (no open question): no question is written, but the cancel during the compile is left undecided (Finding 3).
- §5.6 (review before build): the claim that none is required is right; the specification changes no guest import or export, no artifact and no recipe, and is not structural: no module-level mutable or lock, no private engine API, no platform branch, `_runner.py` at 1,284 lines under the 1,500 ceiling, and `_run_wasm_impl` at 60 lines (READ). This review was asked for anyway.
- §7 never-do list: nothing tripped.
- Writing rules: header and sections present, no open question (EXECUTED), 1,062 words, under the 1,500.

## Premortem

1. The builder follows decision 3, finds `_check_sync_host` in the way, and loosens it for the twin, so `run_wasm_async` takes an async `host=` that `run_async` refuses, against 053 (Finding 1).
2. Criterion 4 is made to pass with an allowlist of entrypoint names, and named exports that work today are refused; or the `allow_host_door` and `wasm` type checks ride to the executor with the compile (Finding 2).
3. The twin awaits the compile unshielded: a cancelled task returns while a worker compiles, one slot of the bounded pool stays busy, and criterion 5 stays green because its counters cannot see executor workers (Finding 3). Close behind: decision 6 built with `iscoroutinefunction` over every protocol name refuses read-only mounts with an async write half (Finding 4).

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Finding 1 (High, an async `host=` contradicts specification 053): fixed in revised `225` (Decision 3: providers may be sync or async and `host=` stays synchronous; Criterion 4 refuses an `async def` `host=`).
2. Finding 2 (High, criterion 4 and the checks inside the step moved to the executor): fixed (Decision 4 lists what runs on the calling thread, a non-`str` `entrypoint`, `wasm=5`, `allow_host_door=1` and an async `host=`, and what runs on the executor; Criterion 4 names those cases and no longer asks for "an unknown `entrypoint`" before the compile).
3. Finding 3 (Medium, a cancel during the compile): fixed (Decision 5: the cancel waits, shielded, for the compile, starts no machine, then raises `CancelledError`; Criterion 6 holds the compile on an event and checks every future is done).
4. Finding 4 (Medium, which methods the sync refusal checks): fixed (Decision 6: the reachable methods by mount kind, the write half only when the mount is writable, tested with the existing `_is_async_callable`; Decision 7: what cannot be known beforehand keeps today's result; Criteria 9 and 10).
5. Finding 5 (Medium, no shared code named, decision 9 unpinned): fixed (Decision 2: one helper taken out of `_run_async_impl` drives and cleans up for both entries; Decision 9 and Criterion 7 pin output while the call runs).
6. Finding 6 (Medium, the refusal in `run` before any work): fixed (Criterion 9: bytes not run before, an empty provider record and an unchanged compiled count).
7. Finding 7 (Low, the intent promised more than decision 6): fixed (the Intent now matches Decisions 6 and 7).
8. Finding 8 (Low, decision 4 stricter than its words): fixed (Decision 4: a bytes-like module is copied on the calling thread, and the compile, the read and the import check run on the executor; Criterion 3 names the two functions it wraps).
9. Finding 9 (Low, the cache is per engine): fixed (Decision 8: shared between the two entries for the same `memory_bytes` class and `determinism`; Criterion 8).
10. Finding 10 (Low, why the shared compile is safe): fixed (Decision 8 and the Scope's out-of-scope line).
11. Finding 11 (Low, criterion 2 called new checks existing): fixed (Criterion 2: each existing check, and one new check for each named limit).
12. Finding 12 (Low, criterion 3's seam): fixed (Criterion 3 names `_wasm_run._prepare_wasm_target` and `_wasm_run._load_wasm_bytes`).
13. Finding 13 (Low, the Kind line and the snapshot line): fixed (the header's Kind line; Criterion 11).

## Verdict

Does not land yet: Findings 1 and 2 (High: decision 3's async `host=` contradicts the code and specification 053; criterion 4's unknown entrypoint cannot be checked before the compile, and three argument checks would move to the executor) and Findings 3 to 6 (Medium: cancel during the compile, decision 6's methods and predicate, the shared async path and `OutputFeed`, criterion 7's counter).

## Round 2

- **Date:** 2026-12-16
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHCgwxD28BML2GbrPY; not the author
- **Reviewed:** revised `context/specifications/225-a-stored-module-runs-async.md` at `ec43638` (60 lines, 1,432 words) against every round-1 finding and the Disposition, and against `python/wasiverse/_runner.py`, `_validate.py`, `_wasm_run.py`, `crates/wasiverse-wasi-p1/src/state.rs` and `context/specifications/222-a-call-names-its-working-directory.md`.
- **Run:** none (a review before build; nothing dispatched, no `gh`).
- **Box:** 15 minutes (round-2 verification); finished within box.
- **Re-ran:** `build/review-225/scan_spec.py` on the revision (EXECUTED) → `spec_shape_errors` `[]`, `open_question_hits` `[]`; `grep -iwF -f` of `context/embedders.txt`'s names → no hit (EXECUTED). Round 1's probes stand for the behaviour the revision now cites (`probe1.py` to `probe5.py`); no new probe was needed.

### Round 1's findings against the revision

1. Finding 1 (High, async `host=`): fixed (READ, Decision 3, line 13; Depends on, line 6; Criterion 4, line 49). `host=` stays synchronous under the check every entry uses, as `_validate.py:341-349` does; the out-of-scope item that described a missing refusal is gone.
2. Finding 2 (High, criterion 4 and the checks inside the executor's step): fixed (READ, Design, line 32; Criterion 4, line 49). The calling-thread list names `entrypoint` as a non-empty `str`, `wasm` bytes-like or path-like and `allow_host_door` a `bool`; the missing file and the missing export are said to raise from the executor's work; "an unknown `entrypoint`" is dropped. R2-4 notes one small change of behaviour this brings to `run_wasm`.
3. Finding 3 (Medium, cancel during the compile): fixed (READ, Decision 5, line 15; Criterion 6, line 51). The shielded wait matches spec 218's drain (`_runner.py:688-697`) and the criterion counts a test-owned executor's futures and calls of the start function. R2-3 notes one case it leaves open.
4. Finding 4 (Medium, decision 6's methods and predicate): fixed (READ, Decisions 6 and 7, lines 16-17; Criteria 9 and 10, lines 54-55). `Mount` follows `_check_mounts` (`_validate.py:125-132`), the predicate is `_is_async_callable` (`_types.py:445-448`), the read-only mount with an async write half keeps running, and the reason now reads "every call of that method". R2-2 asks that the `HandleMount` list be named.
5. Finding 5 (Medium, shared async path and `OutputFeed`): fixed (READ, Decision 2, line 12; Decision 9, line 19; Criterion 7, line 52). The helper's `finally` holds the four cleanups `_run_async_impl` has today (`_runner.py:1201-1207`). R2-1 notes a misplaced word in the Design.
6. Finding 6 (Medium, criterion 7's counter): fixed (READ, Design, line 34; Criterion 9, line 54). `run` counts zero calls of the function that resolves its program, and the check sits before it in `_validate_and_prepare_run`, gated on the sync entry.
7. Finding 7 (Low, the intent): fixed (READ, Intent, line 23; Scope, line 42).
8. Finding 8 (Low, decision 4's words): fixed (READ, Decision 4, line 14; Scope, line 42).
9. Finding 9 (Low, the cache per engine): fixed (READ, Decision 8, line 18; Criterion 8, line 53). Only `canonicalize_nans` among the determinism fields picks the engine (`_process.py:134`), so "the same `determinism`" is stricter than needed and still correct.
10. Finding 10 (Low, the shared compile): fixed (READ, Decision 8, line 18; Scope, line 42).
11. Finding 11 (Low, criterion 2): fixed (READ, Criterion 2, line 47).
12. Finding 12 (Low, criterion 3's seam): fixed (READ, Criterion 3, line 48).
13. Finding 13 (Low, the snapshot line): fixed (READ, Kind, line 5; Criterion 11, line 56). The line is given as `run_wasm`'s with `kw:executor=None` in `kw:cancel=None`'s place, which fixes it exactly.

Specification 222: no matching sentence is missing. 225's Depends on line (line 6) already says "whichever lands second gives `run_wasm_async` the `cwd` argument", the same rule 222 states (222, line 6), and neither is built at `ec43638` (`run_wasm` has no `cwd`, READ). R2-5 asks that the second to land also carry the argument into the snapshot line and criterion 2.

### Findings, round 2

No High, no Medium. Five Low notes, each answerable in writing or in `context/` alone, need no third signing (constitution §5.6):

1. **Low (R2-1): the `asynchronous` flag belongs to `on_output`'s check, not the mounts'** (`225:32`). `_check_on_output(value, asynchronous=...)` is what accepts an `OutputFeed` (`_validate.py:251-261`); `_check_mounts` takes no such flag. Fix text: "the mounts; the limits; `on_output`, with `asynchronous=True` for the twin so that an `OutputFeed` is accepted."
2. **Low (R2-2): name the `HandleMount` methods decision 6 checks** (`225:16`). "Those that change files" leaves `sync`, `set_flags` and `close` (whose `commit` writes) to the builder. A read-only mount's descriptors lack the write rights (`crates/wasiverse-wasi-p1/src/state.rs:372`, READ), so the provider's write methods are not reached there (INFERRED). Fix text: "always `open`, `read_at`, `stat_handle`, `close`, `readdir_page`, `stat_path` and `set_flags`; when writable also `write`, `set_size`, `sync`, `mkdir`, `unlink`, `rmdir` and `rename`", adjusted to what the rights table shows at build.
3. **Low (R2-3): say what a compile error after a cancel raises** (`225:15`). A compile that fails while the cancel waits could surface either error. `_drain_in_flight` drops the slice's error and the cancel is re-raised (`_runner.py:688-697`). Fix text: "If the compile fails while the cancel waits, `CancelledError` is raised and the compile's error is dropped."
4. **Low (R2-4): the shared checks change `run_wasm`'s error for an empty or non-`str` `entrypoint`** (`225:32`). Today `entrypoint=""` becomes a named export and fails after the compile with `RuntimeError` (`convert.rs:290-294`, READ; `probe1.py` showed the same path for `"bogus"`). Fix text: the Design adds "a non-`str` `entrypoint` raises `TypeError` and an empty one `ValueError`, from both entries, before the compile."
5. **Low (R2-5): the second of 222 and 225 to land carries `cwd` everywhere 225 lists arguments** (`225:5-6`, `225:47`). Fix text: the Depends on sentence adds "and adds `kw:cwd=None` to the snapshot line and a `cwd` check to criterion 2's list."

### Constitution checks

- §4.4, §4.5, §4.9, §4.10, §4.13, §4.15, §5.2, §5.6 and §7 hold on the revision (READ): `host=` keeps 053's refusal, no embedder name (EXECUTED), every criterion counts and none times, the cancel during the compile is decided, and the claim that no review before build is required stays right.
- Writing rules: header and sections present, no open question (EXECUTED), 1,432 words, under the 1,500.

### Verdict, round 2

Lands: both High and all four Medium findings of round 1 are closed in the revised specification, and the seven Lows with them; the five round-2 Lows (R2-1 to R2-5) are written-in text that needs no third signing.
