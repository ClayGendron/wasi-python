# 216: plotly-r skips orjson tests

## Changelog

### For contributors

- **plotly's slow suite returns to 2,062 passes after orjson's removal.** Without orjson in the runtime, plotly's 55 orjson-specific tests skip cleanly, returning `plotly-r` from 2,117 to its pre-orjson count of 2,062 passes with zero new failures. [Two tiers of tests](https://claygendron.github.io/wasi-python/contributing/release-process/#two-tiers-of-tests)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "216"
passes = ["tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[plotly-r]"]
fewer = "removing orjson 3.13.0 in 215 caused plotly's 55 orjson-specific tests to skip, returning plotly-r from 2,117 to its exact pre-orjson count of 2,062 passes (0 new failures; run 48877949673, job 150327581019)"
units = 0
[claim.judge]
"context/release-claims/216-plotly-r-skips-orjson.toml" = "216's block: plotly-r pass count returns from 2,117 to 2,062 after removing orjson"
```
