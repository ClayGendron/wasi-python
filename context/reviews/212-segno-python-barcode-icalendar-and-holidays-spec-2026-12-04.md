# Review of 212 — segno, python-barcode, icalendar and holidays

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** the specification as drafted, `context/specifications/212-segno-python-barcode-icalendar-and-holidays.md`, at `08a781f` on `spec/212-segno-python-barcode-icalendar-and-holidays`
- **Run:** none: a specification review
- **Re-ran:** the checks under Confirmed, each labelled; with this file written, `uv run pytest tests/lint -q -p no:cacheprovider` (EXECUTED, the count in the report).
- **Time box:** 45 minutes (build-class, with a patch), shared with 211's review.

Labels: EXECUTED, I ran it; READ, I read the file cited; INFERRED, my reasoning. The drafter's downloads were read, never imported or run. CLDR's `LICENSE` was fetched once from raw.githubusercontent.com. No `gh` call and no dispatch. Only this file changed.

Confirmed:

- **The pins (EXECUTED).** PyPI's JSON, read now, gives Decision 1's version, size and SHA-256 for all ten files, with no vulnerability. holidays 0.110 asks `python-dateutil<5,>=4`, and 0.109 asks `<3,>=2.9.0.post0`. The scratch files pass `sha256sum -c`. Every dependency is in the set (`downloads/SHA256SUMS`).
- **The members (EXECUTED).** Step 70's rules give 11, 4, 22, 87 and 1,115 members, as Decision 7 says. `wheel_members` drops every `tests` folder (`make_stdlib_zip.py:100-110`, `:189`) and keeps `entry_points.txt`. qrcode-artistic's entry points are `artistic` and `pil` under `segno.plugin.converter`, which segno looks up when a `to_` attribute is asked for (`segno/__init__.py:952-962`).
- **holidays (EXECUTED and READ).** `diff -rq` shows the sdist's `holidays/` equals the wheel's: 1,112 files, 772 `.mo` files, 1,372,275 B. `_init_translation` is as Decision 5 says (`holiday_base.py:751-779`), and `DE` supports `de`, `en_US`, `th` and `uk`. The patch's route works with the zip's `Traversable`: `joinpath`, `is_file` and `open` answer from zipimport's dict (`recipes/zip_resources.py:150-200`). The localized tests also exercise the environment route: they set `LANGUAGE` (`tests/common.py:363`) and pass `"invalid"` and `""` (`:633-641`).
- **python-barcode (READ).** The font is read only by `ImageFont.truetype` (`barcode/writer.py:129`, `:476`). Pillow without FreeType raises `ImportError`, as python-pptx's `font_file=` does (`docs/reference/packages.md:87`). The wheel's top-level `docs` has no `__init__.py`, so it would import as a namespace package.
- **CLDR (EXECUTED).** `LICENSE` at `c33a1f0a` is "UNICODE LICENSE V3".
- **The holidays tag (EXECUTED, the drafter's clone).** 319 files, 4.9 MB, with `ProcessPoolExecutor` (`test_utils.py:193`) and polib (`test_l10n.py:19`).

## Acceptance criteria against evidence
1. Licences and the patch: approved (READ, `decisions.md` on `spec/203-url-2-5-9`). The sweep missed one notice (Finding 4).
2. Pins: the PyPI pins match. The tag has no route to a recorded hash (Finding 2).
3. Zip names: can be judged.
4. Golden jobs: two cannot repeat as written (Finding 5).
5. Guest checks: can be judged. "holidays' localized tests pass in the guest" depends on Findings 1 and 2.
6. Families: their release groups cannot be measured the way the criterion says (Finding 3).
7. and 8. Can be judged.

## Findings, most severe first
1. **Medium: holidays' tag archive and its sdist unpack into the same folder** (Decisions 5 and 8). GitHub drops a tag's leading `v` in an archive's folder name, so `v0.109` unpacks to `holidays-0.109/` (INFERRED, as cycler's `v0.12.1` does). The sdist step 70 patches unpacks to the same folder. Three things follow. `fetch.unpack` refuses a tree that is already there (`tests/upstream/fetch.py:170-171`). `pins.source_pair` names the tree `build/<top>` (`tests/harness/pins.py:171`). `source_tie_errors` expects the patches of `recipes/patches/<top>/` (`tests/harness/packages.py:682-690`). Failure: on a host that built the set, the fetch stops, or the tag tarball is tied against the patched sdist tree and the drift is reported. No earlier test source shares a top folder with a build tree: plotly's is `plotly.py-7.1.0`, pdfminer's `pdfminer.six-…`. Fix: "Pin the archive at the tag's commit, `https://github.com/vacanza/holidays/archive/28162f79f01d58d56f7bf0b8b9c13a4229f80ea1.tar.gz`, as `holidays-0.109-tag.tar.gz`, as imageio's test images are pinned (`00_download.sh:537`). Its folder, `holidays-28162f79…`, meets no build tree and no patch folder." 193's folium and branca share this collision too. Their tag archives and sdists are both `folium-0.20.0` and `branca-0.8.2`, so the roadmap's 193 line should say so.

