# Review of 208 — A refused call keeps its feed, and a non-string `output_keep` is a `TypeError`

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `4cb6f13` on `spec/208-a-refused-call-keeps-its-feed` (the pushed head `12eaa75` plus one context-only commit), `git diff origin/dev...HEAD` against `dev` at `37dd571` (204's merge). Read with the specification, its decisions, the news file and the pull request's description.
- **Run:** 47404991980 on `12eaa75`, event `pull_request`, completed, conclusion success; the only jobs not green are `review` and `ci-status`, for want of this file; 11 Windows jobs (READ, `gh api …/actions/runs/47404991980` and its jobs). 0 fail, no `GROWTH` line (READ, the landing notes). Nothing dispatched.
- **Box:** 25 minutes (parallel-safe); past it, for the mutant below, whose run took ten minutes.
- **Re-ran** (EXECUTED, in the worktree, `-n 2` or less, with `WASI_PYTHON_ARTIFACTS` set to the main tree's set):
  - `tests/unit/test_runner_streaming.py` and `test_runner_sessions.py` → 43 passed.
  - The six rows of Decision 5 against `origin/dev`'s `src/` (a `git archive` copy first on `PYTHONPATH`) → 5 failed, 1 passed: 5a and 5c `TypeError: this OutputFeed has served a call already`, 5d and both rows of 5e `ValueError … got 3` / `got None`; 5b's new form passes, as the specification says.
  - `tests/checks/test_rules.py -m "not slow"` → 150 passed, 5 skipped, 0 fail (one more skip than the author's: no artifact dir in that run). `tests/lint` → 14 passed. `typecheck.py` → "both passes are clean". `ruff check` and `ruff format --check` on `src tests` → clean. `api.py --check` → exit 0; `tests/public_api.txt` unchanged.
  - By `ast`: `run_async` 195, `Session.run_async` 74, `_awaited` 65.
  - A probe of my own, not committed: a spent feed handed to a turn is refused, and the next turn runs (`b'3\n'`, `ended` None); an executor shut down before the call raises `RuntimeError`, and the feed is used and ended, its follower empty; a call cancelled while it runs ends its feed after the chunk already delivered.
  - A mutant, in a scratch copy of the branch's `src/`: `release()` dropped from `_awaited`'s first `except` → `test_runner_sessions.py`, `test_runner_streaming.py` and `tests/checks/test_v1_4_sessions.py`, 85 passed: the mutant survives.

Labels: EXECUTED, I ran it; READ, I read it; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. A refused call or turn keeps its feed; a call that ran spends it — met: 5a, 5b and 5c pass on the branch, 5a and 5c fail on `dev`'s code with the feed's `TypeError` (EXECUTED). The turn's claim is given back on the one refusal that comes after it (a spent feed): READ, `_entry.py:219-230`, and EXECUTED by my probe; no committed row holds it (finding 1).
2. A non-string `output_keep` is `TypeError` and `ValueError` from all four entry points, a wrong string `ValueError` — met: 5d and 5e pass on the branch and fail on `dev` (EXECUTED). `_KeepNotAString(TypeError, ValueError)` is raised for a non-string only (READ, `_limits.py:177-190`); the check runs in `_checked` (`_entry.py:326`) and `_turn_io` (`runner.py:830`), both before any claim, so `run`, `run_async`, `Session.run` and `Session.run_async` share it (READ).
3. `_serving` gone, `_awaited` under 80, the API snapshot unchanged, `python-api.md` current — met (EXECUTED, above; READ, the diff drops `contextlib` and `Iterator`).
4. Decision 3 recorded, the line under its heading — met: the landing notes record B; both lines sit under **Fixed** (READ).
5. The news file's lines and claim — met: the CHANGELOG lines match the specification's word for word; `units = 4` counts the four new rows; `[claim.judge]` names `test_runner_streaming.py` (the two rows that change, 5b and 5d) and `test_rules.py` (the lowered length) (READ). `test_runner_sessions.py` only gains rows, which `units` counts.
6. Lint, types, rules, the run — met (EXECUTED locally; READ, the run).

Every exit of `_awaited` after the feed's claim ends it: the first `try` covers the claim, the shutdown check, `build` and `_submit`, and its `except` ends the feed and gives the turn's claim back; the second `try`'s `finally` ends it on return, on an exception from the worker and on cancellation, queued or running (READ; EXECUTED for the executor and cancellation paths by the probe). No `await` sits between `claim()` and `_submit`, so no cancellation lands there (INFERRED). The one line between the two `try`s is finding 2.

No code file names a specification, review or `context/` path: the diff's added lines under `src/` and `tests/` hold none (READ, grep). `LONG_FUNCTIONS` moves only `runner.py:run_async`, 196 → 195, as measured and claimed.

## Findings, most severe first

No High.

1. **Medium: no committed row holds that a turn handed a spent feed gives its claim back** (`src/wasi_python/_entry.py:219-230`; `tests/unit/test_runner_sessions.py:573`). This change moves the feed's refusal from before the session's claim to after it, so a turn with a spent feed now takes the session and must release it in the `except`; if that release were lost, the session would stay in its turn and refuse every later one with "already running". Decision 1 promises it, and the landing notes evidence it by a probe "not committed". A mutant that drops that `release()` passes all 85 rows of the two unit files and `test_v1_4_sessions.py` (EXECUTED, above). Evidence that closes it: a row in `test_runner_sessions.py` (or a last step of `test_a_refused_turn_keeps_its_feed`) that runs one turn with a feed, hands the spent feed to a second `run_async` turn, expects `TypeError` naming `OutputFeed`, then asserts `s.ended is None` and that a third turn without the feed returns its output; it goes into `units` in the news file.
2. **Low: one line between submission and the second `try` is outside both** (`src/wasi_python/_entry.py:233-234`). `_keep_release` can run the turn's `release()`, which can start a closer thread; if it raised, the feed would not be ended there. `_serving`'s `finally` used to cover it. The effect is nil in practice, since `follow` also ends when the task does. Fix: move `if release is not None: _keep_release(event, future, release)` to the first lines inside the outer `try:` at `:235`, so its `finally` covers it; or answer in writing.
3. **Low: "a call refused before it starts does not use it" over-states by two cases** (`src/wasi_python/runner.py:250`, `:450`; `_entry.py:205`; `docs/reference/python-api.md:815`). Decision 1 spends the feed when the interpreter is shutting down or the executor refuses the work, and both of those refuse the call before it starts (EXECUTED: a shut-down executor leaves the feed used). The how-to and the CHANGELOG line ("refused for an argument") are exact. Fix text, at both docstrings: "and serves one call; a call refused for its arguments, or because its session is busy, does not use it. `run` refuses one.", then `api.py --write`.
4. **Low: the self-check's Windows box is unticked.** The description reads "Not yet: the first run is starting. Ticked once it has run." The landing notes record the eleven legs read. Fix: tick the box in one edit of the description.

## Structure

Kind says **not structural**, and the diff bears it out. No module-level mutable or lock, no private-API use, no platform branch, no test seam (the rows drive the public functions), no function past 80 lines; one private exception class in `_limits.py` (READ; the rules subset green). R2 Safety moves toward Strong: the last side effect before the checks is gone, and the claim now sits after the turn's claim with one place that undoes both. R1 Contract holds: no public name moves, and the error is promised by type, now `TypeError` like every wrong type, with the old `ValueError` still caught. R7: `run_async` one line shorter, `_awaited` 65.

## Constitution checks

- §4: the uv-only, ruff and pytest constraints hold on the touched selection; no default moves (safe defaults hold); the public promise (exceptions by type, no break without deprecation) holds through B's two-base class; code speaks for itself (no archive names in code). No other constraint is touched.
- §7: nothing tripped. No `.github/` or `release/` file changes.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Fixed: `test_runner_sessions.py::test_a_turn_handed_a_spent_feed_gives_the_session_back` runs a turn with a feed, hands the spent feed to a second turn (`TypeError` naming `OutputFeed`), then asserts `ended` is None and a third turn prints `c`. With `release()` dropped from `_awaited`'s first `except` it fails, "a turn is already running in this session"; with it, it passes (EXECUTED, the worktree's `build/208/mutant-no-release.log`, `row-with-release.log`). `units` is 5.
2. Fixed: `_keep_release` is now the first statement inside the outer `try`, so its `finally` takes the call out of `live` and ends the feed if it raises.
3. Fixed: the review's text at `run`'s and `run_async`'s `on_output` (one text in both) and in `_awaited`'s docstring; `python-api.md` regenerated. The `on_output` paragraph is reflowed in both, so `run` and `run_async` keep their listed lengths, 183 and 195.
4. The coordinator ticks the description's Windows box; no change to the branch.

## Round 2

Read `git diff defdcd2 27cc7aa`: `_entry.py`, `runner.py`, `python-api.md`, `test_runner_sessions.py`, the news file and this file's Disposition. Nothing else changed. Re-ran (EXECUTED, `-n 2` or less, with the set):

- The Medium's mutant, in a fresh scratch copy of `27cc7aa`'s `src/` (`release()` dropped from `_awaited`'s first `except`), on the new row alone: "1 failed in 0.92s", `RuntimeError: a turn is already running in this session`. The process then did not exit, and `timeout 900` ended it. A claim nobody gives back holds the interpreter's exit as well, so the row is red either way. On the branch's own code the row passes.
- `test_runner_sessions.py`, `test_runner_streaming.py` and `test_runner_env_keys.py::test_the_key_on_a_planted_root_is_refused_before_the_guest_runs` (the row whose worker crashed in the author's precheck) → 47 passed. On its own and at `-n 2`, that row does not fail.
- `tests/checks/test_rules.py -m "not slow"` → 151 passed, 4 skipped, 0 fail. `tests/lint` → 14 passed. `ruff check` and `ruff format --check` → clean. `typecheck.py` → "both passes are clean". `api.py --check` → exit 0.
- By `ast`: `run` 183, `run_async` 195 (both as listed in `LONG_FUNCTIONS`), `_awaited` 66.

Each finding's state at `27cc7aa`:

1. Medium: closed. `test_a_turn_handed_a_spent_feed_gives_the_session_back` holds the release, and the mutant turns it red. `units = 5` counts it.
2. Low: fixed. `_keep_release` is the first statement inside the outer `try`, so its `finally` covers it. A queued turn cancelled before it starts still releases once, because `_take_live` hands the release to whoever takes it (READ).
3. Low: fixed. The text is in both docstrings and in `_awaited`'s, and the page is current. The reflow leaves every line within ruff's width and changes no length in the allowance.
4. Low: answered in writing. The box is ticked in the description, which no commit carries.

## Verdict

Lands: a call or turn refused before it is submitted keeps its `OutputFeed`, a submitted one always ends it, the turn's claim comes back on the one refusal after it (now held by a row a mutant turns red), and a non-string `output_keep` is both `TypeError` and `ValueError` from all four entry points.
