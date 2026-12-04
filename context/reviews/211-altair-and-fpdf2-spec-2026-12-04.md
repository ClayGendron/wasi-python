# Review of 211 — altair and fpdf2

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** the specification as drafted, `context/specifications/211-altair-and-fpdf2.md`, at `223ee80` on `spec/211-altair-and-fpdf2`
- **Run:** none: a specification review
- **Re-ran:** the checks under Confirmed, each labelled; with this file written, `uv run pytest tests/lint -q -p no:cacheprovider` (EXECUTED, the count in the report).
- **Time box:** 45 minutes (build-class), shared with 212's review.

Labels: EXECUTED, I ran it; READ, I read the file cited; INFERRED, my reasoning. The drafter's downloads were read, never imported or run. Two notice files were fetched once each from raw.githubusercontent.com. One slip: a `git ls-tree -l` in the drafter's partial clone of fpdf2 fetched blobs from GitHub before I stopped it. No `gh` call and no dispatch. Only this file changed.

Confirmed:

- **The pins (EXECUTED).** PyPI's JSON, read now, gives Decision 1's version, size and SHA-256 for all four files, with no vulnerability. The scratch files pass `sha256sum -c`. `requires_dist` and `requires_python` are as Decision 1 says, and the set has jinja2 3.1.6, narwhals 2.27.1, packaging 26.3, Pillow 13.0.0 and fonttools 4.67.0 (`downloads/SHA256SUMS`).
- **209 (READ).** 209 pins jsonschema 4.26.0, referencing 0.37.0, jsonschema-specifications 2025.9.1 and rpds-py. altair imports jsonschema at import time, so the altair pull request rightly waits for 209.
- **altair at import (READ).** `load_schema` uses `pkgutil.get_data` (`schema/core.py:488-494`), which zipimport's `get_data` serves. `vega-themes.json` is named only in two docstring URLs (`theme.py:52`, `api.py:3829`), so dropping it is safe. The members count 64. Vega-Lite's `LICENSE` at `d4492fea` is BSD-3-Clause, "University of Washington Interactive Data Lab" (EXECUTED, fetched). The CDN, `inline` and `vl_convert` paths are as Decision 2 says (`html.py:336`, `:407-409`; `_importers.py`).
- **fpdf2 (READ).** `add_font` takes a path that `Path.exists()` finds (`fpdf.py:2695-2700`), so a file under matplotlib's granted `mpl-data` works. The shaping and AES errors are as Decision 3 cites. RC4 is deterministic (`encryption.py:199-211`). The profile is read by `resources.files` from a package with an `__init__.py`. The wheel's licence file is the LGPL-3.0 text, 7,632 B. `fpdf.py:3` reads "LGPL v3.0+".
- **The test trees (EXECUTED, the drafter's clone).** altair has 349 files, 188 plus 120 gallery examples and 32 test modules, and 87 method-syntax examples import `altair.datasets`. fpdf2's tag tree is 122,093,295 B, of which `test/` is 117,112,113 B.

## Acceptance criteria against evidence
1. Licences and notices: approved (READ, `decisions.md` on `spec/203-url-2-5-9`). The sweep is incomplete (Finding 6).
2. Pins: the PyPI pins match. The tag archives have no route to a recorded hash (Finding 2).
3. Zip names: can be judged from the build shard.
4. Notices: can be judged. The facts follow CairoSVG's (`assemble_artifacts.py:662-683`).
5. Golden jobs: `pdf_documents` cannot repeat as written (Finding 3).
6. Guest checks: can be judged.
7. Families: their release groups cannot be measured the way the criterion says (Finding 1).
8. and 9. Can be judged.

## Findings, most severe first
1. **Medium: the pull request's own run never measures the release groups** (Decision 7; criterion 7). Decision 7 says the pull request's run measures each group and replaces the provisional figure before the merge. But a pull request's run never judges the release tier, even when it runs everything; only a release-shape dispatch started by the owner does (READ, 194's specification, `:156`). Neither specification mentions the release ledger either. Failure: `altair-r` and `fpdf2-r` merge on guessed caps, and the first wrong class or overrun shows up in the weekly run or the release pull request. Fix: "Decision 7: each smoke group is measured by the pull request's run. Each release group is measured by a release-shape dispatch on the head, which the owner is asked for by AskUserQuestion, as 191's choice 5 and 194 did. Without that dispatch, the landing notes state the gap. The release groups' claim blocks go in `context/release-claims/211-altair.toml` and `211-fpdf2.toml`."

