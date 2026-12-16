# 225: A stored module runs async

- **Status:** drafted 2026-12-16 on `wasiverse-build`; reviewed before build the same day (`../reviews/225-a-stored-module-runs-async-spec-2026-12-16.md`, "Does not land yet": two High, four Medium, seven Low); revised against all thirteen findings, and the review's Disposition says where each went. Round 2 of the review says it lands; its five Low notes are folded in. Built and reviewed 2026-12-16 on `claude/gracious-thompson-oz1qg2` (see Landing notes); not yet merged into `wasiverse-build`.
- **Owner:** Clay Gendron
- **Kind:** the Python host (`python/wasiverse/_wasm_run.py`, `_runner.py`, `_validate.py`). **Changes the public API:** it adds one line to `tests_wasiverse/public_api.txt`, `async def run_wasm_async(...)`, which is `run_wasm`'s line with `kw:executor=None` in the place of `kw:cancel=None`. And `run` and `run_wasm` now raise for one mistake over which a run completes today (decision 6). Not build-class. Not structural.
- **Depends on:** Specifications 053 (an async door goes through `tools=`; `host=` is synchronous) and 218 (the Python host; decision 7 there, a cancel waits for the slice in flight). It does not depend on 222; whichever lands second gives `run_wasm_async` the `cwd` argument, its snapshot line and a `cwd` check in criterion 2's list.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 4, and its evidence (`p1_surface_and_utils`, parts A and F, and `p3_errors_async_cancel`, EXECUTED on `923fbb2`); the pre-build review's probes (EXECUTED there). The owner's ruling of 2026-12-16 in `context/decisions.md`: "Add the async twin".

## Decisions

1. **The surface is `run_wasm_async`.** It takes `run_wasm`'s arguments with `executor` in place of `cancel`, exactly as `run_async` differs from `run`, and returns the same `Completed`. Why: an embedder whose file store is async can run every catalogue program today and no stored module (the memo, EXECUTED).
2. **One helper drives an async run and cleans up after it.** It is taken out of `_run_async_impl`: it drives a started run on the loop and, in one `finally`, closes the machine and the router, ends an `OutputFeed`, and removes a private root. `run_async` and `run_wasm_async` both call it. Why: the cleanup exists in three copies today, and a fourth written for the twin would be the first that must remember the feed (the review).
3. **Providers may be sync or async; `host=` stays synchronous.** A mount's provider may define `async def` methods, as with `run_async`. An async `host=` is refused by the check every entry already uses; async work through the door goes through `tools=`, which neither `run_wasm` entry takes (specification 053).
4. **The work that grows with the module runs on the executor.** Reading a module from a path, checking its imports and compiling it happen there. A bytes-like module is copied on the calling thread first, so the module that runs is the one that was passed. The native step still hashes the bytes while it holds the interpreter's lock; this specification does not change that. Why: a stored module can be megabytes, and an embedder's loop serves other callers meanwhile.
5. **Cancelling the task ends the guest and leaves nothing behind.** A cancel while the guest runs behaves as `run_async` does today (the memo, EXECUTED). A cancel during the compile waits for the compile to finish, shielded as a run's own slices are, starts no machine, and then raises `CancelledError`; a compile that fails meanwhile has its error dropped, as the drain of a slice in flight drops one. Why wait: a compile cannot be stopped, and raising at once leaves a worker running that no counter shows (the review, EXECUTED). No provider method is called after `CancelledError` reaches the caller.
6. **A sync one-shot call refuses a provider method it can never use.** `run` and `run_wasm` raise `TypeError` before any work when a method the run can reach is async. For a `Mount` the methods are those the mount check already requires: `stat`, `list`, `read`, and the write half only when the mount is writable. For a `HandleMount` they are always `open`, `read_at`, `stat_handle`, `close`, `readdir_page`, `stat_path` and `set_flags`, and when writable also `write`, `set_size`, `sync`, `mkdir`, `unlink`, `rmdir` and `rename`, the split the rights table in `crates/wasiverse-wasi-p1/src/state.rs` gives; the build confirms it against that table. Optional methods are not checked. The test is the host's existing `_is_async_callable`, which also catches an object whose `__call__` is `async def`. The message names the mount, the method and the async entry to use. Why: every call of that method is certain to fail, and today the guest runs to its end while the cause sits in `Completed.files.faults` as `bad answer: coroutine` (the memo, EXECUTED). A read-only mount whose provider has an async write half still runs, as it does today.
7. **What cannot be known beforehand keeps today's result.** A plain function that returns an awaitable, and a sync wrapper around an async function, stay a recorded fault and `EIO` in the guest.
8. **The compiled-module cache is shared between the two entries.** A second call with the same bytes compiles nothing when both calls select the same engine, that is the same class of `memory_bytes` and the same `determinism`. Two calls that arrive at once with new bytes each compile, and the cache keeps one; that is safe today (the review, EXECUTED) and is not changed.
9. **Output while the call runs works as in `run_async`.** `on_output=` takes a callback or an `OutputFeed`.

## Intent

An embedder with an async file store runs a stored module the way it already runs a catalogue program: awaited, cancellable, with the same limits and the same result. And a caller who passes an async provider to `run` or `run_wasm` is told so at once, in words.

## Design

