# Wasiverse

Install with `pip install wasiverse`, `npm install wasiverse` or `cargo install wasiverse`; every route is on [Install](install.md).

Wasiverse runs sandboxed WebAssembly programs through a single Rust engine built on Wasmtime. One runtime serves Rust embedders, Python (`wasiverse`), Node and Bun (`wasiverse`), and a standalone command-line binary (`wasiverse`).

## What is included

- **One host runtime.** `wasiverse-core` executes WebAssembly guests through a resumable step machine backed by `wasiverse-wasi-p1`, a custom WASI preview1 implementation with capability-scoped mounts, virtual filesystems, deterministic clocks and entropy, and strict resource limits.
- **Nine pinned guest programs.** Python 3.15 (with NumPy, pandas, SciPy, and Matplotlib), `awk`, `sed`, `sqlite3`, `rg` (ripgrep), `jq` (jaq), `perl` 5.42, `js` (QuickJS-ng with TypeScript/JSX transpilation and SQLite), and `utils` (16 POSIX command-line utilities).
- **Verified artifact delivery.** Every guest binary and precompiled native cache module (`.cwasm`) is pinned by SHA-256 in the signed release manifest and verified before execution.

## Where to go next

- [Install](install.md) — every install route, the supported platforms, and offline use.
- [CLI reference](cli.md) — catalog inspection, verified downloads, compilation, and one-shot execution.
- [Python API](python.md) — `run`, `run_async`, `run_wasm`, `Session`, `Snapshot`, `download`, grants, mounts, and tools.
- [Node and Bun API](node.md) — native N-API bindings for Node 22+ and Bun 1.2+.
- [Guest catalog](guests.md) — all nine guest programs, versions, licences, and sandbox refusals.
- [Security model](security.md) — import sealing, capability-based filesystem grants, resource limits, and provenance checks.
