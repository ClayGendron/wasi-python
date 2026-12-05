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

## Round 2

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `git diff 6764846c a3fe76c3` on `scratch/210-on-211`, the 211 stack's tip as base. Within it: the rebase (`80942d0f`) checked file by file against round 1's diff, where it differs only in the stack's counts and neighbours; RUSTSEC-2026-0628's second patch (`32063f3a`); and cfb's licence (`a3fe76c3`).
- **Run:** none on this head. The calamine 0.39.0 module has not been compiled for `wasm32-wasip1`, nor run in a guest.
- **Box:** 45 minutes. Done inside it.
- **Re-ran (all EXECUTED):**
  - Checks: `tests/lint` → 14 passed. The scan, artifact-rules, patches and pure-suites unit files at `-n 2` → 722 passed. `test_rules.py -m "not slow"` → 152 passed. `ruff check` and `ruff format --check` are clean.
  - By node id, on the trees under `build/`: `test_the_rust_lock_keeps_the_packages_versions` and `test_source_tree_matches_its_tarball` for python-calamine and rpds-py → 3 passed. The tree check collects 49 trees, as `release.yml` expects.
  - Counts: 159 crate pins in the script, in `SHA256SUMS` and in the lock. 44 patch files, as README says. The four new crates' SHA-256 equal their pins.
  - Probe: the lock rule is clean on the real locks. With the sdist's unpatched lock in place of the tree's, it refuses calamine, "names 0.38.0, recipes/rust/Cargo.lock 0.39.0". So 0002's lock half is what the rule reads, and the source-tree check fixes it.
  - Sums: the test-source smoke `measured` totals 1,580.0 G, which by the rule gives 1.6 T. Smoke-b totals 704.4 G, under 725 G. The Windows Rust shard totals 172.9 G.
  - cfb 0.16.0 reads the clock only when it writes: `Timestamp::now` for a new storage, `touch`, and `create`'s root entry. Opening a file never reads it.

### Round 1's dispositions
Lows 2, 3 and 5 are fixed in the specification and the ledger (READ). Low 4's written answer stands. Low 1 is in the pull request's description, which I did not re-read.

### Findings, most severe first
6. **Medium: the head that ships calamine 0.39.0 has no run** (`recipes/patches/python_calamine-0.10.0/0002-calamine-0-39-for-rustsec-2026-0628.patch`). Round 1 read a guest built on calamine 0.38.0. Since then 0.39.0, cfb, fnv and web-time compile into the binary, checked only by `cargo check` on the host and natively. Failure it would hide: a direct clock or entropy import from the new crates, a notice-table miss, a changed byte in the golden job, or new fuel in the guest. It closes when the pull request's run on the rebased head shows, read by the reviewer with no code change in between:
   - (a) The build job: step 52's line with python-calamine and its shimmed count (two expected), assembly passing `crate_notice_errors` with cfb, fnv and web-time, and the tree step at "49 passed".
   - (b) `own-guest-a` on three systems: imports, tags, constructors, target features and the licence notices, on both binaries.
   - (c) `own-guest-c` on three systems: the three calamine checks, the golden job byte for byte, and `test_packages_carry_their_metadata`. `own-guest-b`: `excel`.
   - (d) The python-calamine smoke group on Linux and Windows: 69 passed and 1 xfailed, its fuel within the 1.5× rule of its `measured` (if not, `measured`, the caps and `SMOKE_TOTAL_BOUND` are set again, as a claimed judge change), and smoke-b under 725 G.
   - (e) Every `GROWTH` row of the gather claimed.
