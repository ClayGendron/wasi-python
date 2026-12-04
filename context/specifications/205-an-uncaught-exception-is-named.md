# 205: An uncaught exception is named

- **Status:** built 2026-12-04, its pull request's run green (run 47372469478) and its review signed "Lands" (`../reviews/205-an-uncaught-exception-is-named-pr-2026-12-04.md`); the real-guest row 3c was dropped after two attempts (landing notes). Drafted 2026-12-04. Asked for by the owner on 2026-12-04, one of the four runtime items chosen for 0.1.7 ("the runner names the trap an uncaught wasm exception ends a run with"; `../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages"). Not structural (Decision 5), and it changes no import or export of the guest, no artifact and no build recipe, so **no pre-build review is required** (constitution §5.6). Its checks are named in Decision 3 and not yet written: the builder writes them first and sees each fail where the row says, then builds. A different agent reviews the pull request.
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

Built 2026-12-04 by a builder sub-agent of session https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb, in the worktree `../wasi_python-wt/205` on `spec/205-an-uncaught-exception-is-named`, made from `dev` at `f9bf678`, with the verified artifact set of `dev`'s tip through `WASI_PYTHON_ARTIFACTS` and wasmtime-py 51.0.0.

### What was built

- `src/wasi_python/_call.py`: `_trap_name` gains one branch: a trap with no code whose cause line is `THROWN` (`"thrown Wasm exception"`, a module-level string) is named `_trap_code_name(wt.TrapCode.UNCAUGHT_EXCEPTION)`, `"uncaught exception"`. The helper `_cause_line` returns the first line with text after the message's first `Caused by:`, stripped, or `None`, as the judge's driver's `trap_cause` reads it. Public names only (`Trap.trap_code`, `Trap.message`, `TrapCode`). The file grows from 1,411 to 1,426 lines; `_cause_line` is 9 lines.
- `tests/unit/test_runner_sweep.py::test_an_uncaught_exception_is_named_by_its_cause` (3a), with the file's `FakeTrap`: the message of "The problem" gives `"uncaught exception"`; the same message with the cause `wasm trap: x` gives the heading; a message with no `Caused by:` gives its first line; and `_trap_code_name(TrapCode.UNCAUGHT_EXCEPTION)` is `"uncaught exception"`.
- `tests/unit/test_runner_calls.py::test_an_uncaught_exception_is_the_calls_trap` (3b), two rows through `drive`: the file's `guest()` gains `(tag $t)`, mode 4 (host_alloc throws it) and mode 5 (run throws it before the door call). Both give `(exit_code, trapped, ran_on) == (None, "uncaught exception", 0)`; the door's answer is `HOST_FAULT` for the throw inside host_alloc and 0 (never written) for the throw from run.
- `docs/reference/results-and-errors.md`: `"uncaught exception"` joins the examples of plain names, with one sentence on its meaning and one on `Session.ended` (Decision 4). `Completed`'s docstring is unchanged, so the generated API page does not move.
- `../upstream/36-wasmtime-uncaught-exception-trap-code/notes.md` and its row in `../upstream/README.md` (Decision 6), numbered 36, the next after 35.
- `../changes/205-an-uncaught-exception-is-named.md`: the CHANGELOG line of "Design", `new = []` and `units = 3`.

### Seen failing first

The two unit checks were written before `_call.py` was touched and run on `dev`'s `_call.py`; the output is kept in the worktree's `build/205-seen-failing.txt` (artifacts and logs are not in git). All three rows failed where Decision 3 says:

```
3a: AssertionError: assert 'error while ...sm backtrace:' == 'uncaught exception'
3b (from run): AssertionError: assert (None, 'error...acktrace:', 0) == (None, 'uncau...exception', 0)
               At index 1 diff: 'error while executing at wasm backtrace:' != 'uncaught exception'
3b (in host_alloc): the same line
3 failed in 0.87s
```

After the change all three pass.

### 3c dropped after two attempts (acceptance criterion 2)

