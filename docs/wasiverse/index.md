# wasiverse

wasiverse ships command-line programs such as Python, JavaScript, Perl, jq, and awk compiled to WebAssembly, and runs them in a sandbox for AI agents inside your application's process. A program has no network or file access beyond what you grant, and it stops at the memory, compute, and time limits you set.

Install with `pip install wasiverse`, `npm install wasiverse` or `cargo install wasiverse`; every route is on [Install](install.md).

One Rust engine, built on Wasmtime, runs every program. The Python package, the Node and Bun package, the Rust crate and the command all use it.

## What is included

- **One host runtime.** `wasiverse-core` executes WebAssembly guests through a resumable step machine backed by `wasiverse-wasi-p1`, a custom WASI preview1 implementation with capability-scoped mounts, virtual filesystems, deterministic clocks and entropy, and strict resource limits.
- **Nine pinned guest programs.** Python 3.15 (with NumPy, pandas, SciPy, and Matplotlib), `awk`, `sed`, `sqlite3`, `rg` (ripgrep), `jq` (jaq), `perl` 5.42, `js` (QuickJS-ng with TypeScript/JSX transpilation and SQLite), and `utils` (16 POSIX command-line utilities).
- **Verified artifact delivery.** Every guest binary and precompiled native cache module (`.cwasm`) is pinned by SHA-256 in the release manifest built into each package, and verified before execution.

## Rust

The `wasiverse` crate runs catalogue programs from Rust. Add `wasiverse = "0.1"` to `Cargo.toml`.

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

This prints `3`. `download` fetches a program and checks it against its pinned SHA-256. `run` never downloads; a program not yet downloaded returns `Error::NotInstalled`, which names `wasiverse download <program>`. `run_wasm` runs a module you supply, `catalog()` lists the programs, and `manual(name)` returns a program's manual. `RunOptions` holds the environment, stdin, grants, working directory and limits. The engine underneath is `wasiverse::core`. A program the command, Python or Node downloaded is found here with no request.

## Where to go next

- [Install](install.md) — every install route, the supported platforms, and offline use.
- [CLI reference](cli.md) — catalog inspection, verified downloads, compilation, and one-shot execution.
- [Python API](python.md) — `run`, `run_async`, `run_wasm`, `Session`, `Snapshot`, `download`, grants, mounts, and tools.
- [Node and Bun API](node.md) — native N-API bindings for Node 22+ and Bun 1.2+.
- [Guest catalog](guests.md) — all nine guest programs, versions, licences, and sandbox refusals.
- [Security model](security.md) — import sealing, capability-based filesystem grants, resource limits, and provenance checks.
- [Tool protocol](tool-protocol.md) — the wire format through which a Python program calls the host's tools.
