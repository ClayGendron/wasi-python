# Review of 210 — python-calamine (before it is built)

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** the specification as drafted on `spec/210-python-calamine` at `b909a9b`, read against AGENTS.md, constitution §4.1, §4.2, §4.12, §5.6 and §7, `decisions.md`'s 0.1.7 section on `spec/203-url-2-5-9`, specifications 187, 190 and 203 and their pre-build reviews, `scripts/steps/52_rust.sh`, `scripts/steps/common.sh`, `scripts/rust_objects.py`, `scripts/assemble_artifacts.py`'s crate tables, `tests/harness/scan.py` and `tests/unit/test_scan.py` on 203's branch, `tests/harness/jobs.py`, `tests/checks/test_v1_3_default_profile.py`, `tests/upstream/pandas.toml` and `.ini`, and `tests/release_shards.toml`.
- **Run:** none; a pre-build review has no pull request run. Nothing built, nothing dispatched, no push.
- **Box:** 45 minutes (build-class).
- **Re-ran** (EXECUTED unless marked; scratch under the session's scratchpad, `rev209/`; the sdist unpacked afresh from the drafter's download; `cargo` 1.97 with a scratch `CARGO_HOME`, `metadata`, `tree` and `update` only, nothing compiled):
  - PyPI's JSON, read once: 0.10.0 is the newest; the sdist's SHA-256 matches; 30 `cp315` wheels, among them `pyemscripten_2026_5_wasm32`; `requires-python >=3.11`.
  - 203's lock (`spec/203-url-2-5-9:recipes/rust/Cargo.lock`) plus python-calamine with 0001 applied, resolved by cargo, then each crate the rule refuses set with `--precise`, repeated until clean: 41 new crate versions (39 names, plus getrandom 0.4.3 and r-efi 6.0.0 beside the umbrella's), the 17 moves Decision 4 lists, `wasm-bindgen-backend` dropped; 113 crate pins become 153. Decision 4 holds exactly.
  - The rule on that lock with 203's tables refuses exactly `portable-atomic` and `syn`, "raises nothing; remove the entry"; with `UMBRELLA_RAISED` `{}` it is clean. With 209's rpds-py added too, in either order, clean (156 pins).
  - `cargo tree -e normal,no-proc-macro --target wasm32-wasip1`: the linked graph gains the 19 crates Decision 4 names, plus bumpalo and log (zopfli's and calamine's), and moves libc, memchr, indexmap and cfg-if; no js-sys, no iana-time-zone. `cargo tree -e features -i zlib-rs`: only `rust-allocator`.
  - Licences from `cargo metadata` and each crate's files match Decision 10. No `#[no_mangle]` or `export_name` in any new crate, so the `foreign` gate is unaffected. Build scripts: crc32fast, encoding_rs and getrandom only print cfgs (READ).
  - The alignment search over the new crates: encoding_rs' two static tables, zlib-rs' `ALIGN = 64` through `std::alloc` and its `align(64)` state structs (heap, served by std's allocator since 190's 0003), bumpalo's only in tests.
  - `grep` over pandas 3.1.0's suite groups' paths: no `read_excel` or `ExcelFile` call, so `pandas.ini`'s `filterwarnings = error` meets no `Pandas4Warning`.
  - READ: pandas' `io/excel/_base.py:1689-1709`; `jobs.py:315-350` (a golden job renders standard output only); getrandom 0.4.3's `backends.rs:139-147`, `wasi_p1.rs` and its `Cargo.toml:90-98` (the `wasm_js` feature zip asks pulls nothing for `target_os = "wasi"`); zip 9.2.2's three `getrandom` calls; Rust 1.100.0's `library/std/src/sys/fs/mod.rs:9` (raw.githubusercontent.com): on `wasi` std's files go through the unix code and wasi-libc, so `from_path` opens through wasi-libc and adds no direct import; python-calamine's `tests/data/` and `test_pandas.py`.

## Acceptance criteria against evidence
1. The owner's answers — recorded (READ). Testable.
2. Pins, the patch, the rules — the sdist holds (EXECUTED). The patch as named would not be applied, and the rule would refuse its folder (finding 1).
3. Step 52 — the graph resolves with one PyO3 0.30.1 and the `chrono` feature unified (EXECUTED); the moved shipped crates are four. Testable.
4. Imports, tags, constructors — testable; the file path is wasi-libc's (READ).
5. The run — testable; the `excel` job's expected file holds (READ).
6. Same bytes — testable.
7. Bytes, fuel, sweep — the sweep holds today (EXECUTED).
8. Fast tier, lint, checks — testable once finding 2's rows are named.

