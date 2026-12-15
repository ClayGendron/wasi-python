# Guest Catalog

Every guest in the Wasiverse catalog compiles to `wasm32-wasip1` from pinned upstream sources with recorded SHA-256 hashes, explicit third-party licence bundles (`*-notices.zip`), and trap-free refusals for host operations outside the sandbox.

## Catalog programs

| Program | Aliases | Upstream version | Licence | Execution model | Host Door |
|---|---|---|---|---|---|
| `python` | `python3` | CPython 3.15.2 + scientific stack | PSF-2.0 AND permissive-notices (`python-NOTICES.txt` / `python-notices.zip`) | Reactor (snapshot + plain) | Yes |
| `awk` | — | onetrueawk 20261106 | Lucent AND MIT | Command | No |
| `sed` | — | FreeBSD 14.2.0 `sed` | BSD-3-Clause | Command | No |
| `sqlite3` | — | SQLite 3.54.1 | Public-Domain | Command | No |
| `rg` | `ripgrep` | ripgrep 16.0.0 | MIT OR Unlicense | Command | No |
| `jq` | `jaq` | jaq 3.2.0 | MIT | Command | No |
| `perl` | — | Perl 5.42.3 + CPAN XS bundle | Apache-2.0 AND Artistic-1.0-Perl | Command + Reactor | Yes |
| `js` | `node`, `bun`, `qjs` | QuickJS-ng 0.18.0 + OXC 0.162 + SQLite 3.54.1 | MIT AND Apache-2.0 AND Public-Domain | Command | Yes |
| `utils` | 16 utility names | Wasiverse Rust multi-call binary | Apache-2.0 | Command | No |

## Program notes

- **`python`** ships the same snapshot reactor (`python-snapshot.wasm`), plain reactor (`python.wasm`), and standard library archive (`python-stdlib.zip`) verified across upstream test suites, including NumPy, pandas, SciPy, and Matplotlib.
- **`awk`** supports `--csv` and refuses `system()` and pipe redirections cleanly without trapping.
- **`sed`** supports POSIX and extended regex (`-E`), optional GNU-style in-place editing (`-i`, `-i.bak`), and refuses shell execution (`e` and `s///e`) with a clear error message.
- **`sqlite3`** includes FTS5, JSON1, R-Tree, math functions, and `STRICT` tables, honors read-only mounts, and refuses `.shell`, `.system`, and pipe commands.
- **`rg`** searches directories respecting `.gitignore` and `--json` output, and refuses external preprocessor flags (`--pre`, `-z`, `--search-zip`).
- **`jq`** is built on `jaq` with nine input/output formats (JSON, YAML, TOML, XML, CBOR, CSV, TSV, raw, raw0).
- **`perl`** bundles `Cpanel::JSON::XS`, `JSON::MaybeXS`, `Text::CSV_XS`, `Text::CSV`, `Algorithm::Diff`, and `Host::Door`, runs `-ne`, `-pi`, `-lane`, and `-0777` one-liners, and refuses `fork`, `exec`, `system`, backticks, pipe opens, and `%SIG` handlers cleanly.
- **`js`** transpiles TypeScript and JSX via `oxc`, exposes `node:fs`, `node:path`, `node:buffer`, `node:crypto`, `node:zlib`, `node:url`, `node:util`, `node:assert`, `node:events`, `node:querystring`, `node:os`, `bun:sqlite`, `bun:test`, `wasiverse:host`, and `Bun` utilities, and refuses `node:child_process`, `node:net`, `Bun.spawn`, `Bun.serve`, and `fetch`.
- **`utils`** dispatches 16 POSIX file and text utilities (`base64`, `cmp`, `column`, `comm`, `df`, `diff`, `du`, `less`, `ln`, `md5sum`, `paste`, `readlink`, `realpath`, `rev`, `sha256sum`, `yes`) from one small binary.

## Precompiled native modules

Release builds precompile and pin portable `.cwasm` modules for every catalog program across six desktop platforms (`linux-x86_64`, `linux-aarch64`, `macos-x86_64`, `macos-aarch64`, `windows-x86_64`, `windows-aarch64`) inside the published catalog manifest so verified release downloads execute with zero local JIT compilation.
