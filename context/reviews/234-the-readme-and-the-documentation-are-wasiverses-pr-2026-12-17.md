# Review of 234 — The README and the documentation are wasiverse's

- **Date:** 2026-12-17
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `131a589..3021f40` (nine commits, `ab62ebe` to `3021f40`); `9cd1b82` is the code owner's and not read as part of the change
- **Run:** none read. This review was briefed with no `gh` call and no network, so no pull request run was read; the counts below are local.
- **Re-ran:** `tests_wasiverse/test_front_pages.py`, `test_ci_classifier.py`, `test_ci_python_set.py`, `test_install_page.py`, `test_package_manifests.py`, `test_release_archives.py` → 95 passed, exit 0; `tests/lint` → 14 passed, exit 0; `tests/checks/test_rules.py::test_carried_patches_follow_the_rules`, `tests/unit/test_patches.py`, `tests/unit/test_news.py::test_the_site_is_the_documentations_own_address` → 42 passed, exit 0; both strict site builds → exit 0 (8 pages and 47 pages); `UV_OFFLINE=1 uv build --sdist` → exit 0; the final `test_front_pages.py` against a clone of `131a589` → 9 failed, 12 passed; 17 mutations, listed below. Box: 45 minutes, overrun.

## Acceptance criteria against evidence

1. Checks seen failing — met. EXECUTED: the final check file against a clone of `131a589` fails 9 of 11 tests, the address test listing 51 files (41 asked); the dead-link test passes there, since no old link matches the new `SITE`, and its unit case plants a dead link and sees it refused.
2. The move is a rename, and the sdist carries the README — met. EXECUTED: `git show -M100% --name-status 2d90d82` shows `R100` for both files; both are byte-equal to `131a589`'s root files; the offline sdist's `PKG-INFO` is wasi-python's README.
3. The fast tier's counts — not determined: the brief forbids it here. EXECUTED instead: the re-pointed readers read the new paths. "carried: 99" in `wasi-python/README.md` turns `test_carried_patches_follow_the_rules` red; a hard wrap in `wasi-python/SECURITY.md` turns the paragraph rule red; "specification 234" in the root README turns the citation rule red. `PUBLIC_FILES` and the paragraph rule hold the root's two files and now the folder's two; nothing is released.
4. Both sites build strictly — met. EXECUTED: 8 pages from the root, no HTML naming wasi-python; 47 from `wasi-python/mkdocs.yml` (the old nav's 54 less 7), no `wasiverse/` folder. READ: `docs.yml` runs on `pull_request`, `wasiverse-v*` and `workflow_dispatch`; the deploy carries the repository guard.
5. The examples equal the package READMEs' — met (EXECUTED; dropping `, end=""` turns it red). The packages' own `3` checks were not run.
6. cargo, Node, Bun and all of `tests_wasiverse` — not run here, by the brief; the lint tier and the six changed check files pass (EXECUTED).

Decisions, READ unless marked: D1's floors (`rust-version = "1.97.0"`, `node >=22.0.0`, `>=3.11`), programs and versions (`manifests/artifacts.toml`), platforms (`release/archives.py`'s ten targets) and sandbox sentence (`docs/wasiverse/security.md`) match. D2: six readers and one fixture, each a path. D3: no `rust.md`, a named departure. D4 (EXECUTED): light equals plain byte for byte, dark differs only in its fill; W, A, S and I are byte-equal to `docs/assets/wasi-python.svg`'s and the second S is the first moved 493.92 px; the scale 538/1076.5 = 0.4998 keeps the old 640/1281.3 = 0.4995. D5's hunks are URL for URL (EXECUTED).

The tool-protocol page, READ against the code: `PROTOCOL`, the nine kinds and `batch` (`tools.py`, `_tool_host.py` 556); 1 MiB, 16 MiB, 64-character integers, 4,096-character messages, 2\*\*53−1 (`_tool_host.py` 93 to 98); nesting 64 and 62, echo 64, 100,000 steps, chain 8 and both keyword lists (`_tool_schema.py` 23 to 46); the name pattern (`tools.py` 77); defaults 1,000 and 16 MiB (`_types.py` 31); 1,000 records, 64 values, `6 * room + 1024`, six types, two flags (`_results.py`); −1, −2 and 0 (`door.rs` 17 to 21). The order of the request checks and the guest's `ImportError` are INFERRED.

## Findings, most severe first

