# 205: An uncaught exception is named

- **Status:** drafted 2026-12-04. Asked for by the owner on 2026-12-04, one of the four runtime items chosen for 0.1.7 ("the runner names the trap an uncaught wasm exception ends a run with"; `../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages"). Not structural (Decision 5), and it changes no import or export of the guest, no artifact and no build recipe, so **no pre-build review is required** (constitution §5.6). Its checks are named in Decision 3 and not yet written: the builder writes them first and sees each fail where the row says, then builds. A different agent reviews the pull request.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **parallel-safe**, **not structural** (Decision 5), a runner change. It touches `src/wasi_python/_call.py` (`_trap_name` and one helper), `tests/` (the checks of Decision 3), `docs/reference/results-and-errors.md`, a draft under `../upstream/`, and its news file. An embedder can observe one change: a run, a session's turn or a snapshot's code that ends in a WebAssembly exception nothing caught reports `trapped == "uncaught exception"`, where it reported `"error while executing at wasm backtrace:"`.
- **Depends on:** landed and unchanged: 016 (its Decision 3: every trap with a code is named by it, which this extends to the one trap wasmtime reports without its code), 202 (wasmtime 51, whose engine reports the exception as below). On nothing in flight. 204 (115's second half) comes first in the roadmap's order and touches `_entry.py`, `runner.py` and judge files, not `_call.py` (READ, its Kind line); no line is shared.
- **Research it stands on:** `../research/2026-11-22-the-gc-proposal-off-under-wasmtime-51.md` §7 (the probe that saw it: a reused kiwisolver `Solver` past about 2,500 failed constraints at 256 MiB ended with the heading and no named cause, and the judge's driver read the cause `thrown Wasm exception`), 202's "For the lane", and the scratch runs below.

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

A *trap* is WebAssembly's word for an error that stops the guest at once. The runner reports why in `Completed.trapped`. Four values are promised strings. Every other value is wasmtime's: a trap's plain name, or an error's first line (READ, `docs/reference/results-and-errors.md:45`).

The runner names a trap by its code. `_call._trap_name` reads `Trap.trap_code`, gives "out of fuel" and "deadline" for their two codes, and turns any other code into its plain name, so `STACK_OVERFLOW` is `"stack overflow"`. A trap with no code is named by its message's first line (READ, `_call.py:1222-1241`).

An uncaught WebAssembly exception carries no code. A *WebAssembly exception* is what a C++ `throw`, a Rust panic or a `longjmp` becomes in the guest; the guest catches almost all of them itself. One that nothing catches leaves the guest's export, and wasmtime-py 51.0.0 raises a `Trap` whose `trap_code` is `None`, though its `TrapCode` enum has `UNCAUGHT_EXCEPTION` (EXECUTED, `scratchpad/s205/probe.py` on wasmtime-py 51.0.0: a module whose export throws a tag). The message is:

```
error while executing at wasm backtrace:
    0:     0x4a - <unknown>!thrower
    1:     0x51 - <unknown>!<wasm function 1>

Caused by:
    thrown Wasm exception
```

So the runner reports the heading, which every trap shares and which says nothing of the cause. Through the runner's own `_call._drive`, a toy module that throws from `run` gives `(None, 'error while executing at wasm backtrace:')`, and one that throws inside `host_alloc`, under the door, gives the same, where `unreachable` in either place gives `'unreachable'` (EXECUTED, `scratchpad/s205/probe3.py` and `probe4.py`).

In the library, `UNCAUGHT_EXCEPTION`'s own message is "uncaught exception propagated out of component", beside "thrown Wasm exception" (EXECUTED, `strings` on wasmtime-py 51.0.0's `_libwasmtime.so`). So the code is the component model's, and a core module's uncaught exception is a different error that the C API reports with no code (INFERRED). The store also still holds the exception afterwards: `wasmtime_context_has_exception` answers true after the throw and false after `unreachable` (EXECUTED, `probe2.py`, through the private binding).

A real guest meets this. The GC probe's reused `Solver` most likely let a `std::bad_alloc` escape at the memory cap (INFERRED there). An embedder reading `trapped` cannot tell it from any other trap without a code, and the documentation's examples do not name it.

## Decisions

### 1. The name is `"uncaught exception"`, the plain name of wasmtime's own code

A trap with no code whose cause line is wasmtime's `thrown Wasm exception` is named `_trap_code_name(TrapCode.UNCAUGHT_EXCEPTION)`, which is `"uncaught exception"` (EXECUTED, `probe3.py`). Two reasons. It is the name the runner already gives that code, so if a later wasmtime-py reports the code for a core module, the existing code path gives the same string and nothing an embedder matches moves. And it reads as the other plain names do: lower case, words, no wasmtime heading.

### 2. Read from the cause line, not the store

The *cause line* is the first line that is not blank after the message's first `Caused by:` line, stripped, as the judge's driver reads it. `_trap_name` gives `"uncaught exception"` when the code is `None` and the cause line is exactly `thrown Wasm exception`. Any other trap without a code keeps today's first line.

The store's pending exception was the other way, and it is refused:

- It needs a new private binding, `wasmtime._ffi.wasmtime_context_has_exception`, in the seam's `NEEDED`, its docstring and the debt sheet, and the store at five catch sites in `_call.py` and `_sessions.py`, where `_trap_name` today takes only the trap (READ, `_call.py:689,706`, `_sessions.py:633,824,841`).
- The message is public API: `Trap.message`. The runner reads the cause line already in its sibling, the judge's driver (READ, `tests/harness/guest.py:140-148`, `trap_cause`).

The words are wasmtime's and may move at a bump. Decision 3b's row runs the installed engine, so a bump that rewords them fails there first, as `test_every_trap_code_has_a_plain_name` fails first on a renamed code. The seam's bump step 4 runs the fast tier, which holds that row (READ, `_wasmtime_ffi.py:66-68`).

### 3. The checks first

Each is written before the code and seen failing on `dev`'s `_call.py`. None measures time.

- **3a. The name from a message.** `tests/unit/test_runner_sweep.py::test_an_uncaught_exception_is_named_by_its_cause`, with the file's `FakeTrap`: code `None` and the message above gives `"uncaught exception"`; code `None` and a cause line of `wasm trap: x` gives the heading, as today; a message with no `Caused by:` gives its first line, as today; and `"uncaught exception"` equals `_trap_code_name(wt.TrapCode.UNCAUGHT_EXCEPTION)`. **Seen failing first:** the first row gets the heading.
- **3b. The name from the installed engine.** `tests/unit/test_runner_calls.py::test_an_uncaught_exception_is_the_calls_trap`, two rows through the file's `drive`: the guest throws a tag from `run`, and the guest throws inside `host_alloc` (the file's `guest()` gains `(tag $t)` and a mode that throws it). Each gives `trapped == "uncaught exception"`, with `exit_code` `None`, and the second the door's `HOST_FAULT` and no run past the stop, as the `unreachable` row does. **Seen failing first:** both give the heading (EXECUTED, `probe3.py` and `probe4.py`).
- **3c. A real guest.** `tests/checks/test_v1_2_hostile_guest.py::test_an_uncaught_wasm_exception_is_named`, beside `test_a_stack_overflow_is_named`: a program that reuses one kiwisolver `Solver` and adds an unsatisfiable required constraint again and again, at `memory_bytes=256 * 2**20` with a fuel cap, ends with `(exit_code, trapped) == (None, "uncaught exception")`. The probe saw this end at about 2,500 failures at that cap (READ, §7); the loop runs up to 20,000. The builder settles the program by running it on the set. If two attempts do not end the guest in an uncaught exception, the row is dropped, 3a and 3b stand, and the landing notes say what the guest did instead (AGENTS.md, "Two strikes"). **Seen failing first:** on `dev`'s runner it reports the heading (READ, the probe; the builder records the run).

No golden output, no gap and no upstream allowance names the heading for this case (EXECUTED: `grep -rn "error while executing" tests/` finds only the judge's own driver and its unit rows).

### 4. Not promised, documented

`"uncaught exception"` joins `"stack overflow"` and `"unreachable"` as an example of a plain name. It is not a fifth promised string: the four promised strings are the runner's own limits, and this one names the guest's failure, as the others in its class do. `Completed`'s docstring already says "a trap's plain name", so it does not change and the generated API page does not move. `docs/reference/results-and-errors.md`'s paragraph at line 45 gains it among the examples, and one sentence: `"uncaught exception"` means a C++ exception or another WebAssembly exception that no code in the guest caught; the program ended where it was thrown, with no traceback. A session whose turn ends so has `Session.ended == "uncaught exception"`, as for any trap (READ, `_sessions.py:824-844` uses the same `_trap_name`).

### 5. The shape of the change (not structural)

`_trap_name` gains one branch and calls a small helper that reads the cause line, in `_call.py`. It reads only public names (`Trap.trap_code`, `Trap.message`, `TrapCode`). No module-level mutable or lock, no private name outside the seam, no platform branch, no test seam. `_call.py` is 1,411 lines (EXECUTED, `wc -l`) and gains about 12, under the ceiling of 1,500; no function nears 80 lines. The helper's comment says in words why it reads the cause and names no document. The wording constant is a module-level string, which no rule counts as mutable.

### 6. For upstream

A short issue is drafted under `../upstream/` for the owner to send to wasmtime: the C API's `wasmtime_trap_code` reports no code for a core module's uncaught exception, so a C or Python embedder can tell it only by the message's words. If a release reports `UNCAUGHT_EXCEPTION` for it, Decision 1's name holds and the cause-line branch may go.

## Design

- `src/wasi_python/_call.py`: `_trap_name`'s new branch and the cause-line helper (Decisions 1, 2, 5).
- The three checks of Decision 3, in `tests/unit/test_runner_sweep.py`, `tests/unit/test_runner_calls.py` and `tests/checks/test_v1_2_hostile_guest.py`.
- `docs/reference/results-and-errors.md`: Decision 4.
- `../upstream/NN-wasmtime-uncaught-exception-trap-code/`: Decision 6, numbered at the build.
- `../changes/205-an-uncaught-exception-is-named.md`: the news file.

### The CHANGELOG lines

Under **New**:

- **A run that ends in an uncaught exception says so.** When a C++ exception or another WebAssembly exception escapes every handler in the guest, `trapped` is now `"uncaught exception"`. It was wasmtime's heading, `"error while executing at wasm backtrace:"`, which every trap shares. A session whose turn ends this way has `ended == "uncaught exception"`. [Results and errors](https://claygendron.github.io/wasi-python/reference/results-and-errors/)

## Intent

An embedder that reads `trapped` can tell a guest that died of an exception nothing caught from one that hit another trap with no code. The name is the one wasmtime's own code would give, so it does not move if wasmtime starts reporting that code.

## Scope

In: `_trap_name` and its helper; the checks of Decision 3; the documentation paragraph; the upstream draft; the news file, whose claim block names 3c under `new` and the unit rows under `units`. Out: the store's pending exception (Decision 2); a promised fifth string (Decision 4); the other trap without a code, an error's first line, which keeps its form; the harness's own driver, which already names the cause; the module cache's features and the output feed, which are 0.1.7's other runtime items, each its own specification.

## Acceptance criteria

1. 3a and 3b pass on three systems, each seen failing first on `dev`'s `_call.py` (the landing notes quote the failing line).
2. 3c passes on three systems, or the landing notes record two attempts and what the guest did, and 3a and 3b stand alone.
3. A trap with a code, and a trap without one whose cause is not `thrown Wasm exception`, are named as before: `test_a_trap_is_named_by_its_code`, `test_every_trap_code_has_a_plain_name`, `test_a_stack_overflow_is_named` and `test_a_trap_in_host_alloc_is_the_calls_trap` pass unchanged.
4. `docs/reference/results-and-errors.md` names `"uncaught exception"` with its meaning, and the generated API page is unchanged (`test_generated_pages_are_current` passes).
5. The upstream draft is present; the news file and its claim block are present; `ruff check`, `ruff format --check`, `mypy --strict`, the rules checks and `uv run pytest tests/lint` pass.

## Landing notes

(Empty until built.)

## One line

Name the trap a WebAssembly exception nothing caught ends a run with, `"uncaught exception"`, read from wasmtime's cause line, so an embedder sees why the guest stopped instead of wasmtime's heading.
