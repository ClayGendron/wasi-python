# 211: altair and fpdf2

- **Status:** drafted 2026-12-04; asked for by the owner 2026-12-04 (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages": altair for "interactive Vega-Lite charts as HTML", fpdf2 for "PDFs from text, images and simple HTML", each licence approved by the choice, fpdf2's **LGPL-3.0-only** named in the option). The owner's choices are answered (2026-12-04, by AskUserQuestion; `../decisions.md`, the 0.1.7 section, "Asked later the same day"), and the specification awaits its pre-build review: it changes the artifact set and the build recipe, so it is reviewed before it is built (constitution §5.6).
- **The owner's choices:** two, both answered 2026-12-04 and written below as recorded: 1, the notices altair carries for the Vega-Lite schema and two adapted snippets, approved; 2, fpdf2's ICC colour profile and its ARC4 note, approved.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **build-class** (the zip's bytes and members, `MANIFEST`'s package lines, two pins and their test sources in `downloads/SHA256SUMS`, the licence notices, `recipes/snapshot-packages.txt`; no patch), **a judge change** (two families, two golden jobs, three guest checks, the oracle's pins, `SMOKE_TOTAL_BOUND`). Not structural: nothing under `src/` changes, and the guest's imports and exports do not change.
- **Depends on:** 209 (jsonschema with referencing, jsonschema-specifications and rpds-py, drafted in parallel): altair imports `jsonschema` at the top of `altair/utils/core.py:26` and `vegalite/v6/api.py:16`, so altair's pull request is built on 209's merge. fpdf2 depends on nothing new and may land first. Landed: 035 and 175 (the zip's resource reader and its folder table), 041 (files read by path from the zip), 063 (every package runs its own tests), 171 (the packages a set carries), 173 (a pure wheel joins the zip), 174 (CairoSVG's LGPL-3.0 notice and `--source`, the model for fpdf2's), 191 (the pure-package recipe this follows), 194 (suites judged on provisional fuel, then measured).
- **Research it stands on:** PyPI's JSON API for altair and fpdf2, read 2026-12-04 (version, files, SHA-256, `requires_python`, `requires_dist`, licence, `vulnerabilities`: none); both wheels and sdists downloaded from `files.pythonhosted.org` into an empty scratch folder and matched to PyPI's SHA-256 (EXECUTED, `sha256sum -c`), unpacked and read, never imported or run; `git ls-remote` of `vega/altair`, `py-pdf/fpdf2` and `vega/vega-lite` for their tags (EXECUTED); the tags' test folders read through a shallow sparse clone (EXECUTED; the tag archive answered 403 through this container's proxy, one request, and was not retried); each wheel's members compiled with CPython 3.14.2 and deflated at level 9 by a scratch script that follows `scripts/make_stdlib_zip.py`'s rules (EXECUTED); `docs/reference/packages.md`, `limitations.md` and `guest-filesystem.md` for the set's facts; 174's notice for CairoSVG (`scripts/assemble_artifacts.py:650-683`).

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

1. The owner chose altair and fpdf2 for an assistant that makes documents, visualizations and interactive artifacts in a cloud file system. The set draws static charts (matplotlib, seaborn) and interactive ones through plotly, and writes PDFs through reportlab. altair gives a declarative grammar whose output is a Vega-Lite spec, a JSON document a browser renders with tooltips, selections and zoom. fpdf2 writes a PDF from a few calls, and from simple HTML.
2. Both are pure Python. altair needs jsonschema, which the set lacks until 209. fpdf2 needs Pillow and fontTools, which the set has.
3. altair writes HTML and JSON itself. It writes PNG, SVG and PDF only through vl-convert-python, a compiled Rust package that embeds a JavaScript engine (READ, `altair/utils/_importers.py:40-63`). The sandbox has none, so those saves must fail by name.
4. fpdf2 is LGPL-3.0-only. Its source must ride beside its bytecode, its licence text and the GPL-3.0 text it builds on must ship, and a program must be able to put a modified fpdf2 in its place.

## Decisions

### 1. What is in

The newest release of each on PyPI (READ, 2026-12-04; both pure, neither lists a vulnerability):

| distribution | version | file | SHA-256 | licence (READ) |
|---|---|---|---|---|
| altair | 6.3.0 | `altair-6.3.0-py3-none-any.whl`, 797,192 B | `7defb6ca730676dfc99a299768e2769f51585fcb3dc960ea71aacc368929d65e` | BSD-3-Clause |
| altair (sdist) | 6.3.0 | `altair-6.3.0.tar.gz`, 766,362 B | `fa632121aca6d0fcb198a3d8a9f7d937fa5b7518ec947951cfffb44e736d97c8` | |
| fpdf2 | 2.9.0 | `fpdf2-2.9.0-py3-none-any.whl`, 360,586 B | `e57f9eb183a61bbfc1a16ccb3eb68654f9ef3de0d9a78e37015a0df2eb29ab89` | LGPL-3.0-only |
| fpdf2 (sdist) | 2.9.0 | `fpdf2-2.9.0.tar.gz`, 408,671 B | `af2e7e06a5a2f9e32e24b146b56f58166142dfff45f55370ab03bfac9c8e3e21` | |

Neither sdist holds a test (EXECUTED: 68 and 54 files, none under a test folder), so neither sdist is pinned; both test trees come from the release tags (Decision 7).

**Python.** altair requires `>=3.11` and fpdf2 `>=3.11`; fpdf2 lists 3.15 among its classifiers, altair stops at 3.14 (READ). altair carries branches written for 3.15: on `sys.version_info >= (3, 15)` it takes `TypedDict` from `typing`, for PEP 728 (`vegalite/v6/api.py:41`, `schema/_typing.py:21`, `schema/_config.py:18`, `datasets/_typing.py:9`, READ). The guest's CPython 3.15.2 runs that branch; the golden job's native side runs it too on the line's own 3.15.2.

**Dependencies** (READ, `requires_dist`):

- altair: jinja2 (the set has 3.1.6), `jsonschema>=3.0` (209), `narwhals>=2.4.0` (the set has 2.27.1), packaging (26.3), and `typing-extensions>=4.12.0` only below 3.15. Its extras (vl-convert-python, vegafusion, anywidget, pyarrow, polars) stay out.
- fpdf2: `Pillow!=9.2.*,>=8.3.2` (13.0.0, with zlib and libjpeg-turbo) and `fonttools>=4.34.0` (4.67.0). It imports cryptography for AES and signing, uharfbuzz for text shaping and numpy for some images, each in a `try` (`encryption.py:34-41`, `fpdf.py:46-50`, `fonts.py:38`, `image_parsing.py:75-78`, READ). The set has numpy and neither of the others.

### 2. altair, as its wheel, one file left out

The wheel goes in by a `--wheel` line (`scripts/steps/70_zip.sh`), with no patch.

- **What it reads at import.** `VegaLiteSchema._rootschema = load_schema()` reads `vega-lite-schema.json` (1,879,222 B) through `pkgutil.get_data` and parses it (`vegalite/v6/schema/core.py:488-499`, READ), which 035's reader serves from the zip. `altair/__init__.py:4` asks `importlib.metadata.version("altair")`, which the zip's METADATA answers (171). So `import altair` parses a 1.9 MB JSON document every time; its fuel is recorded on both binaries, with no line. A starting image from `make_package_snapshot()` holds it parsed.
- **Left out:** `altair/vegalite/v6/schema/vega-themes.json` (25,729 B), by `--drop`. No module reads it (EXECUTED, a grep of the wheel for its name and for `get_data` and `__file__` reads), so the vega-themes notice it would need leaves with it, as folium's scripts left (191).
- **Kept:** `altair/jupyter/js/index.js`, altair's own code under its own licence, read only by `jupyter_chart.py` when anywidget is importable (`altair/jupyter/__init__.py`, READ); without anywidget, `JupyterChart` is a stand-in that raises `ImportError` naming it. The dataset metadata under `altair/datasets/_metadata/` is kept: `altair.datasets` fetches every dataset from `cdn.jsdelivr.net` (READ, `metadata.csv.gz`'s `url` column), so in the guest it raises for want of a network, as the limitations page will say.
- **What works:** `Chart.to_dict()`, `to_json()`, `to_html()` and `save()` to `.html` or `.json`, a path in a writable grant or a file object. The HTML page holds the spec and loads vega 6, vega-lite 6.4.1 and vega-embed 7 from `https://cdn.jsdelivr.net/npm` when a browser opens it (`utils/html.py:336`, READ), as natively; the interactivity lives in that browser. Chart names and parameter names are hashes of their specs (`api.py:405`, READ), so the output is the same on every run.
- **What raises:** `save()` to `.png`, `.svg` or `.pdf`, `to_html(inline=True)` and `save(…, inline=True)` raise `ImportError` naming `vl-convert-python` (`_importers.py:53-63`, `html.py:407-409`, READ). `Chart.show()` starts a local server on a thread and a browser (`utils/server.py`, READ), neither of which the guest has. `alt.data_transformers.enable("vegafusion")` needs vegafusion. For a static image, matplotlib draws one.

### 3. fpdf2, as its wheel, with its source

The wheel goes in by a `--wheel` line and `--source fpdf`, which keeps each `.py` beside its `.pyc`, bytes unchanged (`scripts/make_stdlib_zip.py:46-48`), as CairoSVG's does for the same licence. No patch.

- **Package data:** `fpdf/data/color_profiles/sRGB2014.icc` (3,024 B), read through `importlib.resources.files("fpdf.data.color_profiles")` (`util.py:288-291`, READ) only when a document asks for PDF/A (`fpdf.py:7130-7143`). The zip serves it (035). It ships, with the ICC's terms, by the owner's answer to the choice 2.
- **Fonts:** the wheel carries none. The fourteen standard PDF fonts are metrics in `fonts.py:1046` onward and need no file; they cover Latin-1. `add_font()` takes a TrueType or OpenType file only by a path that `Path.exists()` finds (`fpdf.py:2695-2700`, READ), so a path into the zip does not work, but matplotlib's data is a real read-only folder in every call (`docs/reference/guest-filesystem.md:14`). So DejaVu Sans from `matplotlib.get_data_path()` gives Unicode text, as reportlab's how-to shows (`docs/how-to/excel-pdf-xml.md:33`). The job uses it.
- **Images:** a path in a grant, a file object, bytes or a Pillow image. PNG and JPEG work through Pillow's codecs; WebP and JPEG 2000 raise, as Pillow does here (`docs/reference/limitations.md:70`). An image given by URL fails: `https` needs `ssl`, which the guest lacks, and there is no network.
- **SVG:** fpdf2 draws an SVG as PDF paths itself (`svg.py`, through fontTools' path parser), with no cairo.
- **What raises:** `set_text_shaping(True)` raises `FPDFException` naming uharfbuzz (`fpdf.py:888-891`); `encrypt(…, encryption_method="AES_128")` and AES-256 raise `EnvironmentError` naming cryptography (`encryption.py:165-171`), while RC4 encryption works; `sign_pkcs12` needs endesive and cryptography (READ).
- **Determinism:** each document stamps `datetime.now()` as its creation date (`fpdf.py:474`) unless `set_creation_date()` fixes it; the file `/ID` is an MD5 of the buffer and that date (`_default_file_id`). Streams are deflated by zlib, whose bytes can differ between zlib builds; `set_compression(False)` gives the same bytes on every host.

### 4. fpdf2's licence, and how its notice is written

fpdf2 declares `License-Expression: LGPL-3.0-only` (READ, its METADATA), and its wheel's licence file is the LGPL-3.0 text (7,632 B). The head comment of `fpdf.py:3` reads "LGPL v3.0+" and `template.py:9` "LGPL 3.0". The set takes LGPL-3.0-only, the narrower terms, which the distribution declares and the owner approved.

LGPL-3.0 is GPL-3.0's terms plus added permissions. Shipping fpdf2 in the zip conveys the library itself, as source and as bytecode, inside an aggregate with other programs. What that asks (READ, the two licences; INFERRED, how they fall on this set):

- **The licence texts with every copy** (GPL-3.0 §4, by LGPL-3.0's incorporation). `LICENSES/fpdf2.txt` carries fpdf2's LGPL-3.0 text and the full GPL-3.0 text, from the pin already in `downloads/SHA256SUMS` for CairoSVG (`spdx-31ba1a50-GPL-3.0-only.txt`, `scripts/00_download.sh:469-471`).
- **The source, from the same place as the bytecode** (GPL-3.0 §6(d)). Every `fpdf/*.py` sits in the zip beside its `.pyc` (Decision 3), and the notice names the pinned wheel's URL and SHA-256, from which the recipe rebuilds the zip.
- **A program can use a modified fpdf2 in its place** (LGPL-3.0 §4(d)(1)). fpdf2 is imported by name, never linked into `python.wasm`, and the default snapshot pre-imports none of it (`recipes/reactor_main.c:73`). A program grants a folder holding its own fpdf2 (`import_path=`) and moves that folder ahead of the zip on `sys.path` before the first `import fpdf`. A starting image made by `make_package_snapshot()` imports fpdf2 while it is made, so such an image leaves it out with `packages=`, or its code moves the path first. A guest check holds the replacement (Decision 9).
- **A prominent notice** (LGPL-3.0 §4(a)). The packages page names fpdf2's licence in its row and links the replacement route; `LICENSES/fpdf2.txt` is in the release, the wheel and `MANIFEST`'s licence lines, as every notice is.

So `scripts/assemble_artifacts.py` gains `fpdf2_parts`, built as `cairosvg_parts` is: fpdf2's `LICENSE` (LGPL-3.0); GPL-3.0's full text; the terms the owner approved in the choice 2 (the ICC profile's `sRGB2014.icc.LICENSE`, and a line naming `encryption.py`'s ARC4 sources); and a facts paragraph in CairoSVG's words: fpdf2 2.9.0 is in this release as Python source and bytecode under `fpdf/` in `python-stdlib.zip`; its source is the pinned wheel at its URL, unmodified; it is imported by name and never linked; how a program uses a modified one; and the last sentence, "These facts concern GPL-3.0 sections 4 and 6(d) and LGPL-3.0 section 4(d)(1); this notice makes no claim that they are met." The notice claims nothing it cannot show.

### 5. altair's licence and its notices

altair is BSD-3-Clause (its `LICENSE`, READ). Decision 6's pattern of 191 over the wheel (EXECUTED) finds three more sources, each approved by the owner's answer to the choice 1:

- `vega-lite-schema.json` is Vega-Lite's JSON schema, `SCHEMA_VERSION = "v6.4.1"` (`schema/__init__.py:9`); `schema/core.py`, `channels.py`, `_config.py` and `mixins.py` are generated from it and carry its descriptions as docstrings. Vega-Lite is BSD-3-Clause (INFERRED from its repository's licence; the builder reads `LICENSE` at the tag). The tag `v6.4.1` peels to `d4492fea78c00294e1253776baba21bc280d062f` (EXECUTED, `git ls-remote`); its `LICENSE` is pinned from `raw.githubusercontent.com` at that commit, as the SPDX texts are.
- `utils/server.py:4`: "adapted from the mpld3 package" (mpld3, BSD-3-Clause, INFERRED).
- `utils/mimebundle.py:336`: `_pngxy` is "Taken from IPython.display" (IPython, BSD-3-Clause, INFERRED).

`altair_parts` is altair's `LICENSE`, Vega-Lite's, and one line each for mpld3 and IPython with their texts, pinned as files where the wheel lacks them. The builder runs 191's sweep pattern over every packed file again, and a notice beyond this list is asked (§4.12).

### 6. Size and fuel

| distribution | members | in the zip (EXECUTED under 3.14.2; INFERRED for 3.15.2) |
|---|---|---|
| altair, less `vega-themes.json` | 64 | 1,145,462 B |
| fpdf2, with its source | 80 | 1,087,380 B |
| **both** | **144** | **about 2.23 MB** |

Each member compiled by the scratch script with CPython 3.14.2 and deflated at level 9, with its local and central headers and a `top_level.txt`; fpdf2's 37 sources add 335,262 B to its 752,118. 191's scratch figure under 3.13 fell 13% short of the built zip, so step 70's line under 3.15.2 is the number. The zip was 73,389,030 B at 0.1.6 (202's landing notes, READ); the wheel stays far under `PYPI_FILE_LIMIT` (268,435,456, `tests/harness/artifacts.py:248`). Two folders add almost nothing to a plain start, since a start reads one folder entry each (175). The builder records the zip's and the wheel's bytes, `import altair` and `import fpdf` on both binaries, and each job's fuel, and the news file claims each growth.

### 7. The two families, judged as 194 judged pydantic's

Each package gets `tests/upstream/<name>.toml` and `.ini`, a smoke group in the normal tier, its whole suite in the release tier, a release shard, `kind = "suite"` in `packages.toml`, and its name in `PURE_SUITES`. Both test trees come from the release tags' archives, which the build fetches in CI by their pinned URL and SHA-256 (recorded at the first fetch), as 191's and plotly's are. The tag folders were read here through a shallow sparse `git clone`, as research data only; the build does not use that route:

- **altair**, `vega/altair` `v6.3.0`, tag object `c5f9a3e6`, which peels to `78c66bf226b3bb36277fe0c261f469e5b6200a30` (EXECUTED). Its `tests/` holds 349 files, 1.7 MB: 308 gallery examples (188 in the arguments syntax, 120 in the methods syntax) and 32 test modules (EXECUTED, the sparse clone). Expected classes (INFERRED, the survey decides): `no-network` (gallery examples that call `data.<name>()` fetch from the CDN; 87 of the 120 method-syntax examples import `altair.datasets`, and those that only use `data.<name>.url` need nothing), and not selected or skipped where a module needs polars, pyarrow, duckdb, IPython, anywidget, vegafusion or vl-convert (`tests/__init__.py`'s `skip_requires_*` markers, `find_spec` guards). `test_datasets.py` is not selected. Kit extras: none known.
- **fpdf2**, `py-pdf/fpdf2` `2.9.0`, a lightweight tag at `c6e7fe021511db5d770b3a8a2e8d7d818ed40222` (EXECUTED). Its `test/` holds 1,320 files, 116 MB: 151 Python files with 1,298 test functions, and reference PDFs, images, a 33 MB `fonts` folder (test fonts and their reference PDFs) and a 57 MB `color_font` folder (EXECUTED). With no `qpdf` on the path, its `assert_pdf_equal` compares an MD5 of the whole file (`test/conftest.py:27-31`, `:176-182`, READ), which the guest's zlib must match; that is the suite's own measure of the guest. Expected classes (INFERRED): `no-harfbuzz` (`text_shaping/`), `no-cryptography` (AES encryption, `signing/`), `not-selected` for `test_perfs.py` (memory and timing) and the camelot and tabula tests (Ghostscript, Java), and whatever the hash route finds. Kit extras: `qrcode` (fpdf2's test extra, a pure wheel), Pympler (in the kit), versions read at build. Its test fonts are staged by the judge and never shipped, so §4.12 does not reach them.

**Fuel, as 194 did.** No set with these packages is built where this is written. Each group's first `measured` is one and a half times an estimate from the native session of its files, provisional, and the pull request's own run measures it and replaces it before the merge, with the run's id in the landing notes. `SMOKE_TOTAL_BOUND` rises by 191's rule (the head's sum plus 17 G, rounded up to 10 G), claimed, and is set again from the measurement. If no run can measure a family before the merge, it is `later` in `packages.toml`, closing with a specification the roadmap reserves for it, as 193 was.

### 8. The golden jobs

The oracle (`tests/jobs/oracle/pyproject.toml` and its lock) gains altair 6.3.0, fpdf2 2.9.0 and 209's pins. Each job prints lengths and SHA-256 where its output is long, and never the bytes of a deflated stream (as `pdf_reports.py`'s docstring says), and joins `JOBS`:

- **`vega_charts`:** from a small pandas frame, built in the program: a bar chart with tooltips; a layered line and point chart with an interval selection that filters a second view (`alt.selection_interval`, `transform_filter`), joined with `|`; a faceted chart; a `transform_aggregate` and a `transform_window`; a `TimeUnit` on dates. For each, `to_dict()` as sorted JSON, `to_json()`, `to_html()` and `save()` into an `io.StringIO` as `html` and `json`; a `Chart.from_dict` round trip compared with the original; one `SchemaValidationError`'s first line (an encoding given an invalid `bin`). No `altair.datasets` call and no `vl-convert` path.
- **`pdf_documents`:** an `FPDF` subclass with a header and a footer that prints the page number; the core fonts in their styles; `cell`, `multi_cell` and `write` with a link; `table()` from rows with a header and alignment; `write_html()` of headings, a paragraph with bold and italic, an ordered and an unordered list, a link and a table; a PNG and a JPEG made by Pillow in memory; an SVG drawn by `image()`; a line, a rectangle and an ellipse; Unicode text in DejaVu Sans from matplotlib's data; RC4 encryption with a fixed owner password. `set_creation_date()` with a fixed date, and `set_compression(False)` for the printed SHA-256; the same document compressed is printed only as pypdf reads it back (pages, text, the outline).

### 9. The guest checks

Each is seen failing first on a set without its package, and passes on both binaries:

- `test_altair_names_what_the_set_lacks`: `save(io.BytesIO(), format="png")` raises `ImportError` naming `vl-convert-python`; `to_html()` returns a page naming `cdn.jsdelivr.net`; after `import altair`, neither `vl_convert` nor `anywidget` is in `sys.modules`.
- `test_fpdf2_names_what_the_set_lacks`: `set_text_shaping(True)` raises naming uharfbuzz; AES-128 raises naming cryptography; RC4 writes a document pypdf decrypts.
- `test_fpdf2_can_be_replaced`: an `fpdf` package in a folder the program moves ahead of the zip on `sys.path` is the one imported, as `test_cairo_names_what_it_cannot_do` holds for CairoSVG (`tests/checks/test_v1_3_drawing.py:113-141`); and every `fpdf/*.py` in the zip equals the wheel's member byte for byte.

### 10. The documents

- `docs/reference/packages.md`: in the pure-package table, under plotting, "altair 6.3.0 | interactive Vega-Lite charts: JSON, and HTML pages that load Vega from its CDN"; under PDF, "fpdf2 2.9.0 | write PDFs from text, tables, images, SVG and simple HTML; LGPL-3.0, its source in the zip"; the paragraph's list of carried packages; and a sentence on how a program uses a modified fpdf2, beside CairoSVG's.
- `docs/reference/limitations.md`, under the packages not in the set: altair's PNG, SVG, PDF and inline HTML need vl-convert, `show()` needs a browser, and `altair.datasets` needs the network; fpdf2's text shaping needs uharfbuzz, AES and signing need cryptography, and an image by URL fails.
- `docs/how-to/excel-pdf-xml.md`: a section, "Write PDFs with fpdf2": the core fonts need no file; Unicode text through DejaVu Sans from matplotlib's data; `bytes(pdf.output())` in memory with nothing writable; `set_creation_date()` for the same bytes on every run.

## Design

Two pull requests, in the roadmap's order (altair after 209, then fpdf2), each with its own news file (`211-altair`, `211-fpdf2`) and review. fpdf2's may land first if 209 is late, since it needs nothing of 209's.

- Recipe: `scripts/00_download.sh` and `downloads/SHA256SUMS` (the two wheels; the two tag archives as `tests` lines; Vega-Lite's `LICENSE` and the mpld3 and IPython texts as notice files); `scripts/steps/70_zip.sh` (two `--wheel` lines, `--source fpdf`, `--drop altair/vegalite/v6/schema/vega-themes.json`, and the comment block's sentences for both); `scripts/assemble_artifacts.py` (`PACKAGES`, `WHEELS`, `altair_parts`, `fpdf2_parts`, the fpdf2 facts); `recipes/snapshot-packages.txt` (`altair: altair`, `fpdf2: fpdf`).
- Judge: the two families, their `.ini`, `packages.toml`, `PURE_SUITES`, `tests/release_shards.toml`, `tests/harness/pins.py` (two test-source patterns), `kit-extra.txt` (`qrcode`); the two jobs with their `.expected` and the oracle; the three guest checks; `tests/harness/paths.py` (`LICENCE_COMPONENTS`, `PACKAGES`); `tests/unit/test_artifact_rules.py`'s synthetic set; `SMOKE_TOTAL_BOUND`.
- Documents: Decision 10, and the news files' entries: New (altair's charts as HTML and JSON; fpdf2's PDFs), and Upgrading (a program that brought its own altair or fpdf2 through `import_path=` now gets the runtime's unless it moves its folder first).

## Intent

A program in the guest builds an interactive chart with altair and gets native's JSON and HTML, and writes a PDF with fpdf2 and gets native's bytes. What needs a browser, a JavaScript engine, a shaping library or cryptography raises a named error. fpdf2 ships with its source, its licence and the way to replace it.

## Scope

In: Decisions 1 to 10 in the two pull requests of Design. Out: vl-convert-python, vegafusion, anywidget, uharfbuzz, cryptography and endesive (each compiled, each its own decision); `altair.datasets` without a network; vega-themes' JSON (dropped, Decision 2); a mirror for the tag archives unless the owner asks.

## Acceptance criteria

1. The owner's answers to the choices 1 and 2 are in `../decisions.md` (recorded 2026-12-04 on 203's branch, which lands first); constitution §4.12 is amended to name altair's and fpdf2's licences with their notices as a step of each build, in its pull request. Each pull request's landing notes carry the builder's sweep (191's pattern) over every packed file, and any notice beyond Decisions 4 and 5 is asked first.
2. Every pin's SHA-256 matches PyPI's or, for a tag archive and a notice file, the bytes recorded at its first fetch (EXECUTED).
3. The zip's names differ from the base set's by exactly the computed additions: no `vega-themes.json`, and every `fpdf/*.py` beside its `.pyc` (the build shard).
4. `LICENSES/fpdf2.txt` holds the LGPL-3.0 text, the GPL-3.0 text, the approved terms and the facts of Decision 4, ending with the sentence that claims nothing; `LICENSES/altair.txt` holds Decision 5's notices.
5. The two golden jobs match native (`tests/jobs/regen.py --check`, and their checks in the guest).
6. The guest checks of Decision 9 are seen failing first and pass on both binaries.
7. The two families pass in their tiers with their surveyed classes; each smoke group's `measured` is the pull request's own run's, replacing the provisional figure, with the run's id in the landing notes; `SMOKE_TOTAL_BOUND` follows 191's rule, claimed; every growth is claimed.
8. The bytes and fuel of Decision 6 are recorded per pull request (EXECUTED), the wheel's bytes against `PYPI_FILE_LIMIT`.
9. The fast tier, `tests/lint` and each pull request's `ci-status` are green.

## The owner's choices

Both were asked on 2026-12-04 by AskUserQuestion, and the owner approved all four licence groups of 209 to 212 (`../decisions.md`, the 0.1.7 section, "Asked later the same day", "The packages' licences"). The build follows both answers.

1. **altair's notices (§4.12).** **Answered 2026-12-04: approved**, recorded as "altair's bundled notices (Vega-Lite's JSON schema, BSD-3-Clause; mpld3's server code; IPython's `_pngxy`)". Each ships with its notice: Vega-Lite's schema and the modules generated from it (BSD-3-Clause, University of Washington Interactive Data Lab, its `LICENSE` pinned at `v6.4.1`); mpld3's server code (BSD-3-Clause); IPython's `_pngxy` (BSD-3-Clause). altair ships whole but for the unread themes file. The alternative offered, none, would have left altair out of 0.1.7, since it parses its schema at import.
2. **fpdf2's colour profile and its ARC4 note (§4.12).** **Answered 2026-12-04: approved**, recorded as "fpdf2's `sRGB2014.icc` under the ICC's terms and its RC4 code's MIT note". `sRGB2014.icc` ships with the ICC's terms ("may be copied, distributed, embedded, made, used, and sold without restriction", READ, `sRGB2014.icc.LICENSE`) and that file's text, so PDF/A output works; `encryption.py`'s ARC4 note naming manojpandey/rc4 (MIT, as the line says) ships with that project's licence text, which the builder reads. The alternative offered, dropping the profile, is not taken.

## Landing notes

(Empty until built.)
