# Review of 211 — altair and fpdf2

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `84f622c0..6764846c` on `scratch/211-on-212` (tree `d7c7ad7f`; base: 212 on 209), with the specification, its pre-build review, the news and ledger files and `decisions.md`'s 0.1.7 section. Also constitution §5.6's review of the build's recipe change (fpdf2 from its sdist with one patch).
- **Run:** none yet; see "The run".
- **Re-ran:** `tests/lint` → 14 passed. `tests/unit -n 2` → 3,750 passed, 15 failed, exactly `dev`'s root-only rows (14 in `test_build_progress`, `test_the_walk_judges_links`). `tests/checks/test_rules.py -m "not slow" -n 2` → 151 passed, 5 blocked without a set; by name, `test_carried_patches_follow_the_rules`, the news-file and ledger checks and `test_every_package_names_its_own_suite` → 5 passed. `test_source_tree_matches_its_tarball[fpdf2]` in the builder's worktree, whose patch, pins and check equal this head's → 1 passed. Three pins match `SHA256SUMS`; the sdist plus the patch (`git apply`) equals the builder's `build/fpdf2-2.9.0`; 48 trees collect; 42 patches, 42 drafts. All EXECUTED.
- **Box:** 45 minutes (a package, build-class); done inside it.

## Acceptance criteria against evidence
1. Owner's answers, §4.12, the sweep — partly met. The five choices, "Approve patch" and "Approve notice" are in `decisions.md` (READ). §4.12 names 211's licences but not the altair_saver lines (L2). The sweep missed three lines (M1).
2. Pins and patch — met (EXECUTED, above). No tag archive and no test-source pattern (READ).
3. Zip names — waits for the run's build shard. `--drop` refuses a path that matches nothing (READ).
4. Notices — met in shape on the builder's local set (READ, `build/211/set/LICENSES/`): LGPL-3.0, GPL-3.0, the ICC terms, the ARC4 lines, and the facts ending with the no-claim sentence. See L1.
5. Golden jobs — design met (READ): only the core-font letter is hashed whole, the rest is pypdf's decoded data, and the JPEG leans on the bit-exact integer DCT, as `jpeg_images` does. Green waits for the run.
6. Guest checks — seen failing (landing notes). Both binaries wait for the run.
7. `later` rows, the `Reserved: 213` line, the ledger — met (READ; the `later` check passed).
8. Figures — provisional until the run (L3).
9. Fast tier, lint — met locally (EXECUTED). `ci-status` waits for the run.

**The patch (§4.1):** hashed in `MANIFEST` with every tracked recipe file (`assemble_artifacts.py:1860-1870`), named in the news file, drafted upstream with its six header lines, known to `pins.py` and `needs.py`; 48 trees in `release.yml`, 42 in the README; staged as holidays' sdist is. With `ssl` the opener keeps its three handlers, so the oracle's stock wheel is a fair native; no other module names the HTTPS classes (EXECUTED). No recipe file reaches an import inside a package, so a patch is the least change.

**HOME:** a judge change, claimed in `[claim.judge]` for both files. It matches what the runner gives every call (`_call.py:481`, `_sessions.py:1149`). It does not weaken the judge. See L6.

**Structure:** no `src/` change. **`.github/`:** `release.yml` changes only comments and three `^47` → `^48 passed` greps. No token, permission or refusal changes.

## Findings, most severe first
1. **M1, Medium: three lines that name borrowed code were never asked** (`altair/utils/_dfi_types.py:2`, `fpdf/output.py:2463`, `fpdf/__init__.py:57`). §4.12 and criterion 1 say a notice beyond the approved list is asked first. Each line escaped 191's pattern, which has no `copied from`, `recipe from`, `pattern from` or `stackoverflow`; 212's drafter missed a "copied from" the same way. The three lines:
   - altair's dataframe-protocol types, "Copied from https://data-apis.org/dataframe-protocol/latest/API.html, changed ABCs to Protocols", 164 lines. The dataframe-api repository is MIT (INFERRED, not read here).
   - fpdf2's `_sizeof_fmt`, "Recipe from: https://stackoverflow.com/a/1094933/636849", six lines close to that answer's code (CC BY-SA).
   - fpdf2's "Pattern from sir Guido Von Rossum: https://stackoverflow.com/a/72911884/636849", a two-line quote above a one-line idiom.

   Failure: 0.1.7 ships code whose source the owner never saw, which is what §4.12's "asked again" forbids. Fix:
   - Run the sweep again over every packed file, with `copied from|copy of|vendored|verbatim|recipe from|pattern from|stackoverflow\.com|gist\.github\.com` added.
   - Ask the owner by AskUserQuestion. Recommended: both Stack Overflow lines "References only", as icalendar's were. For the dataframe types, a line in `LICENSES/altair.txt` with the dataframe-api repository's `LICENSE`, pinned at a commit, as Vega-Lite's is.
   - Record the answer in `decisions.md`, the landing notes' sweep paragraph and, if a notice ships, §4.12.
   - A shipped notice is a code change (`PURE_NOTICES` and a pin), which I read before signing again.

   Closing evidence: the recorded answer, and any notice in the run's `LICENSES/altair.txt`.
