# 212: segno, python-barcode, icalendar and holidays

- **Status:** drafted 2026-12-04; asked for by the owner 2026-12-04 (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages": "segno + qrcode-artistic", python-barcode, icalendar and holidays, each licence approved by the choice; of QR codes, "This is a simple task that office people need to get done regularly"). The owner chose holidays **0.109**, not 0.110, on 2026-12-04, because 0.110 needs python-dateutil 4 and the set pins 2.9.0.post0 (`../decisions.md`, the 0.1.7 section, "Asked later the same day": "holidays 0.109"; recorded on 203's branch, which lands first). The owner's choices are answered (2026-12-04, by AskUserQuestion, the same entry), the carried patch of Decision 5 among them. It changes the artifact set and the build recipe and carries one patch, so it is reviewed before it is built (constitution §5.6). Its pre-build review, round 1 (`../reviews/212-segno-python-barcode-icalendar-and-holidays-spec-2026-12-04.md`), found four Mediums and four Lows. This revision takes all eight, three of them on the owner's answers of the same day, and awaits the reviewer's confirmation. One fact is still missing: holidays' tag archive's SHA-256, size and top folder, because the archive host refused the fetch (Decision 8).
- **The owner's choices:** six, all answered 2026-12-04 and written below as recorded: 1, icalendar's table from Unicode's CLDR, approved; 2, holidays' Thai calendar code, adapted from a PHP implementation that states no terms, approved; 3, holidays' carried patch, approved; 4, the tag archive's route, "Allow the archive host (Recommended)"; 5, how the release groups are measured, "Dispatch per package PR (Recommended)"; 6, icalendar's lines copied from dateutil, "Name it under dateutil (Recommended)".
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **build-class** (the zip's bytes and members, `MANIFEST`'s package lines, five pins and their test sources in `downloads/SHA256SUMS`, the licence notices, one carried patch, `recipes/snapshot-packages.txt`), **a judge change** (five families, four golden jobs, two guest checks, the oracle's pins and environment, `SMOKE_TOTAL_BOUND`). Not structural: nothing under `src/` changes, and the guest's imports and exports do not change.
- **Depends on:** 203 (url 2.5.9, on `spec/203-url-2-5-9`, not yet in `dev`): its branch carries the 0.1.7 decisions this cites, holidays 0.109 among them, and every 0.1.7 branch starts from `dev` after it merges. Landed: 035 and 175 (the zip's resource reader and its folder table), 041 (files read by path from the zip), 063 (every package runs its own tests), 170 (Pillow's JPEG codec), 171 (the packages a set carries), 173 (a pure wheel joins the zip), 174 (CairoSVG, which qrcode-artistic uses for an SVG background), 191 (the pure-package recipe this follows, its sdist route for a patched package, and pytz, which icalendar's tests import), 194 (suites judged on provisional fuel, then measured). Siblings that edit the same files: 209 and 211 (the zip, the notices, the oracle, `SMOKE_TOTAL_BOUND`); whichever lands later recomputes the bound and the carried-patch count.
- **Research it stands on:** PyPI's JSON API for segno, qrcode-artistic, python-barcode, icalendar and holidays (the latest and 0.109), read 2026-12-04 (version, files, SHA-256, `requires_python`, `requires_dist`, licence, `vulnerabilities`: none); the five wheels and five sdists downloaded from `files.pythonhosted.org` into an empty scratch folder and matched to PyPI's SHA-256 (EXECUTED, `sha256sum -c`), unpacked and read, never imported or run; `git ls-remote` of the five repositories for their tags (EXECUTED); holidays' tag test folder read through a shallow sparse clone (EXECUTED; GitHub's tag archives answer 403 through this container's proxy, as for 191); after the owner's answer 4, one fetch of holidays' archive from `codeload.github.com` at the tag's commit, 2026-12-04 16:05 UTC, and one by-hand retry at 16:09 UTC, each into a new empty folder under `build/` (EXECUTED: both answered HTTP 403, with the host in the environment's allowed list); each wheel's members compiled with CPython 3.14.2 and deflated at level 9 by a scratch script that follows `scripts/make_stdlib_zip.py`'s rules (EXECUTED); CPython's `gettext.find` and `translation` (READ, `/usr/lib/python3.11/gettext.py:479-564`, the same logic in 3.15); `docs/reference/packages.md` and `limitations.md` for the set's facts.

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

1. Office work asks for QR codes, barcodes, calendar files and public holidays. The set has none of the four. reportlab's barcode and QR modules stay out of the zip (`scripts/steps/70_zip.sh:298`).
2. All five distributions are pure Python, and every dependency they need is already in the set: Pillow, CairoSVG, python-dateutil 2.9.0.post0 and tzdata 2026.6.
3. holidays finds each translation with `gettext.translation(localedir=…)` on a folder beside its own module (`holidays/holiday_base.py:751-779`, READ). In the guest that folder is inside the zip, and `gettext.find` tests each `.mo` path with `os.path.exists` (READ), which a path into the zip fails (041). So any call that names a language raises (Decision 5).
4. python-barcode draws a PNG's text through Pillow's FreeType module, which the set's Pillow lacks (`docs/reference/packages.md:87`). segno has no logo option; the owner's choice was to show a logo pasted over a code made with error correction H.

## Decisions

### 1. What is in

The newest release of each on PyPI, and holidays at 0.109 by the owner's choice (READ, 2026-12-04; each pure, none lists a vulnerability):

| distribution | version | file | SHA-256 | licence (READ) |
|---|---|---|---|---|
| segno | 1.6.6 | `segno-1.6.6-py3-none-any.whl`, 76,503 B | `28c7d081ed0cf935e0411293a465efd4d500704072cdb039778a2ab8736190c7` | BSD-3-Clause |
| segno (tests) | 1.6.6 | `segno-1.6.6.tar.gz`, 1,628,586 B | `e60933afc4b52137d323a4434c8340e0ce1e58cec71439e46680d4db188f11b3` | |
| qrcode-artistic | 3.0.2 | `qrcode_artistic-3.0.2-py3-none-any.whl`, 7,636 B | `a2aa751a7f0220767f70842cceec206b21f9207478b9612d468273a1f46429ae` | BSD-3-Clause |
| qrcode-artistic (tests) | 3.0.2 | `qrcode-artistic-3.0.2.tar.gz`, 9,336 B | `eb71f12673c89f638cf7252554a74ecbe4a22f1ce15920caa53da75a48c181f4` | |
| python-barcode | 0.16.1 | `python_barcode-0.16.1-py3-none-any.whl`, 228,046 B | `5776567478c9a0dae473374bb86631ba0b5ea99aaf302763b364e367ac51f367` | MIT |
| python-barcode (tests) | 0.16.1 | `python_barcode-0.16.1.tar.gz`, 233,777 B | `665ed09516b0088b5593061c5ac8662caa0b08d56bdad328388b1cab39939ac5` | |
| icalendar | 7.3.2 | `icalendar-7.3.2-py3-none-any.whl`, 542,537 B | `f95ce4ff8f41d8ad9ca253a676ef40c672abd3774458d197c215055a0d805cc4` | BSD-2-Clause |
| icalendar (tests) | 7.3.2 | `icalendar-7.3.2.tar.gz`, 525,771 B | `f15380927aed4318860e001c03b543c48578c73aec46e2d384c5d0802082b808` | |
| holidays | 0.109 | `holidays-0.109.tar.gz`, 1,114,391 B | `b1ebc71e8fdb62c7cbf043f781f19e2ea1c69c02ecff5c13dcfda4ebd1d3bb69` | MIT |

holidays' wheel is not pinned: nothing in the build reads it, as folium's and branca's are not (`downloads/SHA256SUMS:150-151`, READ by the review). It was compared once with the sdist (Decision 5), `holidays-0.109-py3-none-any.whl`, 1,744,125 B, SHA-256 `7d39c910167116d41fa6aae18d5e72b4541700cdd37743d799c83db3419201b0` (READ, PyPI), and the landing notes record that comparison.

**Python** (READ, `requires_python`): segno and qrcode-artistic `>=3.5`, python-barcode `>=3.9`, icalendar `>=3.10`, holidays `>=3.11`, which lists 3.15 among its classifiers. None excludes 3.15.

**Dependencies** (READ, `requires_dist`), each already in the set:

- segno: none on 3.10 and later. qrcode-artistic: `segno>=1.0.2` and Pillow; its `svg` extra, CairoSVG, is in the set (2.9.1), so an SVG background works.
- python-barcode: none; Pillow for its `images` extra.
- icalendar: python-dateutil (2.9.0.post0), `tzdata>=2025.3` (2026.6), and typing-extensions below 3.13 only.
- holidays 0.109: `python-dateutil>=2.9.0.post0,<3` (2.9.0.post0). holidays 0.110 asks `>=4,<5`, which is why the owner chose 0.109.

### 2. segno with qrcode-artistic, as wheels

Two `--wheel` lines, no patch. segno writes SVG, PNG (its own encoder over `zlib`), EPS, PDF, PAM, PBM, PPM, text, terminal output and data URIs itself (`segno/writers.py`, READ), and makes Wi-Fi, vCard, MeCard, geo, e-mail and EPC payment codes (`segno/helpers.py`). Its wheel's man page sits under `.data/`, which step 70 never packs.

qrcode-artistic adds `to_pil()` and `to_artistic()` as segno plugins, found through the `segno.plugin.converter` entry points (its `entry_points.txt`; `segno/__init__.py:959-962`, READ). Step 70 keeps a wheel's `entry_points.txt` (`make_stdlib_zip.py:137`), so `importlib.metadata` finds them in the zip (INFERRED; the golden job shows it). `to_artistic()` puts a code over a background image, animated GIFs included, through Pillow, and over an SVG through CairoSVG (`qrcode_artistic.py:233-263`).

**A logo.** segno draws no logo. A code made with `segno.make_qr(data, error="h")` restores about 30% of its codewords, so a logo pasted over its middle, a quarter of its width (about 6% of its area), leaves it readable (INFERRED from QR's error correction levels). `to_pil()` gives the Pillow image, and `Image.alpha_composite` pastes the logo. `make_qr`, not `make`, since `make` may choose a Micro QR code for short data (`segno/__init__.py:24-25`, `:142-152`, READ). The how-to shows it (Decision 9), and the golden job draws it.

### 3. python-barcode, as its wheel, two folders left out

One `--wheel` line, no patch, and two `--drop` lines:

- `--drop docs`. The wheel ships a top-level `docs` folder (Sphinx's `conf.py`, a `Makefile`, six `.rst` pages and a PNG) and a top-level `tests` folder, both named in its `top_level.txt` (READ). Step 70 already leaves every `tests/` folder out (`make_stdlib_zip.py:99-109`); `docs` would otherwise be a top-level package named `docs` in every guest.
- `--drop barcode/fonts`. `DejaVuSansMono.ttf` (321,524 B) is read only by `ImageWriter._paint_text` through `ImageFont.truetype` (`barcode/writer.py:129`, `:466-476`, READ). Pillow's FreeType module is not in the set, so that call raises whatever font it is given, and a path into the zip would not open either (INFERRED). The font leaves, and with it its notice.

So the SVG writer, the default, works whole, text included. `ImageWriter` draws a PNG or JPEG without its text (`writer_options={"write_text": False}`, `barcode/base.py:31`, `:106`); with text it raises `ImportError` from Pillow's missing module (INFERRED; the guest check reads the message). A PNG with text comes from the SVG through CairoSVG, whose cairo draws the digits in DejaVu (`docs/reference/limitations.md:65`).

### 4. icalendar, as its wheel

One `--wheel` line, no patch. Its wheel carries its own tests as `icalendar/tests/` (344 files, 882,790 B, READ), which step 70 leaves out; 87 members remain (EXECUTED, the scratch script).

- **At import** it reads no data file. `icalendar/timezone/tzid.py:29` calls `dateutil.tz.gettz("UTC")` at import; in the guest no system zone file exists, and dateutil answers its own UTC (INFERRED from dateutil 2.9.0's `gettz`). Zones come from `zoneinfo` and the zip's tzdata (`timezone/zoneinfo.py`), which 191's `time_zones` and the `pandas_tz` job already exercise.
- **`Component.example()`** reads `icalendar/tests/<folder>/<name>.ics` beside the package (`cal/examples.py:8-20`, READ). Those files are not shipped, and a path into the zip would not open, so `example()` raises in the guest (INFERRED). It is a documentation helper; the limitations page says so, and no patch is carried for it.
- **Its data:** `timezone/windows_to_olson.py` maps Windows zone names to IANA ones, "taken from the Unicode Consortium" (CLDR's `windowsZones.xml`) at commit `c33a1f0a23e3b676b406345fe0b42c130defc51d` (its docstring, READ). It is what reads an Outlook calendar's `TZID`. The choice 1 decides its notice.

### 5. holidays, from its sdist, with a carried patch

A wheel is never patched (`docs/contributing/adding-a-package.md`), so holidays comes from its sdist, staged under `build/pure-install/` as branca's is, its PKG-INFO as METADATA and its `entry_points.txt` beside it. The sdist's `holidays/` tree equals the wheel's, 1,112 files byte for byte (EXECUTED, a `cmp` of every file; the review's `diff -rq` agrees). The wheel is not pinned (Decision 1).

**Why a patch.** `_init_translation` (`holiday_base.py:751-779`, READ) calls `gettext.translation(entity, fallback=…, languages=…, localedir=<the package folder>/locale)`. When the program names a supported language, `fallback` is false. `gettext.find` builds each `.mo` path under `localedir` and keeps it only if `os.path.exists` says so (READ), and a path inside the zip does not exist to it. So in the guest `holidays.DE(years=2026, language="en_US")` raises `FileNotFoundError`, and so does every entity that names a language (INFERRED from both). 210 entity modules declare `supported_languages` (EXECUTED, a grep of `countries/` and `financial/`), and the wheel carries 772 `.mo` files, 1,372,275 B (EXECUTED). With no `language`, `fallback` is true and gettext reads `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`; the guest has none unless the call's `env=` passes one, so it gets each entity's own-language names.

**The patch**, `recipes/patches/holidays-0.109/0001-read-translations-through-the-package-loader.patch`: when the locale folder is not a folder on disk, `_init_translation` reads each candidate `.mo` through `importlib.resources.files("holidays")` and builds `gettext.GNUTranslations` from its bytes, trying the languages gettext would try (the ones given, or the environment's) in gettext's order, with gettext's fallback rule: a `NullTranslations` when `fallback` is true and nothing is found, `FileNotFoundError` when it is false. On disk it calls `gettext.translation` exactly as today, so native behaviour does not change.

In the zip it does what `gettext.translation` does, step by step (READ, `gettext.py:479-564`; the review's Finding 6):

- **Each language expands as gettext expands it.** gettext's private `_expand_lang` turns `uk` into `uk_UA.KOI8-U`, `uk_UA`, `uk.KOI8-U` and `uk`, through `locale.normalize`. The patch does not call the private function. It reimplements the same expansion on the public `locale.normalize`, in the same order, and stops at `C` as `find` does. The upstream draft says so. Its test compares the patch's candidates with `gettext.find(…, all=True)` on a folder on disk, natively, for every supported language and for `"invalid"` and `""`.
- **Every catalogue found is chained**, in that order: the first is the result, and each later one is added with `add_fallback`, as `translation` does.
- **A cached catalogue is copied before it is chained.** The patch caches each parsed catalogue by its resource path and returns a `copy.copy`, as `translation` caches by path and copies. `_init_translation` then adds the parent entity's catalogue as a fallback (`holiday_base.py:766-775`), so without the copy that fallback would reach the cache and every later entity (INFERRED). This is the route of 167's plotly patch and 191's branca patch. Its upstream pull request is drafted under `../upstream/patches/holidays-0.109/`, written to holidays' contribution rules, read at build; the patch is deleted when a holidays release reads its translations through its package's loader. The README's count of carried patches and the patched-tree count in `release.yml` each gain one.

Rejected: an inner archive under `holidays/locale` that the runner extracts and grants, as matplotlib's data is (`docs/reference/artifacts.md:11`). It needs a runner change and a step for every embedder's own host, for 1.4 MB of translations.

**At import** holidays imports its calendars, the Thai lunisolar one among them (`holidays/calendars/__init__.py:32`, READ), and loads each country's module on first use through a lazy registry guarded by an `RLock` (`registry.py:15`, `:338`), which works without threads. `holidays.ical.ICalExporter` stamps `DTSTAMP` with the time (`ical.py:78`); its `UID`s are `uuid5`, the same on every run (`:35`, `:212`).

### 6. The licences and their notices

`scripts/assemble_artifacts.py`'s `PACKAGES` and `WHEELS` gain the five; each notice is its wheel's licence files, or holidays' sdist's `LICENSE` and `CONTRIBUTORS`. 191's sweep pattern (its Decision 6) over every file packed (EXECUTED in scratch, by the drafter and again by the review) finds, beyond the licences the owner approved by choosing the packages:

- icalendar: the CLDR table of Decision 4 (Unicode-3.0, INFERRED from CLDR's licence; approved by the owner's answer to the choice 1). Its text is pinned from `unicode-org/cldr` at the commit the file names.
- icalendar: `timezone/zoneinfo.py:131-135`, `pickle_rrule_with_cache`, which says it is "mainly copied from rrule.replace", python-dateutil's code (EXECUTED, the review's sweep; the drafter's sweep missed it). The owner was asked by AskUserQuestion on 2026-12-04 how its notice is carried. **The owner's answer, 2026-12-04:** "Name it under dateutil (Recommended)". So icalendar's licence entry names those lines and points to python-dateutil's notice, which the release already carries (python-dateutil 2.9.0.post0 is in `PACKAGES`, `scripts/assemble_artifacts.py:36`, with its wheel's licence files). Nothing new is shipped.
- holidays: `calendars/thai.py:96`, "based on Ninenik Narkdee's PHP implementation", a blog article that states no terms (READ; approved under holidays' MIT notice by the owner's answer to the choice 2). The rest of the pattern's hits are references to sources of dates, facts, named in the sweep's notes.
- segno, qrcode-artistic and python-barcode: their own copyright lines only.

The builder repeats the sweep on the staged trees and asks again for any notice beyond this list (§4.12).

### 7. Size and fuel

| distribution | members | in the zip (EXECUTED under 3.14.2; INFERRED for 3.15.2) |
|---|---|---|
| segno | 11 | 116,331 B |
| qrcode-artistic | 4 | 9,024 B |
| python-barcode, less `docs` and `barcode/fonts` | 22 | 52,608 B |
| icalendar, less its tests | 87 | 393,146 B |
| holidays | 1,115 | 2,171,369 B |
| **all** | **1,239** | **about 2.74 MB** |

Each member compiled by the scratch script with CPython 3.14.2 and deflated at level 9, with its headers and a `top_level.txt`; the patch moves holidays' figure by a few hundred bytes. Step 70's line under 3.15.2 is the number. holidays' 1,115 members sit under one top-level folder, so a plain start reads one more folder entry (175). The builder records the zip's and the wheel's bytes against `PYPI_FILE_LIMIT`, both starts, each package's import, `holidays.US(years=2026)`, and each job's fuel, and the news file claims each growth.

### 8. The five families, judged as 194 judged pydantic's

Each package gets `tests/upstream/<name>.toml` and `.ini`, a smoke group in the normal tier, the rest in the release tier (or the whole suite as its smoke group where it is small, as annotated-types'), a release shard, `kind = "suite"` in `packages.toml`, and its name in `PURE_SUITES`. Expected classes are INFERRED here; each family's survey decides.

| family | test source | size (EXECUTED) | kit extras | expected classes |
|---|---|---|---|---|
| segno | sdist, `tests/` | 67 entries, 641 test functions | pypng (`png`), read at build | none known; the decoding tests skip themselves when pyzbar is missing (`tests/test_encode_decode.py:16-19`, READ by the review), so they are skips, not a class |
| qrcode-artistic | sdist, `tests/` | 2 modules, 22 tests | none | none known; the SVG background test runs through CairoSVG |
| python-barcode | sdist, `tests/` | 7 modules, 29 tests; the whole suite one group | none | `pillow-no-freetype` (`test_writers.py`'s `ImageWriter` tests with text) |
| icalendar | sdist, `src/icalendar/tests`, staged as xarray's `xarray/tests` are (`stage_folders`, `package_inits`) | 344 files, 1,266 tests | hypothesis (in the kit), pytz (in the zip) | `examples-beside-the-package` (tests that call `example()`); `test_cli_tool.py` if it runs a process |
| holidays | tag `vacanza/holidays` `v0.109`, a lightweight tag at `28162f79f01d58d56f7bf0b8b9c13a4229f80ea1`, pinned at that commit (below) | 319 files, 4.9 MB, 6,119 test functions (unittest) | polib for `test_l10n.py`, which reads the tag's `.po` files | `no-processes` (`test_utils.py`'s `ProcessPoolExecutor`); `tests/scripts/` not selected (the repository's scripts) |

The tags of the others, for the record (EXECUTED): segno `1.6.6` peels to `9b67a3f2`, qrcode-artistic `3.0.2` to `d4f53350`, python-barcode `v0.16.1` to `cf58852b`, icalendar `v7.3.2` is `3451fdb2`. holidays' test folder was read here through a shallow sparse `git clone`, as research data only; the build does not use that route.

**holidays' tag archive.** Two problems stood in the draft (the review's Findings 1 and 2). GitHub drops a tag's leading `v` in its archive's folder, so the tag's archive would unpack to `holidays-0.109/`, the same folder as the sdist step 70 patches. `fetch.unpack` refuses a tree already there (`tests/upstream/fetch.py:170-171`), `pins.source_pair` names the tree by its top folder (`tests/harness/pins.py:171`), and the patch rules expect `recipes/patches/<top>/` (READ, the review). And no route reached the archive host: `github.com`'s archive URLs answered 403 here, and `scripts/00_download.sh` never writes `SHA256SUMS`. The owner was asked by AskUserQuestion on 2026-12-04 to choose among the environment allowing the archive host, a release-asset mirror, or `later`. **The owner's answer, 2026-12-04:** "Allow the archive host (Recommended)". The environment now allows `codeload.github.com` only; `github.com` itself still answers 403. So the archive is pinned in the direct form at the tag's commit, which settles both:

| pin | URL | SHA-256, size, top folder |
|---|---|---|
| `holidays-0.109-tag.tar.gz` | `https://codeload.github.com/vacanza/holidays/tar.gz/28162f79f01d58d56f7bf0b8b9c13a4229f80ea1` | not yet recorded |

A commit's archive unpacks to `holidays-28162f79f01d58d56f7bf0b8b9c13a4229f80ea1/` (INFERRED, as GitHub names a commit's archive). That folder meets no build tree and no patch folder. `tests/harness/pins.py` gains a test-source pattern, `holidays-[\w.]+-tag\.tar\.gz`, beside the sdist's `holidays-[\w.]+\.tar\.gz`; neither matches the other's name, since `[\w.]` takes no `-`.

One fetch, `curl -fsSL --proto '=https'` into a new empty folder under `build/`, at 2026-12-04 16:05 UTC, answered HTTP 403, and one by-hand retry at 16:09 UTC answered the same (EXECUTED). Both refusals came inside the proxy's tunnel, with no line from the proxy, while the environment listed `codeload.github.com` among its allowed hosts. Two strikes, so the host was not asked again. The pin's facts come from the first fetch that succeeds: before the holidays pull request opens, one fetch by hand records the archive's SHA-256, its size and its top folder (`tar -tzf … | head -1`), all EXECUTED, in `downloads/SHA256SUMS` and the landing notes. Nothing in the archive is run. If the host still refuses when the holidays pull request is otherwise ready, the orchestrator tells the owner, names the host, and asks by AskUserQuestion between the two routes the owner did not take: a release-asset mirror, as openpyxl's (`00_download.sh:524`), or `later` with a closer the roadmap reserves, as 193. No fetch is repeated on a timer. The guest check of Decision 9 holds the patch's two routes in the meantime.

holidays' localized tests (`tests/common.py:602-641`, `assertLocalizedHolidays` with `language=`) are the suite's own measure of the patch: on an unpatched tree each raises `FileNotFoundError` (INFERRED, Decision 5).

**Fuel, as 194 did.** No set with these packages is built where this is written. Each group's first `measured` is one and a half times an estimate from the native session of its files, provisional.

- **The smoke groups** are measured by their pull request's own run, which replaces the provisional figure before the merge, with the run's id in the landing notes. `SMOKE_TOTAL_BOUND` rises by 191's rule (the head's sum plus 17 G, rounded up to 10 G), claimed, and is set again from the measurement.
- **The release groups** are not measured by that run. A pull request's run never judges the release tier, even when it runs everything; only a release-shape run does (READ, 194's specification, "What the first run measures"). The owner was asked by AskUserQuestion on 2026-12-04 how the new release groups are measured before the release. **The owner's answer, 2026-12-04:** "Dispatch per package PR (Recommended)". So, when each package's pull request is green, the orchestrator asks the owner by AskUserQuestion to start one release-shape run on its head, as 191 and 194 did. That run measures the family's release groups and their classes. Its records replace their provisional `measured` and `fuel`, its minutes set the release shard's, and the landing notes carry the run's id and the measured numbers. A family whose whole suite is its smoke group, as python-barcode's, has no release group to measure. If the owner does not start the run, the landing notes state the gap: the release groups are first judged by the weekly run on `dev` and by 0.1.7's release pull request.
- **The claims.** Each news file's claim block covers its smoke groups. The release groups' claim blocks go in the release ledger, in a file named after the news file: `context/release-claims/212-segno.toml`, `212-barcode.toml` (if it has a release group), `212-icalendar.toml` and `212-holidays.toml`.

### 9. The golden jobs, the guest checks and the documents

The oracle gains the five pins and drops `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG` from the environment it passes through (`tests/harness/jobs.py:251`), as 191 dropped four, so holidays' default language is the same on every host; CPython 3.15's UTF-8 mode keeps every other job's text the same without them (PEP 686, INFERRED; `regen.py --check` shows it). Each job prints lengths and SHA-256 where output is long, a Pillow image as its mode, size and the SHA-256 of `tobytes()`, never a PNG's deflated bytes, and joins `JOBS`:

- **`qr_codes`:** `make_qr` at each error level, with `version`, `error`, `mask` and `designator`, and the matrix as text; `make_micro`; a structured-append sequence; SVG, text and `svg_data_uri()` output; EPS output hashed with its `%%CreationDate` line removed, since segno stamps it from the clock (`segno/writers.py:419`, READ by the review); no PDF or TeX output, since the PDF writer stamps the date and `time.timezone` (`:661`); segno's PNG read back by Pillow; the Wi-Fi, vCard, MeCard, geo, e-mail and EPC helpers; `to_pil()`; the logo of Decision 2, drawn in the program with Pillow's shapes and no text, since Pillow's default font is FreeType's natively and a bitmap font in the guest; `to_artistic()` over an animated GIF made in the program, each frame's pixels.
- **`barcodes`:** each name in `barcode.PROVIDED_BARCODES` with valid data: `get_fullcode()` and its SVG (text included); `ImageWriter` with `write_text: False`; ISBN-10 to EAN-13; a GS1-128 code; the error for a bad check digit and for a bad character.
- **`calendars`:** first `zoneinfo.reset_tzpath(to=[])`, as `tests/jobs/pandas_tz.py:10` does, so native and guest both read their zones from `tzdata`, never from the host's zone folder; then a calendar built with fixed `UID` and `DTSTAMP`: a zoned event in Europe/Berlin, an all-day event, a weekly `RRULE` with an `EXDATE`, a to-do with an alarm, `add_missing_timezones()`; `to_ical()`; `Calendar.from_ical` and `walk("VEVENT")`; `to_jcal()`; the recurrence expanded with `dateutil.rrule.rrulestr`; an event whose `TZID` is a Windows name, read back to its IANA zone.
- **`public_holidays`:** `holidays.US`, `country_holidays("DE", subdiv="BY")` in `de`, `en_US` and `uk`, `UA` in `uk` and `en_US`, `TH` (its lunisolar dates), `SA` and `CN` (Islamic and Chinese calendars), each for 2025 to 2027; `financial_holidays("NYSE")`; the counts of `list_supported_countries()` and `list_localized_countries()`; `get_named`, membership and `observed`; a pandas `CustomBusinessDay` over US holidays; `ICalExporter`'s output with its `DTSTAMP` lines removed.

Guest checks, each seen failing first and passing on both binaries:

- `test_holidays_reads_its_translations_from_the_zip`: `DE(years=2026, language=…)` names New Year's Day as native does in `en_US`, `uk` and `th`; and a call with no `language=`, run with `LANGUAGE=uk` passed through the call's `env=`, names it in Ukrainian, as native does, so the patch's environment route is held too. Seen failing first on a set built from the unpatched tree, where the named-language calls raise `FileNotFoundError` and the environment call gives the German names.
- `test_barcode_names_what_the_set_lacks`: `ImageWriter` with text raises `ImportError` naming Pillow's FreeType module; with `write_text: False` it writes a PNG Pillow reads back; nothing named `docs` imports from the zip.

Documents:

- `docs/reference/packages.md`: a new family, office, with four rows: segno 1.6.6 and qrcode-artistic 3.0.2 (QR and Micro QR codes as SVG, PNG, EPS, PDF and text; Wi-Fi, vCard and payment codes; Pillow images and codes over a picture); python-barcode 0.16.1 (EAN, UPC, ISBN, Code 39, Code 128, GS1-128 and more, as SVG, or PNG without its text); icalendar 7.3.2 (read and write `.ics` calendars: events, to-dos, alarms, time zones); holidays 0.109 (public and market holidays of about 250 countries and markets, in their languages); and the paragraph's list.
- `docs/how-to/qr-codes-and-barcodes.md`, new, and its line in `mkdocs.yml`: make a QR code; **make a QR code with a logo** (Decision 2's recipe, a dozen lines, with the reason for error correction H and the logo's size); make a barcode as SVG, and as PNG through CairoSVG or without its text.
- `docs/reference/limitations.md`: python-barcode's PNG text; icalendar's `example()`; holidays' names in each country's own language unless `language=` or the call's `LANG` says otherwise.

## Design

Four pull requests, in the roadmap's order, so a slip cuts from the bottom: segno with qrcode-artistic; python-barcode; icalendar; holidays with its patch. Each carries its own news file (`212-segno`, `212-barcode`, `212-icalendar`, `212-holidays`) and review.

- Recipe: `scripts/00_download.sh` and `downloads/SHA256SUMS` (the four wheels and holidays' sdist, no holidays wheel; the test sources, holidays' tag archive in Decision 8's direct form with its SHA-256 from the first fetch that succeeds; CLDR's licence text); `scripts/steps/70_zip.sh` (four `--wheel` lines, holidays' staged tree with `--metadata` and `--entry-points`, `--drop docs`, `--drop barcode/fonts`, and the comment block's sentences); `scripts/assemble_artifacts.py`; `recipes/snapshot-packages.txt` (`segno: segno`, `qrcode-artistic: qrcode_artistic`, `python-barcode: barcode barcode.writer`, `icalendar: icalendar`, `holidays: holidays`).
- Patch: `recipes/patches/holidays-0.109/0001-…`, its draft with its native test of the expansion (Decision 5), `tests/harness/pins.py` (`SOURCE_PATTERNS`: the sdist's, and the tag archive's `-tag` pattern), `tests/harness/needs.py` (`SOURCE_COMPONENTS`), the patched-tree count in `release.yml` and the README's patch count.
- Judge: the five families, their `.ini`, `packages.toml`, `PURE_SUITES`, `tests/release_shards.toml`, `kit-extra.txt` (pypng, polib); the four jobs with their `.expected`, the oracle and its environment; the two guest checks; `tests/harness/paths.py` (`LICENCE_COMPONENTS`, `PACKAGES`); `tests/unit/test_artifact_rules.py`'s synthetic set; `SMOKE_TOTAL_BOUND`.
- Claims: each news file's claim block, and the release groups' blocks in `context/release-claims/<news file's name>.toml` (Decision 8).
- Documents: Decision 9's, and the news files' New entries, and one Upgrading entry: a program that brought its own copy of any of the five through `import_path=` now gets the runtime's.

## Intent

A program in the guest makes a QR code, with a logo if it wants one, a barcode, an iCalendar file and a list of public holidays, and gets native's output. What the set cannot do (a PNG barcode's text through Pillow, icalendar's bundled examples) raises a named error and is written down.

## Scope

In: Decisions 1 to 9 in the four pull requests of Design. Out: holidays 0.110 and python-dateutil 4 (the owner's choice); Pillow's FreeType module, which would give python-barcode's PNG text and python-pptx's `fit_text()` (a compiled change of its own); pyzbar and any QR decoder; reportlab's barcode folder; a mirror for holidays' tag archive, unless the owner chooses one when the archive host still refuses (Decision 8).

## Acceptance criteria

1. The owner's choice of holidays 0.109 and the answers to the choices 1 to 6 are in `../decisions.md` (0.109 and 1 to 3 recorded 2026-12-04 on 203's branch, which lands first; 4 to 6 recorded there by the orchestrator); constitution §4.12 is amended to name the five licences with their notices as a step of each build, in its pull request. Each pull request's landing notes carry the builder's sweep (191's pattern), and any notice beyond Decision 6 is asked first. icalendar's licence entry names `timezone/zoneinfo.py:131-135` and points to python-dateutil's notice.
2. Every pin's SHA-256 matches PyPI's or, for a notice file, the bytes recorded at its first fetch (EXECUTED). holidays' tag archive is pinned at `28162f79f01d58d56f7bf0b8b9c13a4229f80ea1` in Decision 8's direct form on `codeload.github.com`; its SHA-256, size and top folder are recorded from one fetch that succeeded (EXECUTED), in `downloads/SHA256SUMS` and the landing notes, before the holidays pull request opens, and its top folder is not `holidays-0.109`. No holidays wheel is pinned.
3. The zip's names differ from the base set's by exactly the computed additions: no top-level `docs`, nothing under `barcode/fonts` or `icalendar/tests`; holidays' tree is its sdist plus its patch (the build shard).
4. The four golden jobs match native (`tests/jobs/regen.py --check`, and their checks in the guest), the qr_codes job's logo among them.
5. The guest checks of Decision 9 are seen failing first and pass on both binaries, the environment route among them; holidays' localized tests pass in the guest. If the archive host still refuses and the owner chooses `later` (Decision 8), the landing notes say so, and the guest check alone holds the patch until the closer.
6. The five families pass in their tiers with their surveyed classes. Each smoke group's `measured` is the pull request's own run's, with the run's id in the landing notes; `SMOKE_TOTAL_BOUND` follows 191's rule, claimed. Each release group's `measured`, `fuel` and classes are the release-shape run's that the owner started on the green head when asked by AskUserQuestion, with that run's id and numbers in the landing notes, or the landing notes state the gap if the owner did not start it. The release groups' claim blocks are in `context/release-claims/<news file's name>.toml`; every growth is claimed.
7. The bytes and fuel of Decision 7 are recorded per pull request (EXECUTED), the wheel's bytes against `PYPI_FILE_LIMIT`.
8. The fast tier, `tests/lint` and each pull request's `ci-status` are green.

## The owner's choices

All six were asked on 2026-12-04 by AskUserQuestion. The owner approved 1 to 3 (`../decisions.md`, the 0.1.7 section, "Asked later the same day": "The packages' licences" and "Three carried patches"). 4 to 6 were asked after the pre-build review, round 1, and are quoted in Decisions 6 and 8; the orchestrator records them in `../decisions.md`. The build follows all six answers.

1. **icalendar's CLDR table (§4.12).** **Answered 2026-12-04: approved**, recorded as "icalendar's CLDR Windows-to-IANA table (Unicode-3.0)". `timezone/windows_to_olson.py` is data from Unicode's CLDR (Decision 4); icalendar's notice carries CLDR's licence text, pinned at the commit the file names, and icalendar reads a Windows `TZID` as natively. The alternative offered, leaving icalendar out of 0.1.7, is not taken.
2. **holidays' Thai lunisolar code (§4.12).** **Answered 2026-12-04: approved**, recorded as "holidays' Thai calendar code under holidays' MIT notice". `calendars/thai.py:96` says the code "is based on Ninenik Narkdee's PHP implementation", a public article that states no terms (Decision 6); holidays' notice carries that line, as Pygments' xterm256-conv line was carried on 2026-11-15. The alternative offered, leaving holidays out of 0.1.7, is not taken.
3. **holidays' carried patch (§4.1).** **Answered 2026-12-04: approved**, recorded as "Approve all three", the third being "holidays reading its `.mo` files through `importlib.resources` inside the zip". Decision 5's patch is recorded under `recipes/patches/holidays-0.109/`, hashed in `MANIFEST`, named in the changelog, with its upstream pull request drafted under `../upstream/patches/holidays-0.109/` for the owner to send.
4. **holidays' tag archive's route (the review's Findings 1 and 2).** **Answered 2026-12-04:** "Allow the archive host (Recommended)". The environment allows `codeload.github.com`, and the archive is pinned there at the tag's commit, `28162f79f01d58d56f7bf0b8b9c13a4229f80ea1`, so its folder does not meet the sdist's (Decision 8). The alternatives offered, a release-asset mirror and `later`, are not taken; they are asked again only if the host still refuses when the holidays pull request is otherwise ready.
5. **How the release groups are measured (the review's Finding 3).** **Answered 2026-12-04:** "Dispatch per package PR (Recommended)". When each package's pull request is green, the orchestrator asks the owner by AskUserQuestion to start one release-shape run on its head, as 191 and 194 did; its landing notes carry the measured numbers, and the release groups' claim blocks go in `context/release-claims/` under the news file's name (Decision 8).
6. **icalendar's lines copied from dateutil (§4.12; the review's Finding 4).** **Answered 2026-12-04:** "Name it under dateutil (Recommended)". icalendar's licence entry names `timezone/zoneinfo.py:131-135` and points to python-dateutil's notice, which the release already carries; nothing new is shipped (Decision 6).

## Landing notes

(Empty until built.)