The real-guest row was settled by running candidate programs through `wasi_python.run` on the artifact set, at `memory_bytes=256 * 2**20`, before any code change. Neither ended in an uncaught exception, so per Decision 3 and AGENTS.md's "two strikes" the row is dropped and 3a and 3b stand alone. The research memo records the probe's finding but not its program, so both attempts reconstruct it:

1. One `Solver`, `addConstraint(x == 1)`, then `addConstraint(x == 2)` 20,000 times, each `UnsatisfiableConstraint` caught. The guest printed `survived 19999` and exited 0, `trapped None`, no stderr. A failed required equality leaves nothing in kiwi's tableau (INFERRED from kiwi's `addConstraint`: the row reduces to dummies with a non-zero constant and is refused before anything is inserted).
2. The same with inequalities, `x <= 1` then `x >= 2` 20,000 times, on the reasoning that the probe's counts (about 2,500 at 256 MiB, 5,500 at 1 GiB, 11,500 at 3 GiB) grow like n squared, as a failed inequality's slack symbol left in the rows would. The guest again printed `survived 19999`, exit 0, in 2.6 s, so nothing grew.

For whoever takes the row up again: the probe's program must make a reused solver grow on each failure, and neither of these does; a program that grows the solver by its successful constraints would test `std::bad_alloc` at the cap but is not the "unsatisfiable again and again" the row names. 3b already runs the installed engine end to end, so the name is held on the real path without it.

### Commands and results

- `uv sync`: wasmtime 51.0.0.
- `uv run pytest tests/unit/test_runner_sweep.py tests/unit/test_runner_calls.py -q`: 66 passed, 2 skipped.
- The rows of acceptance criteria 3 and 4 by node id (`test_a_trap_is_named_by_its_code`, `test_every_trap_code_has_a_plain_name`, `test_a_trap_in_host_alloc_is_the_calls_trap` both rows, `test_a_stack_overflow_is_named` on the artifact set, `test_generated_pages_are_current`) with the two new checks: 9 passed.
- `uv run pytest tests/unit -q -m "not slow" -n 4`: 3,809 passed, 25 skipped, 16 failed. Fifteen are the known failures of a container that runs as root, which fail on `dev` too (`test_build_progress.py`'s fourteen, `test_runner_grants.py::test_the_walk_judges_links`). The sixteenth, `test_several_cores.py::test_each_allowed_option_judges_as_serial`, was a worker the kernel killed for memory while another run shared the machine; alone it passes.
- `uv run pytest tests/lint -q`: 14 passed. `tests/checks/test_rules.py::test_the_news_files_have_their_shape`: passed.
- `uv run ruff check src tests scripts release`, `uv run ruff format --check src tests scripts release`: clean. `uv run mypy --strict src`: no issues in 32 files.

### The pull request's run

Run 47372469478 on `26e40a9` (READ): every Linux and Windows judge leg green; the gather reads `wasi_python v1: 1272/2422 pass · 136 gap · 6 blocked · 0 fail`, nothing under `GROWTH`; `ci-status`'s only refusal was the review file still to come.

### The precheck

`uv run python release/precheck.py` on `748528e`: ruff, mypy, the rules checks (151 passed, 4 skipped, within their time budget) and lint (14 passed) are ok. Its unit step fails 15 of 3,826 (3,811 passed, 25 skipped), exactly the 15 that fail on `dev` in a container that runs as root, in the same place: `tests/unit/test_build_progress.py`'s fourteen and `tests/unit/test_runner_grants.py::test_the_walk_judges_links`. No other test fails. The plan's only note is that the review file is not yet among the changed paths, which waits without failing the run.

### Deviations

- 3c is dropped, as above; the news file's claim names no new check under `tests/checks/`.
- 3b's "from run" row expects the door's answer at 64 to be 0, since run throws before its door call; the specification names `HOST_FAULT` only for the host_alloc row, as built.

## One line

Name the trap a WebAssembly exception nothing caught ends a run with, `"uncaught exception"`, read from wasmtime's cause line, so an embedder sees why the guest stopped instead of wasmtime's heading.
