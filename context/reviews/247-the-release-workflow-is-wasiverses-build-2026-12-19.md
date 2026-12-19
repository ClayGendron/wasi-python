# Review of 247 — The release workflow is wasiverse's (as built)

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of the author's session; not the author
- **Reviewed:** the uncommitted change on `wasiverse-build` above `5a4d92de`, read with `git diff HEAD -B -M`: 35 paths, and the specification with its landing notes. `git diff HEAD --stat` and `git status --short` were the same after the review as before it (EXECUTED).
- **Run:** none. The change is not pushed. No run was dispatched, no `gh` call made, no outside service asked.
- **Box:** 25 minutes, kept.
- **Re-ran:** in an environment of its own (`uv run --isolated --group dev --group release-lint`). The eight wasi-python files of the review before the build → 2 failed, 1166 passed, 64 skipped; the two are criterion 6's. `tests_wasiverse/` `test_release_workflow.py`, `test_front_pages.py`, `test_ci_python_set.py`, `test_program_rust_pin.py`, `test_check_glibc_floor.py` and `tests/unit/test_pypi_readback.py`, linters required → 179 passed, 2 skipped. `tests/lint` → 14 passed. `ruff check` and `ruff format --check` on `release`, `tests`, `tests_wasiverse` → clean. `actionlint` on the five workflows and on their copies from `HEAD` → the same eight shellcheck notes, six in wasi-python's file and two in `accept-release.yml`.

Labels: EXECUTED, run here; READ, read in the file cited; INFERRED, not checked here.

## Acceptance criteria against evidence

1. The two files stand under their new names; their text is otherwise what it was — met (EXECUTED). `git diff HEAD -B -M --stat` shows two renames of eight lines each. Against its old path at `HEAD`, wasi-python's file differs at `:28`, `:1661`, `:1714`, `:1764` alone, and wasiverse's at `:1`, `:591`, `:869`, `:2281` alone. No tracked file outside `context/` and `CHANGELOG.md` holds the retired name.
2. `accept-release.yml` starts on `wasi-python release` alone; no two workflows share a name — met (EXECUTED). The six names are distinct. Mutation 4 below.
3. The lasting check, in four parts, and the list of each `release.yml` left — met (EXECUTED), with finding 1 on part (b). My search of the tracked tree gives the landing notes' list exactly, line for line, in the three meanings. No hit is swapped the wrong way. By shown name, API path and badge: `accept-release.yml:20`, `tests/harness/scan.py:3025`, `release/ci_plan.py:1016` and `wasi-python/README.md:12` are all wasi-python's and all say so. No concurrency group, `gh workflow` call or script reads either workflow's shown name (READ).
4. The read-back — met (EXECUTED and READ). `check` takes `WORKFLOW`, now `wasi-python-release.yml`, by default (`release/pypi_readback.py:42`, `:131`, `:177`, `:255`). The case "the workflow that signed the old releases" refuses `release.yml` for a new wheel. `rehearse` passes `REHEARSAL_WORKFLOW`, `release.yml` (`:54`, `:221`). wasiverse's read-back compares with `WASIVERSE_WORKFLOW`, `release.yml` (`:279`, `:414`). Mutation 3 below.
5. The plan asks for `wasi-python-release.yml`'s runs — met (EXECUTED). Mutation 2 below. A failed answer gives `None`, so a path with no history re-uses nothing (READ, `release/ci_plan.py:960-978`).
6. The gates give what they gave before — met for what ran here (EXECUTED, the Re-ran line). The fast tier is READ from the landing notes, not run here: five failed before and after, the same five by name. The failure of `test_every_tracked_path_maps_to_an_output_or_to_docs_only` names `Cargo.lock` and its kin, no workflow (EXECUTED).

## Mutations

Each file was restored from a saved copy, and its SHA-256 compared.

1. `release.yml:869`'s signer named `wasi-python-release.yml` → `test_each_product_is_released_by_the_file_that_names_it` fails. Caught.
2. `release/ci_plan.py:1016` put back to `release.yml/runs` → `test_the_plan_reads_wasi_pythons_own_workflow` fails. Caught.
3. `release/pypi_readback.py:221` removed, so the rehearsal wants the new name → `test_the_rehearsal_reads_a_released_wheel` fails. Caught.
4. `accept-release.yml:20` put back to `[release]` → the new check and `test_the_real_release_acceptance_holds` both fail. Caught.
5. `release.yml:869`'s signer unquoted, naming wasi-python's file → the new check passes; only shellcheck is red, for the quoting.
6. The same signer joined by `=`, quoted → all 40 checks of the file pass. Not caught (finding 1).

## The changed files under `.github/` and `release/`, read as code