2. **L1, Low: two notices ship SPDX's placeholder copyright line** (`scripts/assemble_artifacts.py:1311-1321`, `:1589-1625`). Under a line that names "the mpld3 developers" and "the IPython Development Team", the BSD-3-Clause text reads `Copyright (c) <year> <owner>.`. The ARC4 text reads `<year> <copyright holders>`. 209 replaced the template line (`:1293-1302`). mpld3's holder is likely Jake Vanderplas (INFERRED). Fix: pin mpld3's and IPython's `LICENSE` at a commit, as Vega-Lite's is, and put each holder's line in place of the template. Or answer in writing that the holders could not be read, and say so in the notice.
3. **L2, Low: the constitution lags the answers** (`context/constitution.md:3`, `:48`). §4.12 does not name altair_saver's lines, which the owner approved ("Approve notice"). The Status line has no 2026-12-04 entry for 211, though 209's and 212's have one. Fix (context only): add ", and its lines ported from altair_saver (BSD-3-Clause, the same team's), approved after the build's sweep" after IPython's `_pngxy`. Add a Status entry in 212's words.
4. **L3, Low: the specification is stale for the stack** (`211-altair-and-fpdf2.md:54`, `:192`, `:202`). Decision 3 says "forty-seven" trees and "41" patches; the head has 48 and 42. The landing notes name 209's branch at `738a917`. Fix (context only): the counts, the branch, base and pull request. Put the run's id and figures in place of the provisional ones (criterion 8).
5. **L4, Low: the claims miss four check ids** (`context/changes/211-altair-and-fpdf2.md:27-34`). The three guest checks collect as `[plain]` and `[snapshot]`, and `_names` matches only an exact id or a `*` prefix (`tests/harness/sameness.py:380-385`). `test_source_tree_matches_its_tarball[fpdf2]` is new and not named. 212's holidays file does both. Fix (context only): a `*` on the three names, and the `[fpdf2]` id in `new`.
6. **L5, Low: the oracle's comment is wrong for fpdf2** (`tests/jobs/oracle/pyproject.toml:147`). "the guest's own wheels" is not true for fpdf2: the guest's copy is its patched sdist. Fix: say, as holidays' comment does, that the oracle has fpdf2's stock wheel and the guest has its sdist with a patch that changes nothing where `ssl` exists. A code file, so the fix goes in the round's commit.
7. **L6, Low: `import altair` needs a `HOME`, and no page says so** (`docs/reference/limitations.md:63`). `DatasetCache` calls `Path.home()` while the class is defined (`altair/datasets/_cache.py:304`, READ). An embedder that runs the set on its own engine (`docs/reference/artifacts.md:52`) without `HOME` gets `RuntimeError: Could not determine home directory`. Fix (docs): "altair reads `HOME` while it is imported. The runner always sets one; an engine of your own must too."
8. **L7, Low: `Chart.show()` does not need a browser by default** (`docs/reference/packages.md:122`, `limitations.md:63`). With the default renderer it imports IPython (`altair/vegalite/v6/api.py:3885-3895`, READ). Only the `browser` renderer starts a server and a browser. Fix (docs, and Decision 2's sentence): "`Chart.show()` needs IPython, or a browser with the browser renderer".

M1's ask and L2 to L7 are `context/` or docs, or one comment; L1 may be answered in writing.

## The run
Before the merge, on the rebased head, the pull request's run must show:
- `quick` green, and every judge and `verify` green on three systems.
- The build job building from the pins, not reusing a set, with its tree step at `^48 passed`.
- The build shard passing `test_fpdf2s_source_in_the_zip_is_its_tree`.
- Both jobs and the six guest rows green on plain and snapshot, on Linux, macOS and Windows.
- `test_goldens_reproduce_under_the_pinned_oracle` green.
- The everything prelude, the starting-image check, `test_a_bare_calls_teardown_costs_less[snapshot]` under 212's cap, the notice checks and the wheel under `PYPI_FILE_LIMIT`.
- No `unclaimed` row under `GROWTH`.
- `ci-status` red only for `review`.

The self-check must come from the template, with `Author:` filled in.

## Constitution checks
- §4.1 holds: a recorded patch, hashed, named, drafted upstream and checked against its tree. The facts paragraph dates the change, as CairoSVG's does.
- §4.2 holds. §4.3, §4.4, §4.15 untouched: no `src/` change, no new import. §4.6 holds: vega-themes dropped; the dataset metadata are facts (READ).
- §4.12 holds once M1 is answered, with L1 and L2. §4.9: bytes and fuel only. §4.10: the figures are labelled provisional. §4.13: lint and unit match `dev`. §4.14: one specification on its branch.
- §7: nothing tripped. No added code or docs line names a specification or `context/` path (EXECUTED, grep; lint). The `spec 213` closers are judge data, as holidays' is.

## Disposition (filled in by the author, then confirmed by the reviewer)
Author's answers, in `c615dba2` (`scripts/assemble_artifacts.py`, the oracle's `pyproject.toml`, two docs pages and four `context/` files); my confirmation after each, from round 2's reading below.
1. M1 — asked by AskUserQuestion at about 00:10 UTC on 2026-12-05. fpdf2's two Stack Overflow lines: "References only (Recommended)", no notice. altair's `_dfi_types.py`: "Name it, MIT text (Recommended)": `PURE_NOTICES` quotes its lines 1-4, and `altair_parts` adds a line naming the dataframe-api and the Consortium for Python Data API Standards, with SPDX's pinned MIT text, its template line naming the Consortium's contributors. Recorded in `decisions.md` ("Asked overnight … 2026-12-05"), §4.12 and the Status line, and the specification's sweep paragraph. The sweep, run again with the review's words and more, found two further lines, which the orchestrator placed without asking: `fpdf/fpdf.py:7165` repeats `fpdf/__init__.py:57`, and `altair/vegalite/v6/api.py:514`, "copied from v4", is altair's own earlier code. **Confirmed**, the placement included (round 2, below).
2. L1 — fixed: `holder_text` gives mpld3, IPython, the dataframe-api and ARC4 each its own text, with SPDX's template line replaced, and stops unless that line appears exactly once. The ARC4 notice says its holder was not read. **Confirmed**, with L8 left: the mpld3 and IPython notices do not say their holders were inferred.
3. L2 — fixed: §4.12 names altair_saver's lines and the 2026-12-05 answers, and the Status line has 211's 2026-12-04 entry. **Confirmed.**
4. L3 — fixed: forty-eight trees and 42 patches, the stack's branch and base. The run's id and figures wait for the run. **Confirmed.**
5. L4 — fixed: a `*` on the three guest checks, and `test_source_tree_matches_its_tarball[fpdf2]` in `new`. **Confirmed.**
6. L5 — fixed: the oracle's comment says the guest's fpdf2 is its sdist with a carried patch, which changes nothing where Python has `ssl`. **Confirmed.**
7. L6 — fixed: `limitations.md` and `packages.md` say altair reads `HOME` while it is imported, which the runner sets and an engine of the embedder's own must set. **Confirmed.**
8. L7 — fixed: `Chart.show()` needs IPython with the default renderer, or a browser with the browser renderer, in both pages and Decision 2. **Confirmed.**