## Findings, most severe first
1. **Medium: the patch and draft folders are named after the distribution, not the tarball's top folder** (Decisions 3, 9; Design). `patch_tree` passes `recipes/patches/$(basename tree)` (`scripts/steps/common.sh:39`), and the tree is `build/python_calamine-0.10.0`; `apply_patches.sh` exits 0 when the folder is absent. `patch_errors` refuses a folder no tarball has as its top and looks for drafts at `context/upstream/patches/<top>/` (`tests/harness/scan.py:4072`, `:4091`). Failure: built as written, the umbrella meets a `cdylib`-only python-calamine; the judge refuses the folder and finds no draft. Fix: `recipes/patches/python_calamine-0.10.0/0001-the-library-is-also-an-rlib.patch` and `context/upstream/patches/python_calamine-0.10.0/` everywhere.
2. **Medium: emptying `UMBRELLA_RAISED` breaks more than one unit row, and leaves its rule path untested** (Decision 4). On 203's branch, `test_the_umbrella_holds_no_version_above_the_packages_unless_named` builds its raised lock from the table and expects refusals for both crates (`tests/unit/test_scan.py:4876-4886`). `test_a_raised_entry_a_packages_lock_caught_up_with_is_refused` expects the table's `syn` message (`:4913-4920`). `package_version_errors` reads the two tables as module names, with no parameter (`scan.py:6526`). Failure: with `{}`, both rows fail, and the only way to keep them is to drop the umbrella half: a judge change that weakens coverage unnamed. Fix: give `package_version_errors` the `umbrella` and `advisory` keyword parameters `raised_table_errors` has. Rewrite both rows to pass `{"portable-atomic": "1.15.0", "syn": "2.0.119"}` explicitly, and keep one row asserting `UMBRELLA_RAISED == {}`. Name the three rows in Decisions 4 and 9 and in the news file's judge claim.
3. **Low: the lock procedure moves more than "only these crates"** (Decision 4). Cargo resolves the new crates to their newest: zip 9.7.3, nix 0.32.0, flate2 1.1.11, crc32fast 1.5.6, zlib-rs 0.6.9, byteorder 1.5.1, bumpalo 3.20.4, android_system_properties 0.1.7. `cargo update -p cc --precise 1.11.0` then carried find-msvc-tools past 0.1.15 to 0.1.17 (EXECUTED). Fix: "set each new and moved crate with `--precise` to the version the rule names, repeating until `package_version_errors` is clean; the result is 41 new, 17 moved, one dropped, 153 crate pins".
4. **Low: the notice tables move existing rows, not only gain `CALAMINE_CRATES`** (Decision 10). `crate_notice_errors` keys on name and version across every table (`scripts/assemble_artifacts.py:1307-1314`). Fix: libc moves to 0.2.191 in `ORJSON_CRATES`, and cfg-if 1.0.5, memchr 2.8.3 and indexmap 2.14.2 move in `PYDANTIC_CORE_CRATES`, as 203 moved url. Add a `MODIFIED` line for the patch (`:1317-1324`), and update `README.md`'s `upstream patches carried` count (`scan.py:4105`). Design names both files.
5. **Low: the licence count** (Decision 10). "Its 19 new linked crates" introduces a list of 21, bumpalo and log being newly linked. Fix: "21: the 19 new crates, and bumpalo and log, newly linked".
6. **Low: the password check has no workbook** (Decision 8). The set writes no encrypted workbook. The only ones are the sdist's `tests/data/password.*`, which the suite's `test_password_errors` already reads (READ). Fix: stage `password.xlsx` from the pinned sdist (`needs.need("downloads")`), or drop that clause.
7. **Low: write-ins.**
   - "Decision 3's A" remains in Decision 9 and Design. Decision 3 now has one answer.
   - "fast" in the New line and in the how-to bullet is a speed claim with no measurement. Speed belongs in a memo, and the pages say the fact. Drop it.
   - `docs/how-to/excel-pdf-xml.md`, the page that teaches `pd.read_excel`, also says Decision 6's warning and how to silence it.
   - Decision 4 reads the lock "from its sdist". Today's check reads each unpacked tree (`test_v1_5_rebuild_from_pins.py:172-175`). Use one mechanism.

