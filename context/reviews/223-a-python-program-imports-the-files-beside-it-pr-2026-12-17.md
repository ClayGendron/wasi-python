# Review of 223 — A Python program imports the files beside it

- **Date:** 2026-12-17
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** specification 223's build, `638ee69`, `7ededf8`, `dcaffd2`, `a7e483a`, on `claude/gracious-thompson-oz1qg2`, head `d860d5f`. It also covers the two follow-ups to specification 222 by the same builder: `276fd4f` (the start step adds no frame), `f18ad46` (the snapshot makers refuse `PWD` before the set lookup) and `d860d5f` (the re-pinned digests). Specification 228's commits are not reviewed here.
- **Run:** none; no pull request is open, nothing dispatched.
- **Re-ran (EXECUTED on `d860d5f`, `build/artifacts` "whole and this commit's"):** `tests_wasiverse` with and without `WASIVERSE_REQUIRE_TREE_PYTHON_SET=1` → 404 passed each; ruff check and format on `python tests_wasiverse` → clean; `mypy --strict python/wasiverse` → clean; `tests/lint` → 14 passed; `cargo fmt --all --check` → 0; `wasiverse-manifest` → 9 passed; `repo_hygiene` → 2 passed. `tests/checks/test_v1_4_embedding.py` whole, alone: this set 3 failed, 201 passed; the published set 4 failed, 200 passed. About 40 probe runs, scripts and logs in `build/review-223/`.
- **Box:** 45 minutes; I went over it.

## Acceptance criteria against evidence
1. Every place, both binaries, a relative script: met (EXECUTED; also `../main.py` under `cwd="/work/sub"` gives `/work`).
2. Switch off, and a bytecode-only entry under the folder: met (EXECUTED). That check was never seen red; I made it red by running its program after `_reactor._stock = ()` and a cleared cache (`No module named 'emb'`).
3. `-c`, `-m`, stdin, sessions, checkpoints, no folder for `/`: met (EXECUTED).
4. The order, `results=` under the prelude, `random.py`, `pyarrow`: met (EXECUTED); `sys.orig_argv` under the prelude is as before.
5. Source-only: met where Decision 7 draws the line (EXECUTED, below), but not on an older set the host accepts (finding 1).
6. Counts: met (EXECUTED). The layout costs 34 calls (21 `stat`, 10 `read`, 3 `list`). `main.py` is read 4 times with the switch on and 4 with it off, so 4 is today's number. The switch adds one `stat` of a script file.
7. Refusals: met (EXECUTED). `-I` or `-X dev` before the flag, or the flag after the script, leave it off. `-Xhost-results` then the flag is refused by the results check, which scans the whole option prefix. `python3`, Python's only alias, refuses it too.
8. Images and `reload`: met (EXECUTED).
9. Met (EXECUTED); the upstream suite in part, as stated.

**Switch off (EXECUTED).** Against `build/b223/set-222`, on both binaries, the path, hooks, cache types and provider record are identical. Only the frame count differs (3 there, 2 here), as intended.

**The finder attacked (EXECUTED).** A planted `.pyc` with a matching header never ran in these cases: from a checkpoint of a session with the switch on, restored with it on as a session and as a run (`_stock` is the stdlib zip alone); in a sibling-prefix folder (`/work/ap` against `/work/app`). `import_path` over any mount is refused, so the stand-aside reaches only read-only grants. A program folder under an `import_path` entry runs its bytecode (`PLANTED`). That is Decision 7, but not what the docs say (finding 2).

**Follow-ups to 222 (EXECUTED).** (a) `_depth` rises before the `try` and falls in its `finally`, so every exit restores it. The directory step runs only at depth 1. The new check pins 2, 4 and 3 frames. On the embedding file, this set fails the three cases the brief names. The published set fails those three and also `test_runner_starts_in_the_folder_pwd_names`, so this set's failures are a subset of the published set's. The builder's XML agrees with the builder: 1183 nodes, two lost, neither from the bootstrap. (b) `make_package_snapshot` checks every argument that needs no set first. The spy would raise `_Reached`, not `ValueError`, on the old order. `test_cwd.py` passes whole.