## Round 2
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Date:** 2026-12-05
- **Reviewed:** `931104a0..c615dba2` on `scratch/211-on-212`, read whole, with the specification, the news file, the ledger file, `decisions.md`'s new entry and §4.12.
- **Run:** none yet for this head; round 1's list under "The run" stands.
- **Re-ran** (logs under `build/211/r2/`): `ruff check` and `ruff format --check` on `src tests scripts release` → clean. `tests/lint` → 14 passed. `tests/checks/test_rules.py -m "not slow" -n 2` → 151 passed, 5 blocked without a set. `tests/unit -n 2` → 3,750 passed, 15 failed, exactly `dev`'s root-only rows (14 in `test_build_progress`, `test_the_walk_judges_links`); the four unit files that import `assemble_artifacts` alone → 757 passed. All EXECUTED.
- **The notices, EXECUTED.** The six pinned inputs (altair's wheel, fpdf2's sdist, Vega-Lite's licence, SPDX's BSD-3-Clause, MIT and GPL-3.0 texts) match this head's `SHA256SUMS`. fpdf2's sdist, unpacked and patched by `git apply` here, equals the builder's `build/fpdf2-2.9.0`. `altair_parts` and `fpdf2_parts`, called on these with `-I`, give eight and six parts. Every part, label and bytes, is in the author's `build/211/licences-round-1/`. No `<year>`, `<owner>` or `<copyright holders>` line is left in either notice; the two left in `fpdf2.txt` are the GPL's own "How to Apply" lines.
- **The placement of the two further lines: sound; it need not go to the owner** (READ). `fpdf/fpdf.py:7165-7168` is byte for byte `fpdf/__init__.py:57-60`: the same Stack Overflow link, the same two quoted lines, the same one-line idiom. The owner answered "References only" for that link and idiom, and a second copy asks nothing new. §4.12's "its two links to Stack Overflow" stays true: there are two distinct links. `altair/vegalite/v6/api.py:513-516` is a `TODO` and "This was copied from v4." above `__getitem__`, which returns `_expr_core.GetItemExpression(self.name, field_name)`. That is altair's own `vegalite/v4` API, the same expression in altair 4's `Selection` (INFERRED, from the reviewer's knowledge; v4 is not in the wheel). It is under altair's licence, so it needs no notice.
- **My own sweep, wider than the author's** (EXECUTED; the same packed files; adding `based on`, `derived from`, `inspired by`, `courtesy`, `copyright` and `github.com/…/blob` links). Every hit beyond the lines above and Decision 4's is a reference, not borrowed code: a link explaining a type-checker workaround (`display.py:159`, `schemapi.py:910`), "Similar to" polars' function above altair's own mapping (`datasets/_cache.py:78`), a link to narwhals' implementation enum in a docstring (`datasets/_reader.py:141`), "inspired by" polars' API (`api.py:1331`, `:3162`), and fpdf2's own lineage (`fpdf.py:1-9`, `template.py:7-9`, under fpdf2's LGPL).
- **The holders** (READ, with what the reviewer knows marked). The dataframe-api line, "the Consortium for Python Data API Standards contributors", is what that project's licences name (INFERRED). mpld3's licence names "Jake Vanderplas" with 2013, and IPython's "IPython Development Team" from 2008, with individual holders before then, which `_pngxy` postdates (INFERRED, the reviewer's knowledge; neither file read here). So the shipped lines are very likely right. See L8.