1. **Low: the wordmark check lets a script, or a stray path, through** (`tests_wasiverse/test_front_pages.py:71`, `:309`). `WORDMARK_REFUSED` has no `<script` or `<foreignObject`. The path comparison reads only `<path d="…"/>`. Failure: `<script>alert(1)</script>` added to `wasiverse.svg` passes all 21 tests (EXECUTED). So does `<path id="x" d="…"/>` added to `wasiverse-dark.svg` (EXECUTED). The SVG is served from the site, where a script runs when the file is opened directly. Close: refuse `<script`, `<foreignObject` and `<image`. Then assert that the three files are equal once the fill value is blanked, which they are today.
2. **Low: the site's first deploy needs two owner steps that no text names** (`.github/workflows/docs.yml:67`). The `github-pages` environment has a branch and tag policy (READ: the 0.1.0 security audit, 2026-10-25). That policy was made for `v*` tags. 233's step 3 adds `wasiverse-v*` rules to five environments, but not to `github-pages`. So a `wasiverse-v*` deploy may be refused (INFERRED: the policy cannot be read from here). Also, after the rename, Pages likely keeps serving its last deployment, which is wasiverse's address showing wasi-python's site, until a wasiverse deploy runs (INFERRED). Close, in `context/` only: add `github-pages` to 233's step 3 for `wasiverse-v*`, and add a hand run of `docs.yml` right after the rename to its step 0.
3. **Low: the Platforms list reads as if `pip install` works on Android** (`README.md:118`). The install page says Android has no Python wheel (`docs/wasiverse/install.md:13`), and the owner chose no sdist (READ, `context/decisions.md`). Failure: a reader on Termux runs the first install line and pip finds nothing. Close: one fact, with no qualifier on Android. For example, introduce the list as the command's platforms, or say once that the Python wheel is built for every platform but Android, and link the install page's table.
4. **Low: "On any other platform, `cargo install wasiverse` builds the command" is a promise not evidenced** (`README.md:120`, also `docs/wasiverse/install.md:15`). Wasmtime's Cranelift targets only a few architectures (INFERRED; not checked against the crate's features). Close: "on another platform Wasmtime supports", or drop the line.
5. **Low: the out-of-scope line sends jq bugs to jq** (`SECURITY.md:25`). The `jq` program is jaq (READ, `manifests/artifacts.toml` 145). Close: write "jaq".
6. **Low: the departures need a home in the landing notes** (`context/specifications/234-…md`, Landing notes). These are: no `rust.md`, `docs.yml` no longer running on a push to `main`, the cost figures dropped from the tool-protocol page, and two scratch edits made with bare `python3`. They are in the builder's report, not in the specification. Dropping the push-to-`main` build loses little. `main` moves only by a release pull request, whose `pull_request` run already builds both sites (READ). Close, in `context/` only: one sentence for each in the landing notes.

Mutations and what turned red (EXECUTED, each restored and its SHA-256 compared):
- Old address in an npm `package.json`, in `wasiverse-release.yml`, in `download.rs` and in `scripts/steps/apply_patches.sh` → the address test.
- "wasi-python" in the root README, and "wasi_python" in `crates/wasiverse-core/README.md` → the name test.
- README example → the examples test.
- Programs version → the programs test.
- `branches: [main]` in `docs.yml` → the site workflow test.
- Dead `…/pythonx/` link in `python/README.md` → the link test.
- `Cargo.toml` homepage without its slash → the fields test.
- Lint and judge: the citation, paragraph and carried-patch mutations above.
- Not caught: the script and the extra path (finding 1), and a URL-encoded `ClayGendron%2Fwasi-python` (contrived, not a finding).

## Constitution checks

- §4: no patch, no new pinned input, no font or artifact committed. The memo's addendum records the npm tarball's SHA-512 and SHA-256; its proof counts (11 paths, 186 commands, 408 numbers) match `docs/assets/wasi-python.svg` (EXECUTED); the remake cannot be re-run, the font being deleted.
- Code speaks for itself: no added code line cites a specification, review or `context/` (EXECUTED). The folder written joined (`test_front_pages.py:41`) is an exclusion prefix, not a citation, with its reason in a comment: the spirit holds.
- uv only: two bare `python3` scratch edits, named, nothing left behind (finding 6).
- §7: nothing tripped; every commit's trailer is Claude Opus 5.5 (EXECUTED).

