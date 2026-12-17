# Wasiverse CLI

The `wasiverse` executable is a standalone native binary that inspects the guest catalog, downloads SHA-256-verified guest programs, precompiles native modules, verifies local stores, and executes guests inside the sandbox. The Linux binaries need glibc 2.28 or later; the `-musl` binaries need no glibc.

## Subcommands

### `wasiverse catalog`

Lists every guest program in the embedded release manifest, including aliases, execution model, Host Door availability, and supported precompiled platforms. Pass `--json` for machine-readable output.

```bash
wasiverse catalog
wasiverse catalog --json
```

### `wasiverse manual`

Prints the manual of a catalogue program or alias. Every name has one, whether or not the program is downloaded. An unknown name lists every name on standard error and exits 2.

```bash
wasiverse manual jq
wasiverse manual sha256sum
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

Runs a verified catalog program (`--program <name>`) or an explicit module (`--wasm <path>`) with no ambient host access.

```bash
wasiverse run --program jq -- -c '.a + 1' <<< '{"a": 41}'
wasiverse run --program python --grant ./data:/data -- -c 'import os; print(os.listdir("/data"))'
wasiverse run --program sed --grant-rw ./work:/work -- -i 's/foo/bar/g' /work/notes.txt
```

Key flags:

- `--program <name>` or `--wasm <path>` — selects a catalog program (or alias) from the local store, or an arbitrary `.wasm` module executed in memory.
- `--grant <host>:<guest>` and `--grant-rw <host>:<guest>` — grants a host directory read-only or read-write at `<guest>`.
- `--cwd <guest_path>` — names the working directory, an absolute guest path a grant serves. The guest gets `PWD` set to it, and a catalogue program reads relative names there.
- `--dir <path>`, `--cache-dir <path>`, `--system-cache`, `--cpu-profile portable|native` — selects the artifact store, private `.cwasm` cache, and CPU profile.
- `--fuel <n>` — caps WebAssembly instruction fuel.
- `--deadline-s <seconds>` — caps wall-clock execution time.
- `--memory-mib <MiB>` — caps guest linear memory (1 to 4096 MiB).
- `--output-bytes <bytes>` and `--max-stdin-bytes <bytes>` — caps combined captured stdout/stderr and piped stdin size.
- `--max-file-calls <n>` and `--max-open-files <n>` — caps WASI filesystem calls and simultaneously open descriptors.
- `--seed <64-hex>` and `--virtual-clock` — pins deterministic random bytes and virtual WASI clocks.
- `--json` — writes structured execution metadata (`program`, `exit_code`, `trapped`, `stdout`, `stderr`, `fuel_used`, `peak_memory_bytes`, and nested `stats.{compiled,loaded,written,snapshots_made,snapshots_restored,sessions_open,tool_threads_running}`) to stdout.

### `wasiverse compile` and `wasiverse verify`

`wasiverse compile` precompiles a verified catalog program into the local cache or cross-compiles a `.wasm` file for a target triple (`--target <triple> --cpu-profile portable --out <path>`). `wasiverse verify` checks every file in the local store against the embedded manifest's SHA-256 digests and fails non-zero on any missing or altered byte.
