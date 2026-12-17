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

## The working directory

A call's `cwd` reaches the guest as `PWD`. Every catalogue program enters that folder before anything else, with one file call, a `stat` of the folder; `/` costs none. A folder it cannot enter ends the run with exit status 125 and the line `wasiverse: cannot enter working directory <path>: <reason>`. No program loads code from that folder as it starts.

A module run with `run_wasm` gets `PWD` and nothing more. It starts in that folder only if it reads `PWD` and changes to it itself, as the catalogue's programs do.

## Files beside a program

A program loads the files beside it by its own language's rule, through any grant or mount. Wasiverse adds no search path, so the same program runs the same way on another machine. Each row is the line a program at `/work/main` writes to load `helper` from the same folder.

| Program | The line in the program | It loads |
|---|---|---|
| `python`, with `local_imports=True` | `import helper` | `/work/helper.py` |
| `node`, `bun` | `import { f } from "./helper.mjs";` | `/work/helper.mjs` |
| `node`, `bun` (CommonJS) | `const h = require("./helper.cjs");` | `/work/helper.cjs` |
| `bun` (TypeScript) | `import { f } from "./helper";` | `/work/helper.ts` |
| `perl` | `use FindBin; use lib $FindBin::Bin; use Helper;` | `/work/Helper.pm` |
| `jq -f` | `import "helper" as h {search: "./"};` | `/work/helper.jq` |

In JavaScript, a name that begins with `./`, `../` or `/`, or is `.` or `..` alone, is a path. It resolves from the file that holds it; code given with `-e` resolves from the working directory. A name with no extension tries `.ts`, `.tsx`, `.js`, `.mjs`, `.cjs` and `.json`, then `index.ts` and `index.js` in a folder of that name. A name that ends in `/`, and `.` or `..` alone, tries only the folder's index files. A name that matches two of these files is refused; name the file with its extension. A `.js` name does not load a `.ts` file. Any other name that is not a built-in module is refused with `Cannot find module`; there is no `node_modules` lookup. An imported `.json` file is parsed as data, with or without `with { type: "json" }`; a leading byte-order mark is dropped first.

In Perl, `-I <folder>`, `PERL5LIB` and `use lib` with a path name a folder. `-I.`, `use lib '.'`, `require "./x.pl"` and `do "./x.pl"` mean the working directory, so they need `cwd`. Perl never loads a `.pmc` file in place of a module's `.pm` source.

In jq, the `search` key resolves from the file that holds the import, or from the working directory in a filter given on the command line. `-L <folder>` adds a folder that every import searches after its `search` key. A path such as `"./helper"` with no `search` key is looked for in those folders, not beside the file. With no `-L`, jq also looks in `$HOME/.jq`, or, with no `HOME`, in a folder named `~/.jq` under the working directory; pass `-L` or the `search` key.

## Manuals

Every catalogue name has a manual: what that name does in the sandbox, the options this build accepts, how it differs from the native tool, its exit status and examples. Read one with `wasiverse manual <name>` or `wasiverse.manual(name)`. Names that behave alike share a text, so 31 names have 27 manuals.

A manual has seven sections in this order: `NAME`, `SYNOPSIS`, `DESCRIPTION`, `OPTIONS`, `DIFFERENCES`, `EXIT STATUS` and `EXAMPLES`. It is at most 8,192 bytes.

Each example is run in the project's checks. It reads files from a fixed read-only folder at `/examples`, with deterministic settings and no `cwd`, so it starts at `/`. It is laid out like this:

```
    $ printf 'hello\n' | rev
    olleh
    [exit 0]
```

The `$` line is a shell command. A leading `printf '...' |` gives the standard input. The lines after it are the exact standard output. The bracket line is the exit status. A program that writes without end, such as `yes`, ends with `[stopped after N bytes]` instead: its output is compared up to N bytes and the run is then stopped.

## Precompiled native modules

Release builds precompile and pin portable `.cwasm` modules for every catalog program across six desktop platforms (`linux-x86_64`, `linux-aarch64`, `macos-x86_64`, `macos-aarch64`, `windows-x86_64`, `windows-aarch64`) inside the published catalog manifest so verified release downloads execute with zero local JIT compilation.
