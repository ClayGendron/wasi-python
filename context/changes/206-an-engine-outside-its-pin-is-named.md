# 206: An engine outside its pin is named

## Changelog

### Upgrading

- **A wasmtime-py outside the pin is named in a warning.** The first call gives one `RuntimeWarning` when the installed wasmtime-py is not 51 or its version cannot be read, as after `pip install --no-deps`. The call runs on, but the pinned engine carries this release's security fixes, the Windows one among them. Install `wasmtime>=51,<52`. [Install](https://claygendron.github.io/wasi-python/get-started/install/#install-without-wasmtime-py)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "206"
new = [
    "tests/checks/test_v1_4_embedding.py::test_a_wasmtime_outside_the_pin_is_named[50.0.1]",
    "tests/checks/test_v1_4_embedding.py::test_a_wasmtime_outside_the_pin_is_named[52.0.0]",
]
# The pin rule reads the range from the new leaf module, the one place it is spelled under src/.
changed = ["tests/checks/test_rules.py::test_the_builds_wasmtime_is_the_runners_line"]
# Unit rows (tallied, not named): the pin's rule, the seam's warning and its order against the
# import error, and the pin loading without wasmtime-py are new; U2 passes the version and
# asserts the error for an engine with no metadata; the runner package's written order and the
# API harness's lists gain the new module. No judge file changed is verdict-bearing.
units = 3
```
