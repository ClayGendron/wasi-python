# 210: python-calamine

- **Status:** drafted 2026-12-04, to be reviewed before it is built (constitution §5.6: it changes the build recipe, the bytes of both binaries and the zip, and MANIFEST). Asked for by the owner on 2026-12-04 (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages": "python-calamine (Rust), from 0.1.5's cut list"). The owner's two choices are answered (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day", on `spec/203-url-2-5-9` until 203 merges): python-calamine's crate type, a carried patch (Decision 3), and the licences of its new crates (Decision 10). It awaits its pre-build review, then is built on those answers. Its checks are named in Decision 8 and not yet written: the builder writes them first and sees each fail where its row says, then builds. A different agent reviews the pull request.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **build-class** (python-calamine in the umbrella library, 41 new crate pins and 17 moved ones in the merged lock, the bytes of `python.wasm`, the snapshot and the zip, MANIFEST's lines, the licence notices), **a judge change** (its suite and shard rows, a golden job, three checks, the rules, and `UMBRELLA_RAISED` emptied), and, under the owner's answer, one carried patch to python-calamine. Not structural: nothing under `src/` changes.
- **Depends on:** 203 (url 2.5.9, on `spec/203-url-2-5-9`, not yet in `dev`): its lock is the one this merges into, and its `ADVISORY_RAISED` table sits beside `UMBRELLA_RAISED` in the lock rule this changes; this branch starts from `dev` after 203 merges. It stands on 187 (the Rust pipeline, step 52, the shim, the gates), 190 (one PyO3 at 0.30.1; the lock's version rule, Decision 4; the allocator answer, Decision 5; the shim's rule, Decision 6), 063 (every package runs its own tests) and 039 (the Excel golden job). Order: 203 lands first, and this branch starts from `dev` after it; 209 (jsonschema with rpds-py) and this edit the same lock, `modules.txt`, umbrella manifest, `lib.rs` and lock rule, so whichever of the two lands second rebases on the other and resolves the lock again by Decision 4's rule.
- **Research it stands on:** PyPI's JSON for python-calamine, read 2026-12-04; its sdist downloaded from files.pythonhosted.org into an empty scratch folder and matched to PyPI's SHA-256 (EXECUTED), and its `cp315` emscripten wheel the same way, listed but not run; `cargo tree` and `cargo metadata` (cargo 1.97.0, a scratch `CARGO_HOME`, `--locked`) over its own lock for `wasm32-wasip1`, which fetched its crates and checked each against the lock's checksum, and ran no build script and compiled nothing (EXECUTED); the crates' sources read as data; its GitHub default branch's `Cargo.toml` (READ, raw.githubusercontent.com); pandas 3.1.0's sdist from its pin, matched to `downloads/SHA256SUMS`, its `io/excel/_base.py`, `_calamine.py` and `compat/_optional.py` read (EXECUTED; READ). Nothing was built, linked or run in a guest, and no package's code ran natively.

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

python-calamine reads spreadsheets: `.xlsx`, `.xlsm`, `.xlsb`, `.xls` and `.ods`, through calamine, a Rust library. pandas uses it as `read_excel(engine="calamine")`. The set reads `.xlsx` through openpyxl and `.xls` through xlrd today, and cannot read `.xlsb` or `.ods` at all. The owner chose python-calamine for 0.1.7 (an assistant that works on a user's files meets all five).

It is PyO3, and on the PyO3 the umbrella already holds, 0.30.1 (READ, its `Cargo.toml` and lock). Three things stand between it and the set.

1. **The crate type.** It declares `crate-type = ["cdylib"]` alone (READ, the sdist's and its default branch's `Cargo.toml`), so the umbrella cannot depend on it (187, Decision 3).
2. **A large graph.** Its lock adds 41 crates to the umbrella's and moves 17 the umbrella holds, four of them in code that orjson and pydantic-core ship; two of them catch up with `UMBRELLA_RAISED`, which the lock rule then refuses.
3. **New licences**, among them Apache-2.0 alone and the WHATWG data's BSD-3-Clause, never yet approved for a crate.

## Decisions

### 1. The pin

| Pin | Kind | SHA-256 (READ from PyPI; EXECUTED on the downloaded file) |
|---|---|---|
| `python_calamine-0.10.0.tar.gz` | source, built; tests | `41732fb4e103cd1c0280996dd0c408d9cc1620fa541ac05aedc5724a790cfc02` |

0.10.0 is its newest release, uploaded 2026-11-27 (READ). It asks `requires-python >=3.11` and lists 3.15 among its classifiers; it ships 30 `cp315` wheels, one of them for `pyemscripten_2026_5_wasm32`, so it already builds for one wasm target (READ). It has no Python dependencies. pandas 3.1.0, the set's, imports it by `import_optional_dependency("python_calamine")`; its minimum-version table is keyed `python-calamine` while the lookup uses the module's name, so no version is checked, and 0.10.0 is above the table's 0.4.0 anyway (READ, `compat/_optional.py:44`, `:69`, `:171`). The sdist carries `tests/` and the 19 workbooks under `tests/data/` (232 KB; READ), so it is both the source and the test source.

### 2. python-calamine joins the umbrella as upstream ships it

Step 52 unpacks the sdist to `build/python_calamine-0.10.0` (the source-tree check's `SOURCE_PATTERNS` gains it), applies Decision 3's patch, and stops unless `PKG-INFO` says 0.10.0. The umbrella depends on it by path, `python-calamine = { path = "../../python_calamine-0.10.0" }`; `recipes/rust/modules/src/lib.rs` gains `extern crate python_calamine as _;`; `recipes/rust/modules.txt` gains `python_calamine._python_calamine PyInit__python_calamine`, the module being `#[pymodule] fn _python_calamine` (READ, `src/lib.rs:20-21`) and maturin's `module-name` `python_calamine._python_calamine` (READ, `pyproject.toml:51`). Its `build.rs` calls `pyo3_build_config::add_extension_module_link_args()`, which writes nothing for a target other than macOS and old emscripten (READ, PyO3 0.30.1 `pyo3-build-config/src/lib.rs:59-80`).

Step 70 packs `python/python_calamine/` as the wheel lays it out (`__init__.py` and `py.typed`; the zip skips the `.pyi`), with METADATA from `PKG-INFO` and a `top_level.txt` of `python_calamine` (READ, the emscripten wheel's listing).

PyO3: python-calamine asks `pyo3` `"0.30.1"` with the `chrono` feature, and pyo3-file 0.18.0 asks `^0.30` (READ). Its lock holds the family at 0.30.1, the umbrella's. Cargo unifies `chrono` into the one `pyo3`, which adds PyO3's chrono conversions and the chrono crate to every module's graph, and changes nothing orjson or pydantic-core call (INFERRED).

### 3. The crate type: a carried patch

`recipes/patches/python-calamine-0.10.0/0001-the-library-is-also-an-rlib.patch` changes `crate-type = ["cdylib"]` to `["cdylib", "rlib"]`, as orjson's 0001 does and for its reason; step 52 already links the throwaway `cdylib` with `--allow-undefined` (187's landing notes). The facts sheet `../upstream/patches/python-calamine-0.10.0/0001-the-library-is-also-an-rlib.md` drafts the pull request to dimastbk/python-calamine, the GitHub repository its `PKG-INFO` names as its source (READ), for the owner to send; that it takes pull requests is INFERRED from its being an open GitHub project.

**The owner's answer** (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day", on `spec/203-url-2-5-9` until 203 merges): "Approve all three": python-calamine's `rlib` crate type is one of the three carried patches approved, "as orjson's 0001". The build follows it: the patch is carried, reviewed, hashed in MANIFEST, named in the CHANGELOG through the news file, its pull request drafted, and deleted when a release declares an rlib.

### 4. The lock

The rule stands (190, Decision 4, with 203's table), and the lock check's package locks gain python-calamine's, read from its sdist. Its lock names 79 packages (READ). Against `recipes/rust/Cargo.lock` on 203's branch (EXECUTED, the two locks compared by name and semver line; "linked" means in the `wasm32-wasip1` normal graph, proc macros and their dependencies left out, by `cargo tree -e normal`):

- **41 new crates.** Linked, 19: atoi_simd 0.18.1, byteorder 1.5.0, calamine 0.38.0, chrono 0.4.45, codepage 0.1.3, crc32fast 1.5.4, debug_unsafe 0.1.4, encoding_rs 0.8.44, fast-float2 0.2.4, flate2 1.1.10, getrandom 0.4.3 (a second semver line beside pydantic-core's 0.3.3), pyo3-file 0.18.0, quick-xml 0.42.0, scopeguard 1.2.0, simd-adler32 0.3.10, typed-path 0.13.0, zip 9.2.2, zlib-rs 0.6.8, zopfli 0.8.4. Proc macros, 2: rustversion 1.0.23, multiversion_no_op 1.0.0. Other targets only, 20: android_system_properties, cfg_aliases, core-foundation-sys, core_detect, futures-core, futures-task, futures-util, iana-time-zone, iana-time-zone-haiku, nix, pin-project-lite, r-efi 6.0.0, slab and seven `windows-*` crates. Each is a `static.crates.io` pin whose SHA-256 is the lock's checksum; cargo checked each file it fetched against it (EXECUTED).
- **17 umbrella crates move up**, each to python-calamine's higher version. In code the set already ships: libc 0.2.190 to 0.2.191 (PyO3, getrandom), memchr 2.7.4 to 2.8.3 (pydantic-core's regex crates and serde_json), indexmap 2.14.0 to 2.14.2 (pydantic-core), cfg-if 1.0.0 to 1.0.5. Newly shipped at the higher version: bumpalo 3.20.3 and log 0.4.35, which the umbrella held only for other targets. On the host only: autocfg, cc, find-msvc-tools, syn 3 (3.0.6 to 3.0.9), unicode-ident. Other targets only: bitflags, js-sys and four `wasm-bindgen` crates (0.2.100 to 0.2.130); wasm-bindgen 0.2.130 no longer needs `wasm-bindgen-backend`, so cargo drops it and its pin goes (INFERRED; the crate-pin rule, "no pin lacks a lock package", holds it). Each moved crate's old pin is replaced. The landing notes name each shipped crate that moved, as 190's did for zmij.
- **15 shared crates** are at the umbrella's version already, among them portable-atomic 1.15.0 and syn 2.0.119.

**`UMBRELLA_RAISED` empties.** Its two entries, portable-atomic 1.15.0 and syn 2.0.119, sat above every package's lock (190's landing notes). python-calamine's lock names both at exactly those versions, so each entry raises nothing, and `raised_table_errors` refuses an entry that raises nothing (READ, `tests/harness/scan.py`). Both entries go, the table becomes `{}`, its comment says why it may be empty, and the unit row that asserts its contents asserts the empty table: a judge change, with that reason in the news file. Seen failing first: python-calamine's lock added to the check's package locks with the table unchanged, the check refuses both entries, named. `ADVISORY_RAISED` is untouched: python-calamine's lock names neither `url` nor `form_urlencoded`.

The build session adds the path dependency and moves only these crates, each to the version the rule gives (`cargo update -p <name> --precise <version>`), then reads the lock's diff against this list.

### 5. Entropy, clocks, threads, memory, C

- **Entropy.** zip 9.2.2 depends on getrandom 0.4.3 on wasm32 (READ, its `Cargo.toml:304-307`), whose `wasi_p1` backend imports `random_get` from `wasi_snapshot_preview1` itself (READ, `src/backends/wasi_p1.rs:9-11`, chosen for `target_env = "p1"` at `src/backends.rs:139-147`). The shim routes every undefined name ending in `::random_get` (190, Decision 6), so it needs no change. zip calls it only to write an encrypted entry or to extract into a folder (READ, `write.rs:868`, `aes.rs:377`, `read/stream.rs:760`), and calamine only reads entries into memory, so link-time optimisation likely drops it and step 52's count stays two (INFERRED); its line records the count, two or three.
- **Clocks.** chrono is built with its `clock` and `now` features, but calamine, python-calamine and pyo3-file never call `Local::now`, `Utc::now`, `SystemTime::now` or `Instant::now` (EXECUTED, a search of their sources). Any clock Rust's std reads goes through wasi-libc's wrapped `clock_gettime` (190's spikes), and step 52 refuses a direct clock import. On `wasm32-wasip1` chrono's graph is num-traits and serde alone: no iana-time-zone, no js-sys (EXECUTED, `cargo tree`).
- **Threads.** zip's writer uses `std::thread::scope` (READ, `write.rs:1881`, `:1998`); calamine reads only. Were it reached, the guest's std cannot spawn a thread and the call would panic into `PanicException` (INFERRED).
- **The GIL.** python-calamine releases it around every read with `py.detach` (READ, `src/types/workbook.rs:239-324`), the first module in the set that does; a file object is then read through pyo3-file, which attaches again for each `read` (READ, pyo3-file `src/lib.rs:206-213`). On a CPython with no threads `PyEval_SaveThread` and `PyEval_RestoreThread` still pair up (INFERRED); Decision 8's second check reads from a file object to prove it.
- **Memory.** zlib-rs asks Rust's allocator for 64-aligned blocks (READ, `src/allocate.rs:16`, `:119`, `:143`, `:179`). Since 190's 0003 std's `System` serves every crate and honours the alignment through `posix_memalign` (190, Decision 5), so this heap case is served correctly. encoding_rs's two `align(64)` types are static tables (READ, `src/data.rs:44`, `src/utf_8.rs:34`). No crate maps memory.
- **C.** None for `wasm32-wasip1`: the only crate that compiles C, cc, is a build dependency of iana-time-zone-haiku, for Haiku alone (EXECUTED, `cargo tree -i cc --target all`). Deflate is zlib-rs, pure Rust, so the binary gains no second zlib.
- **SIMD.** atoi_simd, crc32fast, simd-adler32, memchr and zlib-rs choose SIMD at compile time only for x86, aarch64 or wasm's `simd128` (READ: atoi_simd `src/lib.rs:63-77`, simd-adler32 `src/imp/wasm.rs`, zlib-rs `src/cpu_features.rs:114-118`). The build enables no `simd128`, so their portable paths compile (INFERRED); the target-features check holds it.

The allocator search of 190's Decision 5 runs over the merged lock and the landing notes class each hit.

### 6. pandas reads Excel through it, and warns

pandas' `read_excel(..., engine="calamine")` and `ExcelFile(..., engine="calamine")` reach `CalamineReader` (READ, `io/excel/_base.py:1550`, `:1644-1655`). With python-calamine importable, pandas 3.1.0 warns on every `read_excel` of an `.xlsx` that names no engine: a `Pandas4Warning` that the default will move from openpyxl to calamine (READ, `_base.py:1689-1709`). That is pandas' own behaviour wherever python-calamine is installed, and the set keeps it: no stand-in sets the option. The default engine does not change, so results do not. The news file says it under Upgrading: pass `engine="openpyxl"`, or `engine="calamine"`, to choose and silence it. `tests/jobs/excel.py` calls `read_excel` three times with no engine (READ, `:66`, `:73`, `:89`); a golden job's output is its standard output (READ, `tests/harness/jobs.py`, `run_native` and `run_in_guest`), so its expected file holds, and the warning's fuel is claimed.

### 7. The suite

`tests/upstream/python-calamine.toml` and its `.ini`, `driver = "package"`, the sdist as test source, staging `tests` (with `tests/data`): the whole suite, 45 test functions in five files (EXECUTED, a count of `def test_`), as its smoke group in the normal tier, its fuel first estimated natively by 194's method and then measured by the pull request's first run. It needs pytest, and pandas, xlrd and openpyxl from the set (READ, its imports and `pyproject.toml`'s `pandas[excel]`). Expected classes, found by the run and reasoned: `test_xlsb_pyxlsb_pandas` reads `.xlsb` through pandas' default engine, pyxlsb, which the set does not carry (READ, `_base.py:309-312`); `test_ods_odfpy_pandas` needs odfpy, absent too, and upstream already marks it `xfail` (READ). `tests/upstream/packages.toml`: a `suite` row. `PURE_SUITES` gains it. `tests/release_shards.toml`: its group in a Linux smoke shard and in a Windows shard beside `upstream-windows-pydantic`, since it is compiled Rust.

pandas' own `tests/io/excel`, which would run calamine's engine through pandas' reader tests, is not a group of the pandas suite today (READ, `tests/upstream/pandas.toml`), and adding it is a judge change of its own (Scope).

### 8. The job and the checks, written first

**A golden job,** `tests/jobs/calamine_excel.py`: a workbook written with xlsxwriter in memory (two sheets; strings, integers, floats, booleans, dates, datetimes, times, an empty cell, a merged range), read back through `python_calamine.load_workbook` from bytes (`sheet_names`, `sheets_metadata`, `to_python()` of each sheet), through `pd.read_excel(engine="calamine")` with its dtypes, and through openpyxl's engine for comparison; a `.xlsx` written by openpyxl the same way; and a non-workbook read, whose `CalamineError` it prints by type. It prints each result's bytes and SHA-256; native python-calamine 0.10.0 in the oracle's lock (`tests/jobs/oracle/pyproject.toml`) gives the expected file. The other formats are read by the suite, from its own workbooks; the set writes none of them.

**`tests/checks/test_v1_3_rust.py` gains,** each seen failing first on `dev`'s set, which lacks the module (the row then fails at import), and passing on this branch's:

- `test_python_calamine_is_built_in`: `python_calamine._python_calamine` is in `sys.builtin_module_names`, `python_calamine.__file__` is in the zip, and `importlib.metadata.version("python-calamine")` is `"0.10.0"`.
- `test_calamine_reads_from_a_grant_a_file_and_bytes`: one workbook read from a path in a read-only grant (`from_path`), from an open file and from `io.BytesIO` (`from_filelike`, Decision 5's GIL path) gives the same rows; a workbook with a password raises `python_calamine.PasswordError`; the run then exits 0.
- `test_calamine_excel_job_matches_native`: the golden job, exact bytes.

### 9. The rules

In `tests/harness/scan.py`, each with unit rows in `tests/unit/test_scan.py`, each seen failing first on today's `scan.py`: `RUST_PACKAGE_ROWS` gains `python-calamine`, in both `PACKAGES` tables; the patch rule (spec 020) sees exactly python-calamine's 0001 under Decision 3's A; the lock check reads python-calamine's lock, a planted lock with calamine at 0.38.1 is refused, named; and `UMBRELLA_RAISED` is `{}` (Decision 4).

### 10. The licences

python-calamine is MIT (`LICENSE`), approved by the owner's choice of it (`../decisions.md`, "0.1.7: ..."). Its 19 new linked crates are beyond the approvals of "The Rust crates' licences" (EXECUTED, `cargo metadata`, normal dependencies, proc macros left out):

- **MIT alone:** calamine (`LICENSE-MIT.md`), quick-xml (`LICENSE-MIT.md`), zip (`LICENSE`), simd-adler32 (`LICENSE.md`).
- **MIT among others, taken as MIT:** atoi_simd, bumpalo, byteorder (`Unlicense OR MIT`), chrono, codepage, crc32fast, debug_unsafe, fast-float2, flate2, getrandom 0.4.3, log, pyo3-file, scopeguard, typed-path. pyo3-file ships no licence file (READ), so its notice is SPDX's MIT text with its manifest's author, 187's rule.
- **encoding_rs:** `(Apache-2.0 OR MIT) AND BSD-3-Clause`: its code MIT, and its index tables, derived from the WHATWG Encoding Standard's data, BSD-3-Clause (`COPYRIGHT`, `LICENSE-WHATWG`, READ).
- **zlib-rs:** Zlib, copyright Trifecta Tech Foundation (`LICENSE`, READ); Zlib is approved for foldhash.
- **zopfli:** Apache-2.0 alone (`COPYING`), with a `CONTRIBUTORS` file naming the original Zopfli authors at Google (READ). It is linked because calamine asks zip's `deflate` feature, which includes zopfli's compressor (READ, zip's `Cargo.toml:110-113`, calamine's `:160-163`); calamine never compresses, so link-time optimisation likely drops its code, but the notice follows the resolved graph, not what survives (187, Decision 12).

**The owner's answer** (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day", on `spec/203-url-2-5-9` until 203 merges): all four groups of the packages' licences approved, among them "calamine's three licences new to the set, encoding_rs (WHATWG BSD-3-Clause), zlib-rs (Zlib) and zopfli (Apache-2.0)". The build follows it: MIT for the eighteen crates that offer it, BSD-3-Clause for encoding_rs's WHATWG data, Zlib for zlib-rs and Apache-2.0 for zopfli, each shipping its notice (zopfli's with its `CONTRIBUTORS`) in `LICENSES/python-calamine.txt`. Apache-2.0 is approved for SheenBidi, xarray and colorbrewer already. This pull request then amends §4.12's list, quoting the answer. A crate a sweep finds beyond the approved set is asked again (constitution §4.12).

`scripts/assemble_artifacts.py` gains `CALAMINE_CRATES`, held to step 52's linked crates by `crate_notice_errors`. The build's sweep runs on the merged lock, and any version Decision 4 moved that changes a licence is asked again.

### 11. The zip, MANIFEST and the snapshot list

`recipes/snapshot-packages.txt` gains `python-calamine: python_calamine` after `xlrd`. MANIFEST gains its package line and the patch's; `x-rust` is unchanged.

### 12. Size and fuel

Expected (INFERRED): python-calamine's emscripten module is 1,462,663 bytes uncompressed with its own standard library and PyO3 runtime (EXECUTED, the downloaded wheel's listing); in the umbrella those are shared, and encoding_rs's tables and calamine's readers are most of the rest, so each binary grows by perhaps 0.9 to 1.5 MB. The wheel stays far under `PYPI_FILE_LIMIT` (268,435,456), so no size budget is asked. A plain start and `import pandas` should cost the same fuel: pandas imports python-calamine only when a reader asks. The builder records every artifact's bytes and the fuel of a plain start, of `import python_calamine`, of the golden job and of `excel`'s, and claims each growth in the news file.

### 13. The pages and the news file

- `docs/reference/packages.md`: the row through the news file; the sentences naming the compiled packages gain python-calamine. `docs/how-to/excel-pdf-xml.md`: `.xlsb`, `.ods` and fast reading through `engine="calamine"`.
- `docs/reference/limitations.md`: `.xlsb` and `.ods` read through calamine only, since pyxlsb and odfpy are not in the set.
- `context/changes/210-python-calamine.md`, written at build time. Under New: "**python-calamine is built in**: read `.xlsx`, `.xlsm`, `.xlsb`, `.xls` and `.ods` fast, from Rust, alone or as `pd.read_excel(engine="calamine")`". Under Upgrading: Decision 6's warning and how to silence it. The package row. Claims: the checks, units and files, the suite's group under `passes`, both binaries and the zip under `grows` with Decision 12's reasons, the judge files with theirs (`UMBRELLA_RAISED` among them).
- `.github/workflows/release.yml`: the tree count rises by python-calamine's tree.

## Design

Added: under Decision 3's A, `recipes/patches/python-calamine-0.10.0/0001-the-library-is-also-an-rlib.patch` and its facts sheet under `context/upstream/patches/python-calamine-0.10.0/`; `tests/upstream/python-calamine.toml` and `.ini`; `tests/jobs/calamine_excel.py` and its expected file; `context/changes/210-python-calamine.md`.

Changed: `scripts/00_download.sh` and `downloads/SHA256SUMS` (the sdist, the 41 new crate pins, the 17 moved ones, the dropped one); `recipes/rust/Cargo.lock`, `modules.txt`, `modules/Cargo.toml`, `modules/src/lib.rs`; `scripts/steps/52_rust.sh` (the sdist, its patch, the version stop); `scripts/steps/70_zip.sh`; `scripts/assemble_artifacts.py` (the package, `CALAMINE_CRATES`, the notices); `recipes/snapshot-packages.txt`; `tests/harness/paths.py`, `pins.py`, `scan.py` (`UMBRELLA_RAISED`, the rows), `upstream.py`, `packages.py` (`SMOKE_TOTAL_BOUND`); `tests/checks/test_rules.py`, `test_v1_3_rust.py`; `tests/unit/test_scan.py`; `tests/upstream/packages.toml`; `tests/release_shards.toml`; `tests/lint/budget.toml`; `tests/jobs/oracle/pyproject.toml` and `uv.lock`; `docs/reference/packages.md`, `limitations.md`, `docs/how-to/excel-pdf-xml.md`; `.github/workflows/release.yml`; `context/constitution.md` (§4.12, under Decision 10's answer).

## Intent

A program in the guest reads any of five spreadsheet formats, from a grant, a file or bytes, with python-calamine alone or through pandas, and gets native python-calamine's results, its reader compiled from Rust into every `python.wasm`. It goes in as upstream ships it, with the one small patch a static build needs, on the umbrella's one PyO3, with no C, no new import and no entropy past the wrap.

## Scope

In: Decisions 1 to 13. Out: pyxlsb and odfpy, pandas' other readers for `.xlsb` and `.ods`; pandas' own `tests/io/excel` as a group of the pandas suite (a judge change of its own, which would judge openpyxl's and xlrd's engines too); writing any of these formats (calamine only reads); a stand-in that silences pandas' warning; moving `RUST_VERSION` or PyO3; jsonschema with rpds-py (209).

## Acceptance criteria

1. The build follows the owner's answers to Decisions 3 and 10, recorded in `../decisions.md`; constitution §4.12 names the approved crates.
2. The sdist and every new crate pin match their SHA-256 on first fetch; the patch applies on a fresh extraction with `scripts/steps/apply_patches.sh`; Decision 9's rules are each seen failing first, then pass (EXECUTED).
3. Step 52 builds the umbrella offline with python-calamine beside the other modules on PyO3 0.30.1; its line names python-calamine and its entropy count; the `inits` gate sees `PyInit__python_calamine`; the landing notes list every crate whose version differs from python-calamine's lock or moved for it, the shipped ones named, and the allocator search's hits classed (EXECUTED).
4. Imports equal `recipes/guest-imports.txt`, two exception tags, constructors, target features and the exception form unchanged, on both binaries (EXECUTED).
5. The pull request's run is green on Linux and Windows: the suite's group with measured fuel and its classes reasoned; Decision 8's three checks, each seen failing first; the golden job and `excel` with exact bytes (READ from that run).
6. Two builds of the archive from two folders give one SHA-256, and `same-bytes` is green across hosts (EXECUTED; READ).
7. Decision 12's bytes and fuel are recorded and claimed; the licence sweep on the merged lock finds nothing beyond Decision 10's answer, or the owner is asked again (EXECUTED).
8. The fast tier, `tests/lint`, `ci-status` and `review` are green; the news file is present.

## Landing notes

(Empty until built.)
