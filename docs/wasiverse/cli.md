# Wasiverse CLI

The `wasiverse` executable is a standalone native binary that inspects the guest catalog, downloads SHA-256-verified guest programs, precompiles native modules, verifies local stores, and executes guests inside the sandbox.

## Subcommands

### `wasiverse catalog`

Lists every guest program in the embedded release manifest, including aliases, execution model, Host Door availability, and supported precompiled platforms. Pass `--json` for machine-readable output.

```bash
wasiverse catalog
wasiverse catalog --json
```

### `wasiverse download`

Downloads one or more guest programs from the pinned release and verifies every file's SHA-256 digest before placing it in the local artifact store. When a portable precompiled module (`.cwasm`) matches the current platform and engine compatibility hash, it is verified and placed into the private cache directory automatically.

```bash
wasiverse download --programs python,jq,rg
wasiverse download --all
wasiverse download --programs awk --dir /path/to/store --cache-dir /path/to/cache --json
```

Repeated downloads against an already verified store make zero network requests. Pass `--compile` to compile any downloaded `.wasm` locally into the cache when no precompiled module is published for your target.

### `wasiverse run`

Runs a verified catalog program (or an explicit `--wasm <path>` module) with no ambient host access.

```bash
wasiverse run jq -- -c '.a + 1' <<< '{"a": 41}'
wasiverse run python --grant ./data:/data:ro -- -c 'import os; print(os.listdir("/data"))'
wasiverse run sed --grant ./work:/work:rw -- -i 's/foo/bar/g' /work/notes.txt
```

Key flags:

- `--grant <host>:<guest>[:ro|:rw]` — grants a host directory read-only (`ro`, default) or read-write (`rw`).
- `--env KEY=VALUE` — sets one guest environment variable.
- `--fuel <n>` — caps WebAssembly instruction fuel.
- `--deadline-ms <ms>` — caps wall-clock execution time.
- `--memory-bytes <bytes>` — caps guest linear memory.
- `--output-bytes <bytes>` and `--output-keep head|tail` — caps combined captured stdout and stderr.
- `--max-file-calls <n>` and `--max-open-files <n>` — caps WASI filesystem calls and simultaneously open descriptors.
- `--seed <64-hex>` and `--virtual-clock` — pins deterministic random bytes and virtual WASI clocks.
- `--json` — writes structured execution metadata (`exit_code`, `trapped`, `fuel_used`, `peak_memory_bytes`, `compiled`, `loaded`) to stdout.

### `wasiverse compile` and `wasiverse verify`

`wasiverse compile` precompiles a verified catalog program into the local cache or cross-compiles a `.wasm` file for a target triple (`--target <triple> --cpu-profile portable --out <path>`). `wasiverse verify` checks every file in the local store against the embedded manifest's SHA-256 digests and fails non-zero on any missing or altered byte.
