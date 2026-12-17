<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/wasiverse/assets/wasiverse-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/wasiverse/assets/wasiverse-light.svg">
    <img alt="WASIVERSE" width="538" src="docs/wasiverse/assets/wasiverse.svg">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licence: Apache-2.0" src="https://img.shields.io/badge/licence-Apache--2.0-blue"></a>
  <img alt="Python 3.11 or later" src="https://img.shields.io/badge/python-3.11%2B-3776AB">
</p>

wasiverse runs WebAssembly programs such as Python, jq and ripgrep in a sandbox, from Python, Node, Bun and Rust or with the `wasiverse` command.

## Install

```sh
pip install wasiverse
npm install wasiverse
cargo install wasiverse
```

The npm package needs Node 22 or later. `cargo install` needs Rust 1.97 or later.

On Linux, macOS and Android, one line installs the command alone:

```sh
curl -LsSf https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0/install.sh | sh
```

[Install](https://claygendron.github.io/wasiverse/install/) has every route, Windows's among them.

## The first program

The same program in each world: jq is downloaded once, checked against its pinned SHA-256, and run. A library call never downloads by itself. The command downloads a program the first time it runs it.

### Python

```python
import wasiverse

wasiverse.download("jq")
done = wasiverse.run(["-n", "[1,2]|add"], program="jq")
print(done.stdout.decode(), end="")
```

```text
3
```

### Node and Bun

```js
import { download, runAsync } from "wasiverse";

await download(["jq"]);
const done = await runAsync("jq", ["-n", "[1,2]|add"]);
process.stdout.write(done.stdout);
```

```text
3
```

### Rust

```rust
use wasiverse::{RunOptions, Wasiverse};

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::new()?;
    wv.download(&["jq"])?;
    let done = wv.run("jq", &["-n", "[1,2]|add"], RunOptions::default())?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}
```

```text
3
```

### The command

```sh
cargo install wasiverse
wasiverse run jq -n '[1,2]|add'
```

```text
3
```

## Programs

| Program | What it is | Version |
|---|---|---|
| `python` | CPython with NumPy, pandas, SciPy, scikit-learn, statsmodels and Matplotlib | 3.15.2 |
| `js` | JavaScript and TypeScript on QuickJS-ng, with SQLite | 0.1.0 |
| `perl` | Perl with its core modules and a CSV and JSON bundle | 5.42.3 |
| `jq` | jaq, for JSON, YAML, TOML, XML, CSV and more | 3.2.0 |
| `awk` | POSIX AWK with CSV, from onetrueawk | 20261106 |
| `utils` | 16 POSIX text and file utilities in one binary | 0.1.0 |
| `sqlite3` | The SQLite shell | 3.54.1 |
| `rg` | ripgrep, a fast text search | 16.0.0 |
| `sed` | FreeBSD's sed | 14.2.0 |

## The sandbox

A program sees no host file and no network. It sees only the folders you grant, read-only unless you say otherwise, and it stops at its fuel, memory, time and output limits. [Security model](https://claygendron.github.io/wasiverse/security/) says what is guarded and how.

## Platforms

The command and the npm package are published for each platform below. The Python wheel is published for each but Android. On Android, install with the install script, a release archive, `npm install wasiverse` or `cargo install wasiverse`.

- Linux x86-64 and aarch64, with glibc 2.28 or later or musl 1.2 or later
- macOS x86-64 and aarch64
- Windows x86-64 and aarch64
- Android x86-64 and aarch64

On another platform that Rust and Wasmtime support, `cargo install wasiverse` builds the command from source.

## Documentation

- [The documentation](https://claygendron.github.io/wasiverse/)
- [Security policy](SECURITY.md)
- [Licence](LICENSE): Apache License 2.0
