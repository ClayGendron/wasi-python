# 225: A stored module runs async

- **Status:** drafted 2026-12-16 on `wasiverse-build`. Not reviewed, not built. No review before build is required: it changes no guest's bytes, imports or recipe.
- **Owner:** Clay Gendron
- **Kind:** the Python host (`python/wasiverse/_wasm_run.py`, `_runner.py`, `_validate.py`). **Changes the public API:** one function, `run_wasm_async`; and `run` and `run_wasm` refuse one mistake they accept today (decision 6). Not build-class. Not structural.
- **Depends on:** Specification 218 (the Python host, `run_async` and `run_wasm`). It does not depend on 222; whichever lands second gives `run_wasm_async` the `cwd` argument.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 4, and its evidence (`p1_surface_and_utils`, parts A and F, and `p3_errors_async_cancel`, EXECUTED on `923fbb2`). The owner's ruling of 2026-12-16 in `context/decisions.md`: "Add the async twin".

## Decisions

1. **The surface is `run_wasm_async`.** It takes `run_wasm`'s arguments with `executor` in place of `cancel`, which is exactly how `run_async` differs from `run`. It returns the same `Completed`. Why: an embedder whose file store is async can run every catalogue program today and no stored module (the memo, EXECUTED).
2. **One implementation, two entries.** The async entry prepares its target with the function `run_wasm` uses, and then takes the path `run_async` takes. No check, limit or default is written a second time. Why: a twin that is a copy drifts from its sibling at the first fix.
3. **Providers and the host function may be sync or async**, as with `run_async`. A mount's provider may define `async def` methods, and `host=` may be a coroutine function.
4. **The event loop never does work that grows with the module.** Reading the module's bytes from a path, checking its imports and compiling it all happen on the executor. Why: a stored module can be megabytes, compiling it takes as long as it takes, and an embedder's loop serves other callers meanwhile.
5. **Cancelling the task ends the guest.** It raises `CancelledError` and leaves no session, no thread and no open handle behind, as `run_async` does today (the memo, EXECUTED). No provider method is called after the cancellation completes.
6. **A sync call refuses a provider it can never use.** `run` and `run_wasm` raise `TypeError` before any work when a method of a mount's provider is a coroutine function. The message names the mount, the method and the async call to use. Why: every file call of such a run is certain to fail before the guest starts, and today the guest runs to its end on files it cannot read while the cause sits in `Completed.files.faults` as `bad answer: coroutine` (the memo, EXECUTED). `Session` is not changed: one session may be driven by `Session.run_async`, for which an async provider is right.
7. **A plain function that returns an awaitable keeps today's result.** That cannot be known before the call, so it stays a recorded fault and `EIO` in the guest. Why: decision 6 refuses only what is certain.
8. **The compiled-module cache is shared.** A module compiled by either entry is found by the other. A second call with the same bytes compiles nothing.
9. **Output while the call runs works as in `run_async`.** `on_output=` takes a callback or an `OutputFeed`.

## Intent

An embedder with an async file store runs a stored module the way it already runs a catalogue program: awaited, cancellable, with the same limits and the same result. And a caller who passes an async provider to a sync call is told so at once, in words.

## Design

```
run_wasm(...)        -> check args -> prepare target (bytes, imports, compile) -> sync run   -> Completed
run_wasm_async(...)  -> check args -> [executor] prepare target               -> async run  -> Completed
                                      same function                              run_async's path
```

`_run_wasm_impl` in `python/wasiverse/_wasm_run.py` is split at the point where the target is ready. The argument checks are one function both entries call on the calling thread, so a bad argument raises before anything is scheduled. `_prepare_wasm_target` runs on the executor for the async entry. From there the async entry hands the target to the machinery `run_async` uses, including its mount router for async providers and its handling of a cancelled task.

Decision 6 is one check in `python/wasiverse/_validate.py`, called by the two sync entries after the mounts are checked: for each mount, for each method name of the protocol the provider implements, `inspect.iscoroutinefunction`. It runs before the store is touched and before anything is compiled.

`docs/wasiverse/python.md` gains the function beside `run_wasm` and one sentence on decision 6.

## Scope

In scope: `python/wasiverse/_wasm_run.py`, `_runner.py`, `_validate.py`, `__init__.py`, `tests_wasiverse/public_api.txt`, the stored-module checks, `docs/wasiverse/python.md`.

Out of scope: the Node binding, which already has `runWasmAsync`; one compile shared by calls that arrive at the same moment with the same bytes; a bound on how long a compile may take; a refusal of an async `host=` in a sync call; any change to `Session`.

## Acceptance criteria

1. A fixture module run through `run_wasm_async`, with a provider whose methods are `async def` mounted at `/`, reads a file and prints it; the provider's record holds the one read.
2. Every existing check of `run_wasm` also runs through `run_wasm_async` and gives the same `Completed`: exit codes, output, the import refusal, `allow_host_door`, and each limit (`fuel`, `deadline_s`, `memory_bytes`, `output_bytes`, `max_file_calls`, `max_open_files`).
3. A spy on the compile step records the thread it ran on. For `run_wasm_async` that thread is never the event loop's thread; the same holds for reading a module given as a path.
4. A bad argument (a wrong type for `argv`, an unknown `entrypoint`) raises from `run_wasm_async` before the executor is given any work, counted by a spy on the executor.
5. Cancelling a running `run_wasm_async` task raises `CancelledError`; afterwards `stats()` shows no open session and no running tool thread, and the provider's record grows by no call.
6. After a module has run through one entry, a run of the same bytes through the other leaves the compiled count in `stats()` unchanged.
7. `run` and `run_wasm`, each given a mount whose provider has an `async def` method, raise `TypeError` whose message names the method; the provider's record is empty and `stats()` shows nothing compiled. A provider whose plain method returns an awaitable still completes with the recorded fault.
8. A `Session` opened with an async provider and driven by `Session.run_async` works as it does today.
9. `tests_wasiverse/public_api.txt` shows `run_wasm_async`, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
