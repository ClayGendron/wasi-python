# Review of 247 — The release workflow is wasiverse's (before it is built)

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of the author's session; not the author
- **Reviewed:** specification 247 as drafted and the last section of `context/decisions.md`, both uncommitted, on `wasiverse-build` at `5570589a`; the six workflows; `release/`; the judge's checks of them.
- **Run:** none (a review before build; no run dispatched, no `gh`, no outside service asked).
- **Box:** 25 minutes, passed while the trial rename ran.
- **Re-ran:** a trial rename in a scratch clone, against eight files: `tests/unit/` `test_ci_plan.py`, `test_scan.py`, `test_set_key.py`, `test_precheck.py`, `test_release_version.py`, `test_pypi_readback.py`, and `tests/checks/` `test_rules.py`, `test_v1_5_rebuild_from_pins.py`. The branch as it is → 2 failed, 1165 passed, 64 skipped. Files and displayed names changed, references untouched → 243 failed. The table below applied, less `.claude/settings.json`, `release/pypi_readback.py` and the pages under `docs/` → 4 failed, 1163 passed: the same 2, and `ruff`'s two, for longer lines. With references untouched, seven release and CI files of `tests_wasiverse/` → 5 failed, 198 passed, 41 skipped (no PyYAML here, so `test_release_workflow.py` mostly skipped).

Labels: EXECUTED, run here; READ, read in the file cited; INFERRED, from knowledge of GitHub, PyPI or `gh`, not checked here.

## The references

`W` is wasi-python's file (it becomes `wasi-python-release.yml`), `V` wasiverse's (it becomes `release.yml`), `S` the signer of wheels already published (it stays). "Quiet" means that no check run here failed when it was left stale, or that no check reads it (READ).

| where | means | if missed |
|---|---|---|
| `.claude/settings.json:15` | W | quiet (finding 1) |
| `.github/workflows/release.yml:28`, `:1661`, `:1714`, `:1764` | W | `:1661` loud; comments quiet |
| `.github/workflows/accept-release.yml:20` | W, by displayed name | loud only if `scan.py:3024` moves |
| `.github/workflows/set-cache.yml:10`, `wasiverse-ci.yml:112` | W, comments | quiet |
| `.github/workflows/wasiverse-release.yml:1`, `:591`, `:869`, `:2281` | V | quiet until a release |
| `release/ci_plan.py:79`, `:1016` | W | quiet |
| `release/precheck.py:34` | W | loud |
| `release/set_key.py:35` | W, a comment | quiet (finding 5) |
| `release/version.py:13`, `:490` | W | `:490` loud |
| `release/pypi_readback.py:10`, `:42` | W | quiet |
| `release/pypi_readback.py:49` | S, the rehearsal | quiet |
| `release/pypi_readback.py:258`, `:264` | V | quiet if the stand-in is stale too |
| `release/npm_release.py:31`, `:64`; `release/loopback_registries.py:61`, `:62` | V | quiet if both are stale |
| `tests/checks/test_rules.py:592`, `:597`, `:751`; `test_v1_5_rebuild_from_pins.py:321` | W | loud |
| `tests/harness/scan.py:342`, `:344`, `:349`, `:1625`, `:5772`, `:5785`, `:5928`; `:3024` by name | W | messages quiet |
| `tests/unit/test_ci_plan.py:67`, `:251`, `:660`, `:677`, `:699` | W | `:660` loud |
| `tests/unit/test_scan.py:2688`; `:4371` by name | W | loud |
| `tests/unit/test_set_key.py:22`, `:232`; `test_precheck.py:16`; `test_release_version.py:310`, `:324`, `:334` | W | loud |
| `tests/unit/test_pypi_readback.py:38` | W; S in its rehearsal, `:200` | quiet |
| `tests_wasiverse/test_ci_python_set.py:34`, `:473`, `:475` | W | `:34` loud |
| `tests_wasiverse/test_front_pages.py:46` | W | loud if missed, quiet if added beside (finding 9) |
| `tests_wasiverse/` `test_release_workflow.py:37`, `test_check_glibc_floor.py:442`, `test_download_and_manifest.py:418`, `test_files_beside_a_program.py:753`, `test_program_rust_pin.py:27` | V | loud |
| `docs/contributing/release-process.md:15`, `:49`; `wasi-python/README.md:12` (twice) | W | quiet |
| `docs/how-to/verify-a-download.md:21`, `:27` | S to 0.1.8, then W | quiet |

Not the file, and they stay: the `User-Agent` strings (`wasiverse-release.yml:170`, `publish_common.py:39`, `release_pins.py:70`, `sign_windows.py:125`, `pypi_readback.py:72`), `accept-release.yml`'s own name, and `name: release` in `test_scan.py`'s made-up workflows. No cache key, concurrency group or judge hash holds either filename (READ). `release/ci_classifier.py:70` matches the whole folder.

## A pull request into `dev`, and the first merge

