# 209: jsonschema, referencing and rpds-py

- **Status:** built, awaiting its pull request's run and review. Built 2026-12-04 on `dev`'s `cac6956c` and rebased onto `e9f7ce6c` (see the landing notes). Drafted 2026-12-04 and reviewed before it was built (constitution §5.6: it changes the build recipe, the bytes of both binaries and the zip, and MANIFEST). Asked for by the owner on 2026-12-04 (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages": "jsonschema (with referencing and rpds-py, Rust) ... from 0.1.5's cut list"). The owner's three choices are answered (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day", on `spec/203-url-2-5-9` until 203 merges): rpds-py's crate type, a carried patch (Decision 3); how rpds-py reaches PyO3 0.30 (Decision 4); and the licences of three new crates and of JSON Schema's metaschemas (Decision 11). Its pre-build review, round 1 (`../reviews/209-jsonschema-referencing-and-rpds-py-spec-2026-12-04.md`), found one Medium and four Lows; this revision takes all five; round 2 confirmed it with one Low, written in, and it was built on those answers, each check written first and seen failing where its row says. A different agent reviews the pull request.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **build-class** (rpds-py in the umbrella library, its crate pins and the merged lock, the bytes of `python.wasm`, the snapshot and the zip, MANIFEST's lines, the licence notices), **a judge change** (four suites and their shard rows, a golden job, three checks, the rules, two test-only wheels leaving the kit and one joining it), and, under the owner's answers, one or two carried patches to rpds-py. Not structural: nothing under `src/` changes.
- **Depends on:** 203 (url 2.5.9, on `spec/203-url-2-5-9`, not yet in `dev`): its lock is the one this merges into, and its `ADVISORY_RAISED` table sits beside `UMBRELLA_RAISED` in the lock rule this extends; this branch starts from `dev` after 203 merges. It stands on 187 (the Rust pipeline, step 52, the shim, the gates), 190 (one PyO3 at 0.30.1, Decision 3; the lock's version rule, Decision 4; the allocator answer, Decision 5; the shim's rule, Decision 6; the hash keys' answer, Decision 7), 194 (its Decision 4: the kit's jsonschema 4.17.3 and pyrsistent leave when the set carries jsonschema), 063 (every package runs its own tests) and 173 (a pure wheel in the zip). Order: 203 lands first, and this branch starts from `dev` after it; 210 (python-calamine) and this edit the same lock, `modules.txt`, umbrella manifest, `lib.rs` and lock rule, so whichever of the two lands second rebases on the other and resolves the lock again by Decision 5's rule.
- **Research it stands on:** PyPI's JSON for jsonschema, referencing, jsonschema-specifications, rpds-py, attrs, typing-extensions and jsonpath-ng, read 2026-12-04; the four sdists downloaded from files.pythonhosted.org into empty scratch folders, each matched to PyPI's SHA-256 (EXECUTED) and read as data; `cargo tree` and `cargo metadata` (cargo 1.97.0, a scratch `CARGO_HOME`, `--locked`) over rpds-py's own lock for `wasm32-wasip1`, which fetched its crates and checked each against the lock's checksum, and ran no build script and compiled nothing (EXECUTED); rpds-py's default branch, `Cargo.toml` and `src/lib.rs`, read from raw.githubusercontent.com the same day (READ); PyO3 0.30.1's `CHANGELOG.md` from its crate (READ); the kit's pytest 9.0.3 wheel (READ); the JSON Schema specification repository's `LICENSE` at its default branch (READ). Nothing was built, linked or run in a guest, and no package's code ran natively.

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

jsonschema checks a JSON document against a schema. It is how an agent's tools describe their inputs, and altair, next on the roadmap, needs it. The owner chose it with its two companions for 0.1.7.

Since 4.18, jsonschema needs referencing and rpds-py (READ, PyPI). rpds-py is Rust through PyO3: 127 compiled wheels, no pure one (READ). So jsonschema waits on the Rust pipeline, as 191 said when it left it out of 0.1.5.

Four things stand between it and the set.

1. **The crate type.** rpds-py declares `crate-type = ["cdylib"]` alone (READ, its `Cargo.toml`), so the umbrella cannot depend on it, the problem 187 met with orjson.
2. **PyO3.** rpds-py 2026.9.1, PyPI's newest, asks `pyo3` `"0.29.0"`; the umbrella is on 0.30.1, and cargo admits one `pyo3-ffi` (190, Decision 3). rpds-py's default branch already asks `"0.30.1"`, as version 2026.11.1, which PyPI does not carry (READ, both; PyPI answers 404 for 2026.11.1).
3. **Three new crates and their licences**, and the lock's rule.
4. **Four suites**, and pydantic's suite, which checks its schemas with a test-only jsonschema 4.17.3 that should leave once the set ships one (194, Decision 4).

## Decisions

### 1. The pins

Read from PyPI's JSON on 2026-12-04 (READ; each sdist's SHA-256 also EXECUTED on the downloaded file):

| Pin | Kind | SHA-256 |
|---|---|---|
| `rpds_py-2026.9.1.tar.gz` | source, built; tests | `4793ef7f78268b124b73fa933440f01d258bbae01de9fa53e9080c9ab0425a12` |
| `referencing-0.37.0-py3-none-any.whl` | the package | `381329a9f99628c9069361716891d34ad94af76e461dcb0335825aecc7692231` |
| `referencing-0.37.0.tar.gz` | tests | `44aefc3142c5b842538163acb373e24cce6632bd54bdb01b21ad5863489f50d8` |
| `jsonschema_specifications-2025.9.1-py3-none-any.whl` | the package | `98802fee3a11ee76ecaca44429fda8a41bff98b00a0f2838151b113f210cc6fe` |
| `jsonschema_specifications-2025.9.1.tar.gz` | tests | `b540987f239e745613c7a9176f3edb72b832a4ac465cf02712288397832b5e8d` |
| `jsonschema-4.26.0-py3-none-any.whl` | the package | `d489f15263b8d200f8387e64b4c3a75f06629559fb73deb8fdfb525f2dab50ce` |
| `jsonschema-4.26.0.tar.gz` | tests | `0c26707e2efad8aa1bfc5b7ce170f3fccc2e4918ff85989ba9ffa9facb2be326` |
| `jsonpath_ng-1.17.0-py3-none-any.whl` | test-only, `kit-extra.txt` | `5a44c1d0a02d3f83228256a4a87fcab017f843bf3e0c091a5bb0054fa89431db` |

Each is the newest release (READ). jsonschema 4.26.0 requires `attrs>=22.2.0`, `jsonschema-specifications>=2023.03.6`, `referencing>=0.28.4` and `rpds-py>=0.25.0`; referencing 0.37.0 requires `attrs>=22.2.0`, `rpds-py>=0.7.0`, and typing-extensions only below 3.13 (READ); jsonschema-specifications 2025.9.1 requires `referencing>=0.31.0` (EXECUTED, each pinned wheel's `METADATA` read after its SHA-256 matched, 2026-12-04). The set's attrs is 26.1.0 (READ, `downloads/SHA256SUMS`), and rpds-py's calendar versions sort above 0.25. So nothing else joins. jsonschema's `format` extras (fqdn, idna, isoduration, jsonpointer, rfc3339-validator, rfc3987 and the rest) stay out (Scope).

Python: rpds-py and jsonschema-specifications ask `>=3.11` and `>=3.9`, jsonschema and referencing `>=3.10`; the guest is CPython 3.15.2 (READ, `scripts/line.conf`). rpds-py lists 3.15 among its classifiers and ships 29 `cp315` wheels; the three pure packages list up to 3.14 (READ).

Each sdist carries its tests (READ): rpds-py `tests/` (5 files), referencing `referencing/tests/` and the referencing suite under `suite/`, jsonschema-specifications `jsonschema_specifications/tests/`, jsonschema `jsonschema/tests/` and the JSON-Schema-Test-Suite under `json/` (4.0 MB). rpds-py's sdist is both its source and its test source, as pydantic-core's is.

If Decision 4's answer moves rpds-py to a newer release, its sdist replaces the first row by the same reads, and Decision 5 compares its lock again.

### 2. rpds-py joins the umbrella as upstream ships it

Step 52 unpacks the sdist to `build/rpds_py-2026.9.1` (the source-tree check's `SOURCE_PATTERNS` gains it), applies Decision 3's and 4's patches with `patch_tree`, which reads them from `recipes/patches/` under the tree's own folder name, `rpds_py-2026.9.1` (`scripts/steps/common.sh`'s `patch_tree`, READ), and stops unless `PKG-INFO` names the pinned version. The umbrella depends on it by path, `rpds-py = { path = "../../rpds_py-2026.9.1" }`, and `recipes/rust/modules/src/lib.rs` gains `extern crate rpds as _;`. `recipes/rust/modules.txt` gains `rpds.rpds PyInit_rpds`: the module is `#[pymodule] #[pyo3(name = "rpds")]` (READ, `src/lib.rs:1548-1549`), as orjson's `orjson.orjson PyInit_orjson` is.

Two crates in the graph have the library name `rpds`: rpds-py's own and the `rpds` crate it wraps (READ, its `Cargo.toml`, `[lib] name = "rpds"`). That is upstream's own graph, and cargo names each output by its own metadata hash, so the two do not collide (INFERRED); the umbrella names only rpds-py. 187's `rust_ids.py` names a guest dependency by its replaced hash, not its name, so it tells the two apart too (INFERRED); the build's line and the archive's `inits` gate prove it.

What else in the sdist meets the build (READ): its `build.rs` adds a link argument on macOS only; its `[tool.maturin] features = ["pyo3/extension-module"]` is maturin's, which the build does not run; and the `extension-module` feature its `Cargo.toml` asks of `pyo3` only tells PyO3's build script whether to link libpython, which the build's PyO3 config file already suppresses (`suppress_build_script_link_lines=true`; PyO3 0.30.1 `pyo3-build-config/src/impl_.rs:1657-1674`). Cargo unifies the feature into the one `pyo3` (INFERRED).

The wheel's `rpds/__init__.py` is maturin's, written at wheel time, not in the sdist (READ: the sdist has `rpds.pyi` at its top and no `rpds/` folder; the `cp315` manylinux wheel's `rpds/__init__.py` is four lines: a star import of `.rpds`, `__doc__` and `__all__` from it). Step 70 places `recipes/rpds_package_init.py`, our own file doing the same three things, as `rpds/__init__.py`: it copies the file to `build/pure-install/rpds/__init__.py`, inside the folder it already passes to `make_stdlib_zip.py` as `--tree`, and adds `--metadata "$B/rpds_py-2026.9.1/PKG-INFO=rpds"`, as orjson's `PKG-INFO=orjson` line does, which gives METADATA from `PKG-INFO` and a `top_level.txt` of `rpds` (READ, `scripts/steps/70_zip.sh`). So `import rpds` gives what the wheel gives: a package in the zip whose names come from the builtin `rpds.rpds`. Registering the builtin as top-level `rpds` with no package was weighed: one file fewer, but `rpds.rpds` would not exist and `rpds.__file__` would be unset, where a program or a test may read either.

### 3. The crate type: a carried patch

`recipes/patches/rpds_py-2026.9.1/0001-the-library-is-also-an-rlib.patch` changes `crate-type = ["cdylib"]` to `["cdylib", "rlib"]`, as orjson's 0001 does, for the same reason: a crate depended on as a library must offer an rlib, and cargo cannot change a dependency's crate type from outside (187, Decision 3). Step 52 already links the throwaway `cdylib` with `--allow-undefined` (187's landing notes). rpds-py's default branch still declares `["cdylib"]` alone (READ). pydantic-core declares both and builds its wheel with maturin (190, Decision 2), so the change does not hurt rpds-py's own wheels (INFERRED). The facts sheet `../upstream/patches/rpds_py-2026.9.1/0001-the-library-is-also-an-rlib.md` drafts the upstream pull request to crate-py/rpds, the GitHub repository its `PKG-INFO` names as its source and issue tracker (READ), for the owner to send; that it takes pull requests is INFERRED from its being an open GitHub project.

Both folders are named `rpds_py-2026.9.1`, the sdist's top folder, not the distribution's name. `patch_tree` passes `recipes/patches/` plus the tree's folder name, and `apply_patches.sh` exits 0 when that folder is absent, so a folder under any other name would never be applied. The patch rule refuses a folder that no pinned tarball has as its top, and looks for each draft under `context/upstream/patches/<top>/` (READ, `scripts/steps/common.sh`, `scripts/steps/apply_patches.sh`, `tests/harness/scan.py`'s `patch_errors`).

**The owner's answer** (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day", on `spec/203-url-2-5-9` until 203 merges): "Approve all three": rpds-py's `rlib` crate type is one of the three carried patches approved, "as orjson's 0001". The build follows it: the patch is carried, reviewed, hashed in MANIFEST, named in the CHANGELOG through the news file, its pull request drafted, and deleted when an rpds-py release declares an rlib. Unlike orjson's, it has a natural end.

### 4. One PyO3, 0.30.1

rpds-py 2026.9.1's `pyo3 = "0.29.0"` cannot share the graph with 0.30.1, and a `[patch.crates-io]` cannot cross a semver line (190, Decision 3). Its source would compile against 0.30.1 with only the requirement changed is INFERRED, not shown: `cargo check` runs build scripts, which this draft did not run. What PyO3 0.30.0 changed that could reach it (READ, the changelog): `#[pyclass]` no longer derives `FromPyObject` by default, `#[pymodule_init]`'s accepted signatures, `PyMutex` moved to `pyo3::sync`, and the removal of what 0.28 deprecated. rpds-py's source extracts no `#[pyclass]` by value, uses no `PyMutex` and no `#[pymodule_init]` (EXECUTED, a search of `src/lib.rs`), so none of these meets it as far as a search can tell. Its default branch's `src/lib.rs` differs from 2026.9.1's in 1,248 lines (EXECUTED, a diff), so its move to 0.30.1 cannot be lifted as one small change.

**The owner's answer** (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day", on `spec/203-url-2-5-9` until 203 merges): "Newer if out, else patch": "at build time an rpds-py on PyO3 0.30 if PyPI has one; otherwise 2026.9.1 with a second carried patch moving its PyO3 requirement to 0.30, as orjson's 0002 did, deleted once upstream releases." The build follows it:

- When the build session starts, it reads PyPI once. If an rpds-py release there asks `pyo3` 0.30, the build pins it (Decision 1's reads again, Decision 5's rule again) and carries no second patch. If none does, it pins 2026.9.1 with `0002-pyo3-0-30.patch`, which changes the one requirement to `"0.30"`; its facts sheet names the upstream fix already on rpds-py's default branch rather than drafting a pull request, and the patch goes at the next pin. If 2026.9.1 needs more than that line to build, the builder stops and asks again: a larger patch is a different question.

Not taken, and not offered: building from rpds-py's unreleased default branch, which is not a release (constitution §1: pinned releases); two PyO3 lines in one umbrella, which cargo refuses (190, Decision 3).

### 5. The lock

The rule stands (190, Decision 4, with 203's table): each crate keeps the version its package's own lock names; where two packages' locks name compatible versions, the higher; the PyO3 family is 0.30.1; a crate sits above every package's lock only as `UMBRELLA_RAISED` or `ADVISORY_RAISED` names it. The rule's package locks gain rpds-py's, read from its unpacked tree as orjson's and pydantic-core's are (`test_the_rust_lock_keeps_the_packages_versions`, `needs.need("source tree rpds-py")`), so one mechanism reads every package's lock. The tree's lock is the sdist's own, since the patches change only `Cargo.toml`.

rpds-py's lock names 19 packages (READ). Against `recipes/rust/Cargo.lock` on 203's branch (EXECUTED, the two locks compared by name and semver line):

- **New: three crates,** all linked for `wasm32-wasip1`: `rpds` 1.2.1, `archery` 1.2.3 and `triomphe` 0.1.16. Their `.crate` files' SHA-256 equal the lock's checksums: `e025feb26210bc196b908e72deb063b1b4000754304341cbc168a1e72c857ebc`, `33ca55ee147b1926dbea904f50fe4902494e97bc742205abbbf10c709e43815f` and `b40688ea6389c8171614b25491f71d4a27946e0c7ce2da1c6de27e25abf1a0ae` (EXECUTED). Each becomes a `static.crates.io` pin (187, Decision 2).
- **No umbrella crate moves.** rpds-py names nine shared crates lower than the umbrella holds them, so it builds on the umbrella's: libc 0.2.177 (0.2.190), once_cell 1.21.3 (1.21.4) and smallvec 1.15.1 (1.16.2), which ship; portable-atomic, proc-macro2, quote, syn 2, target-lexicon and unicode-ident, which do not. The landing notes list them.
- **The PyO3 family** is 0.29.3 in rpds-py's lock and 0.30.1 in the umbrella, by the rule.
- **The raised tables are untouched:** rpds-py's lock names portable-atomic 1.11.1 and syn 2.0.111, below `UMBRELLA_RAISED`'s 1.15.0 and 2.0.119, and neither `url` nor `form_urlencoded`, so `raised_table_errors` finds no entry caught up (EXECUTED, read against `tests/harness/scan.py`).

Cargo does not pick all three of rpds-py's versions by itself. Resolved on 203's lock with the path dependency added (0001 and 0002 applied), it adds archery 1.2.3 and rpds 1.2.1, rpds-py's own, and triomphe **0.1.17**, newer than rpds-py's 0.1.16; the rule then refuses triomphe, named. `cargo update -p triomphe@0.1.17 --precise 0.1.16` sets it. After that the rule is clean, `raised_table_errors` included, and the lock's diff is the three crates and the path package alone, 113 crate pins to 116 (EXECUTED, 2026-12-04, cargo 1.97.0 with a scratch `CARGO_HOME`, `cargo metadata` and `cargo update` only, nothing compiled). So the build session adds the path dependency, sets with `--precise` each crate the rule refuses to the version the rule names, repeating until the rule is clean, and checks that `git diff` of the lock shows the new packages and nothing else. If PyPI's newer rpds-py is pinned under Decision 4's answer, its lock is compared again and the same procedure runs.

With 210's python-calamine in the same lock, in either order, the two resolve to one lock: 156 crate pins, and the rule clean once 210 empties `UMBRELLA_RAISED` (EXECUTED, the same way; rpds-py moves nothing over calamine's lock, and the same `--precise` for triomphe is needed).

### 6. Entropy, clocks, threads, memory

rpds' `HashTrieMap` and `HashTrieSet` hash with `std::collections::hash_map::RandomState` (READ, rpds 1.2.1 `src/utils/mod.rs:4`), so their keys come from std's entropy, through the name the shim already routes (187's landing notes: `wasip1::lib_generated::wasi_snapshot_preview1::random_get`). rpds-py's own `DefaultHasher::new()` (`src/lib.rs:218`) is SipHash with zero keys and reads nothing. No new `random_get` name is expected, so step 52's count is unchanged (INFERRED); its line confirms it.

No crate of rpds-py's graph calls a clock, spawns a thread, maps memory or compiles C: the graph for `wasm32-wasip1` is archery, triomphe, rpds, smallvec, libc, once_cell and PyO3 (EXECUTED, `cargo tree -e normal`), and a search of the three new crates' sources finds no `std::thread`, `SystemTime`, `Instant`, `getrandom` or `cc` (EXECUTED). Decision 5's allocator search of 190 over the three new crates finds no alignment above 16 (EXECUTED, its `grep`); since 190's 0003, std's allocator serves every crate anyway.

**The keys in a prepared image.** `import jsonschema` builds `jsonschema_specifications.REGISTRY`, a `referencing.Registry` over rpds maps (READ), so a prepared image whose prelude imports jsonschema draws std's keys while entropy is pinned: the keys of zero entropy, the same in every such image. That is the class 190's Decision 7 named, which the owner answered A, documented, not reseeded (`../decisions.md`, "pydantic-core's four questions"). The limitations page's sentence names rpds' maps beside pydantic-core's. The builder counts `__wasi_random_get` calls while `make_package_snapshot()` prepares its list, now that jsonschema is on it (Decision 12).

### 7. A panic in rpds is caught

rpds-py compares two keys of equal hash by calling `__eq__` and `.expect("__eq__ failed!")` on the result (READ, `src/lib.rs:51-60`). A key whose `__eq__` raises, beside another of the same hash, therefore panics inside a `#[pymethods]` function, and PyO3 turns that into `PanicException` (INFERRED from PyO3's wrappers; 190's Decision 8 proved unwinding through pydantic-core). It is the first real path, in a shipped module, from a Python program to a Rust panic, so Decision 9 checks it.

Ordinary keys likely reach it too. The `.expect` fires whenever `__eq__` raises or returns anything but a `bool`. `int.__eq__(1.0)` returns `NotImplemented`, and `hash(1) == hash(1.0)`, so `HashTrieMap({1: "a"}).insert(1.0, "b")` likely panics wherever upstream builds rpds-py, natively too (INFERRED; not run here). Before writing the check, the builder runs both pairs, the raising `__eq__` and `1` beside `1.0`, natively in the oracle's environment, where rpds-py at its pin already runs for the golden job's expected file. If the ordinary pair panics there, the guest keeps upstream's behaviour, the landing notes say so, and the check uses that pair beside the raising one. If it does not, the check uses the raising pair alone and the landing notes say why.

### 8. The pure packages in the zip

jsonschema, referencing and jsonschema-specifications go in as every pure wheel does (173). jsonschema-specifications reads its metaschemas with `importlib.resources.files(__package__).joinpath("schemas")`, walking two levels with `iterdir()` (READ, `_core.py`); fourteen of its 20 data files have no extension (`schemas/draft202012/vocabularies/core` and kin, READ). `scripts/make_stdlib_zip.py` keeps a data file whatever its name and skips only `tests` folders and source suffixes (READ, its `SKIP_DIRS`, `SKIP_SUFFIXES`), and zipimport's reader walks the zip's folders (INFERRED); `test_jsonschema_validation_job_matches_native` proves it, since every validator needs its metaschema from that registry.

jsonschema imports `urllib.request` only to fetch a remote `$ref` (READ, `validators.py:109`, `:1227`), which the guest has no network for; a schema that needs one raises, as limitations says of the network.

### 9. The suites, the job and the checks, written first

**The suites** (spec 063), each `driver = "package"` with its sdist as test source, each with its `.ini`, and its fuel first estimated natively by 194's method and then measured by the pull request's first run, as 194 did:

- `tests/upstream/rpds-py.toml`: the whole suite, 5 files, as its smoke group in the normal tier; pytest alone (`pytest-run-parallel` is optional, READ).
- `tests/upstream/referencing.toml`: the whole suite as its smoke group; it stages `referencing/tests` and `suite`, which `test_referencing_suite.py` finds three folders up from itself (READ, `:22-25`); its `subtests` fixture is pytest 9's own (READ, `_pytest/subtests.py` in the kit's pytest 9.0.3).
- `tests/upstream/jsonschema-specifications.toml`: its three tests as its smoke group.
- `tests/upstream/jsonschema.toml`: stages `jsonschema/tests` and `json`, with `[env.JSON_SCHEMA_TEST_SUITE]` naming the staged `json`, since `_suite.py` otherwise looks beside the package, which is in the zip (READ, `:34-44`). A smoke group of about a fifth of its files by measured fuel in the normal tier, the rest in the release tier, each test in one. `test_exceptions.py` imports jsonpath-ng at its top (READ), which joins `kit-extra.txt`. Expected classes, found by the run and reasoned: no-processes (`test_cli.py:888-902`'s version and help runs, `test_deprecations.py:389`), no-threads (`TestThreading`, `test_validators.py:2251`); the test suite's format cases for absent checkers skip themselves (`missing_format`, READ). `fuzz_validate.py` (atheris), `benchmarks/` (pyperf) and `tests/typing` are left out.

`tests/upstream/packages.toml`: four `suite` rows. `tests/harness/upstream.py`'s `PURE_SUITES` gains the four. `tests/release_shards.toml` places the smoke groups by measured fuel, rpds-py's also in a Windows shard beside `upstream-windows-pydantic`, since it is compiled Rust; `SMOKE_TOTAL_BOUND` is raised by 191's rule from the measurement.

**pydantic's suite checks the shipped jsonschema.** As 194's Decision 4 said, `jsonschema` and `pyrsistent` leave `kit-extra.txt` and pydantic's `kit_extra`, and `tests/upstream/pydantic.toml`'s comment says why. pydantic's conftest then checks every schema with jsonschema 4.26.0's `Draft202012Validator.check_schema` (READ, 194). A moved count or class in `pydantic-smoke` or `pydantic-r` is claimed in the news file or the release ledger's file, with that reason.

**A golden job,** `tests/jobs/jsonschema_validation.py`: a tool-input schema in draft 2020-12 (`$defs` and `$ref`, `required`, `enum`, `pattern`, `oneOf`, `unevaluatedProperties`), `iter_errors` sorted by path with each error's message, `best_match`, an `ErrorTree`; `FormatChecker` on email, ipv4, ipv6, date, regex and uuid; `check_schema` refusing a bad schema; drafts 7 and 4; a `referencing.Registry` of two resources with a cross-resource `$ref`; and rpds' four types used directly, printed in sorted order where order is the hash's. It prints each result's bytes and SHA-256; native jsonschema 4.26.0, referencing 0.37.0, jsonschema-specifications 2025.9.1 and rpds-py at its pin, in the oracle's lock (`tests/jobs/oracle/pyproject.toml`), give the expected file.

**`tests/checks/test_v1_3_rust.py` gains,** each seen failing first on `dev`'s set, which lacks the modules (the row then fails at import), and passing on this branch's:

- `test_rpds_is_built_in`: `rpds.rpds` is in `sys.builtin_module_names`; `rpds.__file__`, `referencing.__file__`, `jsonschema.__file__` and `jsonschema_specifications.__file__` are in the zip; `importlib.metadata.version` gives each pin.
- `test_a_panic_in_rpds_is_caught`: Decision 7's pairs, the key whose `__eq__` raises and, where it panics natively, Decision 7's exact expression `HashTrieMap({1: "a"}).insert(1.0, "b")`, with `1` the stored key (only that order panics: the stored key's `__eq__` is the one called, and `HashTrieMap({1.0: "a"}).insert(1, "b")` returns a map), each raise `pyo3_runtime.PanicException` from `HashTrieMap.insert`, and the same run then validates a document with jsonschema. Under `x-rust … panic=abort` it is a known gap, as 187's panic check is.
- `test_jsonschema_validation_job_matches_native`: the golden job, exact bytes.

No new entropy check: rpds adds no entropy name, and 187's `test_rust_reads_entropy_through_the_wrap` holds std's.

### 10. The rules

In `tests/harness/scan.py`, each with unit rows in `tests/unit/test_scan.py`, each seen failing first on today's `scan.py`:

- **The requirements are met:** each `Requires-Dist` of the three pinned pure wheels, jsonschema, referencing and jsonschema-specifications, with no `extra` marker, its marker read for CPython 3.15 on `wasi`, names a distribution the set pins at a version its specifier admits; read from each wheel once its bytes match its pin, as `test_the_pinned_pydantic_requires_the_pinned_core` reads pydantic's, so it runs where the downloads are. A planted pin of rpds-py at 0.24.0 is refused, named, and so is a planted referencing at 0.30.0, below jsonschema-specifications' `>=0.31.0`.
- **The package rows:** `RUST_PACKAGE_ROWS` gains `rpds-py`, `referencing`, `jsonschema-specifications` and `jsonschema`, each in `scripts/assemble_artifacts.py`'s and `tests/harness/paths.py`'s `PACKAGES`.
- **The patches:** the patch rule (spec 020) sees exactly rpds-py's patches the answers give, under `recipes/patches/rpds_py-2026.9.1/` with their drafts under `context/upstream/patches/rpds_py-2026.9.1/` (Decision 3): 0001 under Decision 3's answer, and 0002 where Decision 4's answer pins 2026.9.1. The rule also holds `README.md`'s `upstream patches carried` count, and `modified_notice` stops without a `MODIFIED` line for each patch (Design).
- **The lock:** the package locks the lock check reads gain rpds-py's; a planted lock with `rpds` at 1.2.2 is refused, named.

### 11. The licences

The packages are MIT, approved by the owner's choice of them (`../decisions.md`, "0.1.7: ..."): rpds-py (`LICENSE`), referencing, jsonschema-specifications and jsonschema (each `COPYING`) (READ). The crates linked for `wasm32-wasip1` that the approvals of "The Rust crates' licences" do not name (EXECUTED, `cargo metadata`, normal dependencies, proc macros left out): **rpds** 1.2.1 (MIT, `LICENSE.md`), **archery** 1.2.3 (MIT, `LICENSE.md`) and **triomphe** 0.1.16 (`MIT OR Apache-2.0`, taken as MIT). smallvec is pydantic-core's already. One notice the wheels do not carry: jsonschema-specifications ships JSON Schema's metaschemas, which come from the JSON Schema specification repository, licensed BSD-3-Clause to "JSON Schema Specification Authors" at its default branch (READ, its `LICENSE`); the terms of the older drafts at their own publication were not read here.

**The owner's answer** (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day", on `spec/203-url-2-5-9` until 203 merges): all four groups of the packages' licences approved, among them "the JSON Schema metaschemas (BSD-3-Clause), rpds-py's crates (MIT)". The build follows it: MIT for rpds, archery and triomphe, and it ships the metaschemas' BSD-3-Clause notice in `LICENSES/jsonschema-specifications.txt` beside its MIT, as plotly's sweep shipped its bundled libraries' notices. This pull request then amends §4.12's list, quoting the answer. A crate a sweep finds beyond the approved set is asked again (constitution §4.12).

The notices: `LICENSES/rpds-py.txt` with rpds-py's own and each crate's from its pin (the graph cargo resolves, 187's rule), and one file each for the three pure packages. `scripts/assemble_artifacts.py` gains `RPDS_PY_CRATES`, held to step 52's linked crates by `crate_notice_errors` as `PYDANTIC_CORE_CRATES` is. The build's sweep runs on the merged lock; anything beyond this list is asked again.

### 12. The zip, MANIFEST and the snapshot list

`recipes/snapshot-packages.txt` gains, in import order after `attrs`: `rpds-py: rpds`, `referencing: referencing referencing.jsonschema`, `jsonschema-specifications: jsonschema_specifications` and `jsonschema: jsonschema jsonschema.validators`. MANIFEST gains the four packages' lines and the patches' lines; `x-rust` is unchanged.

### 13. Size and fuel

Expected (INFERRED): rpds-py's `cp315` x86_64 extension is 1,046,336 bytes with its own standard library and PyO3 runtime (READ, the wheel's listing); in the umbrella those are shared, so each binary grows by perhaps 0.3 to 0.7 MB. The zip grows by the three pure packages and their 20 metaschemas (the wheels are 90,630, 26,766 and 18,437 bytes, READ). The wheel stays far under `PYPI_FILE_LIMIT` (268,435,456), so no size budget is asked. A plain start's fuel should not move: nothing runs until `import rpds`. `import jsonschema` reads every metaschema from the zip, so its fuel is recorded. The builder records every artifact's bytes and the fuel of a plain start, of `import jsonschema` and of the golden job, and claims each growth in the news file.

### 14. The pages and the news file

- `docs/reference/packages.md`: the four rows come through the news file; the sentences naming the compiled packages gain rpds-py.
- `docs/reference/limitations.md`: a `FormatChecker` checks email, IP addresses, dates, regular expressions and UUIDs, and lets the formats whose checkers need jsonschema's `format` extras (hostnames, URIs, `date-time`, durations, JSON pointers, colours) pass unchecked, as natively without them; a remote `$ref` needs a network the guest does not have; Decision 6's sentence on rpds' keys in a prepared image.
- `context/changes/209-jsonschema-referencing-and-rpds-py.md`, written at build time. Under New: "**jsonschema is built in**: jsonschema 4.26.0 with referencing, and rpds-py's persistent maps compiled from Rust". Package rows for the four. Claims: the checks, units and files, the suites' groups under `passes`, pydantic's groups if they move, both binaries and the zip under `grows` with Decision 13's reasons, the judge files with theirs; the release groups' claims also in `context/release-claims/209-jsonschema-referencing-and-rpds-py.toml`.
- `.github/workflows/release.yml`: the tree count rises by rpds-py's tree.

## Design

Added: `recipes/rpds_package_init.py`; under Decision 3's answer, `recipes/patches/rpds_py-2026.9.1/0001-the-library-is-also-an-rlib.patch`, and where Decision 4's answer pins 2026.9.1, `0002-pyo3-0-30.patch`, with their facts sheets under `context/upstream/patches/rpds_py-2026.9.1/`; `tests/upstream/rpds-py.toml`, `referencing.toml`, `jsonschema-specifications.toml`, `jsonschema.toml` and their `.ini` files; `tests/jobs/jsonschema_validation.py` and its expected file; `context/changes/209-jsonschema-referencing-and-rpds-py.md`; `context/release-claims/209-jsonschema-referencing-and-rpds-py.toml`.

Changed: `scripts/00_download.sh` and `downloads/SHA256SUMS` (Decision 1's pins, the three crate pins); `recipes/rust/Cargo.lock`, `modules.txt`, `modules/Cargo.toml`, `modules/src/lib.rs`; `scripts/steps/52_rust.sh` (the sdist, its patches, the version stop); `scripts/steps/70_zip.sh`; `scripts/assemble_artifacts.py` (the packages, `RPDS_PY_CRATES` joining `crate_notice_errors`' tables, the notices, and a `MODIFIED` line for each carried patch, two, or one if 0002 is not carried); `README.md` (its `upstream patches carried` count rises by the same one or two: 38 on 203's branch, READ); `recipes/snapshot-packages.txt`; `tests/harness/paths.py`, `pins.py`, `scan.py`, `upstream.py`, `packages.py` (`SMOKE_TOTAL_BOUND`); `tests/checks/test_rules.py`, `test_v1_3_rust.py`; `tests/unit/test_scan.py`; `tests/upstream/packages.toml`, `kit-extra.txt`, `pydantic.toml`; `tests/release_shards.toml`; `tests/lint/budget.toml` (the four families' caps); `tests/jobs/oracle/pyproject.toml` and `uv.lock`; `docs/reference/packages.md`, `limitations.md`; `.github/workflows/release.yml`; `context/constitution.md` (§4.12, under Decision 11's answer).

## Intent

A program in the guest imports jsonschema and validates a document against any draft's schema with native jsonschema's results, its maps compiled from Rust into every `python.wasm`. rpds-py goes in as upstream ships it, with at most the two small patches a static build needs, one PyO3, no new entropy route and no new import. pydantic's suite checks its schemas with the jsonschema the set ships.

## Scope

In: Decisions 1 to 14. Out: jsonschema's `format` and `format-nongpl` extras (their checkers' packages, one of them, rfc3987, GPL-3.0); jsonschema's command line beyond what its tests reach (`python -m jsonschema` needs a process the guest cannot start for its tests' own runs); altair, the next specification; python-calamine (210); moving `RUST_VERSION` or PyO3; a reseed of Rust's hash keys (190's Decision 7, answered).

## Acceptance criteria

1. The build follows the owner's answers to Decisions 3, 4 and 11, recorded in `../decisions.md`; constitution §4.12 names the approved crates and notice.
2. Decision 1's pins and the three crate pins match their SHA-256 on first fetch; the patches apply in order on a fresh extraction with `scripts/steps/apply_patches.sh`; Decision 10's rules are each seen failing first, then pass (EXECUTED).
3. Step 52 builds the umbrella offline with orjson, pydantic-core, rpds-py and `_rust_probe` on PyO3 0.30.1; its line names rpds-py and the same entropy count as before; the `inits` gate sees `PyInit_rpds`; the landing notes list every crate whose version differs from rpds-py's lock, and each `cargo update … --precise` command run to set the lock, since cargo's own choice differs from rpds-py's (triomphe, Decision 5) (EXECUTED).
4. Imports equal `recipes/guest-imports.txt`, two exception tags, constructors, target features and the exception form unchanged, on both binaries (EXECUTED).
5. The pull request's run is green on Linux and Windows: the four suites' groups with measured fuel, every expected class reasoned; pydantic's groups with the shipped jsonschema, any move claimed; Decision 9's three checks, each seen failing first; the golden job with exact bytes (READ from that run).
6. Two builds of the archive from two folders give one SHA-256, and `same-bytes` is green across hosts (EXECUTED; READ).
7. Decision 13's bytes and fuel are recorded and claimed; the licence sweep on the merged lock finds nothing beyond Decision 11's answer, or the owner is asked again (EXECUTED).
8. The fast tier, `tests/lint`, `ci-status` and `review` are green; the news file is present.

## Landing notes

Built 2026-12-04 on `dev`'s `cac6956c` (203 merged) and rebased onto `e9f7ce6c`, on `spec/209-jsonschema-referencing-and-rpds-py`, by a builder sub-agent of the session https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb. The pre-build review's round-2 Low is written into Decision 9 (commit `fe1aa08c`, `fe8a656` before the rebase). No set was built here: the PR's run builds it. The reviewer's scratch folders were read as leads only.

**The owner's answers, followed.** Decision 3: rpds-py's library is also an `rlib`, carried as `recipes/patches/rpds_py-2026.9.1/0001-the-library-is-also-an-rlib.patch`. Decision 4: PyPI was read once at build time. rpds-py's newest release is still 2026.9.1, on PyO3 0.29, so `0002-pyo3-0-30.patch` is carried. It moves `[dependencies.pyo3]` from `0.29.0` to `0.30`, as orjson's 0002 did. Neither patch changes code. Each has its draft under `context/upstream/patches/rpds_py-2026.9.1/`: 0001 a pull request for crate-py/rpds, 0002 a facts sheet naming upstream's own move on its default branch. README's count goes from 38 to 40. Decision 11: rpds and archery are MIT, and triomphe is taken as MIT. `LICENSES/rpds-py.txt` carries rpds-py's licence, the two `MODIFIED` lines and each crate's notice. `LICENSES/jsonschema-specifications.txt` carries its MIT notice, then the metaschemas' BSD-3-Clause notice. Constitution §4.12 is amended, quoting the answer.

**The lock.** `cargo` first resolved triomphe to 0.1.17, and the lock rule refused it. The lock was then set with exactly one command, run offline in a scratch copy of the workspace (its `CARGO_HOME` seeded from the pinned crates):

    cargo update --offline -p triomphe@0.1.17 --precise 0.1.16

The diff to `recipes/rust/Cargo.lock` is exactly archery 1.2.3, rpds 1.2.1, rpds-py 2026.9.1 (path), triomphe 0.1.16, and `rpds-py` among `wasi_python_rust`'s dependencies. The crate pins go from 113 to 116. `cargo metadata --locked --offline` passes on it. These crates differ from rpds-py's own lock, each at the version orjson's or pydantic-core's lock or the umbrella's raised table already holds:

- libc 0.2.177 → 0.2.190
- once_cell 1.21.3 → 1.21.4
- portable-atomic 1.11.1 → 1.15.0
- proc-macro2 1.0.103 → 1.0.107
- the PyO3 family 0.29.3 → 0.30.1
- quote 1.0.42 → 1.0.47
- smallvec 1.15.1 → 1.16.2
- syn 2.0.111 → 2.0.119
- target-lexicon 0.13.3 → 0.13.5
- unicode-ident 1.0.22 → 1.0.26

archery, heck, rpds and triomphe match rpds-py's lock. The graph linked for `wasm32-wasip1` from rpds-py is archery, libc, once_cell, pyo3, pyo3-ffi, rpds, smallvec and triomphe (`cargo metadata`, normal dependencies, proc macros left out). So this sweep finds nothing beyond Decision 11's answer.

**The pins.** All of Decision 1's pins matched their SHA-256 on first fetch from files.pythonhosted.org, and so did the three crates from static.crates.io. One more pin, SPDX's BSD-3-Clause text at the license-list-data commit `31ba1a50e5397e00a304dbadc76531740e89ee48`, is `spdx-31ba1a50-BSD-3-Clause.txt`, `5a93d583…`. Each wheel's files equal its sdist's, byte for byte (READ: the three wheels against their sdists). The patches apply cleanly with `scripts/steps/apply_patches.sh` on a fresh extraction. `test_source_tree_matches_its_tarball` passes for rpds-py, orjson and pydantic-core.

**The panic, natively (Decision 7).** I ran this in the oracle's environment: CPython 3.15.2 and rpds-py at its pin (`build/panic-native.txt`). `HashTrieMap({1: "a"}).insert(1.0, "b")` raises `pyo3_runtime.PanicException` ("`__eq__` failed!", a `TypeError` that `NotImplementedType` is not a bool). A key whose `__eq__` raises panics too. `HashTrieMap({1.0: "a"}).insert(1, "b")` returns a map. So the guest keeps upstream's behaviour, and `test_a_panic_in_rpds_is_caught` uses both pairs.

**Seen failing first.** Output is under the worktree's `build/` (`seen-failing-units.txt`, `seen-failing-checks.txt`).

- Units: the five new `tests/unit/test_scan.py` rows each failed on the base `scan.py`. They are the rpds-py lock read beside the others (a planted rpds 1.2.2), modules.txt's rpds line, the four package rows, exactly two rpds-py patches, and each pure wheel's requirement (rpds-py 0.24.0 and referencing 0.30.0 refused).
- The lock check failed on cargo's own lock, naming triomphe 0.1.17.
- `test_the_rust_packages_have_their_rows` failed, with 8 findings, before PACKAGES gained the four.
- `test_the_pinned_jsonschema_wheels_require_what_the_set_pins` failed ("which the set does not pin") before the four were pinned.
- On `dev`'s set (`WASI_PYTHON_ARTIFACTS=/home/user/wasi-python/build/artifacts`), these failed at import with `ModuleNotFoundError`: `test_rpds_is_built_in[plain]`, `test_a_panic_in_rpds_is_caught[plain]` and `test_jsonschema_validation_job_matches_native`. pydantic's control row passed there.

**The golden job.** `tests/jobs/jsonschema_validation.expected` was written by `tests/jobs/regen.py --online --job jsonschema_validation` (2,317 bytes; two hash seeds agree). `regen.py --check` reproduces it. The oracle's `uv.lock` was written by the pinned uv 0.9.22 (`uvx uv@0.9.22 lock`) with the oracle's Python. The change is additions only.

**The suites (Decision 9).** Each suite was run natively under a stand-in for the package driver (pytest 9.0.3 on the oracle's CPython 3.15.2, the package mapped into the staged tree). The stand-in refuses a process (errno 58) and a thread, as the guest does.

| suite | result |
|---|---|
| rpds-py | 132 passed, 0.23 s |
| referencing | 503 passed, 132 xfailed, 0.63 s |
| jsonschema-specifications | 4 passed, 0.13 s |
| jsonschema's seven smoke files | 4 failed, 480 passed, 0.59 s |
| jsonschema whole | 4 failed, 7,284 passed, 527 skipped, 8.49 s; the test suite's file alone 7.66 s |

The four jsonschema failures are the two expected classes:

- no-processes: `test_cli.py`'s `test_version` and `test_no_arguments_shows_usage_notes`, and `test_deprecations.py`'s `test_cli`;
- no-threads: `TestThreading::test_validation_across_a_second_thread`.

`test_deprecations.py::test_import_cli` passes only when `test_cli.py` ran earlier in the session, so the two share the smoke group. The collected ids are the same under three hash seeds for all four suites, so no group needs `drawn_ids`. jsonschema runs with `package_inits` because its tests fail under the module name `tests.test_cli`. referencing and jsonschema-specifications use `package_inits` too, so their tests keep upstream's module names. `tests/typing` holds no test and is not selected.

**Fuel, measured where a run could.** No set with rpds-py could be built here, so the first commit's `measured` figures were upper estimates by 194's method: 1.5 × (10 G + 10.4 G per second of the native session), each cap the rule's. The pull request's first run (47387619546, head `87c4e61`) built the set, and its figures replace the smoke groups' estimates. rpds-py-smoke and referencing-smoke passed there, so their fuel is the record's, the larger of Linux's and Windows'. jsonschema-smoke and jsonschema-specifications-smoke failed there (the two package-in-zip findings below), and a failed suite's record holds no fuel, so theirs was measured on Linux on that run's set, by node id, once their classes held.

| group | estimate | measured | cap before | cap now | where measured |
|---|---|---|---|---|---|
| rpds-py-smoke | 18.6 G | 14,660,224,327 | 28 G | 22 G | failed-record-linux-upstream-pure-smoke-b-1 (Windows 14,658,116,491 in failed-record-windows-upstream-windows-pydantic-1) |
| referencing-smoke | 24.9 G | 15,875,576,424 | 38 G | 24 G | failed-record-linux-upstream-pure-smoke-b-1 |
| jsonschema-specifications-smoke | 17.0 G | 10,330,761,885 | 26 G | 16 G | the run's set, by node id |
| jsonschema-smoke | 24.2 G | 16,335,147,908 | 37 G | 25 G | the run's set, by node id |
| jsonschema-r | 134.5 G | provisional | 210 G | 210 G | waits for a release-shape run |

The families' budgets are the sums of their caps: rpds-py 22 G, referencing 24 G, jsonschema-specifications 16 G, jsonschema 235 G. `tests/lint/budget.toml`'s caps are twice each smoke group's measured fuel: 29,320,448,654, 31,751,152,848, 20,661,523,770 and 32,670,295,816. `SMOKE_TOTAL_BOUND` goes from 1.37 T to 1.43 T by 191's rule: the head's test-source smoke groups measure 1,404.0 G (the four new ones 57.2 G), plus 17 G, rounded up to 10 G. The estimates had set it at 1.45 T. `upstream-pure-smoke-b` holds 687.3 G with the measured figures, down from 714.8 G. `upstream-release-071` holds `jsonschema-r`, with 0.8 minutes still estimated at `upstream-release-070`'s rate. `jsonschema-r` is release tier, so this pull request's runs leave it unmeasured: its fuel, its cap and that shard's minutes stay provisional until a release-shape run, which measures `pydantic-r` too.

**The pull request's first run (47387619546) and what it moved.** Three findings, fixed as judge changes with their reasons:

- jsonschema-smoke's `test_import_cli` compares importlib's `.py`, as its bytecode names it, with `importlib.__file__`, its `.pyc` in the zip.
- jsonschema-specifications-smoke's two dotfile cases write a `.DS_Store` into the read-only zip, which answers EPERM.

Each was confirmed in the guest on the pull request's set, and each is now a package-in-zip class.

pydantic-smoke's no-asyncio-loop keeps four members, but the two tests that carry the failed loop's report moved. `test_item_method` and `test_field_that_is_being_validated_is_excluded_from_validator_values` left, and `test_json_schema` and `test_validate_call_with_pep_695_syntax` joined. pydantic-r's report moved from `test_config_title` to `test_string_annotation`, which fails and errors. So that class is now node-limited, with either outcome, as tqdm's collector-timing class is. The counts are unchanged (pydantic-smoke 7 failed, 2,600 passed, 65 skipped, 8 xfailed).

The report lands on the test the collector next runs during after a failed loop, and adding packages to the set moved it. 212's pull request (run 47405860286) adds no jsonschema and touches nothing of pydantic's, yet shows the same pydantic-smoke membership on Windows. So jsonschema 4.26.0's allocations, this branch's first reason, are not the cause alone.

What moves it was not isolated (two strikes, EXECUTED on linux, with jsonschema 4.17.3 back in the kit):

- dev's set reproduces the old membership;
- the 56 entries of this branch's four packages, added to dev's zip under an unimported name, do not move it, with the dev snapshot;
- nor do they with a snapshot rebuilt over that zip by step 80's wizer command, which rebuilds dev's own snapshot byte for byte.

212 carries the same move. The post-merge run decides the state once both are on `dev`.

**Deviations.**

1. *The metaschemas' notice.* I could not read the JSON Schema specification repository's `LICENSE`. The auto-mode classifier refused a read of raw.githubusercontent.com and a `git ls-remote`, and the proxy refused api.github.com. So the notice is SPDX's pinned BSD-3-Clause text, with the holder line "the JSON Schema Specification Authors" from the spec's own READ of that licence. Upstream's year line was not read here. The reviewer, or the owner, may replace the holder line with upstream's exact text.
2. *Fuel was provisional* (above). The smoke groups' figures are now measured; `jsonschema-r`'s stays provisional.
3. *Decision 12's count* of `__wasi_random_get` calls while `make_package_snapshot()` prepares its list was not made: it needs a built set. The limitations page says the conservative thing: an image whose prelude imports jsonschema keeps keys it drew then.
4. *pydantic's suite with jsonschema 4.26.0* was not run natively. The news file claims any move in `pydantic-smoke`, and the release ledger's file claims any in `pydantic-r`. The PR's run and a release-shape run read the moves.

**Commands run here, and their results** (the container runs as root):

- `uv run ruff check` and `uv run ruff format --check` on `src tests scripts release`: clean.
- `uv run pytest tests/lint`: 14 passed.
- `uv run pytest tests/checks/test_rules.py -m "not slow"`: 151 passed, 5 skipped.
- `uv run pytest tests/unit -n 2`: 17 failed, 3,736 passed, 104 skipped before the last two fixes. The 15 that fail on `dev` as root (14 in `test_build_progress.py`, and `test_runner_grants.py::test_the_walk_judges_links`) failed here too. The other two were this branch's: the smoke total's unit row, fixed for the raised bound, and the set key's row, which passes once `recipes/rpds_package_init.py` is tracked. The two files then pass, 90 rows.
- `tests/unit/test_scan.py` (590 rows) and `tests/unit/test_artifact_rules.py` (46): pass.
- `tests/checks/test_v1_5_rebuild_from_pins.py`, by node id: the lock check, the jsonschema wheels' requirements, pydantic's requirement and the three Rust trees pass.
- `uv run python release/precheck.py`: lint ok and the plan refuses nothing. Its unit step fails only on the 15 rows that fail on `dev` as root: 15 failed, 3,738 passed, 104 skipped. Its rules step: 151 passed, 5 skipped. The build commit is `cb393fd2`.

**What the first run's records answered** (run 47387619546, head `87c4e61`; the records of its 58 shards):

- *Guest checks: answered.* `test_rpds_is_built_in`, `test_a_panic_in_rpds_is_caught` and `test_jsonschema_validation_job_matches_native` pass on Linux, macOS and Windows, in record-linux-own-guest-c, record-macos-own-guest-c and record-windows-own-guest-c. Their fuel is the same on all three: `test_rpds_is_built_in` 1,346,565,449 plain and 1,299,994,059 snapshot; `test_a_panic_in_rpds_is_caught` 1,138,715,612 and 1,028,791,797; the golden job 1,489,436,750. `test_rust_reads_entropy_through_the_wrap` passes beside them.
- *`test_v1_3_rust`'s cap: answered, it holds.* The module's largest fuel is `test_pydantic_models_job_matches_native`'s 2,371,318,037 (Linux), under its cap of 4,615,032,360, so the cap is unchanged.
- *Bytes: answered.* From record-linux-own-guest-a, against the accepted figures of `06e3052`: `python.wasm` 109,562,123 to 109,867,349 (+305,226), the snapshot 116,408,662 to 116,740,182 (+331,520), the zip 73,389,030 to 73,541,350 (+152,320).
- *Fuel of a plain start: answered.* `test_main_starts_as_native[plain]` 138,311,373 to 139,160,725 (+0.61%), the same in record-linux-own-embedding-a, record-macos-own-embedding-a and record-windows-own-embedding-a.
- *The suites: answered for the smoke groups.* failed-record-linux-upstream-pure-smoke-b-1 holds the four new groups (rpds-py and referencing pass; jsonschema and jsonschema-specifications failed on the two package-in-zip findings, fixed since). failed-record-windows-upstream-windows-pydantic-1 holds rpds-py-smoke on Windows (passes) and pydantic-smoke with the shipped jsonschema (78,194,242,665; Linux 78,156,525,929).
- *The imports gate: answered for the binaries' imports.* `test_imports_are_wasi_and_the_door_only` passes, plain and snapshot, in record-{linux,macos,windows}-own-guest-a.
- *Step 52's line, the `inits` gate, the exception tags, constructors and target features: implied, not recorded.* The set these records ran on was built with rpds-py, and its guest checks import `rpds` from both binaries, so the build and its gates passed. No build shard's record is among the 58, so none of these is read from a record.
- *`same-bytes`: not answered.* `test_same_bytes_passed_on_three_systems` is blocked in every own-guest-c record: a pull request's run does not run the two builds of the archive.
- *`jsonschema-r` and `pydantic-r`: not answered.* Release tier.

What the paragraph below listed, as written before the run:

**These wait for the PR's set.** Step 52's build of the umbrella with rpds-py and its line (the entropy count unchanged), and the `inits` gate seeing `PyInit_rpds`, wait for it. So do the imports gate, the exception tags, constructors and target features on both binaries. The three guest checks pass only on a set with rpds-py, and so does the golden job in the guest. Then the four suites' groups and pydantic's groups with the shipped jsonschema, on Linux and Windows. Then the two builds of the archive and `same-bytes`. Then Decision 13's bytes of `python.wasm`, the snapshot and the zip, and the fuel of a plain start, of `import jsonschema` and of the golden job. Last, whether `test_v1_3_rust`'s cap (4,615,032,360) holds the new checks. Each growth is claimed in the news file, and the figures come into these notes from that run.

**The pull request's newest run (47426832416 on `8206523`).** Every judge is green on Linux, Windows and macOS; the only red job is `review`, which waits for this pull request's review file (READ, the run's jobs). pydantic-smoke's moved class holds in it. Its Windows legs were read: 13 judges and `verify`, all green. The release-tier run on this head is the owner's to dispatch: the session's token is refused `workflow_dispatch` (HTTP 403, "Resource not accessible by integration").

**The pull request's review, round 1** (`context/reviews/209-jsonschema-referencing-and-rpds-py-pr-2026-12-04.md`), and its fix commit:

- *Medium 1, the metaschemas' notice.* SPDX's BSD-3-Clause text opens with its template line, `Copyright (c) <year> <owner>.`, which the notice shipped as is. `scripts/assemble_artifacts.py` now writes `Copyright (c) the JSON Schema Specification Authors.` in its place, the holder the specification read, and stops if the pinned text has no single template line. Upstream's year line is still unread (Deviation 1). Run on the main tree's pinned downloads, the text now opens with the holder's line (EXECUTED). The licence files sit in `LICENSES/` beside the zip, so the zip and both binaries keep their bytes; the next run reads the change.
- *Low 2, the self-check.* The pull request's description is brought up to date.
- *Low 3, the asyncio move's cause.* The reason in `tests/upstream/pydantic.toml`, the news file's claim and the release ledger's now say the move came when packages joined the set, and that the mechanism is not isolated (INFERRED).
- *Low 4, `jsonschema-r` in the guest.* Answered in writing: its fuel, cap and minutes stay the native estimate until a release-shape run measures them; the release ledger's block claims it. The owner first planned to dispatch that run on this pull request's head, then answered on 2026-12-04, about 22:45 UTC, "Merge; release PR measures (Recommended)": the pull request merged on its normal run, and the 0.1.7 release pull request's run measures `jsonschema-r`.
- *Low 5, the commit ids.* `fe1aa08c` and `cb393fd2`, and the rebase onto `e9f7ce6c`, are written above.