Judged sound (no finding): Decision 4's counts and the caught-up rule's demand (EXECUTED); entropy only through getrandom 0.4.3's `wasi_p1` and zip's write, AES and extract-to-folder paths, so a count of two or three (READ); no C for `wasm32-wasip1` (EXECUTED); zlib-rs on std's allocator only (EXECUTED, READ); SIMD chosen at compile time with portable fallbacks (READ); pandas' warning, stdout-only golden jobs, and no pandas suite group reading Excel (READ, EXECUTED); 45 test functions in five files, `test_ods_odfpy_pandas` already `xfail` (EXECUTED, READ).

## Constitution checks
- §4.1: one carried patch, approved ("Approve all three"); it holds once finding 1 names its folder.
- §4.2: the sdist and the crate pins match their publishers (EXECUTED).
- §4.4: no new import by design; files open through wasi-libc (READ), and step 52's gate holds the rest.
- §4.12: encoding_rs' WHATWG BSD-3-Clause, zlib-rs' Zlib and zopfli's Apache-2.0, approved on 2026-12-04; the sweep finds nothing else (EXECUTED).
- §5.6: reviewed before it is built, as required. AGENTS.md, "Never weaken the judge": finding 2.
- §7: nothing tripped.

## Disposition (filled in by the author, then confirmed by the reviewer)

All seven taken in the specification, in one revision (the commit after this review's).

1. Medium 1, the folders: fixed. Every path is now `recipes/patches/python_calamine-0.10.0/` and `context/upstream/patches/python_calamine-0.10.0/` (Decisions 2, 3 and 9, Design), and Decision 3 says why: `patch_tree` passes the tree's folder name, `apply_patches.sh` exits 0 on a missing folder, and `patch_errors` refuses a folder no tarball has as its top.
2. Medium 2, the unit rows: fixed as the finding asks. Decision 4 gives `package_version_errors` the `umbrella` and `advisory` keyword parameters, defaulting to the module tables. The two rows pass `{"portable-atomic": "1.15.0", "syn": "2.0.119"}` as `umbrella=` and keep every assertion, and a new row asserts `UMBRELLA_RAISED == {}`. Decision 9 and the news file's judge claim name the three rows. The author re-derived it on a scratch copy of 203's tree (EXECUTED): with the table `{}`, exactly these two of `test_scan.py`'s 585 rows fail. With the parameters and the three rows, all 586 pass.
3. Low 3, the procedure: fixed. Decision 4 now says to set each crate the rule refuses with `--precise`, one at a time, re-reading the rule after each, until it is clean. The author re-derived it on 203's lock (EXECUTED, cargo 1.97.0, a scratch `CARGO_HOME`). It took 20 commands, among them pin-project-lite 0.2.19 to 0.2.17, which `js-sys`'s move brought in. The result is 41 new, 17 moved, one dropped, 113 crate pins to 153, clean with the table `{}`. With 209, in either order, it is one lock of 156 pins. Criterion 3's landing notes list each command.
4. Low 4, the notice tables and the patch's files: fixed. Decision 10 moves libc to 0.2.191 in `ORJSON_CRATES`, and cfg-if 1.0.5, memchr 2.8.3 and indexmap 2.14.2 in `PYDANTIC_CORE_CRATES`. Decision 3 and Design add the patch's `MODIFIED` line and `README.md`'s count (38 on 203's branch, plus one).
5. Low 5, the licence count: fixed. The count is now 21, with bumpalo and log named as newly linked.
6. Low 6, the password workbook: fixed by dropping the clause. The check reads one workbook three ways. `PasswordError` is left to the suite's `test_password_errors`, which already reads the sdist's four `password.*` workbooks. Decision 8 says so.
7. Low 7, write-ins: all four fixed. "Decision 3's A" is now "Decision 3's answer" in Decision 9 and Design. "fast" is gone from the New line and the how-to bullet. Decision 6 and Decision 13 put the warning and how to silence it on `docs/how-to/excel-pdf-xml.md`. Decision 4 reads the lock from the unpacked tree (`needs.need("source tree python-calamine")`), as orjson's and pydantic-core's are.

## Verdict
Does not land yet: Medium 1, the patch and draft folders named `python_calamine-0.10.0`, and Medium 2, the two unit rows kept with the table passed explicitly; the Lows need no further round.

