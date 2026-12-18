# Wasiverse CLI

Install with `pip install wasiverse`, `npm install wasiverse` or `cargo install wasiverse`; every route is on [Install](install.md).

The `wasiverse` executable is a standalone native binary that inspects the guest catalog, downloads SHA-256-verified guest programs, precompiles native modules, verifies local stores, and executes guests inside the sandbox. The Linux binaries need glibc 2.28 or later; the `-musl` binaries need no glibc.

`wasiverse --help` and `wasiverse <subcommand> --help` print help on standard output. A usage error prints it on standard error and exits 2. `wasiverse --version` prints the version, the build target and the catalogue release.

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

### `wasiverse packages`

Lists the packages a program carries, one per line with its version and the names it imports as. Only `python` (or its alias `python3`) has a package listing today, read from its standard library zip. Any other catalogue name exits 2 with one line that says so, and an unknown name lists every name. With no program named, the command prints its usage on standard error and exits 2. Pass `--json` for machine-readable output.

```bash
wasiverse packages python
wasiverse packages python --json
```

### `wasiverse download`

Downloads one or more guest programs from the pinned release and verifies every file's SHA-256 digest before placing it in the local artifact store. When a portable precompiled module (`.cwasm`) matches the current platform and engine compatibility hash, it is verified and placed into the private cache directory automatically.

```bash
wasiverse download python jq rg
wasiverse download --all
wasiverse download --dir /path/to/store --cache-dir /path/to/cache --json awk
wasiverse download --from ./release-files jq
```

With no program named, it lists the catalogue on standard error and exits 2. `--from <folder>` reads the release's files from a folder and opens no connection. `$WASIVERSE_BASE_URL` names a mirror, `https://` or `http://` on a loopback address.

Repeated downloads against an already verified store make zero network requests. Pass `--compile` to compile any downloaded `.wasm` locally into the cache when no precompiled module is published for your target.

### `wasiverse run`

Runs a verified catalog program or an explicit module (`--wasm <path>`) with no ambient host access. The first word that is not an option names the program; every word after it goes to the program. Options for `wasiverse` itself come before the program's name.

```bash
wasiverse run jq -c '.a + 1' <<< '{"a": 41}'
wasiverse run --grant ./data:/data python -c 'import os; print(os.listdir("/data"))'
wasiverse run --grant-rw ./work:/work sed -i 's/foo/bar/g' /work/notes.txt
```

A program that is not downloaded is fetched first, with one line on standard error before the first request and one once its files are verified. `--no-download`, or `WASIVERSE_NO_DOWNLOAD=1`, turns this off; a missing program then exits 3. Standard input is read only when it is a pipe or a file. When writing the program's output fails, the command says so and exits 1; a closed pipe ends it quietly with status 1.

Key flags:

- `<program>`, `--program <name>` or `--wasm <path>` — selects a catalog program (or alias) from the local store, or an arbitrary `.wasm` module executed in memory. With `--program` or `--wasm`, every word that is not an option goes to the program.
- `--no-download` — runs only a program already downloaded.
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
