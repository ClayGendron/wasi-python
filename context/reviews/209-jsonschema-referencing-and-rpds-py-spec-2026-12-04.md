# Review of 209 — jsonschema, referencing and rpds-py (before it is built)

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** the specification as drafted on `spec/209-jsonschema-referencing-and-rpds-py` at `203fb39`, read against AGENTS.md, constitution §4.1, §4.2, §4.12, §5.6 and §7, `decisions.md`'s 0.1.7 section on `spec/203-url-2-5-9`, specifications 187, 190 and 203 and their pre-build reviews, `scripts/steps/52_rust.sh`, `scripts/steps/common.sh`, `scripts/steps/apply_patches.sh`, `scripts/rust_ids.py`, `scripts/rust_objects.py`, `scripts/assemble_artifacts.py`'s crate tables, `scripts/make_stdlib_zip.py`, `tests/harness/scan.py` (203's), `tests/harness/upstream.py`, `tests/upstream/package_drive.py`, `tests/upstream/pydantic.toml`, `kit-extra.txt`, `tests/release_shards.toml` and `tests/checks/test_v1_5_rebuild_from_pins.py`.
- **Run:** none; a pre-build review has no pull request run. Nothing built, nothing dispatched, no push.
- **Box:** 45 minutes (build-class).
- **Re-ran** (EXECUTED unless marked; scratch under the session's scratchpad, `rev209/`; the sdists unpacked afresh from the drafter's downloads; `cargo` 1.97 with a scratch `CARGO_HOME`, `metadata`, `tree` and `update` only, nothing compiled):
  - PyPI's JSON for the six packages, read once: rpds-py 2026.9.1 is still the newest, so Decision 4's patch route applies unless a release appears before the build. All eight SHA-256 values of Decision 1 match PyPI's; the four sdists and the three pure wheels hash to them. jsonschema-specifications requires `referencing>=0.31.0` (finding 2).
  - 203's lock (`spec/203-url-2-5-9:recipes/rust/Cargo.lock`, equal to the staged workspace's) plus rpds-py (0001 and 0002 applied) resolved by cargo: archery 1.2.3, rpds 1.2.1 and triomphe **0.1.17**; after `cargo update -p triomphe --precise 0.1.16` the diff is exactly the three crates and the path package, and `scan.package_version_errors` plus `raised_table_errors` (203's) are clean with the three locks. Without the precise step the rule refuses triomphe, named, so Decision 5's three `--precise` commands are needed.
  - The same with 210's python-calamine too, in either order: clean once `UMBRELLA_RAISED` is `{}`, 156 crate pins; rpds adds no move over calamine's lock.
  - `cargo tree -e normal,no-proc-macro --target wasm32-wasip1`: rpds-py adds archery, rpds and triomphe to the linked graph, nothing else. Licences from `cargo metadata`: rpds MIT (`LICENSE.md`), archery MIT (`LICENSE.md`), triomphe `MIT OR Apache-2.0`. No `#[no_mangle]` or `export_name` in the three, so the `foreign` gate is unaffected; no `align(N)` above 16 and no clock, thread or `getrandom` use.
  - The wheels: jsonschema-specifications ships 20 metaschema files, 14 with no extension; `make_stdlib_zip.py` skips only `tests` folders and source suffixes (READ).
  - READ: PyO3 0.30.1's `CHANGELOG.md` (0.30.0's Changed and Removed, 0.28's deprecations) against rpds-py's `src/lib.rs`: its pyclasses carry hand-written `FromPyObject` impls (`:74`, `:97`), no `PyMutex`, `#[pymodule_init]`, `from_owned_ptr`, `get_refcnt` or tuple base initialisation, no `deny(warnings)`. Building on 0.30 stays INFERRED, as the specification says, and its stop rule covers it. `pyo3-build-config` 0.30.1 `impl_.rs:1657-1674` and `pyo3-ffi`'s `build.rs:356-357`: the `extension-module` feature only decides link lines, which the build's config file suppresses. `rust_ids.py:160-162` names each `.rustc-id` file with cargo's `extra-filename`, so the two `rpds` libraries cannot collide. jsonschema's `_suite.py:34-44`, `test_cli.py:888-902`, `test_deprecations.py:389`, `test_validators.py:2251`; referencing's `test_referencing_suite.py:22-25`; `_core.py` of jsonschema-specifications; rpds 1.2.1's `utils/mod.rs:4` (`std` is a default feature).

## Acceptance criteria against evidence
1. The owner's answers — recorded (READ, `decisions.md` on 203's branch). Testable.
2. Pins, patches, rules — pins hold (EXECUTED). The patches as named would not be applied, and the rule would refuse their folders (finding 1).
3. Step 52 on PyO3 0.30.1 — the graph resolves to one PyO3 (EXECUTED); the build is INFERRED and has a stop rule. Testable.
4. Imports, tags, constructors — testable, as in 187.
5. The run — testable. The four suites' staging needs `package_paths` for `jsonschema.tests._suite` (READ, `package_drive.py:47`); the driver has it.
6. Same bytes — testable.
7. Bytes, fuel, sweep — the sweep holds today (EXECUTED).
8. Fast tier, lint, checks — testable.