2. **Medium: the tag archive has no working fetch** (Decision 8; criteria 2 and 5). The Research line says GitHub's tag archives answered 403 here. `00_download.sh` never writes `SHA256SUMS`. 191's tag archives, cited as precedent, were never fetched, and its suites are `later` (`tests/upstream/packages.toml:452-495`, `roadmap.md:98`). Failure: holidays' suite, which is criterion 5's measure of the patch, does not run. Then the patch rests on one guest check that never passes a language through the environment. Fix: "Before the holidays pull request, the owner chooses by AskUserQuestion among the environment's allowance of the archive host, a release-asset mirror, or `later` with a reserved closer. `test_holidays_reads_its_translations_from_the_zip` adds a call with no `language=` and `LANGUAGE=uk` passed through `env=`."

3. **Medium: the pull request's own run never measures the release groups** (Decision 8; criterion 6). A pull request's run never judges the release tier; only a release-shape dispatch started by the owner does (READ, 194's specification, `:156`). Neither the dispatch nor the release ledger is named. Fix: "Each smoke group is measured by its pull request's run. Each release group is measured by an owner-started release-shape dispatch, asked by AskUserQuestion, or the gap is stated in the landing notes. Claim blocks for the release groups go in `context/release-claims/212-<slug>.toml`."

4. **Medium: one notice is beyond Decision 6's list.** `icalendar/timezone/zoneinfo.py:131-135`, `pickle_rrule_with_cache`, says it is "mainly copied from rrule.replace", which is python-dateutil's (EXECUTED, the sweep). Constitution §4.12 says such a notice is asked again, as Pygments' tomllib line was. Failure: icalendar ships dateutil-derived code that its notice does not name. Fix: "Decision 6 names it, under python-dateutil's notice, which the release already carries. The owner is asked before the icalendar pull request."

5. **Low: two jobs would not repeat.** segno's EPS writer stamps `%%CreationDate` from the clock (`segno/writers.py:419`). Its PDF writer stamps the date and `time.timezone` (`:661`). The calendars job reads Europe/Berlin through `zoneinfo`, which natively reads the host's zone folder before tzdata. Fix: "qr_codes hashes EPS without its `%%CreationDate` line and writes no PDF or TeX. calendars calls `zoneinfo.reset_tzpath(to=[])` first, as `tests/jobs/pandas_tz.py:10` does. The logo is drawn with shapes and no text, since Pillow's default font is FreeType's natively and a bitmap font in the guest."

6. **Low: the patch must do what gettext does.** `gettext.translation` chains every catalogue it finds with `add_fallback` and caches each by path. It returns a copy, because `_init_translation` then adds the parent entity's catalogue as a fallback (`holiday_base.py:766-775`). Each language expands through `gettext._expand_lang`: `uk` becomes `uk_UA.KOI8-U`, `uk_UA`, `uk.KOI8-U` and `uk`. Fix: "Decision 5: chain all the catalogues found, in gettext's order. Copy a cached one before chaining. Name the expansion: the private `_expand_lang`, or `locale.normalize` reimplemented, stated in the upstream draft."

7. **Low: the holidays wheel pin is read by nothing.** folium and branca pin their sdists alone (`downloads/SHA256SUMS:150-151`). Fix: "Pin no holidays wheel. The landing notes record the one comparison (EXECUTED above)."

8. **Low: pointers.** Depends on should name 203. segno's pyzbar tests skip themselves when pyzbar is missing (`tests/test_encode_decode.py:16-19`), so `no-ctypes` is a skip, not a class. icalendar's sdist test folder has 344 files (EXECUTED), not 346. Fix: those values.

## Constitution checks
- §4.1: the patch is a source change of the kind 191's branca and 167's plotly patches were. It is recorded, drafted upstream and approved, and leaves native behaviour unchanged. Holds once Finding 1 keeps its folder apart from the tests' folder.
- §4.2: the PyPI pins hold (EXECUTED); the tag pin does not yet (Finding 2).
- §4.12: holds once Finding 4 is asked.
- §4.3, §4.4 and §4.15: no change.
- Code speaks for itself: the planned doc pages name no specification.
- §7: nothing tripped.

## Disposition (filled in by the author, then confirmed by the reviewer)

All eight taken in the specification, in one revision (the commit after this review's). Mediums 1 to 4 follow the owner's answers of 2026-12-04, by AskUserQuestion.

1. Medium 1, the shared folder: fixed. Decision 8 pins holidays' tests at the tag's commit, `28162f79f01d58d56f7bf0b8b9c13a4229f80ea1`, in the owner's direct form, `https://codeload.github.com/vacanza/holidays/tar.gz/28162f79f01d58d56f7bf0b8b9c13a4229f80ea1`, as `holidays-0.109-tag.tar.gz`. GitHub names a commit's archive folder `holidays-<full sha>/` (INFERRED; the first fetch that succeeds records it, EXECUTED), which meets no build tree and no patch folder. The sdist's pattern, `holidays-[\w.]+\.tar\.gz`, does not match the `-tag` name. The same collision for 193's folium and branca is answered in writing: it is 193's, and the orchestrator carries it to the roadmap's 193 line; this specification edits no roadmap.
2. Medium 2, a route to the archive: the route is fixed; the pin's facts are not yet. The owner chose "Allow the archive host (Recommended)", and the environment now lists `codeload.github.com`. One fetch at 2026-12-04 16:05 UTC and one by-hand retry at 16:09 UTC both answered HTTP 403 inside the proxy's tunnel, with no proxy line (EXECUTED). Two strikes, so the host was not asked again. Decision 8 says the SHA-256, size and top folder are written from the first fetch that succeeds, before the holidays pull request opens. If the host still refuses then, the owner is asked between the routes not taken. The guest check gains a call with no `language=` and `LANGUAGE=uk` passed through `env=`, so the patch's environment route is held in the guest even before the suite runs.
3. Medium 3, the release groups: fixed. The owner chose "Dispatch per package PR (Recommended)". Decision 8 and criterion 6: each smoke group is measured by its pull request's run. Once the pull request is green, the orchestrator asks the owner by AskUserQuestion for one release-shape run on its head, as 191 and 194 did. The landing notes carry its id and numbers, and the release groups' claim blocks go in `context/release-claims/212-<slug>.toml`, named after the news file. Without that run, the landing notes state the gap.
4. Medium 4, icalendar's dateutil lines: fixed. The owner chose "Name it under dateutil (Recommended)". Decision 6 names `icalendar/timezone/zoneinfo.py:131-135` in icalendar's licence entry and points to python-dateutil's notice, which the release already carries. Nothing new ships.
5. Low 5, two jobs that would not repeat: fixed as proposed. `qr_codes` hashes EPS without its `%%CreationDate` line and writes no PDF or TeX. `calendars` calls `zoneinfo.reset_tzpath(to=[])` first, as `pandas_tz.py` does. The logo is drawn with shapes and no text.
6. Low 6, the patch and gettext: fixed. Decision 5 now says the patch chains every catalogue it finds, in gettext's order, with `add_fallback`; it caches parsed catalogues by resource path and returns a `copy.copy`, as `gettext.translation` does, so `_init_translation`'s added fallback never reaches the cache. The expansion of each language is `locale.normalize` reimplemented in `gettext._expand_lang`'s order, not the private function; the upstream draft says so, and a native test there compares its candidates with `gettext.find(…, all=True)` on disk.
7. Low 7, the unread wheel pin: fixed. Decision 1 pins no holidays wheel; the comparison of the sdist's `holidays/` with the wheel's (EXECUTED, by the drafter and by this review) stays as research and goes in the landing notes.
8. Low 8, pointers: all three fixed. Depends on names 203. segno's pyzbar tests are a skip, not a class (Decision 8). icalendar's sdist test folder is 344 files.

## Verdict
Does not land yet: Mediums 1 (the holidays tag and sdist share a build folder), 2 (a working route to the tag archive), 3 (release groups measured only by an owner's dispatch) and 4 (icalendar's dateutil-derived code, to be asked) stand.