7. **Low: the growth figures name the calamine 0.38.0 set** (`context/changes/210-python-calamine.md:44`, the landing notes' "The run's figures"). The bytes and fuel are run 47387195316's, and cfb changes them. Fix: once the new run is in, replace them with its figures and run id. This touches only `context/`.
8. **Low: "its carried patch" in three code comments** (`scripts/steps/52_rust.sh:74-75`, `scripts/00_download.sh:196`, `tests/harness/pins.py:97`). The tree now carries two patches, and 52's comment gives only the rlib's reason. Fix: "with its carried patches: its library is also an rlib, so the umbrella links it, and it asks calamine 0.39.0". The fix is the author's, in the round's fix commit if one is needed.
9. **Low: a table's comment came apart in the rebase** (`tests/harness/scan.py:6672-6674`). "The carried patches the owner chose for each Rust package's tree…" and rpds-py's two lines now sit above `CALAMINE_PATCHES`, not above `CHOSEN_PATCHES`. Fix: move those three lines to just above `CHOSEN_PATCHES`.
10. **Low: smoke-b's first figure was rewritten** (`tests/release_shards.toml:716`). The line opens "647.2 G measured", a figure left from the pre-stack branch. The base has "465.8 G measured", the list's opening total, and the comment's own running total ends at 704.5 G. Fix: restore "465.8 G measured". This is a judge file, so the author fixes it, in the fix commit if one is made; otherwise answer in writing.
11. **Low, written in (`92239c7f`): the specification after 0002.** Decision 4 said "the patch changes only `Cargo.toml`, so the tree's lock is the sdist's own". Design counted 41 pins and one patch. Deviation 5 said no ledger file existed. All three now match the tree.

### Constitution checks
- §4.1: holds for 0002. It is a manifest line and a lock change, applied after 0001. MANIFEST hashes it among the recipe lines. The Security line in the news file names its path. Its draft says to check upstream first. `MODIFIED`, `CHOSEN_PATCHES`, a rule and a unit row hold it, and the rule fails if it is absent.
- §4.2: holds for the four new pins.
- §4.12: cfb's MIT is approved and quoted in §4.12 and `decisions.md`. fnv and web-time offer MIT and are taken as MIT. All three ship their `LICENSE` files.
- Judge changes: `SMOKE_TOTAL_BOUND`, the rule's rename and the renamed unit row are claimed with true reasons. Nothing is weakened: the unit row now also asserts that each patch alone is refused when missing.
- `release.yml`: only the count, 48 to 49.
- §7: nothing tripped.
- Structure: nothing under `src/`.

## Round 3: the run on the rebased head (7dabf3c0)

- **Date:** 2026-12-05
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `7dabf3c0` on `scratch/210-on-211`, rebased onto `dev` at `344979a1` (209, 212 and 211 merged). `git diff 344979a1 7dabf3c0` equals round 2's `git diff ffaf3cf4 e98c46a2` line for line, apart from index lines and hunk headers (EXECUTED). `git show 7dabf3c0` read whole.
- **Run:** 47473366916 on `7dabf3c0`, read through the jobs API: 83 jobs. 68 succeeded. 13 were skipped, as on any pull request (both rebuilds, `same-bytes`, the release tier, publication, acceptance). `review` failed, and `ci-status` failed for `review` alone. Logs read: the build job, the gather, `upstream-pure-smoke-b`, `upstream-windows-pydantic`, `own-guest-a` and `own-guest-c` on three systems, `own-guest-b` on Linux. The gather's record artifact was not read: its storage host is refused by this session's network.
- **Box:** 45 minutes. Done inside it.
- **Re-ran (all EXECUTED):**
  - `tests/unit/test_shards.py` and `test_ci_plan.py` → 352 passed. `test_pure_suites.py` → 41 passed.
  - `own-guest-c` collected locally → 257 nodes, as the run's 255 and 2. They include the five calamine nodes and `test_packages_carry_their_metadata` on both binaries.
  - Sums of `measured` on this base: smoke-b 704.4 G, smoke-c 158.9 G, `upstream-windows-pydantic` 172.9 G. The test-source smoke groups total 1,580.0 G; plus 17 G, rounded up, that is 1.6 T, the head's `SMOKE_TOTAL_BOUND` (the base's is 1.58 T, from 212). 212's third shard does not hold python-calamine's group.
  - After this round's edits: `tests/lint`, `tests/unit/test_news.py` and `release/precheck.py --plan-only`.