No job, step, permission, environment or token moves. `release.yml` and `wasi-python-release.yml`: the name and the signer each names. `accept-release.yml`, the holder of the deploy key: the name it starts on. `set-cache.yml`, `wasiverse-ci.yml`: one comment each. `ci_plan.py`: the file whose env the set's key reads, and whose runs may be re-used. `precheck.py`: the file it reads. `set_key.py`: a comment, which moves the key. `version.py`: the note's command. `pypi_readback.py`: what is refused, as criterion 4. `npm_release.py`, `loopback_registries.py`: the path the read-back and its stand-in compare.

## The Disposition of the review before the build

All eleven lines are confirmed against the specification's text and the diff (READ). 1: Decision 4, Scope and the owner's step 3 carry it, and `.claude/settings.json:15` is unchanged, open. 2: the owner's step 2. 3: 233's step 5, `context/roadmap.md:46` and the owner's step 1. 4: criterion 3 and the two new checks. 5 and 6: Design. 7: Decision 2. 8: Decision 6. 9: Decision 4, and `test_front_pages.py:46` swaps. 10: criterion 6. 11: Decision 5. One line of that review outside its Disposition does not hold: finding 2 below.

## Findings, most severe first

1. **Low. The signer check reads one spelling** (`tests_wasiverse/test_release_workflow.py:1000`) — the pattern wants `--signer-workflow "` and a file name, so a signer written another way is not counted. Failure: `--signer-workflow="${REPO}/.github/workflows/wasi-python-release.yml"` at `release.yml:869` passes every check (EXECUTED, mutation 6); so would a signer that names the folder alone, which matches any workflow of the repository. The four signers in the tree are all read, three and one (EXECUTED). Fix, after `signers` is built: `for f in sorted(folder.glob("*.yml")):` / `text = f.read_text(encoding="utf-8")` / `assert text.count("--signer-workflow") == len(signer.findall(text)), f.name`.
2. **Low. There is no news file** (`context/changes/`; `context/reviews/247-the-release-workflow-is-wasiverses-spec-2026-12-19.md:87`) — the review before the build says "the news file says so", and none exists for 247. Failure: at the pull request into `dev`, `ci-status` refuses the change, and the judge's change has no claim. Fix, in the landing notes: "No news file yet. This branch carries none for its specifications. 247's is written at the branch's pull request into `dev`, with its judge claim: `tests/checks/test_rules.py`, `tests/checks/test_v1_5_rebuild_from_pins.py` and `tests/harness/scan.py` change by name only." It touches `context/` alone.

## Open before the first tag, the owner's

These are not defects of the build. The specification names each. They fall due today, since the first release is asked for today.

- **`.claude/settings.json:15`** pre-approves `gh workflow run release.yml`, which now starts wasiverse's release. On a tag's ref with `ENABLE_WASIVERSE_PUBLISH` on, a dispatch publishes: the publish jobs read the ref, not the event (READ, `release.yml:80`, `:2299`, `:2351`). The owner said "not a priority right now". The specification says it is settled before publishing is turned on.
- **PyPI, `wasi-python`:** the publisher that names `release.yml` is removed before the first wasiverse tag (the owner's step 2). Until then it trusts wasiverse's workflow while the repository keeps its name (INFERRED).
- **PyPI, `wasiverse`:** the pending publisher names `release.yml` (the owner's step 1). The owner's word is recorded. The page was not read back.

## Constitution checks

- §4 constraints: every input, pin, patch and licence is untouched. Proofs of origin: each product's check names its own file and its tag, and both read-backs want the right file (EXECUTED). PyPI's trust in the old name is the owner's step 2, above.
- §7 never-do list: nothing tripped. The judge's files change by name, plus one refused case added; no check is weakened (READ, every hunk).
- Structure: no change to `src/` or `crates/`. `judge_once` and `check` gain a parameter with a default, no seam and no state. The Kind line is right.
- Code speaks for itself: the changed code names no specification, review or knowledge path (`tests/lint`, EXECUTED).

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Fixed in the build's one commit, as the finding words it: `tests_wasiverse/test_release_workflow.py` asserts, for each workflow, that every `--signer-workflow` is one the pattern reads. Seen failing with the signer at `release.yml:869` joined by `=`, then 40 passed with the file restored.
2. Taken: the landing notes carry the finding's line.

Confirmed by the reviewer, 2026-12-19, at the second reading. 1: the hunk is read (`tests_wasiverse/test_release_workflow.py:1000-1008`); the file gives 40 passed; the signer at `release.yml:869` joined by `=`, and then naming the folder alone, each fails the check, and the file was restored from its saved copy, SHA-256 compared (EXECUTED). `ruff` and `tests/lint` are clean on it (EXECUTED). 2: the line is at the specification's `:69` (READ). The fast tier's line is filled in: five failed before and after, the same five by name (READ, not run here).

## Verdict

Lands, at the second reading, after the round's one fix: the two renames and every reference are as the specification says, the checks catch a stale or swapped name and now a signer written any other way, and the fast tier gives the same five failures before and after, as the landing notes record.

The first reading's verdict, before the fix, was "Lands" with two Lows.
