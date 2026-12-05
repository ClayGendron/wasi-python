# 214: The pydantic-r carrier moves

## Changelog

### For contributors

- **pydantic's slow suite names its event loop report's new carrier.** A failed event loop's warning lands on whichever test runs when the collector frees it, and the new packages moved it from one deprecated-decorator test to another, so the class names the new one. [Two tiers of tests](https://claygendron.github.io/wasi-python/contributing/release-process/#two-tiers-of-tests)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "214"
changed = ["tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[pydantic-r-no-asyncio-loop]"]
units = 0
[claim.judge]
"tests/upstream/pydantic.toml" = "pydantic-r's no-asyncio-loop names test_config_title_cls in place of test_string_annotation: in the 0.1.7 release pull request's run 47487470930 (job 145580185577, upstream-release-070) the failed loop's report moved to test_config_title_cls (an exception group of unraisable warnings) and test_string_annotation passed; the group's passes stay 8234"
"tests/known_gaps.toml" = "pydantic-r-no-asyncio-loop 2, 77bd930229c2 to 2, 2ab77c7b8d49: the judge's class_findings over the new nodes and run 47487470930's two failures; the accepted digest and the run's red one, b15aa454ce13, were reproduced first"
"context/release-claims/214-the-pydantic-r-carrier-moves.toml" = "214's block: pydantic-r's class, release tier"
```