2. **Medium: the tag archives have no working fetch** (Decisions 1 and 7; criterion 2). The Research line says the archive host answered 403 here. `scripts/00_download.sh` never writes `SHA256SUMS` (its header), so "recorded at the first fetch" needs a fetch the builder can actually make. The spec cites 191 as precedent. But 191's tag archives were never fetched, and its suites are `later` for 193 (`tests/upstream/packages.toml:452-495`, `roadmap.md:98`). Failure: both families stay without tests, or someone pushes to see what CI fetches, which AGENTS.md forbids. Fix: "Before the build, the owner is asked by AskUserQuestion to choose one of three routes. (a) The environment allows the archive host, by `update_environment`. (b) A release-asset mirror, as openpyxl's (`00_download.sh:524`). (c) `later`, with a closer reserved in the roadmap, as 193. Decision 7 records fpdf2's archive size (its tree is 122 MB, EXECUTED) and stages only `test/`."

3. **Medium: an uncompressed fpdf2 document still holds deflated streams** (Decision 3, "Determinism"; Decision 8, `pdf_documents`). `set_compression` switches only page content. fpdf2 always deflates the font files (`PDFFontStream`, `output.py:356-358`), the ICC profile (`:438`) and the CID maps (`:1592`, `:1611`). It also deflates every FlateDecode image, the PNG among them, with `zlib.compress` (`image_parsing.py:1133`). Native Pillow deflates with zlib-ng (READ, `tests/jobs/plot_line.py:8`), and the oracle's own `zlib` is whatever its Python links. Failure: the printed SHA-256 of the "uncompressed" document, with its DejaVu font and PNG, depends on the oracle's zlib, not on fpdf2. "Same bytes on every host" is false. Fix: "Print a whole-document SHA-256 only for a document with core fonts and no image. Print the full document as pypdf reads it back, with each stream's decoded data hashed (`get_data()`). Decision 3 and the how-to say the same bytes on every run in the guest."

4. **Low: the documentation sentence it copies does not exist** (Decision 10). No page under `docs/` and no line of the README says how to use a modified CairoSVG (EXECUTED, grep for `LGPL` and `modified`). Fix: "packages.md gains one paragraph on using a modified fpdf2 (and CairoSVG): grant a folder, put it ahead of the zip on `sys.path`, leave the package out of a package snapshot."

