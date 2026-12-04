# 207: A cached module is named for its engine

## Changelog

### Fixed

- **A compiled module is never loaded under other engine settings.** The module cache's file names carry a tag of the engine that compiled them. Two runners with different settings sharing a cache keep a file each, instead of replacing each other's, and a setting wasmtime does not check no longer loads code compiled the other way. [How it works](https://claygendron.github.io/wasi-python/explanation/how-it-works/)

### Upgrading

- **The first call after upgrading compiles again.** The cache's new names do not match the files 0.1.6 wrote, so each binary compiles once more, and later calls load it. The old `.cwasm` files are not read again; you may delete them. [Install](https://claygendron.github.io/wasi-python/get-started/install/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "207"
# No check under tests/checks/ is added, retired or moved, and no fuel or bytes change: the
# artifact set is untouched and only the name of a file the runner keeps outside it moves.
# Unit rows (tallied, not named): test_two_engines_keep_their_own_cached_module,
# test_a_runtime_setting_keeps_the_cached_modules_name and the two rows of
# test_a_module_cached_under_other_settings_is_not_loaded are new; the name helpers of the two
# module-cache files now call the runner's own name function, which moves no verdict.
units = 4
```
