# 215: Remove orjson

- **Status:** built 2026-12-11 on `spec/215-remove-orjson` (PR #147), pre-build review landed in round 2 (`../reviews/215-remove-orjson-spec-2026-12-11.md`), CI run `48847852639` green across all 59 shards, PR review landed (`../reviews/215-remove-orjson-pr-2026-12-11.md`). Asked for by the owner on 2026-12-11 (`../decisions.md`, "Remove orjson (2026-12-11)").
- **Date:** 2026-12-11
- **Owner:** Clay Gendron
- **Kind:** **build-class** (removes orjson 3.13.0 and its three carried patches from the Rust umbrella library, `python.wasm`, the snapshot, `python-stdlib.zip`, `MANIFEST`, the licence notices, `downloads/SHA256SUMS`, `scripts/00_download.sh` and `.github/workflows/release.yml`; removes 8 crate pins and moves `zmij` from 1.0.23 to 1.0.6), **a judge change** (retires five `orjson` goal checks, adds `test_orjson_is_absent` and updates two Rust panic checks to use `rpds`, updates `tests/upstream/packages.toml`, `tests/harness/` tables, `tests/jobs/oracle/`, and unit tests). Not structural: nothing under `src/` changes. Reviewed before it is built (constitution §5.6), by a fresh agent that did not write it.
- **Depends on:** `dev` at `7fbabce` (after 0.1.7). Stands on 187, 190, 209 and 210.
- **Research it stands on:** Trail of Bits' and OpenAI's joint advisory of 2026-12-10 (`https://blog.trailofbits.com/2026/12/10/unpatched-critical-vulnerabilities-in-orjson/`, READ); `cargo update --package zmij --precise 1.0.6` and `cargo tree --locked -e normal,no-proc-macro --target wasm32-wasip1` (cargo 1.100.0) in a scratch copy of `recipes/rust/` over the verified, patched sdists of `pydantic_core-2.50.4`, `rpds_py-2026.9.1` and `python_calamine-0.10.0` (EXECUTED, 2026-12-11); `encoding_rs-0.8.44.crate`'s `Cargo.toml` and `zmij-1.0.6.crate`'s archive verified against `pydantic_core-2.50.4/Cargo.lock`'s checksum (EXECUTED, 2026-12-11); `tests/harness/scan.py`'s `package_version_errors` and `raised_table_errors` against the three remaining package locks (EXECUTED, 2026-12-11); full-repository searches for `orjson` and `yyjson` (EXECUTED, 2026-12-11).

Labels: EXECUTED, run and seen; READ, read from a file or page, cited; INFERRED, reasoned.

## Intent

Remove `orjson 3.13.0` from `wasi-python` so no artifact, lockfile, or oracle ships a vulnerable JSON library with no upstream fix.

On 2026-12-10, Trail of Bits and OpenAI jointly disclosed five unpatched vulnerabilities in `orjson` through `3.13.0` after more than four months without an upstream fix:

- `CVE-2026-111182` (2.0.10–3.13.0): `orjson.loads()` caches key names by a weak hash without comparing keys, letting attacker-controlled JSON keys substitute parsed fields within one call or persistently across calls in the same process (reaching separate turns of a `wasi_python.Session`).
- `CVE-2026-111186` (3.12.0–3.13.0): heap buffer overflow in `orjson.dumps()` on lists mixing strings and numbers.
- `CVE-2026-111189` (3.5.0–3.13.0): use-after-free read in `orjson.loads()` on a released `memoryview`.
- `CVE-2026-120505` and `CVE-2026-120506` (CERT/CC VU#691395; 3.10.6–3.13.0): heap buffer overflows in `orjson.dumps()` when serialising deeply nested arrays and NumPy `float64` arrays.

`wasi-python` 0.1.5 through 0.1.7 statically compile `orjson 3.13.0` into `python.wasm` and `python-snapshot.wasm`, pack `orjson` into `python-stdlib.zip`, and pin `orjson==3.13.0` in `tests/jobs/oracle/`. WASI's linear memory keeps memory corruption inside the guest and away from the host, but inside the guest these flaws still allow data corruption, forged parsed keys across `Session` turns, crashes, and supply-chain scanner alerts.

No other package in `wasi-python` depends on `orjson` (READ, `tests/jobs/oracle/uv.lock`; `plotly` falls back to stdlib `json`, and `tests/jobs/plotly_figures.py` already passes `engine="json"`). `wasi-python` already ships Python's standard library `json` and Rust-compiled `pydantic-core 2.50.4`—the two replacements Trail of Bits recommends. The owner chose to remove `orjson` (`../decisions.md`, "Remove orjson (2026-12-11)").

## Design

Drop `orjson` as a Rust crate, builtin module, stdlib zip package, source pin, carried-patch set, licence component, and oracle dependency while leaving the rest of the Rust pipeline (`pydantic-core`, `rpds-py`, `python-calamine`, `_rust_probe`) intact.

## Decisions

### 1. Remove orjson from the Rust umbrella, build steps, zip, and patches

- **Umbrella and modules.** Remove `orjson` from `recipes/rust/modules/Cargo.toml`, `extern crate orjson as _;` from `recipes/rust/modules/src/lib.rs`, `orjson.orjson PyInit_orjson` from `recipes/rust/modules.txt`, and `orjson: orjson` from `recipes/snapshot-packages.txt`. Update comments in `recipes/rust/Cargo.toml` and `recipes/rust/modules/probe/src/lib.rs`.
- **Carried patches.** Delete `recipes/patches/orjson-3.13.0/` (all three patches: `0001-the-library-is-also-an-rlib.patch`, `0002-pyo3-0-30.patch`, `0003-no-global-allocator.patch`) and their draft sheets under `context/upstream/patches/orjson-3.13.0/`. `README.md`'s carried-patch count drops from 44 to 41.
- **Step 52 (`scripts/steps/52_rust.sh`).** Remove unpacking, patching and version-checking `orjson-3.13.0.tar.gz`. Pass `wasi_python_rust rust_probe` (dropping `orjson`) to `scripts/rust_objects.py keep`: no remaining Rust module compiles C via a build script (READ, 210's Decision 5), so `keep` retains only `wasi_python_rust.o`. Update the final `echo "rust: ..."` progress line to drop `orjson` and place the `kept`/`dropped`/`shimmed` counts before the package names, and remove that completed item (210's review Low 12) from `context/roadmap.md`. Update comments in `scripts/steps/60_link.sh`, `scripts/rust_objects.py` and `scripts/rust_ids.py`.
- **Step 70 (`scripts/steps/70_zip.sh`).** Remove the `$B/orjson-3.13.0/pysrc/orjson/__init__.py` guard, `--tree "$B/orjson-3.13.0/pysrc"`, and `--metadata "$B/orjson-3.13.0/PKG-INFO=orjson"`.

### 2. Re-resolve `recipes/rust/Cargo.lock` and update pins

Removing `orjson` from the umbrella and updating `zmij` to match `pydantic-core`'s own `Cargo.lock` (`cargo update --package zmij --precise 1.0.6`, cargo 1.100.0, EXECUTED) changes the lock by exactly:

- **Removed (9 entries: 8 crates.io pins + path crate `orjson 3.13.0`):** `associative-cache 3.0.1`, `bytecount 0.6.9`, `gimli 0.34.0`, `itoap 1.0.1`, `jiff-core 0.1.1`, `no-panic 0.1.37`, `unwinding 0.2.10`, `xxhash-rust 0.8.19`. (`no-panic 0.1.37` was depended on only by `zmij 1.0.23`; `zmij 1.0.6` has no resolved dependencies because `serde_json` does not enable its optional `no-panic` feature.)
- **Moved (1 crate pin):** `zmij` moves from `1.0.23` down to `1.0.6` (`sha256: aac060176f7020d62c3bcc1cdbcec619d54f48b07ad1963a3f80ce7a0c17755f`, matching `pydantic_core-2.50.4/Cargo.lock`, EXECUTED on the downloaded `zmij-1.0.6.crate`).
- **Retained:** `simdutf8 0.1.5` remains in `Cargo.lock`, `downloads/SHA256SUMS` and `scripts/00_download.sh` because `encoding_rs 0.8.44` lists it for non-wasip1/simd128 targets (READ, `encoding_rs-0.8.44/Cargo.toml`).

Against the three remaining package locks (`pydantic-core`, `rpds-py`, patched `python-calamine`), `scan.package_version_errors` and `scan.raised_table_errors` both return `[]` (EXECUTED). Remove `orjson-3.13.0.tar.gz` and the 8 dropped `.crate` pins from `downloads/SHA256SUMS` and `scripts/00_download.sh`, and replace `zmij-1.0.23.crate` with `zmij-1.0.6.crate`.

### 3. Update `scripts/assemble_artifacts.py` and licence notices

`cargo tree --locked -e normal,no-proc-macro --target wasm32-wasip1` on the updated umbrella resolves 93 crates: 92 non-std-table crates plus `hashbrown 0.17.1` (already noticed in `STD_CRATES`), for 97 unique linked crates total with `STD_CRATES` (EXECUTED). Compared with the existing notice tables:

- Remove `"orjson": "3.13.0"` from `PACKAGES`, and remove `ORJSON_CRATES`, `ORJSON_SDIST`, `ORJSON_URL`, `ORJSON_PATCHES`, `YYJSON_MIT`, `orjson_source_part`, `orjson_parts`, and `"orjson"` from the licence map and `crate_notice_errors`.
- Move the three crates from `ORJSON_CRATES` still linked by PyO3 (`("libc", "0.2.191", "LICENSE-MIT")`, `("once_cell", "1.21.4", "LICENSE-MIT")`, `("pyo3-ffi", "0.30.1", "LICENSE-MIT")`) into `PYO3_CRATES` (4 crates total).
- Add `("zmij", "1.0.6", "LICENSE-MIT")` (verified `zmij-1.0.6/LICENSE-MIT` inside the pinned crate, EXECUTED) into `PYDANTIC_CORE_CRATES` (61 crates total, linked by `serde_json 1.0.151`).
- Drop `("simdutf8", "0.1.5", "LICENSE-MIT")` from all notice tables: `encoding_rs 0.8.44` enables `simdutf8` on `wasm32` only under `target_feature = "simd128"`, which this build does not enable (READ, `encoding_rs-0.8.44/Cargo.toml`; confirmed absent from `linked-crates.txt`, EXECUTED).
- No new licence enters the set; every remaining crate notice is already approved under constitution §4.12.

### 4. Update the judge, oracle, workflow, documentation, and news file

- **Retired goal checks (5, claimed in `retired` in `context/changes/215-remove-orjson.md`):**
  - `tests/checks/test_rules.py::test_orjson_carries_the_patches_the_owner_chose`
  - `tests/checks/test_v1_3_rust.py::test_orjson_is_built_in[plain]`
  - `tests/checks/test_v1_3_rust.py::test_orjson_is_built_in[snapshot]`
  - `tests/checks/test_v1_3_rust.py::test_orjson_json_job_matches_native`
  - `tests/checks/test_v1_5_rebuild_from_pins.py::test_source_tree_matches_its_tarball[orjson]`
- **New and updated checks:**
  - Add `tests/checks/test_v1_3_rust.py::test_orjson_is_absent[plain]` and `[snapshot]` (claimed in `new` in `context/changes/215-remove-orjson.md`): asserts `"orjson.orjson" not in sys.builtin_module_names`, `"_rust_probe" in sys.builtin_module_names`, and `import orjson` raises `ModuleNotFoundError`.
  - Update `test_a_rust_panic_raises_panicexception` and `test_a_panic_in_c_ends_the_run_with_its_message` in `tests/checks/test_v1_3_rust.py` to call `rpds` (`rpds.List` / `rpds.HashTrieMap`) instead of `orjson.dumps(...)` after a panic: `recipes/rpds_package_init.py` imports only its builtin `rpds.rpds` (READ), keeping fuel near the accepted baseline rather than pulling in `typing` via `pydantic_core`.
  - Remove `"orjson"` from `DISTRIBUTIONS` in `tests/checks/test_v1_3_data_stack.py`.
- **Harness and upstream suites:**
  - Remove `"orjson"` from `tests/harness/paths.py` (`LICENCE_COMPONENTS`, `PACKAGES`, `TOP_LICENCE`, `MORE_LICENCE`), `tests/harness/pins.py` (`SOURCE_PATTERNS`), `tests/harness/needs.py`, `tests/harness/jobs.py` (`"orjson_json"`), and `tests/harness/scan.py` (`RUST_PACKAGE_LOCKS`, `RUST_PACKAGE_ROWS`, `RUST_MODULE_LINES`, `CHOSEN_PATCHES`, `ORJSON_PATCHES`, `orjson_patch_errors`).
  - Delete `tests/jobs/orjson_json.py` and `tests/jobs/orjson_json.expected`.
  - Remove `[package.orjson]` from `tests/upstream/packages.toml` and point `[package.rust-std]` to `via = "pydantic-core"` (claimed under `[claim.judge]` in the news file).
  - Update unit tests in `tests/unit/test_scan.py` and `tests/unit/test_artifact_rules.py` to match the updated tables (drop `test_orjson_carries_exactly_its_three_patches` and `orjson` assertions on live tables).
- **Oracle:** Remove `"orjson==3.13.0"` from `tests/jobs/oracle/pyproject.toml` and regenerate `tests/jobs/oracle/uv.lock` with `uv lock`.
- **Workflow (`.github/workflows/release.yml`):** Update the three `zero-patch.txt` assertions (lines 395, 507, 612) and adjacent comments from 49 (`forty-nine`) to 48 (`forty-eight`) source trees.
- **Documentation and news file:** Remove `orjson` from `docs/reference/packages.md`, `docs/reference/limitations.md`, and `docs/contributing/building.md`; update `README.md` carried-patch count (44 to 41); add an `orjson` paragraph under `## Upstream advisories` in `SECURITY.md` naming the five CVEs and stating that `orjson` is removed after 0.1.7 in favour of `json` and `pydantic_core`. In `context/changes/215-remove-orjson.md`, write `### Security`, `### Upgrading` (telling embedders to switch to `json` or `pydantic_core`), and `### For contributors` entries (naming all three dropped `recipes/patches/orjson-3.13.0/*.patch` paths per `context/changes/README.md`), plus `## Claims` with `new`, `retired`, and `[claim.judge]`.

## Scope

- **In:** removing `orjson 3.13.0` and its exclusive crates, patches, notices, tests, oracle pin, and documentation references across the repository; reordering step 52's progress line (210's review Low 12); recording the advisory in `SECURITY.md` and retiring reserved 192.
- **Out:** modifying `src/wasi_python/`; adding `meteorjson` or any replacement JSON library; cutting or tagging a 0.1.8 release (done in a separate release preparation pull request).

## Acceptance criteria

1. `recipes/rust/Cargo.lock`, `downloads/SHA256SUMS`, `scripts/00_download.sh`, `recipes/rust/modules.txt`, `recipes/rust/modules/Cargo.toml`, `recipes/rust/modules/src/lib.rs`, `recipes/snapshot-packages.txt`, `scripts/steps/52_rust.sh`, `scripts/steps/70_zip.sh`, `scripts/assemble_artifacts.py`, and `tests/jobs/oracle/` carry no `orjson` pin, module, or patch; `recipes/patches/orjson-3.13.0/` and `context/upstream/patches/orjson-3.13.0/` are absent.
2. `uv run python release/precheck.py` passes (all `quick` steps: ruff, mypy, `tests/lint`, `tests/unit`, `tests/checks/test_rules.py`, and `--plan-only`).
3. CI builds `python.wasm`, `python-snapshot.wasm`, and `python-stdlib.zip` cleanly without `orjson`, passes `crate_notice_errors`, passes all 48 source-tree zero-patch checks, passes `test_orjson_is_absent` and the updated Rust panic checks on both binaries, and is green in `ci-status` and `review`.
4. `SECURITY.md`, `docs/reference/packages.md`, `docs/reference/limitations.md`, `docs/contributing/building.md`, `README.md`, and `context/changes/215-remove-orjson.md` accurately reflect the removal and meet all `tests/lint` rules.

## Landing notes

- **Build & verification (EXECUTED):** CI run `48832783761` built the artifact set cleanly on arm64 Linux (`wasi-python-set-v1-a18565655ba90cb0ac8dfe7f7d3a9ecc3fe2cd59f15b257355d92d4d2079a4a2`, wasm sha256 `a6a22c243881a33587a5c8a896be00aee7675c6dbb841825caa02621c96f4655`, set sha256 `c656ca0f82cdde98e8a7e597b11199d8417eb46f1915b3c7427371adfbb3dc61`): `python.wasm` `111,326,258 → 111,234,551` B, `python-snapshot.wasm` `118,672,182 → 118,592,564` B, `python-stdlib.zip` `78,559,022 → 78,545,909` B; step 52 logged `ok 52_rust: rust: panic=unwind, 1 kept, 1 dropped, 2 shimmed, 10561708 bytes; pydantic-core 2.50.4, rpds-py 2026.9.1, python-calamin [1m57s]`.
- **CI run (EXECUTED):** Run `48847852639` on `06acdb0` (reusing the cached set from `48832783761`) passed `quick`, `build`, `verify` on Linux/macOS/Windows, all 59 judge shards across Linux, macOS, and Windows, and `gather` (`1308/2483 pass · 145 gap · 7 blocked · 0 fail`, `unit suite 8688/8810, 122 skipped`); every retired check and macOS layout fuel shift matched `context/changes/215-remove-orjson.md`.
- **Reviews:** Pre-build spec review `../reviews/215-remove-orjson-spec-2026-12-11.md` (Lands, round 2); pull request review `../reviews/215-remove-orjson-pr-2026-12-11.md`.
- **Follow-up:** Cut `0.1.8` in a separate release pull request so published binaries drop `orjson 3.13.0`.