## Findings, most severe first
1. **Medium: `local_imports=True` on a set that predates the flag runs a planted `.pyc` without a word** (`python/wasiverse/_runner.py:986`, `_validate.py:310`). The host checks a found Python set only against its own `SHA256SUMS`. It accepts any older set named by `WASIVERSE_ARTIFACTS` or the shared legacy `WASI_PYTHON_ARTIFACTS`. An older bootstrap skips `-Xhost-local-imports` as an ordinary `-X` option. Failure (EXECUTED, `build/review-223/probe_old.py`): a program that does `sys.path.append('/other')` and imports `helper`, with a matching `__pycache__/helper.cpython-315.pyc` planted, `local_imports=True`. On this set it prints `42` and reads no `__pycache__` path. On `build/b223/set-222` it prints `PLANTED` and reads `/other/__pycache__/helper.cpython-315.pyc`, with exit 0 and no error. Decision 12 makes the switch the way an embedder gets the source-only rule, so a call that cannot give the rule must not be accepted. Fix: refuse `local_imports=True` before any work with `ArtifactsMissing` when the set's bootstrap does not carry the flag. `tools=` already does this for a set without the guest package (`_runner.py:874`). The set must declare the capability in a form the host can read, for example a line the build writes into `MANIFEST`. Add a check that runs the call against a set without the declaration (a copy of the staged set with the line removed and `SHA256SUMS` re-made, not a published set) and sees the refusal with zero provider calls.
2. **Low: the docs promise more than Decision 7 and Decision 10 give** (`docs/wasiverse/security.md`, the new section; `docs/wasiverse/python.md`, the new section). The security page says "Every folder that was not on the import path when the call started is then read from `.py` source alone. That covers the program's folder…". A program folder under an `import_path` entry is read with its bytecode (EXECUTED above). The Python page says a restored session "keeps the folder of its opening". A session opened with the switch off has no folder, and restored with it on it takes the directory it is in at the restore. Fix, in `security.md`: "Every folder outside the import path the call started with, and outside the folders under those entries, is then read from `.py` source alone." and "The standard library, the `import_path` entries and the folders under them are read as before, bytecode included." In `python.md`: "a session restored from a checkpoint with `local_imports=True` keeps the folder its opening recorded, or, if it was opened without the switch, takes the directory it is in when it is restored." Documentation only; a commit after this review that touches only `docs/` leaves it standing.
3. **Low: the bootstrap's `run` is 111 lines** (`recipes/reactor_bootstrap.py:363`). It was 94 before specification 222 and 98 as `_run`. The 80-line rule binds `src/` only, so this is the rubric's R7 and not a rules check. The frame constraint asks only that nothing stand between `run` and the program's `exec`. A helper that parses the arguments and returns `(mode, target, rest, unbuffered)` or an exit status returns before the program runs, so it adds no frame. Fix: move the `while i < len(args)` loop into such a helper, or answer in writing that the length stays.

## Constitution checks
- §4.1: no upstream source changed. §4.15: off by default, and nothing changes with it off (EXECUTED); finding 1 is a call that does not fail closed.
- Code speaks for itself: no new comment names a specification or memo; `tests/lint` passes.
- Structure: no module-level mutable under `python/wasiverse`. In the bootstrap, `_hook` is made once, `_stock` is set at each start with the flag, and `_folder` is dropped at a session's opening without it. A start without the flag removes the hook (EXECUTED). Not structural, as the Kind line says. Trailers and the two manifests are right.
- §7: nothing tripped.

**The other host** does not refuse the flag in a caller's `argv`. I think that is a record and no more. A caller gains the folder at the end of the path, which the program could add itself, and a rule that only narrows what runs.

## Disposition (filled in by the author, then confirmed by the reviewer)
1.
2.
3.

## Verdict
Does not land yet: finding 1 (Medium). `local_imports=True` on an older set the host accepts runs planted bytecode in silence, and needs a refusal in code.
