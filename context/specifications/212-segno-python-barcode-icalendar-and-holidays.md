# 212: segno, python-barcode, icalendar and holidays

- **Status:** drafted 2026-12-04; asked for by the owner 2026-12-04 (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages": "segno + qrcode-artistic", python-barcode, icalendar and holidays, each licence approved by the choice; of QR codes, "This is a simple task that office people need to get done regularly"). The owner chose holidays **0.109**, not 0.110, on 2026-12-04, because 0.110 needs python-dateutil 4 and the set pins 2.9.0.post0 (`../decisions.md`, the 0.1.7 section, "Asked later the same day": "holidays 0.109"; recorded on 203's branch, which lands first). The owner's choices are answered (2026-12-04, by AskUserQuestion, the same entry), the carried patch of Decision 5 among them, and the specification awaits its pre-build review: it changes the artifact set and the build recipe and carries one patch, so it is reviewed before it is built (constitution §5.6).
- **The owner's choices:** three, all answered 2026-12-04 and written below as recorded: 1, icalendar's table from Unicode's CLDR, approved; 2, holidays' Thai calendar code, adapted from a PHP implementation that states no terms, approved; 3, holidays' carried patch, approved.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **build-class** (the zip's bytes and members, `MANIFEST`'s package lines, five pins and their test sources in `downloads/SHA256SUMS`, the licence notices, one carried patch, `recipes/snapshot-packages.txt`), **a judge change** (five families, four golden jobs, two guest checks, the oracle's pins and environment, `SMOKE_TOTAL_BOUND`). Not structural: nothing under `src/` changes, and the guest's imports and exports do not change.
- **Depends on:** landed: 035 and 175 (the zip's resource reader and its folder table), 041 (files read by path from the zip), 063 (every package runs its own tests), 170 (Pillow's JPEG codec), 171 (the packages a set carries), 173 (a pure wheel joins the zip), 174 (CairoSVG, which qrcode-artistic uses for an SVG background), 191 (the pure-package recipe this follows, its sdist route for a patched package, and pytz, which icalendar's tests import), 194 (suites judged on provisional fuel, then measured). Siblings that edit the same files: 209 and 211 (the zip, the notices, the oracle, `SMOKE_TOTAL_BOUND`); whichever lands later recomputes the bound and the carried-patch count.
- **Research it stands on:** PyPI's JSON API for segno, qrcode-artistic, python-barcode, icalendar and holidays (the latest and 0.109), read 2026-12-04 (version, files, SHA-256, `requires_python`, `requires_dist`, licence, `vulnerabilities`: none); the five wheels and five sdists downloaded from `files.pythonhosted.org` into an empty scratch folder and matched to PyPI's SHA-256 (EXECUTED, `sha256sum -c`), unpacked and read, never imported or run; `git ls-remote` of the five repositories for their tags (EXECUTED); holidays' tag test folder read through a shallow sparse clone (EXECUTED; GitHub's tag archives answer 403 through this container's proxy, as for 191); each wheel's members compiled with CPython 3.14.2 and deflated at level 9 by a scratch script that follows `scripts/make_stdlib_zip.py`'s rules (EXECUTED); CPython's `gettext.find` and `translation` (READ, `/usr/lib/python3.11/gettext.py:479-564`, the same logic in 3.15); `docs/reference/packages.md` and `limitations.md` for the set's facts.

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
| holidays (wheel, compared once) | 0.109 | `holidays-0.109-py3-none-any.whl`, 1,744,125 B | `7d39c910167116d41fa6aae18d5e72b4541700cdd37743d799c83db3419201b0` | |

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

A wheel is never patched (`docs/contributing/adding-a-package.md`), so holidays comes from its sdist, staged under `build/pure-install/` as branca's is, its PKG-INFO as METADATA and its `entry_points.txt` beside it. The sdist's `holidays/` tree equals the wheel's, 1,112 files byte for byte (EXECUTED, a `cmp` of every file).

**Why a patch.** `_init_translation` (`holiday_base.py:751-779`, READ) calls `gettext.translation(entity, fallback=…, languages=…, localedir=<the package folder>/locale)`. When the program names a supported language, `fallback` is false. `gettext.find` builds each `.mo` path under `localedir` and keeps it only if `os.path.exists` says so (READ), and a path inside the zip does not exist to it. So in the guest `holidays.DE(years=2026, language="en_US")` raises `FileNotFoundError`, and so does every entity that names a language (INFERRED from both). 210 entity modules declare `supported_languages` (EXECUTED, a grep of `countries/` and `financial/`), and the wheel carries 772 `.mo` files, 1,372,275 B (EXECUTED). With no `language`, `fallback` is true and gettext reads `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`; the guest has none unless the call's `env=` passes one, so it gets each entity's own-language names.

**The patch**, `recipes/patches/holidays-0.109/0001-read-translations-through-the-package-loader.patch`: when the locale folder is not a folder on disk, `_init_translation` reads each candidate `.mo` through `importlib.resources.files("holidays")` and builds `gettext.GNUTranslations` from its bytes, trying the languages gettext would try (the ones given, or the environment's) in gettext's order, with gettext's fallback rule: a `NullTranslations` when `fallback` is true and nothing is found, `FileNotFoundError` when it is false. On disk it calls `gettext.translation` exactly as today, so native behaviour does not change. This is the route of 167's plotly patch and 191's branca patch. Its upstream pull request is drafted under `../upstream/patches/holidays-0.109/`, written to holidays' contribution rules, read at build; the patch is deleted when a holidays release reads its translations through its package's loader. The README's count of carried patches and the patched-tree count in `release.yml` each gain one.

Rejected: an inner archive under `holidays/locale` that the runner extracts and grants, as matplotlib's data is (`docs/reference/artifacts.md:11`). It needs a runner change and a step for every embedder's own host, for 1.4 MB of translations.

**At import** holidays imports its calendars, the Thai lunisolar one among them (`holidays/calendars/__init__.py:32`, READ), and loads each country's module on first use through a lazy registry guarded by an `RLock` (`registry.py:15`, `:338`), which works without threads. `holidays.ical.ICalExporter` stamps `DTSTAMP` with the time (`ical.py:78`); its `UID`s are `uuid5`, the same on every run (`:35`, `:212`).

### 6. The licences and their notices

`scripts/assemble_artifacts.py`'s `PACKAGES` and `WHEELS` gain the five; each notice is its wheel's licence files, or holidays' sdist's `LICENSE` and `CONTRIBUTORS`. Decision 6's pattern of 191 over every file packed (EXECUTED in scratch) finds, beyond the licences the owner approved by choosing the packages:

- icalendar: the CLDR table of Decision 4 (Unicode-3.0, INFERRED from CLDR's licence; approved by the owner's answer to the choice 1). Its text is pinned from `unicode-org/cldr` at the commit the file names.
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
| segno | sdist, `tests/` | 67 entries, 641 test functions | pypng (`png`), read at build | `no-ctypes` (pyzbar loads libzbar; `test_encode_decode.py` and the issue tests that decode) |
| qrcode-artistic | sdist, `tests/` | 2 modules, 22 tests | none | none known; the SVG background test runs through CairoSVG |
| python-barcode | sdist, `tests/` | 7 modules, 29 tests; the whole suite one group | none | `pillow-no-freetype` (`test_writers.py`'s `ImageWriter` tests with text) |
| icalendar | sdist, `src/icalendar/tests`, staged as xarray's `xarray/tests` are (`stage_folders`, `package_inits`) | 346 files, 1,266 tests | hypothesis (in the kit), pytz (in the zip) | `examples-beside-the-package` (tests that call `example()`); `test_cli_tool.py` if it runs a process |
| holidays | tag `vacanza/holidays` `v0.109`, a lightweight tag at `28162f79f01d58d56f7bf0b8b9c13a4229f80ea1` | 319 files, 4.9 MB, 6,119 test functions (unittest) | polib for `test_l10n.py`, which reads the tag's `.po` files | `no-processes` (`test_utils.py`'s `ProcessPoolExecutor`); `tests/scripts/` not selected (the repository's scripts) |

The tags of the others, for the record (EXECUTED): segno `1.6.6` peels to `9b67a3f2`, qrcode-artistic `3.0.2` to `d4f53350`, python-barcode `v0.16.1` to `cf58852b`, icalendar `v7.3.2` is `3451fdb2`. holidays' tag archive is fetched by the build in CI by its pinned URL and SHA-256 (recorded at the first fetch), as 191's and plotly's are. Its test folder was read here through a shallow sparse `git clone`, as research data only; the build does not use that route.

holidays' localized tests (`tests/common.py:602-641`, `assertLocalizedHolidays` with `language=`) are the suite's own measure of the patch: on an unpatched tree each raises `FileNotFoundError` (INFERRED, Decision 5).

**Fuel, as 194 did.** No set with these packages is built where this is written. Each group's first `measured` is one and a half times an estimate from the native session of its files, provisional; the pull request's own run measures it and replaces it before the merge, with the run's id in the landing notes. `SMOKE_TOTAL_BOUND` rises by 191's rule (the head's sum plus 17 G, rounded up to 10 G), claimed. If no run can measure a family before the merge, it is `later` in `packages.toml`, closing with a specification the roadmap reserves for it, as 193 was.

### 9. The golden jobs, the guest checks and the documents

The oracle gains the five pins and drops `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG` from the environment it passes through (`tests/harness/jobs.py:251`), as 191 dropped four, so holidays' default language is the same on every host; CPython 3.15's UTF-8 mode keeps every other job's text the same without them (PEP 686, INFERRED; `regen.py --check` shows it). Each job prints lengths and SHA-256 where output is long, a Pillow image as its mode, size and the SHA-256 of `tobytes()`, never a PNG's deflated bytes, and joins `JOBS`:

- **`qr_codes`:** `make_qr` at each error level, with `version`, `error`, `mask` and `designator`, and the matrix as text; `make_micro`; a structured-append sequence; SVG, EPS, text and `svg_data_uri()` output; segno's PNG read back by Pillow; the Wi-Fi, vCard, MeCard, geo, e-mail and EPC helpers; `to_pil()`; the logo of Decision 2, drawn in the program with Pillow's shapes; `to_artistic()` over an animated GIF made in the program, each frame's pixels.
- **`barcodes`:** each name in `barcode.PROVIDED_BARCODES` with valid data: `get_fullcode()` and its SVG (text included); `ImageWriter` with `write_text: False`; ISBN-10 to EAN-13; a GS1-128 code; the error for a bad check digit and for a bad character.
- **`calendars`:** a calendar built with fixed `UID` and `DTSTAMP`: a zoned event in Europe/Berlin, an all-day event, a weekly `RRULE` with an `EXDATE`, a to-do with an alarm, `add_missing_timezones()`; `to_ical()`; `Calendar.from_ical` and `walk("VEVENT")`; `to_jcal()`; the recurrence expanded with `dateutil.rrule.rrulestr`; an event whose `TZID` is a Windows name, read back to its IANA zone.
- **`public_holidays`:** `holidays.US`, `country_holidays("DE", subdiv="BY")` in `de`, `en_US` and `uk`, `UA` in `uk` and `en_US`, `TH` (its lunisolar dates), `SA` and `CN` (Islamic and Chinese calendars), each for 2025 to 2027; `financial_holidays("NYSE")`; the counts of `list_supported_countries()` and `list_localized_countries()`; `get_named`, membership and `observed`; a pandas `CustomBusinessDay` over US holidays; `ICalExporter`'s output with its `DTSTAMP` lines removed.

Guest checks, each seen failing first and passing on both binaries:

- `test_holidays_reads_its_translations_from_the_zip`: `DE(years=2026, language=…)` names New Year's Day as native does in `en_US`, `uk` and `th`; seen failing first on a set built from the unpatched tree, where it raises `FileNotFoundError`.
- `test_barcode_names_what_the_set_lacks`: `ImageWriter` with text raises `ImportError` naming Pillow's FreeType module; with `write_text: False` it writes a PNG Pillow reads back; nothing named `docs` imports from the zip.

Documents:

- `docs/reference/packages.md`: a new family, office, with four rows: segno 1.6.6 and qrcode-artistic 3.0.2 (QR and Micro QR codes as SVG, PNG, EPS, PDF and text; Wi-Fi, vCard and payment codes; Pillow images and codes over a picture); python-barcode 0.16.1 (EAN, UPC, ISBN, Code 39, Code 128, GS1-128 and more, as SVG, or PNG without its text); icalendar 7.3.2 (read and write `.ics` calendars: events, to-dos, alarms, time zones); holidays 0.109 (public and market holidays of about 250 countries and markets, in their languages); and the paragraph's list.
- `docs/how-to/qr-codes-and-barcodes.md`, new, and its line in `mkdocs.yml`: make a QR code; **make a QR code with a logo** (Decision 2's recipe, a dozen lines, with the reason for error correction H and the logo's size); make a barcode as SVG, and as PNG through CairoSVG or without its text.
- `docs/reference/limitations.md`: python-barcode's PNG text; icalendar's `example()`; holidays' names in each country's own language unless `language=` or the call's `LANG` says otherwise.

## Design

Four pull requests, in the roadmap's order, so a slip cuts from the bottom: segno with qrcode-artistic; python-barcode; icalendar; holidays with its patch. Each carries its own news file (`212-segno`, `212-barcode`, `212-icalendar`, `212-holidays`) and review.

- Recipe: `scripts/00_download.sh` and `downloads/SHA256SUMS` (the four wheels and holidays' sdist and wheel; the test sources; CLDR's licence text); `scripts/steps/70_zip.sh` (four `--wheel` lines, holidays' staged tree with `--metadata` and `--entry-points`, `--drop docs`, `--drop barcode/fonts`, and the comment block's sentences); `scripts/assemble_artifacts.py`; `recipes/snapshot-packages.txt` (`segno: segno`, `qrcode-artistic: qrcode_artistic`, `python-barcode: barcode barcode.writer`, `icalendar: icalendar`, `holidays: holidays`).
- Patch: `recipes/patches/holidays-0.109/0001-…`, its draft, `tests/harness/pins.py` (`SOURCE_PATTERNS`), `tests/harness/needs.py` (`SOURCE_COMPONENTS`), the patched-tree count in `release.yml` and the README's patch count.
- Judge: the five families, their `.ini`, `packages.toml`, `PURE_SUITES`, `tests/release_shards.toml`, `kit-extra.txt` (pypng, polib); the four jobs with their `.expected`, the oracle and its environment; the two guest checks; `tests/harness/paths.py` (`LICENCE_COMPONENTS`, `PACKAGES`); `tests/unit/test_artifact_rules.py`'s synthetic set; `SMOKE_TOTAL_BOUND`.
- Documents: Decision 9's, and the news files' New entries, and one Upgrading entry: a program that brought its own copy of any of the five through `import_path=` now gets the runtime's.

## Intent

A program in the guest makes a QR code, with a logo if it wants one, a barcode, an iCalendar file and a list of public holidays, and gets native's output. What the set cannot do (a PNG barcode's text through Pillow, icalendar's bundled examples) raises a named error and is written down.

## Scope

In: Decisions 1 to 9 in the four pull requests of Design. Out: holidays 0.110 and python-dateutil 4 (the owner's choice); Pillow's FreeType module, which would give python-barcode's PNG text and python-pptx's `fit_text()` (a compiled change of its own); pyzbar and any QR decoder; reportlab's barcode folder; a mirror for holidays' tag archive unless the owner asks.

## Acceptance criteria

1. The owner's choice of holidays 0.109 and the answers to the choices 1 to 3 are in `../decisions.md` (recorded 2026-12-04 on 203's branch, which lands first); constitution §4.12 is amended to name the five licences with their notices as a step of each build, in its pull request. Each pull request's landing notes carry the builder's sweep (191's pattern), and any notice beyond Decision 6 is asked first.
2. Every pin's SHA-256 matches PyPI's or, for the tag archive and a notice file, the bytes recorded at its first fetch (EXECUTED).
3. The zip's names differ from the base set's by exactly the computed additions: no top-level `docs`, nothing under `barcode/fonts` or `icalendar/tests`; holidays' tree is its sdist plus its patch (the build shard).
4. The four golden jobs match native (`tests/jobs/regen.py --check`, and their checks in the guest), the qr_codes job's logo among them.
5. The guest checks of Decision 9 are seen failing first and pass on both binaries; holidays' localized tests pass in the guest.
6. The five families pass in their tiers with their surveyed classes; each smoke group's `measured` is the pull request's own run's, with the run's id in the landing notes; `SMOKE_TOTAL_BOUND` follows 191's rule, claimed; every growth is claimed.
7. The bytes and fuel of Decision 7 are recorded per pull request (EXECUTED), the wheel's bytes against `PYPI_FILE_LIMIT`.
8. The fast tier, `tests/lint` and each pull request's `ci-status` are green.

## The owner's choices

All three were asked on 2026-12-04 by AskUserQuestion, and the owner approved each (`../decisions.md`, the 0.1.7 section, "Asked later the same day": "The packages' licences" and "Three carried patches"). The build follows all three answers.

1. **icalendar's CLDR table (§4.12).** **Answered 2026-12-04: approved**, recorded as "icalendar's CLDR Windows-to-IANA table (Unicode-3.0)". `timezone/windows_to_olson.py` is data from Unicode's CLDR (Decision 4); icalendar's notice carries CLDR's licence text, pinned at the commit the file names, and icalendar reads a Windows `TZID` as natively. The alternative offered, leaving icalendar out of 0.1.7, is not taken.
2. **holidays' Thai lunisolar code (§4.12).** **Answered 2026-12-04: approved**, recorded as "holidays' Thai calendar code under holidays' MIT notice". `calendars/thai.py:96` says the code "is based on Ninenik Narkdee's PHP implementation", a public article that states no terms (Decision 6); holidays' notice carries that line, as Pygments' xterm256-conv line was carried on 2026-11-15. The alternative offered, leaving holidays out of 0.1.7, is not taken.
3. **holidays' carried patch (§4.1).** **Answered 2026-12-04: approved**, recorded as "Approve all three", the third being "holidays reading its `.mo` files through `importlib.resources` inside the zip". Decision 5's patch is recorded under `recipes/patches/holidays-0.109/`, hashed in `MANIFEST`, named in the changelog, with its upstream pull request drafted under `../upstream/patches/holidays-0.109/` for the owner to send.

## Landing notes

(Empty until built.)
