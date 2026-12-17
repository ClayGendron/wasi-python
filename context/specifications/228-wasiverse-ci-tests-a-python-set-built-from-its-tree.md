# 228: Wasiverse's CI tests a Python set built from its tree

- **Status:** drafted 2026-12-17 on `claude/gracious-thompson-oz1qg2` from the owner's instruction of the same day (`context/decisions.md`, "Wasiverse's CI tests a Python set built from its own tree"). No pre-build review: it changes no guest, no artifact set and no build recipe (constitution §5.6), only which set the pull-request jobs run. Built and reviewed 2026-12-17 on `claude/gracious-thompson-oz1qg2` (see Landing notes); not yet merged into `wasiverse-build`.
- **Owner:** Clay Gendron
- **Kind:** the pull-request pipeline (`.github/workflows/wasiverse-ci.yml`, `release/ci_classifier.py`, their checks under `tests_wasiverse/`). No change to the public API, to any guest, to `crates/` source or to the release workflow. Not build-class. Not structural.
- **Depends on:** Specification 222 as built (its checks of the Python guest are the first that a published set cannot run). Nothing in flight.
- **Research it stands on:** the workflows as they stand (READ). `wasiverse-ci.yml` downloads `wasi-python-0.1.8-wasm32-wasip1.tar.xz` in two jobs (`rust-core` on three systems, `python-binding`) and runs their tests on it. `release.yml` and `set-cache.yml` already build a set from the pins, name it by a key (`release/set_key.py key`, the SHA-256 of every build input), keep it in the Actions cache under that key, and check a kept set against the checkout (`release/set_key.py verify`). EXECUTED here on 2026-12-17: on this branch `set_key.py key` prints a key, and `set_key.py verify build/artifacts` passes on the set built from this tree.

## Terms

The **Python set** is `python.wasm`, `python-snapshot.wasm`, `python-stdlib.zip`, `MANIFEST`, `SHA256SUMS` and `LICENSES`: what `scripts/build.sh` leaves in `build/artifacts`. The **set's key** is the name `release/set_key.py key` gives it: a hash of the pins, `scripts/`, `recipes/` and the build's environment. Two trees with the same key build the same set.

## Decisions

1. **No job of `wasiverse-ci.yml` downloads a published Python set.** The two download steps go. No release tag of this repository is named in the workflow.
2. **One job provides the set, built from the pull request's tree.** It computes the set's key. It restores a set kept under that key from the Actions cache. On a miss it runs `scripts/00_download.sh` and `scripts/build.sh`, as `set-cache.yml` does, and saves the set under the key. Hit or miss, it runs `release/set_key.py verify` with the key before anything uses the set. It hands the set to the other jobs as a workflow artifact.
3. **The jobs that run the Python guest take the set from that job.** `rust-core` (all three systems) and `python-binding` download the artifact into `build/artifacts`. A set is the same bytes on every system, so one build serves the three.
4. **The job's environment is the build's.** The key hashes five variables (`set_key.py`'s `ENV`). The job sets them to `release.yml`'s values, name for name, and installs the uv that `UV_VERSION` names. So a tree whose inputs equal `dev`'s reads the set `dev` already keeps, and builds nothing.
5. **A change to a build input runs the jobs that use the set.** The classifier turns on `rust_core` and `python_binding` for a path under `recipes/` or `scripts/`, for `downloads/SHA256SUMS`, and for every other file `set_key.py`'s closure names. It does so already, by its rule that a path no rule names runs everything (READ at build, 2026-12-17; the draft said such a change ran neither, which was wrong). So the classifier does not change. A check holds the property for every file of the closure, so a later narrowing of that rule cannot drop one quietly.
6. **The set job runs only when a job that uses it runs.** A pull request that touches only documentation restores and builds nothing. One that touches only the Node host turns on `rust_core`, so it restores the set; its key is unchanged, so it builds nothing.
7. **The set is trusted because it is checked, not because it is cached.** `verify` checks every file against the set's `SHA256SUMS`, allows no other file, and holds `MANIFEST`'s `pin` and `recipe` lines equal to the checkout. A pull request's cache is readable only by that pull request, its base branch and the default branch, and the release still builds its own set from the pins. So a planted cache entry reaches no release.
8. **In CI a Python-guest check never skips for want of the set.** `tests_wasiverse/_fixtures.py` skips a check of how the Python guest starts when the staged set's `MANIFEST` does not match the tree, and skips every Python-guest check when no set is staged. Both are right on a developer's machine. In CI the set is the tree's and is there, so the Python job turns both skips into failures. The jobs that take the set refuse an empty artifact id before the download and check every file against the set's `SHA256SUMS` after it, as the release's readers do, so a set that did not arrive is a red step and not a quiet skip (the build review's finding 1).
9. **A Python variant of a nine-program check needs only the Python set.** The checks of specification 222 that run each of the nine programs skipped all nine unless all eight other guests were built, so the pull request's Python job ran none of the three Python variants. A variant now skips only when its own guest's files are absent. The eight other guests' variants still skip in the pull request's jobs, which do not build them; specification 226 names their closer.

