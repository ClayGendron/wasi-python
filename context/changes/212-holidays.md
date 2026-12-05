# 212: segno, python-barcode, icalendar and holidays (holidays)

## Changelog

### New

- **Public holidays with holidays.** holidays 0.109 is in the zip. It lists the public and market holidays of about 250 countries and markets, in their own languages or in one you name. [Packages](https://claygendron.github.io/wasi-python/reference/packages/)

### Upgrading

- **Your own holidays is no longer reached.** The runtime now carries `holidays`, and its own modules come first, so one shipped through `import_path=` is not imported. Remove yours, or name your module apart. [The import path](https://claygendron.github.io/wasi-python/reference/guest-filesystem/#the-import-path)

### For contributors

- **A carried patch lets holidays read its translations from the zip.** `recipes/patches/holidays-0.109/0001-read-translations-through-the-package-loader.patch` reads each language's catalogue through the package's loader when its locale folder is not on disk. Its own suite waits for its release tag's archive to be pinned. [Carrying a patch](https://claygendron.github.io/wasi-python/contributing/carrying-a-patch/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "212"
new = [
  "tests/checks/test_v1_3_default_profile.py::test_public_holidays_job_matches_native",
  "tests/checks/test_v1_3_default_profile.py::test_holidays_reads_its_translations_from_the_zip*",
  "tests/checks/test_v1_5_rebuild_from_pins.py::test_source_tree_matches_its_tarball[holidays]",
]
grows = ["tests/checks/*"]
growth = "holidays 0.109 joins the zip from its sdist with its carried patch, 1,115 members under one top-level folder (2,171,369 B deflated by the specification's scratch packing, 772 of them translation catalogues), so every start reads a longer directory and the MANIFEST and notices grow; not measured on a built set here: the pull request's own run records every figure"
[claim.judge]
"tests/upstream/packages.toml" = "holidays' row is later, closing with the reserved 213: its suite and its localized tests live in its release tag's archive, which could not be fetched and pinned; its golden job and its guest check run it until then"
"tests/harness/jobs.py" = "the public_holidays job joins JOBS, and the oracle drops LANGUAGE, LC_ALL, LC_MESSAGES and LANG from its environment, so holidays' default language is each entity's own on every host, as in the guest"
"tests/harness/pins.py" = "holidays' sdist is a source component, so its carried patch has a tree"
"tests/harness/needs.py" = "holidays joins SOURCE_COMPONENTS, the trees the build unpacks and patches"
"tests/checks/test_v1_3_data_stack.py" = "DISTRIBUTIONS gains holidays, in name order"
"context/release-claims/212-holidays.toml" = "every release group's start reads a longer directory with holidays in the zip"
"tests/checks/test_v1_4_the_end_of_a_call.py" = "TEARDOWN_FUEL's snapshot bound from 36 M to 38 M: the snapshot reads the zip's whole directory when it is built and keeps it past teardown, and teardown still grows by about 370 to 570 fuel an entry (measured on dev's set by adding 1,239 entries to the kept directory: +455,105 once collected, +703,265 when just made); dev's set measures 35.65 M at 12,489 entries, and the four families add 1,239 members, so the pull request's first run measured 36.25 M; the plain binary reads the directory by folder and does not grow"
"tests/upstream/expected/pydantic-smoke/no-asyncio-loop.txt" = "the failed asyncio loop's report lands at the next test the cyclic collector runs during, and with this set's members added to jsonschema's it landed elsewhere (INFERRED: the move was seen in run 47458381148 on the branch rebased onto jsonschema's merge, not isolated; each branch alone reached test_json_schema and test_validate_call_with_pep_695_syntax): test_json_schema_custom_title and test_validators.py's test_annotated_validator_after carry it now, beside the two async tests that fail"
"tests/upstream/pydantic.toml" = "pydantic-smoke's no-asyncio-loop reason names the tests that carry the failed loop's report on this set, test_json_schema_custom_title and test_annotated_validator_after; its match and outcome are unchanged"
"tests/known_gaps.toml" = "pydantic-smoke-no-asyncio-loop's gap matches its moved list: 4 finding(s), digest 17aac56f23e1, measured in run 47458381148 on the branch rebased onto jsonschema's merge"
```
