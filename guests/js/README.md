# js (QuickJS-ng 0.18.0 + OXC + SQLite 3.54.1)

Built for `wasm32-wasip1` (`exec_model = "command"`, `supports_snapshots = false`) from pinned QuickJS-ng `v0.18.0`, SQLite `3.54.1` (`unix-none`), and Rust OXC (`oxc_parser`, `oxc_semantic`, `oxc_transformer`, `oxc_codegen`), `flate2`, `toml`, `yaml-rust2`, `sha2`, `md-5`, and `hmac`.

## Identity and `argv[0]` dispatch

- Aliases: `bun`, `node`, `js`, `qjs`.
- `--version` / `-v` always reports honest sandbox identity: `wasiverse-js 0.1.0 (QuickJS-ng 0.18.0 + OXC; sandboxed <alias> compatibility)`.
- Supported forms: `bun run <file>`, `bun -e`/`-p <code>`, `bun test [files...]`, `node -e`/`-p <code>`, `node <file>`, `js`/`qjs` file or stdin execution.

## Sandbox refusals (clean catchable JS errors, zero traps)

- Refused modules: `node:child_process`, `node:net`, `node:http`, `node:https`, `node:dgram`, `node:tls`, `node:dns`, `node:worker_threads`, `node:cluster`.
- Refused APIs: `Bun.spawn`, `Bun.spawnSync`, `Bun.serve`, `Bun.$`, and `fetch`.

## Compatibility notes

- `Bun.hash(data)` computes a deterministic 64-bit FNV-1a digest (`BigInt`) rather than native Bun's Wyhash.
- JSX transpiles with OXC's classic runtime (`React.createElement`) so standalone `.tsx`/`.jsx` scripts run without an external `react/jsx-runtime` package.