Not determined: the pull request's run; the fast tier and its judge-hash lines; cargo, Node, Bun and the rest of `tests_wasiverse`; whether private vulnerability reporting is on (a repository setting); the `github-pages` environment's tag rules; whether GitHub renders a relative `srcset`; what Pages serves after a rename.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Fixed in `f2f5292`. `WORDMARK_REFUSED` adds `<script`, `<foreignObject`, `<image` and `javascript:`, matched in any case. A new `WORDMARK_ELEMENTS` allows only `svg`, `title`, `style`, `g` and `path`. The three files must be equal byte for byte once each file's one fill value is blanked. Both of the reviewer's mutations were made on scratch copies and run through the check before and after (EXECUTED). Before: both passed. After: the `<script>` in `wasiverse.svg` is refused as `('wasiverse.svg', '<script')`, and the extra `<path id="x" d="…"/>` in `wasiverse-dark.svg` as "the three files differ beyond their fill".
2. The code owner's, in the landing notes.
3. Fixed in `f2f5292`. The README's Platforms section now opens: the command and the npm package are published for each platform below; the Python wheel is published for each but Android; on Android, install with the install script, a release archive, `npm install wasiverse` or `cargo install wasiverse`. It is the install page's table (`docs/wasiverse/install.md`, Platforms) and its Android section, stated with no qualifier, as the owner's ruling asks. A new check, `test_the_readme_says_where_the_python_wheel_is_not_published`, reads the install page's table for the platforms whose wheel column says no. It requires the README's sentence naming them, and refuses a README line that puts one beside `pip install`. It failed first on `3021f40`'s README (EXECUTED).
4. Fixed in `f2f5292`, in `README.md` and `docs/wasiverse/install.md`: "On another platform that Rust and Wasmtime support". No architecture is listed: wasmtime 51.0.1's README and `Cargo.toml` in cargo's registry cache name none (READ).
5. Fixed in `f2f5292`: `SECURITY.md` names jaq, as the catalogue does.
6. The code owner's, in the landing notes.

## Verdict

Lands: every Decision is in the files and every criterion I could run holds, and the six Lows are write-ins, three of them in `context/` alone and three a line each in the README, the policy or the check.

## Second read, 2026-12-17

Read: `f2f5292` (the fix: `README.md`, `SECURITY.md`, `docs/wasiverse/install.md`, `tests_wasiverse/test_front_pages.py`) and `5c2048a` (the Disposition), on top of `8001b10`.

1. Fixed (EXECUTED). The script in `wasiverse.svg` and the stray `<path id=…>` in the dark file each turn `test_the_wordmark_is_three_outline_drawings` red. A `<use>` element added to all three files, which the new element allowlist should refuse, turns it red too. A trailing newline added to all three, which it should allow, passes.
2. Open, the code owner's: it goes into 233's owner steps when 233 is rebased (READ, Disposition). It touches `context/` alone.
3. Fixed (READ, EXECUTED). The new sentences match the install page's table: release archive and npm on every row, no wheel on Android. They name Android's routes as facts and use no word that calls Android experimental, untested or lesser. The new check passes for the right reason. Changing the README's sentence turns it red. So does marking Android's wheel "yes" in the install page's table (EXECUTED).
4. Fixed in both pages (READ).
5. Fixed (READ).
6. Open, the code owner's: it goes into 234's landing notes (READ, Disposition). It touches `context/` alone.
7. **Low: an event-handler attribute passes the wordmark check** (`tests_wasiverse/test_front_pages.py:71`). Failure: `onload="alert(1)"` on the `<svg>` element of all three files passes all 22 tests (EXECUTED), since equality across the files cannot see a change made to all three, and the refused list names elements, not attributes. Close: refuse `on` followed by a letter and `=` in an attribute position (a pattern like `\son\w+\s*=`), in any case.

Ran (EXECUTED): `tests_wasiverse/test_front_pages.py` and `test_install_page.py` → 24 passed; `tests/lint` → 14 passed. Mutated 7 times, each file copied first and restored, its SHA-256 compared and `git status` empty after: script, stray path, `<use>` in all three, `onload` in all three (missed: finding 7), a newline in all three (allowed, passes), the README's wheel sentence and the install table's Android cell. The fix introduced nothing else that I found.

The verdict stands: Lands. Finding 7 is a write-in Low, and 2 and 6 are `context/` text.

## Third read, 2026-12-17

Read: `4cd02ae`, which adds two lines to `tests_wasiverse/test_front_pages.py` refusing `\son\w+\s*=` in any case.

7. Fixed (EXECUTED). Each of these mutations, made to all three files, now turns `test_the_wordmark_is_three_outline_drawings` red: `onload="alert(1)"`, `ONClick = "alert(1)"` with spaces around `=`, and `onload` after a newline. The files were copied first and restored, the SHA-256s matched afterwards, and `git status` was empty. The three real files still pass. No `on` followed by a letter appears in them (EXECUTED, grep count 0).

False positives (READ, INFERRED): the pattern reads the whole file, so text such as ` one = …` in `<title>` or `<style>` would be refused too. The drawing holds no such text today, and the title is fixed to "WASIVERSE", so the risk is small and fails safe.

Ran (EXECUTED): `test_front_pages.py` → 22 passed; `tests/lint` → 14 passed.

The verdict stands: Lands. Findings 2 and 6 stay with the code owner, in `context/`.