## Findings, most severe first
1. **Medium: the patch and draft folders are named after the distribution, not the tarball's top folder** (Decisions 3, 4, 10; Design). `patch_tree` passes `recipes/patches/$(basename tree)` (`scripts/steps/common.sh:39`), and the tree is `build/rpds_py-2026.9.1`. `apply_patches.sh` exits 0 when that folder is absent. `patch_errors` refuses a folder no tarball has as its top (`tests/harness/scan.py:4071-4072`) and looks for drafts at `context/upstream/patches/<top>/` (`:4091`). Failure: built as written, `recipes/patches/rpds-py-2026.9.1/` is never applied, so the umbrella meets a `cdylib`-only rpds-py; the judge refuses the folder and finds no draft. Fix: `recipes/patches/rpds_py-2026.9.1/0001-the-library-is-also-an-rlib.patch` and `0002-pyo3-0-30.patch`, and `context/upstream/patches/rpds_py-2026.9.1/`, everywhere the specification names them.
2. **Low: the requirements rule leaves out one of the three wheels** (Decision 10). jsonschema-specifications 2025.9.1 requires `referencing>=0.31.0` (EXECUTED, PyPI). Fix: the rule reads the `Requires-Dist` of all three pinned pure wheels, and Decision 1 names this requirement.
3. **Low: the panic is reached by ordinary keys too** (Decision 7). `Key::eq` panics whenever `__eq__` raises or returns anything but a `bool` (`src/lib.rs:51-60`). `int.__eq__(float)` returns `NotImplemented`, and PyO3's `bool` extraction refuses it, so `HashTrieMap({1: "a"}).insert(1.0, "b")` likely panics wherever upstream builds it (INFERRED; the native probe was not run here). Fix: the builder checks the pair natively first. If it panics there, Decision 7 says so, and `test_a_panic_in_rpds_is_caught` uses that pair beside the raising `__eq__`.
4. **Low: Design leaves out files the patch rules hold.** `patch_errors` requires `README.md` to say `upstream patches carried: N` (`scan.py:4103-4105`), and `modified_notice` stops without a `MODIFIED` line for each patch (`scripts/assemble_artifacts.py:1317-1324`). Fix: Design names `README.md`'s count and `MODIFIED`'s two lines (one if 0002 is not carried).
5. **Low: write-ins.**
   - Decision 5 reads rpds-py's lock "from its sdist (`needs.need("downloads")`)". Today's check reads each package's unpacked tree (`test_v1_5_rebuild_from_pins.py:172-175`, `needs.need("source tree …")`). Say which, preferably the tree, so one mechanism reads every package's lock.
   - Decision 2: say how step 70 lays one recipe file down as `rpds/__init__.py` (for example, copied into a staged folder passed as `--tree`), and name its `--metadata …=rpds` line.
   - Criterion 3: the landing notes also list the `--precise` command for each new crate, since cargo's own choice for triomphe differs (EXECUTED).

