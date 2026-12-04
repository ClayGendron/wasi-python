# 205: An uncaught exception is named

## Changelog

### New

- **A run that ends in an uncaught exception says so.** When a C++ exception or another WebAssembly exception escapes every handler in the guest, `trapped` is now `"uncaught exception"`. It was wasmtime's heading, `"error while executing at wasm backtrace:"`, which every trap shares. A session whose turn ends this way has `ended == "uncaught exception"`. [Results and errors](https://claygendron.github.io/wasi-python/reference/results-and-errors/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "205"
new = []
# No check under tests/checks/ is added: the real-guest row (a reused kiwisolver Solver) was
# dropped after two programs ran 20,000 failed constraints cleanly at 256 MiB (the
# specification's landing notes). No fuel or bytes move: the change is a branch taken only
# when a trap without a code is named.
# Unit rows (tallied, not named): test_runner_sweep.py's name-from-a-message row, and
# test_runner_calls.py's two rows through the installed engine, the throw from run and the
# throw inside host_alloc.
units = 3
```
