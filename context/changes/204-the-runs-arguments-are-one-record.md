# 204: The run family's arguments are one record

## Changelog

### For contributors

- **The runner's entry points hand their argument check one record.** `run`, `run_async` and `Session` now pass every argument to their shared check by name, in one typed record, so a new argument costs one field and no two can trade places. Nothing an embedder sees changes. [Your first change](https://claygendron.github.io/wasi-python/contributing/first-change/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "204"
new = []
retired = []
changed = []
passes = []
grows = []
units = 1
[claim.judge]
"tests/checks/test_rules.py" = "LONG_FUNCTIONS: run_async lowered from 197 to its measured 196; Session.__init__ raised from 187 to 189, since it now names the five record fields it passed positionally or left to the check's defaults (argv, stdin, cancel, on_output, output_keep); the group's comment gives the reason that holds once the record exists, and _open_session, which builds no record, has a comment of its own"
"tests/checks/test_v1_4_public_api.py" = "the argument check is called with the record the harness builds and the defaults read once; the same test still counts one read per entry point; no expectation changes"
"tests/harness/calls.py" = "given(**fields) builds the record an entry point hands its check, with run's own defaults, for the tests that call the check directly"
```
