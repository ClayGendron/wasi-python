# awk (onetrueawk 20261106)

Built for `wasm32-wasip1` from pinned upstream `onetrueawk 20261106` with zero upstream source patches.

## Compatibility notes (`onetrueawk` vs GNU `gawk`)

- Supported: POSIX AWK, UTF-8 string functions, and RFC-4180 `--csv` mode.
- Not supported (GNU `gawk` extensions): `gensub()`, `strftime()`, `systime()`, `asort()`, `asorti()`, `BEGINFILE`/`ENDFILE`, and `--inplace`.
- Sandbox refusals (clean non-trapping error with `ENOSYS`): `system()`, `getline` from command pipes, and `print | "cmd"` (`popen()`/`pclose()`).