Judged sound (no finding): the pins (EXECUTED); Decision 5's "three new crates, no moves, raised tables untouched" (EXECUTED); the merged lock with 210 in either order (EXECUTED); entropy through std's already-shimmed name only (READ); no C, no exported name, no high alignment in the three crates (EXECUTED); the `extension-module` feature (READ); two `rpds` libraries told apart (READ); 20 metaschemas reach the zip (READ, EXECUTED); jsonschema's `format` checkers absent as the limitations sentence says, the set pinning no Python `idna`, `fqdn` or `rfc3339-validator` (EXECUTED, `downloads/SHA256SUMS`); the snapshot keys' class, which 190's answer covers.

## Constitution checks
- §4.1: two carried patches, approved ("Approve all three"; "Newer if out, else patch"); they hold once finding 1 names their folders.
- §4.2: Decision 1's pins and the three crate pins match their publishers (EXECUTED).
- §4.4: no new import by design; step 52's gate holds it.
- §4.12: MIT for rpds, archery and triomphe, and the metaschemas' BSD-3-Clause, approved on 2026-12-04; the sweep finds nothing else (EXECUTED).
- §5.6: reviewed before it is built, as required.
- §7: nothing tripped.

## Disposition (filled in by the author, then confirmed by the reviewer)

All five taken in the specification, in one revision (the commit after this review's).

1. Medium 1, the folders: fixed. Every path is now `recipes/patches/rpds_py-2026.9.1/` and `context/upstream/patches/rpds_py-2026.9.1/` (Decisions 3 and 10, Design), and Decision 3 says why: `patch_tree` passes the tree's folder name, `apply_patches.sh` exits 0 on a missing folder, and `patch_errors` refuses a folder no tarball has as its top.
2. Low 2, the third wheel: fixed. Decision 1 names jsonschema-specifications' `referencing>=0.31.0` (EXECUTED by the author, each pinned wheel's `METADATA` read after its SHA-256 matched). Decision 10's rule reads all three pure wheels, as `test_the_pinned_pydantic_requires_the_pinned_core` reads pydantic's, and plants referencing 0.30.0 too.
3. Low 3, ordinary keys: fixed. Decision 7 names `1` beside `1.0` (INFERRED, not run). The builder runs both pairs natively in the oracle's environment first, and `test_a_panic_in_rpds_is_caught` uses the ordinary pair beside the raising one where it panics natively; the landing notes say which.
4. Low 4, the files the patch rules hold: fixed. Design names `README.md`'s count (38 on 203's branch, rising by one or two) and a `MODIFIED` line per patch; Decision 10's patch row says the rule holds both.
5. Low 5, write-ins: all three fixed. Decision 5 reads rpds-py's lock from its unpacked tree (`needs.need("source tree rpds-py")`), as orjson's and pydantic-core's are. Decision 2 says step 70 copies the recipe file to `build/pure-install/rpds/__init__.py` and adds `--metadata "$B/rpds_py-2026.9.1/PKG-INFO=rpds"`. Criterion 3 lists each `--precise` command. Decision 5 now says what cargo does, re-derived by the author (EXECUTED, 2026-12-04, cargo 1.97.0, a scratch `CARGO_HOME`, 203's lock): cargo adds archery 1.2.3, rpds 1.2.1 and triomphe 0.1.17. One command, `cargo update -p triomphe@0.1.17 --precise 0.1.16`, makes the rule clean. The diff is then the three crates and the path package, 113 crate pins to 116. With 210, in either order, the result is one lock of 156 pins, clean once `UMBRELLA_RAISED` is `{}`.

## Verdict
Does not land yet: Medium 1, the patch and draft folders, must be named `rpds_py-2026.9.1` before the build; the Lows need no further round.

