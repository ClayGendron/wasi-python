# Security Model

Wasiverse treats every guest program and its inputs as untrusted. Isolation is enforced in `wasiverse-core` and `wasiverse-wasi-p1` before and during every call.

## Two-channel import sealing

Before a WebAssembly module is instantiated, `wasiverse-core` validates every import it declares. Only two namespaces are ever linked:

1. `wasi_snapshot_preview1` — the 46 WASI preview1 functions implemented by `wasiverse-wasi-p1`. Socket syscalls (`sock_accept`, `sock_recv`, `sock_send`, `sock_shutdown`) and `proc_raise` always refuse with `ENOSYS` or `ENOTSUP`.
2. `wasiverse_host` — an optional single-function Host Door import (`wasiverse_host::call`, plus legacy alias `host::call`, with signature `(i32, i32, i32, i32) -> i32`), linked only when the caller explicitly enables it and the guest declares it (the guest exports `host_alloc` for response buffer allocation).

Any module importing an unknown namespace or function is refused before instantiation.

## Capability-based filesystem isolation

Guests see no host files by default.

- **Explicit grants.** Host directories are mounted only through `Grant(host_path, guest_path, writable=False)`. Every host directory grant is opened via capability-scoped directory handles (`cap-std`) after walking the path without following symlinks at the granted leaf.
- **No symlink escapes.** Absolute symlink targets (`/...`) are refused with `EPERM` on both in-memory and host directory mounts, and relative paths resolving outside a granted root are rejected. Special files such as FIFOs and device nodes are refused on open.
- **Virtual mounts and rollback.** Writable virtual mounts buffer changes until the call exits cleanly; a trap, cancellation, or fuel exhaustion discards uncommitted writes.
- **No overlapping grants or mounts.** Duplicate or overlapping guest mount paths, and grants targeting the runtime's own artifact directories, are refused before execution starts.

## Imports from stored files

With `local_imports` off, the runtime puts no stored folder on a Python program's import path. The one exception is a script that is itself a folder or a zip, which runs with itself first on the path and is read with its bytecode files, as CPython reads it.

With `local_imports` on, the files beside the program are code, as the program file already is. Every folder outside the import path the call started with, and outside the folders under those entries, is then read from `.py` source alone. That covers the program's folder, its packages, a script that is a folder, and a folder the program adds to `sys.path` itself. A bytecode file in `__pycache__`, or a lone `.pyc`, is never loaded, so the code that runs is the source a reader sees. The standard library, the `import_path` entries and the folders under them are read as before, bytecode included. A zip archive is one stored file and is read as CPython reads it. A module kept only as a `.pyc` outside `import_path` does not import. The guest writes no bytecode.

The sandbox, the limits and the grants are the same with the switch on or off. The switch is how an embedder gets the source-only rule for stored code. Turn it on only where whoever names the program may trust the files in its folder.

## A call's environment

A call's environment is part of its program. `PERL5LIB`, `PERLLIB` and `PERL5OPT` load Perl code, and `HOME` names a folder jq searches for modules. An embedder that forwards a caller's variables forwards these with them.

## Resource limits and deterministic execution

Every call runs under explicit bounds enforced inside Rust:

- **Fuel and deadlines.** Wasmtime instruction fuel stops infinite loops deterministically, and a cooperative ticker enforces `deadline_s` even across sleeps and host calls. Modules carrying a WebAssembly `start` section have fuel armed before instantiation.
- **Memory, output, and descriptors.** Linear memory growth is capped per instance by a strict resource limiter (`memory_bytes`). Captured stdout and stderr are bounded (`output_bytes`, `head` or `tail`), and WASI calls (`max_file_calls`) and open file descriptors (`max_open_files`) are strictly counted.
- **Deterministic replay.** Setting `DeterminismConfig` replaces host entropy and clocks with a seeded ChaCha20 stream, virtual monotonic and wall clocks, sorted directory reads, normalized timestamps, and optional NaN canonicalization.

## Artifact and cache integrity

- **Pinned digests.** Every release asset is pinned by SHA-256 in the embedded `artifacts.toml` manifest and verified before moving into the store.
- **Private `.cwasm` cache.** Precompiled native modules are loaded only from a private, owner-only directory verified not to be a symlink or world-writable path. Untrusted custom manifests cannot write into the default system cache, and arbitrary modules passed to `run_wasm` are compiled strictly into an in-memory cache and never written to disk.
- **Release provenance.** Release workflows verify bit-for-bit reproducibility across Linux x86_64 and aarch64 for guest binaries, run pre-publish download and upstream test gates before creating any public release, attest every artifact via GitHub build provenance, and verify published digests back from PyPI (PEP 740), npm (SLSA provenance and SHA-512 integrity), and crates.io (exact `.crate` SHA-256 matching the GitHub-attested tarball).
