# jq (jaq 3.2.0)

Built for `wasm32-wasip1` from pinned upstream `jaq v3.2.0` with one minimal WASI patch (`guests/jq/patches/0001-wasi-skip-dirs-repl-history.patch`) that target-gates the unused `dirs` REPL-history crate out of `target_os = "wasi"` builds so transitive `MPL-2.0` `option-ext` is never compiled into `jq.wasm`.

## Compatibility notes (`jaq` vs C `jq`)

- Supported input/output formats (`--from` / `--to`): `json`, `yaml`, `toml`, `xml`, `csv`, `tsv`, `cbor`, `raw`, and `raw0`.
- Key differences vs C `jq`: `jaq` uses Rust arbitrary-precision integers cleanly where applicable, has stricter module/regex semantics (`regex` crate syntax rather than Oniguruma), and omits interactive REPL history and C-specific debug filters.