- **The pull request.** GitHub takes the workflows from the merge result (INFERRED), so `wasi-python-release.yml` runs and reports `ci-status` and `review`. wasiverse's `release.yml` has no `pull_request` trigger (READ).
- **Re-use.** The new path has no history, so the first runs re-use nothing. The key's comparison cannot read the new path at the base, calls the key moved, and builds the set (READ, `ci_plan.py:1072-1078`). Both fail safe.
- **History.** Runs are kept by path (INFERRED): wasi-python's old runs will show under wasiverse's `release.yml`. A branch cut before the merge still finds its own old runs there.
- **The merge.** The push to `dev` starts `wasi-python-release.yml`. The weekly schedule and `accept-release.yml` both follow the default branch, so they change together.
- **Until then.** A wasiverse run named `release` would wake `dev`'s `accept-release.yml`, whose `if:` skips it (READ). Harmless.

## Signatures

- **GitHub attestations: not weaker.** Every check binds the tag: `--source-ref` at `release.yml:1662` and `wasiverse-release.yml:592`, `:870`, `:2282` (READ). `workflows/release.yml` is no prefix of `workflows/wasi-python-release.yml`.
- **npm: not weaker.** Path, repository and ref are compared (READ, `npm_release.py:254-264`).
- **PyPI: weaker until the old publisher goes** (finding 2). A publisher record names repository, file and environment, and no tag.

## Acceptance criteria against evidence

1. Testable, with `git diff -B -M` (finding 6).
2. Testable. `scan.py:3024` holds the first half; the second needs a new check.
3. The first half is testable. The second is a reader's judgement (finding 4).
4. Testable. Today's read-back accepts `release.yml` and refuses the new name; changing the constant alone breaks the rehearsal (EXECUTED).
5. Testable, and needed: nothing reads that address today. Not sufficient (finding 4).
6. Testable against a stated baseline (finding 10).

READ claims: the three `--signer-workflow` checks, the documented command's tag and `accept-release.yml`'s trigger are as written. PyPI's record for 0.1.8 was not re-read.

## Findings, most severe first

