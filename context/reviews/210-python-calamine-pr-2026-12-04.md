# Review of 210 — python-calamine

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `origin/dev...ee5f119` (code head `1ca3f7f`; `ee5f119` touches only the landing notes), 45 files, +1,513 −180
- **Run:** 47422010293 on `1ca3f7f`, read once through the jobs API: 78 jobs; every judge shard green on Linux (29), Windows (13) and macOS (14), `quick`, `plan` and the three `verify` legs green, the rebuild, `same-bytes` and publish jobs skipped as on any pull request, `review` red, and the gather still queued, so its `GROWTH` table was not read. Figures were read from the 58 shard records of the first run, 47387195316, under `build/138-records/all/`. That run's build job also ran "The source trees are their tarballs plus the recorded patches", which greps for exactly 46 passed, and it succeeded (READ, its steps).
- **Box:** 45 minutes (a package and a build-class change). Done inside it.
- **Re-ran (all EXECUTED):** `tests/lint` → 14 passed. `tests/unit -n 2` → 15 failed (the root-container rows), 3,747 passed. `test_rules.py -m "not slow"` → 151 passed. The two patch rules and the news-file shape → 3 passed. `test_the_rust_lock_keeps_the_packages_versions` and `test_source_tree_matches_its_tarball[python-calamine]` on the worktree's trees → 2 passed; the lock check never runs in a pull request's CI. The source-tree check collects 46, as `release.yml` now expects. A probe of the real locks: `raised_table_errors` gives `[]` with the empty table and refuses portable-atomic and syn with the old one. `package_version_errors` gives `[]`, and refuses a planted calamine 0.38.1, named.

## Acceptance criteria against evidence
1. The owner's answers are followed, and §4.12 names the crates. Met. `decisions.md:725-726` records "Approve all three" and the licences. The constitution's status line and §4.12 quote them (READ).
2. The pins, the patch and the rules seen failing first. Met. The sdist's SHA-256 equals `downloads/SHA256SUMS` (EXECUTED). There are 153 crate pins in the script, in SUMS and in the lock's registry entries (EXECUTED). The fail-first logs are under `build/210-seen-failing-*` and named in the landing notes (READ).
3. Step 52 builds, its `inits` gate passes, and the lock work is listed. Met, with one gap. The set built in run 47387195316, and the three guest checks pass on three systems (READ, records). The 20 `--precise` commands and the allocator classes are listed. The step's own line, with its entropy count, is not recorded (Low 3).
4. Imports, tags, constructors and target features hold on both binaries. Met. All pass in `own-guest-a` on each system (READ, records).
5. The suite, the three checks and the golden jobs. Met. The smoke group: 69 passed on Linux (17,156,682,847 fuel) and on Windows (17,157,972,893). The golden job: 6,804,322,792. `excel`: 7,080,963,859 (READ, records).
6. Two builds give one SHA-256; `same-bytes` green. Not on a pull request: §5.7 proves reproducibility at the release, as 190 left it, and the notes say so. Not a finding.
7. Bytes, fuel and the licence sweep. Met. Bytes are 110,878,485, 117,722,955 and 73,391,429 (READ, records, equal to the notes). Each crate carries its notices, and `test_licence_notices_cover_every_component` passes (READ). zopfli's crate has no NOTICE file, only `COPYING` and `CONTRIBUTORS`, and both ship (EXECUTED, its listing).
8. The fast tier, lint, `ci-status`, `review` and the news file. Met, apart from this review file.