### Findings, round 2, most severe first
9. **L8, Low: two notices state an inferred holder as read** (`scripts/assemble_artifacts.py:1317-1325`). "adapted from mpld3, Copyright Jake Vanderplas" and "taken from IPython, Copyright The IPython Development Team" read as copied from each project's licence. Neither licence was read (the specification's sweep paragraph says INFERRED). The ARC4 notice says its own holder was not read, so the three are not alike. Round 1's L1 asked for a pinned licence or for the notice to say so. Failure: a reader of `LICENSES/altair.txt` takes a guessed line for a quoted one. Fix, either: answer in writing that the holders agree with the reviewer's reading above, and leave pinning mpld3's and IPython's licences to a later change; or say in each line, as ARC4's does, that the project's licence file was not read. The second is a code change, which I read before signing again.
10. **L9, Low: two copies of one function** (`scripts/assemble_artifacts.py:1294-1303`, `:1315`, `:1345-1350`). `metaschemas_bsd_3_text` is `holder_text(d, BSD_3_TEXT, …, METASCHEMAS_COPYRIGHT_LINE)`, and `METASCHEMAS_TEMPLATE_LINE` equals `BSD_3_TEMPLATE_LINE`. Fix: fold the first into the second in a later change, or now in L8's commit if there is one. A written answer is enough.

No Medium stands. M1 is closed: the owner answered, the answers are recorded, the notice ships, and the two further lines are placed soundly.

## Verdict
Lands, once the pull request's run on the rebased head shows everything round 1's "The run" lists, with `ci-status` red only for `review`, and L8 and L9 are answered in writing in the pull request (or fixed in one commit I read): round 1's Medium is closed by the owner's recorded answers and the `_dfi_types.py` notice, and its seven Lows are fixed in `c615dba2`.
