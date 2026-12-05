# 212: segno, python-barcode, icalendar and holidays (icalendar)

## Changelog

### New

- **iCalendar files with icalendar.** icalendar 7.3.2 is in the zip. It reads and writes `.ics` calendars with their events, to-dos, alarms and time zones, and reads a Windows time zone name as its IANA zone. [Packages](https://claygendron.github.io/wasi-python/reference/packages/)

### Upgrading

- **Your own icalendar is no longer reached.** The runtime now carries `icalendar`, and its own modules come first, so one shipped through `import_path=` is not imported. Remove yours, or name your module apart. [The import path](https://claygendron.github.io/wasi-python/reference/guest-filesystem/#the-import-path)

### For contributors

- **icalendar's own tests run in the sandbox.** Its suite runs in the guest from its sdist: a smoke group in every merge's run, and the rest in the release tier, with seven reasoned classes. [Adding a package](https://claygendron.github.io/wasi-python/contributing/adding-a-package/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "212"
new = [
  "tests/checks/test_v1_3_default_profile.py::test_calendars_job_matches_native",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[icalendar-smoke]",
]
grows = ["tests/checks/*"]
growth = "icalendar 7.3.2 joins the zip without its tests, 87 members (about 393 kB deflated by the specification's scratch packing), so every start reads a longer directory and the MANIFEST and notices grow; not measured on a built set here: the pull request's own run records every figure"
[claim.judge]
"tests/upstream/icalendar.toml" = "icalendar's own suite from its sdist: src/icalendar/tests staged alone and joined to the package's path, funding.json staged for the test that reads it; 25 test files as the smoke group and the rest in the release tier; seven release classes: examples-beside-the-package (52), examples-beside-the-package-error (3), sdist-lacks-data (2), no-threads (1), dateutil-bundled-zones (1), module-named-by-its-stage (1) and docs-not-staged (2); the smoke group's measured fuel 62.24 G, the pull request's first run's (run 47405860286, linux; 63.74 G before), and the release group's 571.13 G from a plain-binary session on a set built with the package, provisional until a release-shape run, each cap the rule's"
"tests/upstream/icalendar.ini" = "icalendar's own pytest options from its pyproject.toml: its fuzzing folder is not collected and deprecation warnings are ignored"
"tests/upstream/expected/icalendar-r/examples-beside-the-package.txt" = "the tests that call Component.example(), which reads .ics files beside the package in the zip, found in a plain-binary session of the release group's files on a set built with the package"
"tests/upstream/expected/icalendar-r/examples-beside-the-package-error.txt" = "test_issue_756's three tests, whose fixture reads an example beside the package"
"tests/upstream/expected/icalendar-r/sdist-lacks-data.txt" = "the two tests that run generate_windows_to_olson_mapping.py, which the sdist does not carry"
"tests/upstream/expected/icalendar-r/no-threads.txt" = "test_zoneinfo_thread_safe_initialization, which starts threads"
"tests/upstream/expected/icalendar-r/dateutil-bundled-zones.txt" = "the Arctic/Longyearbyen case, whose zone dateutil's bundled tarball names Atlantic/Jan_Mayen"
"tests/upstream/expected/icalendar-r/module-named-by-its-stage.txt" = "test_this_module_is_among_them, whose module pytest names tests.test_with_doctest in the stage"
"tests/upstream/expected/icalendar-r/docs-not-staged.txt" = "test_files_is_included's two cases, README.rst and index.rst, which are not staged"
"tests/known_gaps.toml" = "icalendar-r's seven classes, each computed with scan.digest from its list file: examples-beside-the-package 52 finding(s), digest 04c8ce0e9164; examples-beside-the-package-error 3, 900dfba44c51; sdist-lacks-data 2, 28c5e9a12892; no-threads 1, 409f5226f3a7; dateutil-bundled-zones 1, 3b2eac5e0904; module-named-by-its-stage 1, e4edda9a19d6; docs-not-staged 2, 2e0897375dfc"
"tests/upstream/packages.toml" = "icalendar names its suite"
"tests/release_shards.toml" = "icalendar's smoke group joins upstream-pure-smoke-c, which measures 158.9 G with the four families' groups; its release group is upstream-release-073, after jsonschema's 071 and segno's 072, its minutes estimated from its fuel at upstream-release-070's rate"
"tests/harness/packages.py" = "SMOKE_TOTAL_BOUND rises with icalendar's smoke group by 191's rule; with the four families' smoke groups measured in run 47405860286 the head's test-source smoke groups sum to 1,562.9 G, icalendar's 62.2 G of it, plus 17 G, rounded up to 10 G: 1.58 T"
"tests/unit/test_pure_suites.py" = "the smoke total's row moves with the bound: fourteen groups of 120 G, 1,680 G, are past it (printed as 1.6 T), thirteen, 1,560 G, are not"
"tests/harness/upstream.py" = "icalendar joins PURE_SUITES"
"tests/harness/pins.py" = "icalendar's sdist is a test source"
"tests/lint/budget.toml" = "icalendar's cap, twice its smoke group's fuel measured in run 47405860286"
"tests/checks/test_v1_3_data_stack.py" = "DISTRIBUTIONS gains icalendar, in name order"
"tests/harness/jobs.py" = "the calendars job joins JOBS"
"context/release-claims/212-icalendar.toml" = "every release group's start reads a longer directory with icalendar in the zip; icalendar's release group, its suite check and its seven class checks are new release-tier checks"
```
