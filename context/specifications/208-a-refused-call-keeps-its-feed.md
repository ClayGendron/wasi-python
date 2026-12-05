# 208: A refused call keeps its feed, and a non-string `output_keep` is a `TypeError`

- **Status:** built 2026-12-04 on `spec/208-a-refused-call-keeps-its-feed` from `dev` at `37dd571` (204's merge), the code, judge and news file at `f59d036`, its pull request's run green (47404991980), awaiting its review. Asked for by the owner on 2026-12-04, as one of 0.1.7's four runtime items (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages"). **No pre-build review was required** (constitution §5.6; Decision 7). Decision 3 was answered B, "Both types" (2026-12-04, by AskUserQuestion), and the build follows B.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **parallel-safe**, **not structural** (Decision 7), runner code, **a judge change** (Decision 5: two unit rows change what they expect, with the reason in the news file). The files are in Design. No public name, signature or default moves, so `tests/public_api.txt` is unchanged.
- **Depends on:** landed and unchanged: 178 (the runner's entry points share one check: `_entry.py`, `_serving` and `_awaited`), whose Decision 8 carried this out of its scope. Ordered after 204 (115's second half, the typed argument record for `_checked`, drafted in parallel), as `../decisions.md` puts 115's second half before the runtime's items; Decision 6 says how the two meet.
- **Research it stands on:** the 0.1.3 structural review's L7 (`../reviews/0.1.3-structural-review-2026-11-01.md`, finding 9, with its fix text), carried by 178's Decision 8 and by the 0.1.5 and 0.1.6 structural reviews (`../reviews/0.1.5-structural-review-2026-11-16.md`, finding 8; `../reviews/0.1.6-structural-review-2026-11-22.md`, row R1); `docs/reference/support-and-versioning.md` (what is promised: exceptions by type); and the drafting session's reading of `src/` on `764186d`, whose `src/` is `dev`'s at `f9bf678` (EXECUTED, `git diff --stat dev..HEAD -- src/` empty).

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

An `OutputFeed` serves one call of `run_async` or `Session.run_async`. Today it is claimed before any argument is checked. Both bodies open with `with _entry._serving(on_output):`, and `_serving` marks the feed used on entry and ends it on exit (READ, `runner.py:482`, `:1056`; `_entry.py:185-193`). So a call refused for a bad `fuel` spends the feed, and a retry with the same feed raises `TypeError: this OutputFeed has served a call already`. The embedder fixed the argument and is told something false about the feed. EXECUTED: `tests/unit/test_runner_streaming.py::test_a_feed_used_twice_is_refused` passes on `dev` and asserts exactly that, a feed refused for `fuel=-1` and then refused as served. The same holds for a turn refused because its session is busy: the feed is claimed before the session is.

It is also the one side effect before the checks in either entry point (the 0.1.5 structural review, row R2). Every other argument is checked before anything changes.

The second half is `output_keep`. Every Raises section says a wrong type is `TypeError`, but `_check_output_keep` raises `ValueError` for anything that is not `"head"` or `"tail"`, `3` and `None` included (READ, `_limits.py:177-181`; EXECUTED, `test_the_two_new_keywords_are_checked` passes on `dev` with `None` and `1` raising `ValueError`). The parameter's own text says so ("Anything else raises `ValueError`", `runner.py:254`, `:454`), so it is documented, and it is the one argument that differs.

## Decisions

### 1. `_awaited` claims the feed, after every check

`_serving` is removed, and neither `run_async` body is wrapped any more. `_awaited` claims the feed it is given, the checked `on_output`, at one place: after the session's turn claim when there is one, and before the call is registered in `live` and submitted. If the feed is spent, the claim raises the same `TypeError` as today, and the session's claim is released, as on any refusal there. Once claimed, the feed is ended when `_awaited` returns or raises, whatever the outcome, as `_serving` ended it, so `follow` ends.

- **What leaves the feed unspent:** every refusal before that point. That is every argument `_checked`, `_turn_args` or `_turn_io` refuses, `cache_dir=""`, an `executor` of the wrong type, a forked process, a wasmtime-py that cannot load, and a session that has ended or runs a turn.
- **What spends it:** a call once it is submitted, whatever its outcome (an `ArtifactsMissing` raised on the worker included), and the two refusals between the claim and the submission: an interpreter shutting down, and an executor that refuses the work. Both end the feed, so a follower ends. Giving a claim back would add a state to the feed for a case no one retries.
- **The order of errors changes.** A spent feed passed with a bad argument now raises the argument's error first, then the feed's on the next try. That follows "every argument is checked before any work".
- **Nothing else moves.** `run` and `Session.run` still refuse a feed in `_check_on_output`, before any work. A task cancelled before it starts never reaches `_awaited`, and `follow` still ends because it watches the task (READ, `OutputFeed.follow`; the row `test_a_feed_ends_when_its_task_is_cancelled_before_it_starts` stays).

### 2. A non-string `output_keep` raises `TypeError`

`_check_output_keep` raises `TypeError` for a value that is not a `str`, and `ValueError` for a string other than `"head"` or `"tail"`, as L7's fix text says. The check runs where it runs today, in `_checked` and in `_turn_io`, so the CLI, whose `--output-keep` takes only those two words through `argparse` (READ, `cli.py:122`), is unchanged.

### 3. What the owner decides: whether the old `ValueError` still catches it

**Answered 2026-12-04: B, "Both types".** The build follows B.

The public promise says exceptions are promised by type, and changing one needs a deprecation unless it is a security fix (READ, `docs/reference/support-and-versioning.md`). `output_keep=3` was documented to raise `ValueError`. Two ways to meet Decision 2:

- **(B, recommended) An exception that is both.** A private class in `_limits.py` that derives from `TypeError` and `ValueError`, raised for a non-string only. Code that catches `TypeError`, as every Raises section says, catches it. Code that catches `ValueError`, as the parameter said, still catches it. Python's own `io.UnsupportedOperation` derives from two errors the same way. Nothing breaks, so the line goes under Fixed. The cost is one small class.
- **(A) A plain `TypeError`,** as the roadmap's line reads. Code that catches `ValueError` for `output_keep` stops catching a non-string. The line goes under Upgrading and says to catch `TypeError`.

The builder builds B unless the owner chooses A. A deprecation in the promise's form cannot be given here: a raised exception cannot warn its catcher.

### 4. The documents

- `run` and `run_async`, `output_keep`: "A value that is not a string raises `TypeError`; another string raises `ValueError`." The turn methods say "as for `run`" and stay. Each docstring keeps its line count where it can.
- `OutputFeed`'s docstring and `run_async`'s `on_output` text: a feed serves one call, and a call refused before it starts does not use it.
- `docs/how-to/output-while-it-runs.md:55`: "A feed serves one call. A call refused for its arguments does not use it, so you can pass the feed again."
- `docs/reference/python-api.md` is regenerated from the docstrings (`uv run python tests/harness/api.py --write`); `test_generated_pages_are_current` holds it.
- Code comments give the reason in words: the feed is claimed after the checks so that a refused call leaves it as it was.

### 5. The checks first

Each is written or changed before the code. None measures time.

- **5a. A refused call keeps its feed.** New, `tests/unit/test_runner_streaming.py::test_a_call_refused_for_its_arguments_keeps_its_feed`. One feed is passed to `run_async` calls refused in turn for `fuel=-1`, for `fuel=-1` again, for `output_keep="middle"`, for `cache_dir=""` and for `executor=5`. Each raises its own error, never the feed's. It needs no artifact set: every call is refused before any work. **Seen failing first** on `dev`'s code: the second call raises `TypeError` naming `OutputFeed` (INFERRED from `_serving`; EXECUTED in kind by the row of 5b, which passes on `dev`).
- **5b. A used feed is still refused (changed: a judge change).** `test_a_feed_used_twice_is_refused` asserts today that a call refused for `fuel=-1` spends the feed. It becomes: a call that runs (`print('x')`) spends the feed, its chunk arrives through `follow`, and a second call with the feed raises `TypeError` before any work. It now needs the artifact set, as the file's other running rows do. **Seen failing first:** its old form fails on the branch's code, which is the change; its new form passes on `dev` too, and holds that a used feed stays refused.
- **5c. A refused turn keeps its feed.** New, `tests/unit/test_runner_sessions.py::test_a_refused_turn_keeps_its_feed`. One feed is passed to `Session.run_async` turns refused for `fuel=-1`, for `output_keep="middle"`, and while another turn runs (`RuntimeError`, as `tests/checks/test_v1_4_sessions.py:268` makes one). Then a turn with the same feed streams its output through `follow`, and the session stays open. **Seen failing first** on `dev`'s code: the second refusal raises `TypeError` naming `OutputFeed`.
- **5d. The keep's types (changed: a judge change).** `test_the_two_new_keywords_are_checked` loops `("HEAD", "", None, 1)` expecting `ValueError`. It becomes: `"HEAD"` and `""` raise `ValueError`; `None` and `1` raise `TypeError` (and under B are also `ValueError`). **Seen failing first** on `dev`'s code: `None` raises `ValueError`, not `TypeError`.
- **5e. Every entry point says so.** New, `test_a_non_string_output_keep_is_a_type_error`: `run`, `run_async`, `Session.run` and `Session.run_async` given `output_keep=3` each raise `TypeError` before any work, and the session stays open. The two calls in `test_runner_streaming.py`, the two turns beside 5c. **Seen failing first** on `dev`'s code: `ValueError`.

The news file's `[claim.judge]` names `tests/unit/test_runner_streaming.py` with the reason: "a call refused for its arguments no longer spends its `OutputFeed`, and a non-string `output_keep` is a `TypeError`; the two rows that pinned the old behaviour change with it". The file is not verdict-bearing, so the accept job does not ask for the claim; the review reads it, as it reads a raised length (`../reviews/README.md`, step 4). If a length in `LONG_FUNCTIONS` falls (`runner.py:run_async`, 197 today, EXECUTED by an `ast` walk), it is listed as it becomes; a rise is claimed there with its reason.

### 6. With 204

204 gives `_checked` a typed argument record and rewrites the docstrings that say "as for `run`" (`../roadmap.md`, the reserved line for 115); it is structural, reviewed before it is built. The two meet in three places:

- **The `run_async` bodies.** The `_checked(...)` call 204 rewrites sits inside the `with` this specification removes, so the removal re-indents 204's lines: a certain conflict, mechanical either way.
- **The `output_keep` docstrings.** If 204 gives them one source, Decision 4 edits that source.
- **`_entry.py`.** 204 changes `_checked` (`:256-334`), this `_serving` and `_awaited` (`:185-253`): separate hunks (INFERRED).

**The order:** 204 first, as decided. This is built from `dev`'s tip after 204's merge, where its change to `runner.py` is two lines and a re-indent; built at once, whichever lands second rebases. 204 should leave `_serving` and the feed's claim alone, and its pre-build review is the place to say so. Neither depends on the other's behaviour: this adds no argument, and 204 changes no check's outcome (INFERRED from its roadmap line).

### 7. Not structural

`_serving` (9 lines) goes and `_awaited` (57 lines, EXECUTED by an `ast` walk) gains about eight, staying well under 80. `_check_output_keep` gains one branch; under B, `_limits.py` gains a class of a few lines. No module-level mutable or lock, no private API, no platform branch, no test seam: the rows drive the public functions. It moves row R2 toward Strong: the last side effect before the checks goes.

## Design

- `src/wasi_python/_entry.py`: `_serving` removed, with its `contextlib` import if nothing else uses it (READ: only `_serving` does, `:15`, `:185`); `_awaited` claims and ends the feed (Decision 1).
- `src/wasi_python/runner.py`: the two `with _entry._serving(...)` lines removed; the `output_keep` and `on_output` text (Decision 4).
- `src/wasi_python/_limits.py`: `_check_output_keep` (Decision 2), and under B its class.
- `src/wasi_python/_outputs.py`: `OutputFeed`'s docstring.
- `docs/reference/python-api.md` (regenerated), `docs/how-to/output-while-it-runs.md`.
- The rows of Decision 5; `LONG_FUNCTIONS` as it becomes.
- `context/changes/208-a-refused-call-keeps-its-feed.md`: the news file, its lines below, and a claim block with `units` and the `[claim.judge]` of Decision 5. No release-tier row moves, so no release-claims file.

### The CHANGELOG lines

Under **Fixed**:

- **A refused call no longer uses up its `OutputFeed`.** A `run_async` call or session turn refused for an argument, or because its session was busy, used to spend the feed, so passing it again raised `TypeError`. The feed is now taken only once the call is accepted. [Read output while the guest runs](https://claygendron.github.io/wasi-python/how-to/output-while-it-runs/)
- **A non-string `output_keep` raises `TypeError`, as other wrong types do.** It is still a `ValueError` too, so code that caught that keeps working. A string other than "head" or "tail" raises `ValueError`. [Python API](https://claygendron.github.io/wasi-python/reference/python-api/)

Under A, the second line goes under **Upgrading** instead: "**A non-string `output_keep` raises `TypeError`.** It raised `ValueError` before. Catch `TypeError` for a wrong type, as for every other argument." with the same link.

## Intent

An embedder can retry a refused call with the same feed. Every argument of the run family is checked before anything changes, and every wrong type is a `TypeError`.

## Scope

In: the feed's claim and end (Decision 1); `output_keep`'s types (Decisions 2 and 3); the documents (Decision 4); the checks (Decision 5); the news file. Out: the typed argument record and the docstrings that say "as for `run`" (204); any other argument's error type; giving a claimed feed back (Decision 1); `run` and `Session.run`, which never claim a feed.

## Acceptance criteria

1. A `run_async` call or `Session.run_async` turn refused before `_awaited`'s claim leaves its feed unspent, and a call that ran spends it: 5a, 5b and 5c pass on the branch, and 5a and 5c fail on `dev`'s code as stated.
2. A non-string `output_keep` raises `TypeError` from all four entry points before any work, and under B is a `ValueError` too; a wrong string raises `ValueError`: 5d and 5e pass, and fail on `dev`'s code as stated.
3. `_serving` is gone; `_awaited` stays under 80 lines; `tests/public_api.txt` is unchanged; `docs/reference/python-api.md` is current.
4. The owner's choice of Decision 3 is recorded in the landing notes, and the CHANGELOG line sits under its heading.
5. The news file carries the lines above and the claim of Decision 5; the review reads the two changed rows against it.
6. `ruff check`, `ruff format --check`, `mypy --strict`, the rules checks and `uv run pytest tests/lint` are green, and the branch's run is green on three systems.

## Landing notes

Built 2026-12-04 by an agent (Claude Opus 5.5), a sub-agent of the orchestrator's session, in the worktree `../wasi_python-wt/208`, on 204's record. Logs are under the worktree's `build/208/`. Labels as above.

- **Decision 3 (criterion 4).** The owner chose B, "Both types": `_limits._KeepNotAString(TypeError, ValueError)` is raised for a non-string only, and both CHANGELOG lines sit under **Fixed**.
- **Seen failing first (criteria 1, 2).** The rows of Decision 5 on `dev`'s code (`red-on-dev.log`, EXECUTED): 5a and 5c `TypeError: this OutputFeed has served a call already` at the second refusal; 5d `ValueError ... got None`; both rows of 5e `ValueError ... got 3`; 5b's new form passed, as stated. On the branch all six pass, and 5b's old form, run from a scratch file since removed, fails with "DID NOT RAISE TypeError" (`green-on-branch.log`). Without the artifact set, 5a and 5e's streaming row pass and the other two skip (`without-artifacts.log`).
- **The release path of Decision 1.** A turn handed a spent feed raises the feed's `TypeError`, and the session stays open and runs the next turn (EXECUTED, a probe not committed, `probe-spent-feed-on-a-turn.log`).
- **Criterion 3.** `_serving`, `contextlib` and `Iterator` are gone from `_entry.py`; `_awaited` is 65 lines; `LONG_FUNCTIONS` lowers `run_async` from 196 to 195 (`Session.run_async`, 74, is unlisted); `uv run python -I tests/harness/api.py --check` exits 0, `tests/public_api.txt` unchanged, `docs/reference/python-api.md` regenerated. Sizes: `runner.py` 1,126 → 1,122, `_entry.py` 436 → 431, `_limits.py` 239 → 248, `src/` 17,547 → 17,547 (EXECUTED).
- **Adaptations to 204's record, mechanical.** `_awaited` already took the checked `on_output` (`checked.on_output`, `io.on_output`), so the claim reads it there; the claim sits inside `_awaited`'s existing `try` before `live` is written, so its `except` gives the turn's claim back and ends a claimed feed, with no new nesting. The cited line numbers moved; `run_async`'s length was 196 after 204, not 197.
- **Beyond the letter.** `run`'s docstring carries the same `on_output` and `output_keep` text as `run_async`'s, and both changed, so the two stay one text (the page renders `run`'s). 5b's second call passes a `host` and the row asserts it is never asked, to show "before any work". 5c makes the session busy with a blocking tool, as `test_v1_4_sessions.py::test_one_turn_at_a_time` does. The news file's `[claim.judge]` names `tests/checks/test_rules.py` too, for the lowered length.
- **Checks (criterion 6, EXECUTED).** `ruff check` and `ruff format --check` on `src tests scripts release` clean (252 files); `uv run pytest tests/lint` 14 passed; `tests/checks/test_rules.py -m "not slow"` 151 passed, 4 skipped (prior-art 1, git history 3); `typecheck.py` "both passes are clean"; `tests/unit -n 2` with the set, 3,827 passed, 25 skipped, 15 failed, the 14 of `test_build_progress.py` and `test_runner_grants.py::test_the_walk_judges_links` that fail as root on `dev` too (`unit.log`). Guest rows with the set: `test_v1_4_embedding.py -k "async or exit_stops"` 14 passed; `test_v1_4_public_api.py` and three session rows 14 passed.
- **Precheck.** ruff, mypy, the rules checks, their budget and lint ok; the unit step fails on the same 15 root rows; the plan waits only for the review file (`precheck.log`). Lint warns this specification is past 2,000 words.
- **The run (criterion 6).** Pull request 140's run 47404991980 on `12eaa75`: every judge green on Linux, macOS and Windows, the eleven Windows legs read; the gather's summary 1,157 of 2,424 pass, 0 fail, and no `GROWTH` line (READ, the gather's log). `review` and `ci-status` were red only for want of the review file.
