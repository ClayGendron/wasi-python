# 228: Wasiverse's CI tests a Python set built from its tree

- **Status:** drafted 2026-12-17 on `claude/gracious-thompson-oz1qg2` from the owner's instruction of the same day (`context/decisions.md`, "Wasiverse's CI tests a Python set built from its own tree"). No pre-build review: it changes no guest, no artifact set and no build recipe (constitution §5.6), only which set the pull-request jobs run.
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
7a. With the eight other guests absent and the tree's Python set staged, the three Python variants of the nine-program checks run and pass, and the other variants skip naming their guest. A check counts them.
8. The steps of the set job run here, in a fresh clone, as the file holds them: the key step prints a key; with the main tree's set copied in as a restored cache, the verify step passes; with one byte of one set file changed, the verify step fails. The build step itself is not re-run for this; the 2026-12-16 build stands for it.
9. Every action is pinned by commit, as its neighbours are, and the job's permissions are `contents: read`.
10. `uv run --no-sync pytest tests_wasiverse -q`, the lint tier and `cargo test -p wasiverse-core --test repo_hygiene` stay green.

## What this does not prove

No run of the workflow on GitHub is part of this change: pushes to this branch start none. The first pull request into `wasiverse-build` is the first real run, and it pays the cold build.

## Landing notes

Not landed.