## Findings, most severe first
1. **Low: the self-check's Windows box is unticked** (pull request 138's description). The landing notes say the Windows legs were read, yet the box still says "Not yet". Its paragraph also still calls the caps "provisional". Fix: tick the box with "run 47422010293: 13 Windows judges and `verify`, green", and drop the "provisional" sentence.
2. **Low: the landing notes leave an answered item open, and give the wrong baselines** (`context/specifications/210-python-calamine.md:173`, `:175`). The source-tree check of python-calamine's tree is listed under "Still open". In fact run 47387195316's build job ran it under the 46-tree grep, and the step succeeded. The caps are given "from 20 G" and "from 1.42 T", which were the branch's own provisional values. Against `dev` they move from 4,615,032,360 and from 1.37 T. Fix: move the tree check to answered, citing that step. Write "from 4,615,032,360 on `dev`" and "from 1.37 T on `dev`".
3. **Low: step 52's line is not recorded** (`context/specifications/210-python-calamine.md:173`). Acceptance criterion 3 and Decision 5 ask for the line's entropy count, two or three. The imports check holds the wall whatever the count is. Fix: quote the `rust: … python-calamine 0.10.0 … N shimmed …` line from run 47387195316's build log.
4. **Low: a figure that reads backwards** (`tests/upstream/python-calamine.toml:6-7`). "the larger of windows' and linux's (17,156,682,847)" puts Linux's smaller figure where the reader expects the value taken. Fix: "(linux's was 17,156,682,847)". This is a judge file, so the fix is the author's.
5. **Low: the release ledger** (Deviation 5, `:171`). AGENTS.md and `context/release-claims/README.md` ask a pull request that changes what a release-tier row runs to write its own ledger file. 203 did, for pydantic-core-r and pydantic-r. This change moves memchr, indexmap, libc and cfg-if under them, and adds a release-tier check. The news file's `grows = ["tests/checks/*"]` and its growth text already give the release a reason, and a lost pass would still be red there. So no guarantee is missing, only the rule's letter. Fix: add `context/release-claims/210-python-calamine.toml` with a `grows` block for those two groups and this reason, or say in the landing notes why the news file's block is enough.

## Constitution checks
- §4.1: holds. One patch, `crate-type` only, applied under the tarball's top folder. MANIFEST hashes it among the recipe lines (READ, `git ls-files recipes`). The news file names it, its draft is under `context/upstream/patches/python_calamine-0.10.0/`, `MODIFIED` states it, and README counts 39 (the rule passes).
- §4.2, §4.4, §4.6, §4.9, §4.12: hold (above).
- Code speaks for itself: no added code line cites a specification, memo, review or `context/` path; `docs/` and README name no number (EXECUTED, grep; lint green).
- Judge changes: every verdict-bearing file changed, and `scan.py`, `DISTRIBUTIONS`, `SMOKE_TOTAL_BOUND` and both caps, has a true `[claim.judge]` line. Sum of `measured` 1,363.96 G, plus 17 G, rounds up to 1.39 T. Both caps are twice their largest fuel. The group cap, 1.5 × 17.16 G, rounds to 26 G. The shard comments' 647.2 G and 158.3 G equal their sums (EXECUTED). `units = 4` is right. Nothing is weakened: the rewritten rows keep every assertion.
- `.github/workflows/release.yml`: only the tree count, 45 to 46, in the build and two rebuild jobs. No token, permission or selection changes.
- Structure: nothing under `src/`. §7: nothing tripped.

Outside this change: `docs/explanation/pinned-releases-and-patches.md:35` says 27 patches, stale on `dev`; queued apart.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Fixed in the pull request's description: the Windows box is ticked with run 47422010293's 13 Windows judges and `verify`, and the "provisional" sentence is gone.
2. Fixed in cc87e6ad: the tree check is answered by run 47387195316's build job; the two baselines read "from 4,615,032,360 on `dev`" and "from 1.37 T on `dev`".
3. Fixed in cc87e6ad: step 52's line from that build job is quoted; it counts two shimmed imports, as Decision 5 expected.
4. Answered in writing: the value the judge takes is the `measured` field under the comment, Windows' 17,157,972,893; the parenthesis gives Linux's figure beside it. Rewording a judge file's comment would need a code commit and a second signing, so it waits for the file's next judge change, where the parenthesis will read "(linux's was …)".
5. Fixed in cc87e6ad: `context/release-claims/210-python-calamine.toml` claims growth for `pydantic-core-r` and `pydantic-r`, and the landing notes name it; their figures follow the release-shape run.

## Verdict
Lands: the build follows the owner's answers and the spec, every judge change is claimed with a true reason and matches the records, the run is green on three systems, and the five Lows are write-ins that need no further round.