5. **Low: the oracle and the dependency on 203.** 209 adds its four packages to the oracle for its own golden job (209's specification, `:120`, `:166`). Fix: "The oracle gains altair 6.3.0 and fpdf2 2.9.0 on top of 209's. Depends on names 203, whose branch carries the decisions."

6. **Low: the sweep misses provenance written as "Ported".** `fpdf.py:3-9` credits FPDF, the PHP library by Olivier Plathey, "Ported to Python". `CORE_FONTS_CHARWIDTHS` (`fonts.py:1064`) holds Adobe's core-font widths with no notice, unlike pdfminer's `fontmetrics.py`. The wheel's `entry_points.txt` names a `mkdocs.plugins` entry in a `docs` module it does not ship. Fix: "The pattern adds `ported`. The sweep notes name FPDF (PHP) and the width tables as facts. If manojpandey/rc4 has no licence file at a commit, the pinned `spdx-31ba1a50-MIT.txt` goes with the line that names it."

7. **Low: two expected classes are missing for fpdf2.** `test/image/test_load_image.py` imports `ssl` at its top (`:3`), so it does not collect. `test_url_images.py` catches only `HTTPError` and `socket.timeout` (`:19`). Fix: "add `no-ssl` and `no-network`".

## Constitution checks
- §4.1: no patch. Holds.
- §4.2: the PyPI pins hold (EXECUTED). The tag pins do not yet (Finding 2).
- §4.3, §4.4 and §4.15: no import, export or default changes.
- §4.12: the LGPL design states facts and claims nothing it cannot show. It holds once Finding 6 is in.
- Code speaks for itself: the planned comments and doc rows name no specification.
- §7: nothing tripped.

## Disposition (filled in by the author, then confirmed by the reviewer)

All seven taken in the specification, in one revision (the commit after this review's). Mediums 1 and 2 follow the owner's answers of 2026-12-04, by AskUserQuestion.

1. Medium 1, the release groups: fixed. The owner chose "Dispatch per package PR (Recommended)". Decision 7 and criterion 7 now say: the pull request's run measures each smoke group. Once the pull request is green, the orchestrator asks the owner by AskUserQuestion to start one release-shape run on its head, as 191 and 194 did. That run measures `altair-r` and `fpdf2-r`, and the landing notes carry its id and numbers. The release groups' claim blocks go in `context/release-claims/211-altair.toml` and `211-fpdf2.toml`.
2. Medium 2, the tag archives: the route is fixed; the pins' facts are not yet. The owner chose "Allow the archive host (Recommended)", and the environment now lists `codeload.github.com`. Decision 7 pins each archive at its tag's commit in the direct form `https://codeload.github.com/<owner>/<repo>/tar.gz/<sha>`, as `altair-6.3.0-tag.tar.gz` and `fpdf2-2.9.0-tag.tar.gz`. One fetch of each, 2026-12-04 16:05 UTC, answered HTTP 403 (EXECUTED). It came inside the proxy's tunnel, with no proxy line. One by-hand retry of 212's holidays archive at 16:09 UTC answered the same 403, so the host was not asked again: two strikes. Decision 7 says the SHA-256, size and top folder are written from the first fetch that succeeds, before the family's pull request opens. It records fpdf2's tree, 122,093,295 B, of which `test/` is 117,112,113 B, and the judge stages only `test/`.
3. Medium 3, fpdf2's bytes and zlib: fixed as proposed. Decision 3 says fpdf2 deflates font files, the ICC profile, the CID maps and every FlateDecode image with `zlib.compress`, whatever `set_compression` says, so a document's bytes are the same on every run in the guest, not on every host. Decision 8's `pdf_documents` prints a whole-document SHA-256 only for a document with core fonts and no image. Every other document is printed as pypdf reads it back, each stream's decoded `get_data()` hashed. Decision 10's how-to says the same. Decision 7 adds that a reference-PDF comparison in fpdf2's suite may fail for zlib's bytes alone, a class the survey names.
4. Low 4, the documentation sentence: fixed. Decision 10 gives `docs/reference/packages.md` one new paragraph on using a modified fpdf2 or CairoSVG: grant a folder, put it ahead of the zip on `sys.path` before the first import, and leave the package out of a package snapshot.
5. Low 5, the oracle and 203: fixed. Decision 8: the oracle gains altair 6.3.0 and fpdf2 2.9.0 on top of 209's four. Depends on names 203, whose branch carries the decisions.
6. Low 6, the sweep: fixed. Decision 5's pattern adds `ported`. Decision 4's sweep notes name FPDF, the PHP library `fpdf.py:3-9` says fpdf2 was ported from, and `CORE_FONTS_CHARWIDTHS`, the core fonts' widths, as facts. The ARC4 line ships with manojpandey/rc4's licence text read at a commit, or, if the project has none, the pinned `spdx-31ba1a50-MIT.txt` with that line. Decision 3 notes the wheel's `mkdocs.plugins` entry point, kept and inert.
7. Low 7, two classes: fixed. Decision 7's fpdf2 classes add `no-ssl` (`test/image/test_load_image.py` imports `ssl` at its top) and `no-network` (`test_url_images.py`).

## Verdict
Does not land yet: Mediums 1 (release groups measured only by an owner's dispatch), 2 (a working route to the tag archives) and 3 (fpdf2's printed bytes depend on the host's zlib) stand.
