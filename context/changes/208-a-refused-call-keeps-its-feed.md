# 208: A refused call keeps its feed, and a non-string `output_keep` is a `TypeError`

## Changelog

### Fixed

- **A refused call no longer uses up its `OutputFeed`.** A `run_async` call or session turn refused for an argument, or because its session was busy, used to spend the feed, so passing it again raised `TypeError`. The feed is now taken only once the call is accepted. [Read output while the guest runs](https://claygendron.github.io/wasi-python/how-to/output-while-it-runs/)
- **A non-string `output_keep` raises `TypeError`, as other wrong types do.** It is still a `ValueError` too, so code that caught that keeps working. A string other than "head" or "tail" raises `ValueError`. [Python API](https://claygendron.github.io/wasi-python/reference/python-api/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "208"
new = []
retired = []
changed = []
passes = []
grows = []
# Unit rows (tallied, not named): test_runner_streaming.py's refused call that keeps its feed
# and its non-string output_keep under run and run_async; test_runner_sessions.py's refused
# turn that keeps its feed, its turn handed a spent feed that gives the session back, and its
# non-string output_keep under both turn methods.
units = 5
[claim.judge]
"tests/unit/test_runner_streaming.py" = "a call refused for its arguments no longer spends its `OutputFeed`, and a non-string `output_keep` is a `TypeError`; the two rows that pinned the old behaviour change with it: the used feed is now one a call ran with, and None and 1 are a TypeError that is also a ValueError"
"tests/checks/test_rules.py" = "LONG_FUNCTIONS: run_async lowered from 196 to its measured 195, the `with` line that claimed the feed before the checks gone"
```