## Round 2

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** the revision `c1eda99` against round 1's findings and the Disposition at `10cbcf1` (`git diff 10cbcf1 c1eda99`), read beside `spec/203-url-2-5-9` at `ed72615`: `tests/harness/scan.py`, `tests/unit/test_scan.py`, `tests/checks/test_v1_5_rebuild_from_pins.py`, `scripts/steps/70_zip.sh`, `scripts/assemble_artifacts.py`'s `MODIFIED` and crate tables, and `README.md`.
- **Run:** none; nothing built, nothing dispatched, no push.
- **Re-ran** (EXECUTED unless marked; scratch under the session's scratchpad, `rev209-r2/`; the four sdists, orjson, pydantic-core, rpds-py and python-calamine, unpacked afresh after their SHA-256 matched the pins; orjson's three patches from 203's branch applied; rpds-py's two changes and python-calamine's one made by hand; `cargo` 1.97.0 with a scratch `CARGO_HOME`, `metadata` and `update` only, nothing compiled):
  - 203's lock plus rpds-py: cargo adds archery 1.2.3, rpds 1.2.1 and triomphe 0.1.17, 116 crate pins. The rule, 203's tables, refuses triomphe alone. After `cargo update -p triomphe@0.1.17 --precise 0.1.16` it is clean, `raised_table_errors` included, and the lock's diff is the three crates and the path package. Decision 5 holds exactly.
  - 203's lock plus both packages, each crate the rule refuses set with `--precise` until clean with `UMBRELLA_RAISED` `{}`: 21 commands, triomphe's among them, 156 crate pins; the diff over 210's lock alone is archery, rpds, rpds-py and triomphe. Decision 5's last paragraph holds.
  - Natively, with the host's rpds-py 2026.6.3 (a wheel under the system Python 3.13; its `Key::eq` reads as 2026.9.1's `src/lib.rs:51-60`): `HashTrieMap({1: "a"}).insert(1.0, "b")` raises `pyo3_runtime.PanicException` ("'NotImplementedType' object is not an instance of 'bool'"); a key whose `__eq__` raises does too; `HashTrieMap({1.0: "a"}).insert(1, "b")` gives `HashTrieMap({1: 'b'})`, with no panic. Round 1's Low 3 holds, and the order matters (finding 1).
  - READ: `patch_tree` and `patch_errors` against the new folder names; `70_zip.sh:205` (`--tree "$B/pure-install"`) and `:291` (`--metadata "$B/orjson-3.13.0/PKG-INFO=orjson"`); `test_the_rust_lock_keeps_the_packages_versions` (`needs.need("source tree orjson", "source tree pydantic-core")`, each lock read from `pins.source_pair`'s tree); `test_the_pinned_pydantic_requires_the_pinned_core`; `README.md:307`, `upstream patches carried: 38`.

### Round 1's findings against the revision
1. Medium 1, the folders: fixed. No `rpds-py-2026.9.1` path is left; Decisions 2, 3 and 10 and Design name `recipes/patches/rpds_py-2026.9.1/` and `context/upstream/patches/rpds_py-2026.9.1/`, and Decision 3's new paragraph states the reason as the code has it (READ).
2. Low 2, the third wheel: fixed. Decision 1 names `referencing>=0.31.0`; Decision 10's rule reads three wheels, and the planted referencing 0.30.0 is refused only by that third requirement (jsonschema's floor is 0.28.4), so the plant tests the new wheel and nothing else.
3. Low 3, ordinary keys: taken. The panic is now EXECUTED natively, on a neighbouring release; the builder's native run at the pin still decides, as Decision 7 says.
4. Low 4, the patch rules' files: fixed. Design names the `MODIFIED` lines and `README.md`'s count, 38 on 203's branch (READ).
5. Low 5, write-ins: all three fixed. Decision 5 reads the unpacked tree as the check does today. Decision 2's copy into `build/pure-install/` and its `--metadata` line match step 70's own form. Criterion 3 lists the `--precise` commands, and Decision 5's one command is the one cargo needs.

### Findings, most severe first
1. **Low: the check row leaves the pair's order open** (Decision 9, `test_a_panic_in_rpds_is_caught`). It says "`1` beside `1.0`". Only one order panics: the stored key's `__eq__` is the one called. `{1: …}.insert(1.0, …)` panics; `{1.0: …}.insert(1, …)` returns a map (EXECUTED, natively, above). Built the other way round, the row would pass natively and fail in the guest for no fault of the guest's. Fix: the row names Decision 7's expression, `HashTrieMap({1: "a"}).insert(1.0, "b")`, and says the stored key is `1`.

No new problem otherwise: the counts, the commands and the paths the revision added are each re-derived or read above.

### Verdict
Lands. Medium 1 is fixed and the four Lows are taken. Round 2's Low touches only the specification; the author or the builder takes it, and it needs no further signing.