```
run_wasm(...)        check on the caller's thread -> prepare target (read, imports, compile) -> sync drive
run_wasm_async(...)  check on the caller's thread -> [executor, shielded] prepare target      -> decision 2's helper
```

The checks made on the calling thread, before anything is scheduled, are one function both entries call: `argv`; `entrypoint` a non-empty `str`; `wasm` bytes-like or path-like; `allow_host_door` a `bool`; `host` synchronous; the mounts; the limits; `on_output`, with `asynchronous=True` for the twin so that an `OutputFeed` is accepted. A non-`str` `entrypoint` raises `TypeError` and an empty one `ValueError`, from both entries, before the compile; today `run_wasm` reports an empty one after it. Two failures are known only from the executor's work and raise from there: a path that does not exist, and an `entrypoint` that names no export of the module. The type checks that sit inside `_load_wasm_bytes` and `_prepare_wasm_target` today move into that function.

Decision 6 is one check in `python/wasiverse/_validate.py`. `run_wasm` calls it after its mounts are checked. `run` reaches it inside `_validate_and_prepare_run`, which `run_async` shares, so it is gated on the sync entry and placed before the program is resolved.

`docs/wasiverse/python.md` gains the function beside `run_wasm`, decision 3's sentence on `host=`, and one sentence on decision 6.

## Scope

In scope: `python/wasiverse/_wasm_run.py`, `_runner.py`, `_validate.py`, `__init__.py`, `tests_wasiverse/public_api.txt`, the stored-module checks, `docs/wasiverse/python.md`.

Out of scope: the Node binding, which already has `runWasmAsync`; one compile shared by calls that arrive together; a bound on how long a compile may take; the hash made under the interpreter's lock; the same refusal in `Session.run`, `make_snapshot` and `make_package_snapshot`, where one object may serve a sync and an async driver.

## Acceptance criteria

1. A fixture module run through `run_wasm_async`, with a provider whose methods are `async def` mounted at `/`, reads a file and prints it; the provider's record holds the one read.
2. Each existing `run_wasm` check, and one new check for each of `fuel`, `deadline_s`, `output_bytes`, `max_file_calls` and `max_open_files`, runs through both entries and gives equal `exit_code`, `stdout`, `stderr`, `trapped` and `fuel_used`.
3. A wrapper around `_wasm_run._prepare_wasm_target` and `_wasm_run._load_wasm_bytes` records the thread it ran on; for `run_wasm_async` it never equals the loop's thread.
4. A wrong type for `argv`, a non-`str` `entrypoint`, `wasm=5`, `allow_host_door=1` and an `async def` `host=` each raise from `run_wasm_async` before a test-owned executor is given any work, counted by its submissions.
5. Cancelling a running `run_wasm_async` task raises `CancelledError`; afterwards `stats()` shows no open session and no running tool thread, and the provider's record grows by no call.
6. A cancel made while a test-owned executor holds the compile on a `threading.Event`: when `CancelledError` reaches the caller every future that executor was given is done, and the function that starts a prepared run was called zero times.
7. `run_wasm_async` with an `OutputFeed`: the chunks its `follow` yields join to `Completed.stdout`, and `follow` ends.
8. After a module has run through one entry, a run of the same bytes through the other, with the same `memory_bytes` and `determinism`, leaves the compiled count in `stats()` unchanged.
9. `run_wasm`, given bytes not run before and a mount whose provider has an `async def` `read`, raises `TypeError` naming the method; the provider's record is empty and the compiled count is unchanged. `run`, given the same mount, raises the same error with zero calls to the function that resolves its program.
10. A read-only mount whose provider has an `async def` `write` still completes through `run_wasm`. A provider whose plain method returns an awaitable still completes with the recorded fault. A `Session` opened with an async provider and driven by `Session.run_async` works as today.
11. `tests_wasiverse/public_api.txt` shows the new line, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Built on 2026-12-16 on the branch `claude/gracious-thompson-oz1qg2`, made from `wasiverse-build` at `b79f2eb`. Not yet merged into `wasiverse-build`.

- **Commits:** `48fcff1` (the build) and `994524e` (the review's fix round).
- **Review:** `context/reviews/225-a-stored-module-runs-async-pr-2026-12-16.md`, by an agent that did not write the change. Round 1 found four Lows and no High or Medium. All four were fixed in `994524e`. Round 2 says "Lands", with no new finding.
- **Run:** none. No workflow runs on this branch. Run here instead (EXECUTED by the builder, the reviewer and the orchestrator): `pytest tests_wasiverse` 120 passed and 2 skipped (the two skips need built guests), `mypy --strict python/wasiverse` clean, `ruff check` and `ruff format --check` clean, `pytest tests/lint` 14 passed, the repository hygiene test passed. The Windows legs were not run.
- **What the fix round changed beyond the findings' text:** an `OutputFeed` is now claimed on the calling thread after the other argument checks, in `run_async` as well as `run_wasm_async`, and a call that fails after the claim ends its feed. A feed that a failed call claimed is used up; a retry makes a new feed.
- **Left for later:** a private root is not removed if `_start_prepared_run` fails between making the layout and starting the machine. The reviewer read that window and found no input that reaches it. It is older than this change.
- **Not built here, by design:** `cwd` on `run_wasm_async`. Specification 222 adds it, as the Depends line says.