### Medium 6, item by item
- **(a) Met; the entropy count is not in the log.** The build job built from the pins; its reuse steps were skipped (READ). Step 52's line reads `rust: orjson 3.13.0, pydantic-core 2.50.4, rpds-py 2026.9.1, python-calamine 0.10.0, _rust_probe, panic=unwind, 2 kept,  [1m17s]` (READ). The progress screen fits it to 80 columns, so the dropped and shimmed counts are cut. The step's `imports` gate stops the step on any direct import the shim does not route, and it passed. So did the binaries' import check in `own-guest-a`. Round 1 named these two as the wall. Assembly passed (`ok 90_artifacts`, READ). `crate_notice_errors` compares the notice tables with the linked graph both ways, and `CALAMINE_CRATES` names cfb 0.16.0, fnv 1.0.7 and web-time 1.1.0 (READ, `scripts/assemble_artifacts.py:1372-1392`); so all three are linked and noticed (INFERRED). The tree step printed `49 passed, 30 deselected` under the grep for 49 (READ).
- **(b) Met.** `own-guest-a`: 156 passed on Linux, Windows and macOS, lost 0 (READ).
- **(c) Met.** `own-guest-c`: 255 passed and 2 skipped (the accepted blocked pair) on each system, gained 5, lost 0 (READ). 211 added no node to that shard's files since the acceptance (EXECUTED, its diff), so the five gained are the calamine nodes; the golden job, `test_calamine_excel_job_matches_native`, is one, and it compares byte for byte. `test_packages_carry_their_metadata` is kept on both binaries. `own-guest-b`: green on three systems; on Linux 146 passed, lost 0; `excel` on macOS 7,079,059,464 to 7,083,022,045 (READ, the gather).
- **(d) Met; the count is inferred.** The gather's budget lines give python-calamine's largest fuel: 17,274,216,586 on Linux and 17,272,816,071 on Windows (READ). That is 1.007 times its `measured`, 17,157,972,893, inside the 1.5× rule and under the 26 G cap; no judge change is needed. Both shards are green, lost 0, gained 1. The check fails on a failure outside a class (the group has none), a trap, a fuel overrun or a collection error, so the suite ran clean on both systems. The 69 and 1 sit in the shard records I could not fetch; I infer them from a clean group within 0.7% of the 69-and-1 run's fuel. Smoke-b's `measured` totals 704.4 G, under 725 G (EXECUTED).
- **(e) Met.** 40 `GROWTH` rows, all on macOS (the accepted metrics are darwin-arm64's), each with a reason, none `unclaimed` (READ). The gather shows five a shard; macOS's `own-guest-c` log counts 189 grown. Every check node is under `tests/checks/`, which 210's `grows` names, so the unshown rows are claimed too (INFERRED).

### Round 2's Lows
- 7: written in by this round, as a bullet in the landing notes ("The third run") and as the news file's growth figures, from this run.
- 8, 9 and 10: fixed in `7dabf3c0` as their fix texts said (READ). Comments only, and the comment's figure in `tests/release_shards.toml`; no value or assertion moved. The run judged that commit.

### Findings, most severe first
12. **Low, answered here: step 52's line hides its counts** (`scripts/steps/52_rust.sh:197`). With four packages named, the 80-column progress line ends at "2 kept,". The shimmed count is in `build/rust/imports.log`, which a green build does not keep. The gates hold the guarantee whatever the count. Fix at the step's next change: put the counts before the package names. No round needed.

Outside this change: a pull request's gather gives each `GROWTH` row the reason of the first news file whose claim matches (`news.reason`). Here that is 209's, merged and accepted, though 210's claim names every row too. Queued apart.

### Constitution checks
- §4.1: holds. Both patches applied to the tree (READ, "applied 0002-calamine-0-39-for-rustsec-2026-0628.patch" in the smoke shards' logs).
- §4.2: holds. The build verified 315 pins, `calamine-0.39.0.crate`, `cfb-0.16.0.crate`, `fnv-1.0.7.crate` and `web-time-1.1.0.crate` among them (READ).
- §7: nothing tripped. Structure: nothing under `src/`.

## Verdict
Lands: run 47473366916 on `7dabf3c0` shows round 2's (a) to (e), calamine 0.39.0 built into both binaries behind its gates, its checks and golden job green on three systems, its smoke group at 1.007 times its measured fuel on Linux and Windows and every growth row claimed, with the entropy count and the suite's 69 and 1 inferred from the gates and a clean group, and Low 12 answered in writing.
