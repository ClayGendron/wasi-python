# Review of 205 — An uncaught exception is named

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `git diff f9bf678..26e40a9` on `spec/205-an-uncaught-exception-is-named` (pull request #135), with the pull request's description, the specification and its landing notes, and the news file
- **Run:** 47372469478 on `26e40a9` (READ, the orchestrator's reading: every Linux and Windows judge leg green; the gather `1272/2422 pass · 136 gap · 6 blocked · 0 fail`, nothing under `GROWTH`; `ci-status` refuses only the missing review file. READ, `build/135-145196921146.log`: the plan's only refusal is that file; `judge-windows: success`.)
- **Re-ran:** with `WASI_PYTHON_ARTIFACTS` the main tree's set and wasmtime-py 51.0.0 (EXECUTED):
  - `tests/unit/test_runner_sweep.py tests/unit/test_runner_calls.py` → 67 passed, 1 skipped.
  - The two new checks on `dev`'s `_call.py`, copied in from `f9bf678` and the head's copied back (`git status` clean after) → 3 failed, each `'error while executing at wasm backtrace:' != 'uncaught exception'`.
  - `test_generated_pages_are_current`, `test_a_stack_overflow_is_named`, `test_a_trap_is_named_by_its_code`, `test_every_trap_code_has_a_plain_name`, `test_a_trap_in_host_alloc_is_the_calls_trap` → 6 passed.
  - `tests/checks/test_rules.py` → 151 passed, 4 skipped; `tests/lint` → 14 passed; `ruff check`, `ruff format --check`, `mypy --strict src` → clean.
  - The upstream draft's reproducer as written → `None`, and a message whose cause is `thrown Wasm exception`.
- **Box:** 25 minutes (parallel-safe); within it.

Labels: EXECUTED, I ran it; READ, I read the file or log cited; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. 3a and 3b pass, seen failing first — met. They fail on `dev`'s `_call.py` and pass on the head (EXECUTED); the landing notes quote the lines (READ). Linux and Windows are green in the run (READ); macOS is the post-merge run's.
2. 3c, or two attempts recorded — met by its second branch. The landing notes record both programs, the cap and what the guest did: `survived 19999`, exit 0, no trap (READ; `build/205-seen-failing.txt` agrees). Decision 3 names this exit: "the row is dropped, 3a and 3b stand". Both attempts are the program the row names, and the notes say what a third would need. 3b drives the installed engine end to end, so the name is held on the real call path. The deviation is acceptable.
3. Other traps named as before — met (EXECUTED, the four rows). The new branch follows the `trap_code is not None` return, so no trap with a code reaches it (READ, `_call.py:1237-1240`); a codeless trap with another cause keeps its first line (EXECUTED, 3a's second row).
4. The docs page — met. `results-and-errors.md:45` lists the name among the plain names, gives its meaning and the session's `ended`, and keeps "not promised" (READ). The other pages listing trap names give examples only and stay true (READ, `python-api.md:71`, `how-to/limits.md:100`). The generated page did not move (EXECUTED).
5. Upstream draft, news file, ruff, mypy, rules, lint — met (READ the draft and its `README.md` row; EXECUTED the rest).

**Code** (READ, `_call.py:1227-1251`). `_cause_line` is 9 lines and reads the cause as the judge's `trap_cause` does (`tests/harness/guest.py:140-148`). Public names only: `Trap.trap_code`, `Trap.message`, `TrapCode.UNCAUGHT_EXCEPTION`. `THROWN` is an immutable string, like `EVENT`. If wasmtime later chains a context onto this error, the cause gains a number and the branch gives the heading, as today: it fails safe, and 3b catches it at the bump (INFERRED).

**Structure** (4a). Row R8, Operability, moves toward stronger: `trapped` now says what the guest did. No module-level mutable or lock, no private-API use, no platform branch, no test seam. `_call.py` grows 1,411 to 1,426 lines, under 1,500; no function nears 80, and `LONG_FUNCTIONS` is unchanged. **Not structural** holds (READ, the diff; EXECUTED, `test_rules.py`).

**Code speaks for itself.** The comment, the docstrings and the docs paragraph cite no specification, review or `context/` path (READ; EXECUTED, `tests/lint`).

**News file.** One `### New` entry in the shape, under sixty words, link last; `None.` for package rows (READ; EXECUTED, `test_the_news_files_have_their_shape`). The claim is honest: `units = 3` is 3a's row and 3b's two; `new = []` matches 3c's drop; no growth claimed or seen. The changed test files are not verdict-bearing (`tests/harness/paths.py:383-392`), so no `[claim.judge]`.

## Findings, most severe first

1. **Low: the self-check has one empty box** (the pull request's description). It reads "The Windows legs of the newest run on this pull request's head were read. (Not yet: no run on this head.)" That run now exists. Fix text: tick the box and say "Run 47372469478 on `26e40a9`: every Windows judge leg green, `judge-windows: success`."
2. **Low: the landing notes do not name the green run** (`context/specifications/205-an-uncaught-exception-is-named.md`, Status line and "Landing notes"). AGENTS.md step 6 says "The landing notes name the green run's id". The Status line still says "awaiting its pull request's run and review". Fix text: add a line under "Commands and results": "Run 47372469478 on `26e40a9`: every Linux and Windows judge leg green, the gather 1272/2422 pass, 0 fail, nothing under GROWTH." At the merge, add the review file to the Status line. This touches `context/` only and needs no second signing.

## Constitution checks

- §4 constraints: no recipe or patch (§4.1); the wasmtime gap is answered in our code, with an issue drafted for the owner. The guest's imports and exports, the artifact set and the build recipe do not move, so no pre-build review is due (§5.6). No artifact in git; no test measures time.
- §7 never-do list: nothing tripped. No check, golden output, gap or allowance was edited to pass; nothing is posted upstream.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. The Windows box — open.
2. The landing notes' run id — open.

## Verdict

Lands: the trap is named from public names only, its three unit rows fail on `dev` and pass on the head, and 3c's drop is the exit Decision 3 provides; the two Lows are write-ins.
