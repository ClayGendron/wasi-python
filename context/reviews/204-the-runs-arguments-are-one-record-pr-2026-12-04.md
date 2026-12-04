# Review of 204 — The run family's arguments are one record

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `d642689` on `spec/204-the-runs-arguments-are-one-record` (the pushed head `263fb44` plus one context-only commit), `git diff origin/dev...HEAD` against `dev` at `e9f7ce6`. Read with the specification, its pre-build review, the news file and the description.
- **Run:** 47379293814 on `263fb44`, event `pull_request`, conclusion success (READ, `gh api …/actions/runs/47379293814`). Every judge green on Linux and Windows, 0 fail, no `GROWTH` line (READ, the landing notes). Nothing dispatched.
- **Box:** 45 minutes (structural); within it.
- **Re-ran** (EXECUTED, in the worktree, `-n 2` or less):
  - `tests/unit/test_runner_package.py`, `test_runner_limits.py`, `test_runner_tools.py`, `tests/checks/test_v1_4_public_api.py` → 75 passed.
  - `tests/checks/test_rules.py -m "not slow"` → 150 passed, 5 skipped (one more than the author's: no artifact dir here).
  - `tests/lint` → 14 passed. `ruff check src tests` → all passed; `ruff format --check src tests` → 231 formatted.
  - `tests/harness/typecheck.py` → "both passes are clean". `tests/harness/api.py --check` → exit 0.
  - `Any` 385, `type: ignore` 4; by `ast`, `_checked` 56 lines and 3 parameters, `run` 183, `run_async` 196, `Session.__init__` 189. `import wasi_python` loads none of `asyncio`, `concurrent.futures`, `wasi_python.tools`.
  - The 24 fields: `run_async`'s and `Session.__init__`'s annotations and defaults equal `run`'s, 0 mismatches; `run`'s defaults are the old `_checked`'s. `_check_inputs([], …) == _check_inputs((), …)`: True, argv `()`.
  - Two mutants of my own, in a scratch clone: `fuel=deadline_s, deadline_s=fuel` in `run_async`'s record → red, "run_async passes deadline_s=fuel, not deadline_s; run_async passes fuel=deadline_s, not fuel"; `output_keep="head"` dropped from `Session.__init__`'s → red, "Session.__init__ passes output_keep=None, not 'head'".
  - The merge with `dev`'s tip: `git merge-tree` clean; `dev` has not touched `runner.py` or `_entry.py` since the base; merged, the new row, `test_no_function_is_over_eighty_lines`, the order, by-name and seam rows → 6 passed.

Labels: EXECUTED, I ran it; READ, I read it; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. Seen failing first — met: the base's `AttributeError` and three mutants are in the landing notes (READ); my two further mutants are red with named lines (EXECUTED).
2. The record — met: 24 fields in `run`'s order and annotations (the row asserts both, EXECUTED green); `_checked(given, limits, *, asynchronous=False)`, 56 lines (EXECUTED).
3. Same checks, same order — met: the diff of `_checked` replaces each name `x` with `given.x` and nothing else; the call sequence is unchanged (READ, the diff; the author's `ast` script, READ in the notes).
4. Long functions — met: 183, 196, 189, the comments as Decision 7 words them (EXECUTED, READ); the rise of two claimed in `[claim.judge]` (READ).
5. Nothing public — met: `api.py --check` exit 0, `tests/public_api.txt` and `docs/` untouched (EXECUTED).
6. No seam, no state — met: the rules subset green, `SEAM_ALLOWED` unchanged; `_Given` is a frozen class, no module-level value (EXECUTED, READ).
7. The defaults — met: both rows green; each entry point reads `_current_defaults()` once, after building the record, which reads and checks nothing (EXECUTED, READ).
8. Types and words — met (EXECUTED, above).
9. Behaviour — met: the run and the author's node-id comparison (READ); the run predates 206 and 207 (finding 1), and my merge check covers the rows this change touches (EXECUTED).

For embedders: no docstring, signature, default, error type or message changes; the record's construction cannot fail for a caller, since every entry point passes all 24 keywords and none takes `**kwargs`. `Session.__init__`'s `argv=[]` becomes `()`, which checks to the same `()`. No two arguments can trade places: `_Given` is keyword-only, and the new row reads each call by `ast` and names any field passed something other than its own parameter. The judge changes are each in `[claim.judge]`; none is verdict-bearing (`paths.VERDICT_BEARING`). No code file names a specification, review or `context/` path (READ, grep).

## Findings, most severe first

No High, no Medium.

1. **Low: the landing notes say the branch is rebased on `e9f7ce6`; it is not** (`context/specifications/204-the-runs-arguments-are-one-record.md:160`, and `:147`'s "from `dev` at `f9bf678`"). The branch's base is `cac6956` (203's merge), and the run, created 16:44Z, predates the merges of 206 (16:50) and 207 (16:55), so its merge ref did not hold them (EXECUTED, `git merge-base`, commit times). Fix text, at line 160: "on `263fb44` (this branch rebased on `dev` at `cac6956`, 203's merge; the run's merge ref predates 206 and 207, whose merge with this branch is clean and leaves `runner.py` and `_entry.py` untouched; the post-merge run judges the two together)"; at line 147: "from `dev` at `f9bf678`, rebased onto `cac6956` before its push".
2. **Low: the landing notes cite commits no branch holds** (`…204-the-runs-arguments-are-one-record.md:147`). `2175304` (the code) and `dafab61` (round 2's Lows) are the pre-rebase commits; after the rebase they are on no local or remote branch (EXECUTED, `git branch -a --contains`). Fix text: "`156a753`" for `dafab61`, and "The code, the judge and the news file are `f407fbd`" for `2175304`.
3. **Low: the self-check's Windows box is unticked.** The description reads "Not yet: no run on this head. Ticked in one edit once read." The landing notes record the eleven legs read. Fix: tick the box in one edit of the description.

## Structure

Kind carries **structural**; the pre-build review has its Structure section (READ). R1 Contract: Strong, unchanged (snapshot identical). R2 Safety: Strong, unchanged checks in unchanged order, and the hand-off now held by a row. R3 Layering: Strong; the new imports are under `TYPE_CHECKING`, no runtime edge. R4 Process state: Strong; no mutable, the record is a per-call frozen value. R5 Portability: Strong, untouched. R6 Testability: Adequate, unchanged; no seam, no patch of `_checked` or `_Given`. R7 Evolvability: Adequate, toward Strong; `_checked` 79 → 56 lines and 26 → 3 parameters, `Any` 407 → 385; six long functions stay, net one line longer. R8 Operability: Strong, untouched.

## Constitution checks

- §4: 13 (ruff, pytest green on the touched selection) holds; 10 (claims labelled) holds but for findings 1 and 2; 15 (safe defaults) holds, no default moves. No other constraint is touched.
- §7: nothing tripped.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Base and run wording — fixed in `f0857d7` (`context/` only), with the review's fix text at lines 147 and 160.
2. Stale commit ids — fixed in `f0857d7`: `156a753` and `f407fbd`.
3. Windows box — ticked in one edit of the description, before this head's push.

## Verdict

Lands: the record holds every entry point's arguments by name with no change an embedder can see, and the three Lows touch only `context/` and the description.