1. **Medium. A command agents may run unasked changes its meaning** (`.claude/settings.json:15`; `247:18`). `gh workflow run release.yml` is pre-approved for wasi-python's dry runs, and the specification does not name it. Failure: after the rename it starts wasiverse's release. On a tag's ref that is not a dry run: `plan-lane` sets `is_tag` from the ref alone, and the sign, attest and publish jobs never read the event (READ, `wasiverse-release.yml:83`, `:1062`, `:2299`, `:2351`), though the file's header says a dispatch publishes nothing. With `ENABLE_WASIVERSE_PUBLISH` on, it publishes. `dev` already has a `release.yml` that takes a dispatch, so this may work with `--ref` before the merge (INFERRED). Fix, in Decision 4: "`.claude/settings.json` pre-approves `gh workflow run wasi-python-release.yml` in place of `release.yml`; wasiverse's release is not pre-approved. It is a permission, so the owner approves the line." And in Scope, Out: "a dispatch on a tag's ref signs and publishes as the tag's push does; a later specification makes those jobs require a push."
2. **Medium. wasi-python's present PyPI publisher would trust wasiverse's workflow** (`247:44`). It names `ClayGendron/wasi-python`, `release.yml`, `pypi`. After the rename that is wasiverse's file and environment. Failure: a wasiverse tag pushed before the repository is renamed can upload to `wasi-python` on PyPI, with provenance like a true 0.1.8's (INFERRED). The same holds if the publisher is later given the new repository and keeps the old file. The step says only "before its next release". Fix: "**PyPI, `wasi-python`, before the first wasiverse tag:** remove the publisher that names `release.yml`. Before wasi-python's next release, add one naming the repository it is then released from, `wasi-python-release.yml` and environment `pypi`. No publisher of `wasi-python` ever names `release.yml` again."
3. **Medium. The owner's open instructions still give the old name** (`context/specifications/233-the-wasiverse-command-is-signed-for-macos-and-windows.md:32`; `context/roadmap.md:46`; `247:19`). 233's step 5 tells the owner to enter `wasiverse-release.yml` for the pending publisher, and Decision 5 leaves earlier specifications alone. Failure: the owner follows 233, and PyPI refuses the first upload after the GitHub release is already public (READ, `wasiverse-release.yml:2349`). Fix, in Decision 5: "Two lines are instructions, not records, and change: 233's step 5 says `release.yml`, and the roadmap's line on wasi-python's publisher says `wasi-python-release.yml`." And in the owner's step 1: "If it was already made with `wasiverse-release.yml`, replace it."
4. **Medium. The quiet references have no check that lasts** (`247:36-38`). With the references left stale, 248 checks failed, and none was for `ci_plan.py:1016`, the read-back's constant, or the npm and loopback pair (EXECUTED). The wasiverse check asks only that `--signer-workflow` is present, not what it names (READ, `test_release_workflow.py:809`). Fix, replace criterion 3: "A check holds that (a) no file outside `context/` and `CHANGELOG.md` names `wasiverse-release.yml`; (b) every `--signer-workflow` in a workflow names that workflow's own file; (c) `npm_release.WORKFLOW_PATH`, the loopback's `path` and `file`, and `pypi_readback`'s wasiverse name are `release.yml`; (d) `ci_plan.WORKFLOWS[0]` exists and its top-level env holds every name of `set_key.ENV`. The pull request lists each `release.yml` left, with which of the three it means."
5. **Low. Editing a comment rebuilds the Python set** (`release/set_key.py:35`). The file is part of its own key: the one-word edit moves the key from `8ddbbfe6…` to `da2942ed…` (EXECUTED), so the next runs build from the pins and download the sources again. Decision 4's "the set key's path" is in fact `ci_plan.WORKFLOWS`. Fix, in Design: "`release/set_key.py` names the file in a comment. Correcting it moves the set's key, so one build from the pins follows; it goes in the same push as the rest."
6. **Low. Git does not see two renames** (`247:15`, `:24`). `release.yml` exists before and after, so a plain diff shows 4,298 lines added and as many removed; `git diff -B -M` shows two renames at 99% (EXECUTED). If `dev` edits its `release.yml` first, the merge conflicts there and `wasi-python-release.yml` does not get the edit (EXECUTED). `dev` has no commit past the merge base today. Fix, in Design: "Review it with `git diff -B -M`. A later change to `dev`'s `release.yml` is carried by hand into `wasi-python-release.yml`."
7. **Low. Decision 2 gives the wrong harm** (`247:16`). Left as it is, `accept-release.yml` would wake on wasiverse's runs and skip them. What breaks is that wasi-python's release acceptance is never pushed. Fix: "left as it is, it would never start for wasi-python, and the release's acceptance would not reach `dev`."
8. **Low. Decision 6 leaves out two tag families** (`247:20`). wasiverse's file also signs at `sec-runner-*` and `sec-guest-*`. Fix: "`v<version>` for one; `wasiverse-v<version>`, `sec-runner-*` and `sec-guest-*` for the other. Each wasiverse check names its tag by `--source-ref`. PyPI's provenance names no tag, so there the project and the file tell them apart."
9. **Low. Two replacements must replace, not add** (`tests_wasiverse/test_front_pages.py:46`; `release/version.py:490`). If `release.yml` stays in `WASI_PYTHON_FILES` beside the new name, wasiverse's release file is excused from the old-address check with nothing red. And `version.py notes 0.1.8` would print a command naming a file that did not sign 0.1.8. Fix, in Decision 4: "`test_front_pages.py` swaps the name. `verify_note` is for the version being released; its docstring says that 0.1.8 and earlier are signed by `release.yml`."
10. **Low. Criterion 6 has no baseline** (`247:39`). `test_every_tracked_path_maps_to_an_output_or_to_docs_only` and `test_main_is_linear` already fail on this branch (EXECUTED). Both will also meet the pull request into `dev`. Fix: name them in the criterion as failing before and after.
11. **Low. Published PyPI pages will show another product's badge** (`pyproject.toml:5`; `wasi-python/README.md:12`). The README is the wheel's PyPI page, and a published page cannot change. After the merge, pages up to 0.1.8 show wasiverse's release status under wasi-python's name (INFERRED). Fix, in Decision 5: "The badge on PyPI's pages up to 0.1.8 reads `release.yml` and will show wasiverse's runs; it cannot be changed."

## Constitution checks

- §4: proofs of origin hold once finding 2 is closed. No pin, patch or licence moves.
- §7: nothing tripped. The judge files change by name only; the news file says so.
- Structure: no row moves, and the Kind line is right.

## Disposition (filled in by the author, then confirmed by the reviewer)

The author, 2026-12-19, before the build. Each finding is in the specification's text.

1. **In the text, and open.** Decision 4 and the owner's step 3 carry the line. Asked that day, the owner said "not a priority right now", so `.claude/settings.json` still pre-approves `gh workflow run release.yml`. It is to be settled before publishing is turned on.
2. **Taken.** The owner's step 2 has the fix's words.
3. **Taken.** 233's step 5 says `release.yml`, and the roadmap's line on wasi-python's publisher says `wasi-python-release.yml` (Decision 5).
4. **Taken.** Criterion 3 asks for the lasting check, in four parts.
5. **Taken.** Design says the set's key moves and one build from the pins follows.
6. **Taken.** Design names `git diff -B -M` and the hand carry from `dev`.
7. **Taken.** Decision 2 gives the harm as the finding words it.
8. **Taken.** Decision 6 names the three wasiverse tag families.
9. **Taken.** Decision 4 says the name is swapped, not added beside the old one, and what `verify_note`'s docstring says.
10. **Taken.** Criterion 6 names the two checks that fail before and after.
11. **Taken.** Decision 5 says what PyPI's old pages will show.

## Verdict

Do not build yet: Mediums 1 to 4 each need the lines given above in the specification, and none changes its design.
