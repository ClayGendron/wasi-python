# 210: python-calamine

## Changelog

### New

- **python-calamine is built in.** Read `.xlsx`, `.xlsm`, `.xlsb`, `.xls` and `.ods` with a reader compiled from Rust, from a path in a grant, an open file or bytes, alone or as `pd.read_excel(engine="calamine")`. [Excel, PDF and XML](https://claygendron.github.io/wasi-python/how-to/excel-pdf-xml/)

### Upgrading

- **pandas now warns on `read_excel` of an `.xlsx` with no engine.** With python-calamine present, pandas 3.1.0 raises a `Pandas4Warning` that its default reader will move from openpyxl to calamine. The default has not moved. Pass `engine="openpyxl"` or `engine="calamine"` to choose one and silence it. [Excel, PDF and XML](https://claygendron.github.io/wasi-python/how-to/excel-pdf-xml/#silence-pandas-warning-about-its-default-engine)

### For contributors

- **python-calamine carries one patch, `recipes/patches/python_calamine-0.10.0/0001-the-library-is-also-an-rlib.patch`.** It declares the library an rlib as well as a cdylib, so the one Rust library links it, and changes no code; its upstream pull request is drafted. [Pinned releases and patches](https://claygendron.github.io/wasi-python/explanation/pinned-releases-and-patches/)
- **The Rust lock raises only the advisories' crates now.** python-calamine's lock names portable-atomic and syn at the versions the build had raised them to, so that table is empty; 41 crates join the lock and 17 move to python-calamine's versions. [Pinned releases and patches](https://claygendron.github.io/wasi-python/explanation/pinned-releases-and-patches/)

## Package rows

| python-calamine | 0.10.0 | Built in, compiled from Rust: reads `.xlsx`, `.xlsm`, `.xlsb`, `.xls` and `.ods` from a path, a file or bytes, alone or as pandas' `engine="calamine"`, with native python-calamine's results. It only reads. |

## Claims

```toml
[[claim]]
spec = "210"
new = [
  "tests/checks/test_v1_3_rust.py::test_python_calamine_is_built_in",
  "tests/checks/test_v1_3_rust.py::test_calamine_reads_from_a_grant_a_file_and_bytes",
  "tests/checks/test_v1_3_rust.py::test_calamine_excel_job_matches_native",
  "tests/checks/test_rules.py::test_python_calamine_carries_the_patch_the_owner_chose",
  "tests/checks/test_v1_5_rebuild_from_pins.py::test_source_tree_matches_its_tarball[python-calamine]",
  "tests/upstream/python-calamine.toml",
  "tests/jobs/calamine_excel.py",
]
retired = []
changed = []
passes = ["tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[python-calamine-smoke]"]
grows = ["tests/checks/*"]
growth = "python-calamine, compiled from Rust, is linked into both binaries beside orjson and pydantic-core, with calamine's readers, encoding_rs's tables, zip and zlib-rs, and its package joins the zip; PyO3's chrono conversions join every module's graph, and memchr, indexmap, libc and cfg-if move to python-calamine's versions under pydantic-core and orjson. In run 47387195316, against the acceptance at 06e3052 (before 203's url 2.5.9), python.wasm grew from 109,562,123 to 110,878,485 bytes, the snapshot from 116,408,662 to 117,722,955 and the zip from 73,389,030 to 73,391,429; a plain start's fuel from 138,220,646 to 138,421,882, and the larger module costs every check that loads it a little fuel"
# Unit rows (tallied): the umbrella table is empty; the lock check reads python-calamine's lock
# and refuses a planted calamine 0.38.1; python-calamine is a Rust package row; it carries exactly
# its one patch. Two rows rewritten to pass the old umbrella table as a parameter, with their
# assertions kept; one row gains python-calamine's modules.txt line.
units = 4
[claim.judge]
"tests/harness/scan.py" = "UMBRELLA_RAISED is emptied, since python-calamine's lock names portable-atomic 1.15.0 and syn 2.0.119 and the rule refuses an entry that raises nothing; package_version_errors takes the umbrella and advisory tables as parameters, defaulting to the shipped ones, so the rule's umbrella path is still tested through the parameter; the lock check reads python-calamine's lock too, the fourth of RUST_PACKAGE_LOCKS beside orjson's, pydantic-core's and rpds-py's; python-calamine is a Rust package row and module line, and carries exactly the one patch the owner chose, its entry in CHOSEN_PATCHES beside orjson's and rpds-py's"
"tests/unit/test_scan.py" = "three rows for the emptied table: the two that read the table now pass the old one, {portable-atomic 1.15.0, syn 2.0.119}, as umbrella= and keep every assertion, and one asserts the table is empty; rows for python-calamine's lock, package row, module line and patch; the two rows that name RUST_PACKAGE_LOCKS, rpds-py's and python-calamine's, assert its four packages"
"tests/harness/pins.py" = "python-calamine's sdist is a source tree the tree check reads"
"tests/harness/needs.py" = "python-calamine joins the built source components"
"tests/harness/paths.py" = "python-calamine joins the packages and the licence components"
"tests/harness/upstream.py" = "python-calamine's suite is a test-source family"
"tests/harness/packages.py" = "SMOKE_TOTAL_BOUND rises from 1.58 T to 1.6 T by its rule, the head's test-source smoke groups (1,580.0 G: 1,562.9 G with python-calamine's 17.2 G measured in run 47387195316) plus 17 G, 1,597.0 G, rounded up to 10 G"
"tests/harness/jobs.py" = "the golden job calamine_excel joins the jobs"
"tests/checks/test_v1_3_data_stack.py" = "python-calamine joins the distributions whose metadata the guest must carry at its pin"
"tests/checks/test_rules.py" = "a rule: python-calamine carries the one patch the owner chose"
"tests/checks/test_v1_5_rebuild_from_pins.py" = "the lock check reads every package lock RUST_PACKAGE_LOCKS names, python-calamine's among them"
"tests/upstream/python-calamine.toml" = "python-calamine's whole suite as its smoke group in the normal tier, its fuel measured in run 47387195316, 17.2 G, and its cap the rule's of it"
"tests/upstream/packages.toml" = "python-calamine's suite row"
"tests/release_shards.toml" = "python-calamine's smoke group in upstream-pure-smoke-b on Linux and upstream-windows-pydantic on Windows, since it is compiled Rust"
"tests/lint/budget.toml" = "python-calamine's family cap and test_v1_3_rust's, each twice its largest fuel in run 47387195316: the smoke group's 17.2 G and the calamine golden job's 6.8 G"
```
