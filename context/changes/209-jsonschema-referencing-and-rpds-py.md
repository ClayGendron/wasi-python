# 209: jsonschema, referencing and rpds-py

## Changelog

### New

- **jsonschema is built in.** jsonschema 4.26.0 with referencing, and rpds-py's persistent maps compiled from Rust: `import jsonschema` validates a document against a schema of any draft, with native jsonschema's results. A `FormatChecker` checks email and IP addresses, dates, regular expressions and UUIDs; a remote `$ref` needs a network the guest lacks. [Packages](https://claygendron.github.io/wasi-python/reference/packages/)

### For contributors

- **rpds-py carries two build patches.** `recipes/patches/rpds_py-2026.9.1/0001-the-library-is-also-an-rlib.patch` lets the umbrella library link it, and `recipes/patches/rpds_py-2026.9.1/0002-pyo3-0-30.patch` moves it to the PyO3 every Rust module shares; neither changes code, and each goes once upstream releases its fix. [Pinned releases and patches](https://claygendron.github.io/wasi-python/explanation/pinned-releases-and-patches/)
- **jsonschema's own tests run in the sandbox.** The suites of rpds-py, referencing, jsonschema-specifications and jsonschema run in the guest from their sdists, rpds-py's on Windows too, and pydantic's suite checks its schemas with the jsonschema the set ships. [Adding a package](https://claygendron.github.io/wasi-python/contributing/adding-a-package/)

## Package rows

| rpds-py | 2026.9.1 | Built in, compiled from Rust: the persistent maps, sets, lists and queues under jsonschema 4.26.0, which the zip carries with referencing and jsonschema-specifications; validation against every draft's schema, with native jsonschema's results. |

## Claims

```toml
[[claim]]
spec = "209"
new = [
  "tests/checks/test_v1_3_rust.py::test_rpds_is_built_in",
  "tests/checks/test_v1_3_rust.py::test_a_panic_in_rpds_is_caught",
  "tests/checks/test_v1_3_rust.py::test_jsonschema_validation_job_matches_native",
  "tests/checks/test_rules.py::test_rpds_py_carries_the_patches_the_owner_chose",
  "tests/checks/test_v1_5_rebuild_from_pins.py::test_the_pinned_jsonschema_wheels_require_what_the_set_pins",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[rpds-py-smoke]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[referencing-smoke]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[jsonschema-specifications-smoke]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[jsonschema-smoke]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[jsonschema-smoke-no-processes]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[jsonschema-smoke-no-threads]",
]
retired = []
changed = []
passes = ["tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[pydantic-smoke]"]
fewer = "pydantic's conftest checks every JSON Schema it builds with jsonschema; it now checks them with the set's jsonschema 4.26.0 over referencing and rpds-py, in place of the test-only jsonschema 4.17.3 with pyrsistent, so a schema 4.26.0's metaschemas judge differently may move a count"
grows = [
  "tests/checks/*",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[pydantic-smoke]",
]
growth = "rpds-py, compiled from Rust, is linked into both binaries beside orjson and pydantic-core, sharing their PyO3 and standard library, and jsonschema, referencing and jsonschema-specifications with its twenty metaschemas join the zip; the larger module and zip cost every check that loads them a little fuel and bytes. pydantic's smoke group checks its schemas with jsonschema 4.26.0, which builds a registry of metaschemas over rpds' maps, in place of 4.17.3. Measured by this pull request's run against dev's accepted set"
units = 5
[claim.judge]
"tests/harness/scan.py" = "the lock rule reads rpds-py's Cargo.lock beside orjson's and pydantic-core's; modules.txt lists rpds.rpds; rpds-py carries exactly its two chosen patches; each requirement of a pinned pure wheel that applies in the guest names a package the set pins at a version it admits"
"tests/harness/pins.py" = "rpds-py's sdist is a source tree, and jsonschema's, referencing's and jsonschema-specifications' sdists are test sources"
"tests/harness/needs.py" = "rpds-py joins the built source components"
"tests/harness/paths.py" = "rpds-py, referencing, jsonschema-specifications and jsonschema join the packages and the licence components"
"tests/harness/jobs.py" = "the golden job jsonschema_validation joins the jobs"
"tests/harness/upstream.py" = "the four families join PURE_SUITES"
"tests/harness/packages.py" = "jsonschema's family may set JSON_SCHEMA_TEST_SUITE, naming its staged copy of the JSON Schema Test Suite; SMOKE_TOTAL_BOUND rises from 1.37 T to 1.45 T by its rule, the head's test-source smoke groups (1,431.5 G, the four new ones 84.7 G as upper estimates) plus 17 G rounded up to 10 G, set again from the first measurement"
"tests/checks/test_rules.py" = "a rule: rpds-py carries the patches the owner chose"
"tests/checks/test_v1_3_data_stack.py" = "the four distributions join the list whose metadata the guest must carry at its pin"
"tests/unit/test_artifact_rules.py" = "the good set's fixture pins and ships the four packages"
"tests/unit/test_pure_suites.py" = "the smoke total's row plants thirteen groups past the raised bound and twelve under it"
"tests/upstream/rpds-py.toml" = "rpds-py's own suite from its sdist, whole, as its smoke group; its fuel an upper estimate by the native-session method until this pull request's run measures it, its cap the rule's"
"tests/upstream/referencing.toml" = "referencing's own suite from its sdist with the referencing suite beside it, whole, as its smoke group; its fuel an upper estimate until this pull request's run measures it, its cap the rule's"
"tests/upstream/jsonschema-specifications.toml" = "jsonschema-specifications' own suite from its sdist, whole, as its smoke group; its fuel an upper estimate until this pull request's run measures it, its cap the rule's"
"tests/upstream/jsonschema.toml" = "jsonschema's own suite from its sdist with the JSON Schema Test Suite staged and named by JSON_SCHEMA_TEST_SUITE: seven files as its smoke group in the normal tier, the rest (chiefly the test suite) in the release tier, the typing module left out; no-processes and no-threads classes in the smoke group, found natively with stand-ins that refuse a process and a thread; each fuel an upper estimate until a run measures it"
"tests/upstream/pydantic.toml" = "jsonschema 4.17.3 and pyrsistent leave its kit_extra: its conftest's schema check runs on the set's jsonschema 4.26.0"
"tests/upstream/packages.toml" = "rpds-py, referencing, jsonschema-specifications and jsonschema name their suites"
"tests/upstream/kit-extra.txt" = "jsonpath-ng 1.17.0 joins, which jsonschema's test_exceptions.py imports; jsonschema 4.17.3 and pyrsistent leave, since the set ships jsonschema"
"tests/upstream/expected/jsonschema-smoke/no-processes.txt" = "test_cli.py's version and usage-notes runs and test_deprecations.py's test_cli start `python -m jsonschema` in another process, found natively with a stand-in that refuses to start one"
"tests/upstream/expected/jsonschema-smoke/no-threads.txt" = "TestThreading's test validates in a second thread, found natively with a stand-in that refuses to start one"
"tests/known_gaps.toml" = "the two classes' gaps, each computed with scan.digest from its list file: jsonschema-smoke-no-processes 3 finding(s), digest 98c57a99a656; jsonschema-smoke-no-threads 1, d679d3234b08"
"tests/release_shards.toml" = "the four smoke groups join upstream-pure-smoke-b (714.8 G with their upper estimates); rpds-py's also runs on Windows in upstream-windows-pydantic; jsonschema's release group forms upstream-release-071, its minutes estimated at upstream-release-070's rate"
"tests/lint/budget.toml" = "the four families' caps, each twice its smoke group's upper estimate until a run measures it"
"tests/jobs/jsonschema_validation.py" = "a golden job: draft 2020-12 validation, errors, best_match, an ErrorTree, formats, drafts 7 and 4, a referencing registry and rpds' four types"
"tests/jobs/oracle/pyproject.toml" = "the oracle pins rpds-py, referencing, jsonschema-specifications and jsonschema for the golden job's expected file"
"context/release-claims/209-jsonschema-referencing-and-rpds-py.toml" = "209's block: jsonschema-r is a new release-tier group, and pydantic-r's schema check moves to the set's jsonschema"
```