## Round 2

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** the revision `83db133` against round 1's findings and the Disposition at `bdf2c3e` (`git diff bdf2c3e 83db133`), read beside `spec/203-url-2-5-9` at `ed72615`: `tests/harness/scan.py` (`UMBRELLA_RAISED`, `package_version_errors`, `raised_table_errors`), `tests/unit/test_scan.py`, `tests/checks/test_v1_5_rebuild_from_pins.py`, `scripts/assemble_artifacts.py`'s crate tables and `MODIFIED`, and `README.md`.
- **Run:** none; nothing built, nothing dispatched, no push.
- **Re-ran** (EXECUTED unless marked; scratch under the session's scratchpad, `rev209-r2/`; the sdists unpacked afresh after their SHA-256 matched the pins, python-calamine's crate type changed by hand, orjson's three patches from 203's branch applied; `cargo` 1.97.0 with a scratch `CARGO_HOME`, `metadata` and `update` only, nothing compiled):
  - 203's lock plus python-calamine, then each crate the rule refuses set with `cargo update -p <name>@<have> --precise <want>`, one at a time, the rule re-read after each, with `UMBRELLA_RAISED` `{}`: clean after 20 commands, among them `cc` to 1.11.0, `find-msvc-tools` back to 0.1.15 and `pin-project-lite` back to 0.2.17. The lock against 203's: 41 new crate versions, 17 moved, `wasm-bindgen-backend` dropped, 113 crate pins to 153. With 203's table unchanged, `raised_table_errors` refuses exactly portable-atomic and syn, "raises nothing; remove the entry". Decision 4 holds exactly.
  - With 209's rpds-py too: 21 commands, 156 crate pins, clean with the table `{}`.
  - `tests/unit/test_scan.py` from a scratch copy of 203's tree: 585 pass as it stands. With the table `{}`, exactly the two named rows fail. With Decision 4's three changes (the two parameters on `package_version_errors`, the two rows passing the old table as `umbrella=`, one new row asserting `{}`), all 586 pass, and `ruff check` is clean on both files. The author's numbers hold.
  - The same rows against 203's `scan.py` unchanged, to test "each seen failing first": the first row fails (`package_version_errors` takes no `umbrella`) and the new row fails (the table is not `{}`), but `test_a_raised_entry_a_packages_lock_caught_up_with_is_refused` passes, since it calls `raised_table_errors`, which already takes `umbrella=` (finding 1).
  - READ: `assemble_artifacts.py:1115`, `:1132`, `:1150` and `:1158`, the four rows Decision 10 moves (libc 0.2.190, cfg-if 1.0.0, indexmap 2.14.0, memchr 2.7.4), and the moves in the re-resolved lock (0.2.191, 1.0.5, 2.14.2, 2.8.3); `README.md:307`, 38; no file outside `tests/` names `UMBRELLA_RAISED` on 203's branch.

### Round 1's findings against the revision
1. Medium 1, the folders: fixed. Every path is `python_calamine-0.10.0`; no `python-calamine-0.10.0` path is left; Decision 3's new paragraph states the reason as the code has it (READ).
2. Medium 2, the unit rows: fixed as asked, and re-derived above: the shipped tables still govern the lock check, and the umbrella path keeps its test through the parameter. One sentence about the rows overstates (finding 1).
3. Low 3, the procedure: fixed; 20 commands, re-derived.
4. Low 4, the notice tables and the patch's files: fixed; the four moved rows match the lock.
5. Low 5, the count: fixed, 21.
6. Low 6, the password workbook: fixed by dropping the clause; `test_password_errors` covers `PasswordError` (READ, round 1).
7. Low 7, write-ins: all four fixed; no "Decision 3's A" and no speed claim are left.

### Findings, most severe first
1. **Low: one rewritten row is not seen failing first** (Decision 9's rules paragraph). It says the two rewritten rows "pass on today's `scan.py` only once the parameter exists". That holds for `test_the_umbrella_holds_no_version_above_the_packages_unless_named`. It does not hold for `test_a_raised_entry_a_packages_lock_caught_up_with_is_refused`. That row calls `raised_table_errors`, which already takes `umbrella=`, so it passes on today's `scan.py` (EXECUTED, above). Nothing is weakened; it is a rewrite that keeps its coverage, not a new behaviour. Fix: say that the first rewritten row and the new row are seen failing first; the second passes before and after, and keeps its assertions word for word.

No new problem otherwise.

### Verdict
Lands. Both Mediums are fixed and the five Lows are taken. Round 2's Low touches only the specification; the author or the builder takes it, and it needs no further signing.