## Intent

A pull request that changes how the Python guest starts, or anything else the set is built from, is tested on a guest with that change in it.

## Design

```
wasiverse-ci.yml
  classify      -> rust_core, python_binding, … (on every build input of the set already, by the catch-all)
  python-set    if rust_core or python_binding or full:
                  key = release/set_key.py key
                  restore wasi-python-set by key        (this pull request, its base, dev)
                  on a miss: scripts/00_download.sh; scripts/build.sh; save under key
                  release/set_key.py verify <set> --key <key>
                  upload the set as an artifact
  rust-core     needs python-set: download the artifact into build/artifacts; tests as today
  python-binding needs python-set: the same
  ci-summary    needs python-set too
```

The job and step names are suggestions.

## Scope

In scope: `wasiverse-ci.yml`, the checks that read it and the classifier, and the comment of `crates/wasiverse-core/tests/python_snapshot_e2e.rs` that names the published set.

Out of scope: `wasiverse-release.yml` (it builds its own set already), `release.yml`, `set-cache.yml` and `release/set_key.py` (read, not changed), and the digests of the Python set in the wasiverse manifest.

## What it costs

A cold build of the set takes 22 minutes 47 seconds on this machine (4 cores, EXECUTED 2026-12-16) and `set-cache.yml` allows 120 minutes on a runner. A pull request pays it once for each new key: when it first changes a build input, and again each time it changes one. Every other run restores the set. The jobs that use the set wait for it.

## Acceptance criteria

1. `wasiverse-ci.yml` holds no URL of a release of this repository and no `urlretrieve`. A check reads the file and fails on either.
2. The workflow has one job that computes the key, restores by it, builds on a miss with `scripts/00_download.sh` and `scripts/build.sh`, saves under the key, runs `set_key.py verify` with `--key`, and uploads the set. A check holds each of these in the job, and holds the verify step free of any `if:`.
3. `rust-core` and `python-binding` need that job and place its artifact in `build/artifacts` before their first test step. A check holds both.
4. The set job's five variables equal `release.yml`'s top-level values. A check reads both files and compares them, so a change to one without the other is red.
5. The set job runs when `rust_core`, `python_binding` or `full` is true and not otherwise. `ci-summary` needs it and treats its failure as a failure.
6. The classifier turns on `rust_core` and `python_binding` for one path of each kind the key reads: a file under `recipes/`, one under `scripts/`, `downloads/SHA256SUMS`, `release/set_key.py`, `release/build-constraints.txt`, and one gate module under `tests/harness/`. Each case is a row of the classifier's test, and one more check walks the whole closure; both are seen failing with the catch-all rule narrowed.
7. The Python job fails when a test would skip for a set from another tree, or for no set. The check that proves the first runs the skip's own test on a `MANIFEST` with one changed hash and sees the failure; the second, on a folder with no set. Both consumers refuse an id that is not all digits and check the downloaded files against `SHA256SUMS`; a check holds both steps in both jobs, on every system of the matrix.
8. With the eight other guests absent and the tree's Python set staged, the three Python variants of the nine-program checks run and pass, and the other variants skip naming their guest. A check counts them.
9. The steps of the set job run here, in a fresh clone, as the file holds them: the key step prints a key; with the main tree's set copied in as a restored cache, the verify step passes; with one byte of one set file changed, the verify step fails. The build step itself is not re-run for this; the 2026-12-16 build stands for it.
10. Every action is pinned by commit, as its neighbours are, and the job's permissions are `contents: read`.
11. `uv run --no-sync pytest tests_wasiverse -q`, the lint tier and `cargo test -p wasiverse-core --test repo_hygiene` stay green.

## What this does not prove

No run of the workflow on GitHub is part of this change: pushes to this branch start none. The first pull request into `wasiverse-build` is the first real run, and it pays the cold build.

## Landing notes

Built on 2026-12-17 in a worktree on the branch `spec/228-ci-tree-set` and brought onto `claude/gracious-thompson-oz1qg2` by cherry-pick. Not yet merged into `wasiverse-build`.

- **Commits:** `db84bbe` (the classifier's rows; `8b5b61c` on the worktree's branch, which is the name the review uses), `9cb0c1d` (the set job and its checks; `3616e32`), `ff824fb` (one comment; `c4fbbd3`) and `0d24dac` (the review's fix round; `92d4fdf`). Three context commits changed this specification as the build and the review taught it: `b31526f`, `3b37f0f` and `26a8435`.
- **Review:** `context/reviews/228-wasiverse-ci-tests-a-python-set-built-from-its-tree-pr-2026-12-17.md`, by an agent that did not write the change. Round 1 said "Does not land yet": one Medium (the jobs that take the set trusted the artifact id and never checked what arrived, so an empty id could turn every Python-guest test into a skip on a green run) and five Lows. All were fixed in `0d24dac`, with two additions the owner of the code asked for (Decisions 8 as widened and 9). Round 2 says "Lands", with one new Low answered here: the count check of criterion 8 calls the helper the `catalogue` fixture calls, not the fixture, so an edit to the fixture's two lines would stay green. Accepted as it is: the fixture only passes its arguments on.
- **Run:** none. No workflow runs on this branch, so **the workflow itself has never run on GitHub**. Run here instead (EXECUTED by the builder, the reviewer and the orchestrator, each alone): the three workflow-check files 97 passed, with the switch and without it; the whole of `tests_wasiverse` 365 passed and 0 skipped, both ways, in the worktree with a wheel built from the branch; `pytest tests/lint` 14 passed; `ruff check` and `ruff format --check` clean; `cargo fmt --all --check` clean. After the cherry-pick, in the main tree: the three files 97 passed, the lint tier 14 passed, and `release/set_key.py verify build/artifacts` says the set is whole and this commit's.
- **The pull request's Python job, as it will be (EXECUTED here, the eight other guests moved aside, the switch on):** 281 passed, 84 skipped, 0 failed. The three Python variants of the nine-program checks ran. Every skip names a guest the job does not build.
- **With no set staged and the switch on:** the Python-guest checks error or fail where they skipped. In CI this state cannot reach a test: the action that takes the set fails first.
- **Criterion 9, the steps as the file holds them (EXECUTED in a fresh clone, by the builder and again by the reviewer):** the key step prints a key; the verify step passes on a copy of the set built from this tree and fails on one changed byte, an extra file and a wrong key. The local action's two scripts pass on the whole set and fail on an empty or non-numeric id, one changed byte, an extra file, a missing `SHA256SUMS` and a wrong hash. The build step was not re-run for this.
- **Mutations:** the reviewer made 37 changes to the workflow in round 1 (26 red, 11 green) and 25 more in round 2 (24 red). Eight of the eleven are red now. The four that stay green are harmless and named in the review.
- **What a first run will cost.** The set's key on this branch is not `dev`'s (specifications 222 and 223 changed `recipes/`), so the first pull request into `wasiverse-build` builds the set: about 23 minutes on four cores here, with 120 allowed on the runner. Later runs with the same key restore it. A push to `wasiverse-build` seeds that branch's cache for the pull requests after it.
- **Not proven here:** that a cache entry saved by one runner is restored by the next as assumed (the set job alone restores and saves, always on arm64 Linux); the artifact handed to the Windows and macOS legs; and the set job's `setup-uv`, which names its version without a checksum, as `set-cache.yml` does.
- **Skips the switch does not turn into failures:** three older skips for a missing set (`test_audit_regressions.py`, `test_download_and_manifest.py`, `test_legacy_parity.py`) and the Rust end-to-end test that prints "skipping". In CI the action's red step comes before any of them.
- **Found on the way, outside this change:** with no set staged, `make_package_snapshot` looks the set up before it refuses `PWD` in `env`, so one check of specification 222 fails there instead of skipping. It is fixed as a follow-up to 222.
- **The first run on GitHub (pull request 151, run 50025901597, 2026-12-17).** The set job built the set cold. The three jobs whose logs were read took it (the Rust jobs on Linux and Windows, and the Python job); the other consumers were green and their logs were not read. Two jobs were red, each on one test. The Python job's download test holds the staged set to the manifest's pins, and the pins were this machine's build, which differs from the run's in two files; the pins moved to the run's set. The Windows job's hygiene test of the manuals compared a path with forward slashes where Windows gives backslashes; the scan now reports forward slashes on every system. The same run skipped 170 checks in the Python job, for guests that job does not build. The release's guest job runs 168 of them: the 82 in `tests_wasiverse/test_cwd.py` and the 86 in `tests_wasiverse/test_files_beside_a_program.py`. The other two, in `tests_wasiverse/test_audit_regressions.py` (the catalogue's store layout and the Perl library's mount), run with built guests in no job of either workflow; they run on a machine that has `build/guests`, as here. That gap is older than this branch, and the specification that next changes the guest job closes it by adding that file to the job's run. The second run, on `6e13ef2` (run 50035176101), was green in all eleven jobs, the Windows Rust job among them; it is the first run in which Windows reached the test binaries after the hygiene test.
