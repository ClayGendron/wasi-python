# Security Model

wasiverse treats every program it runs, and every input to it, as untrusted. A model's code may be wrong, and it may be hostile. This page describes what wasiverse guards, how, and where the guard is enforced. [How It Works](how-it-works.md) explains the ideas underneath.

The guards are enforced in Rust, in wasiverse's engine and its WASI layer, before and during every run. The libraries for Python, Node, and Bun call that same engine.

## Sealed Imports

A WebAssembly program can affect the world only by calling its imports, the functions it declares it needs from outside. Before a program starts, wasiverse reads every import it declares. Only two sets are ever supplied.

1. `wasi_snapshot_preview1`, the 46 WASI preview 1 functions, which wasiverse implements itself. The socket calls (`sock_accept`, `sock_recv`, `sock_send`, and `sock_shutdown`) and `proc_raise` always refuse. They answer `ENOTSUP`, or `EBADF` for a socket call on a descriptor that is not open.
2. `wasiverse_host::call`, one function that carries tool calls and a raw callback's bytes. It is supplied only when the run asks for it and the program declares it. Its signature is `(i32, i32, i32, i32) -> i32`, and the program must export `host_alloc` for wasiverse to write the answer into.

A program that declares any other import is refused before it starts. No program can reach a function wasiverse did not choose to give it.

## Files

A program sees no file of yours unless you grant it.

- **Grants are opened by handle.** A granted folder is opened once, before the run, as a directory handle. Every later path is resolved inside that handle. The walk to the granted folder does not follow a link at its last step.
- **No symbolic link leads out.** A symbolic link with an absolute target is refused, in granted folders and in mounts alike. A relative path that would resolve outside a grant is refused. FIFOs, device nodes, and other special files are refused when opened. A hard link is not a path. It is the file itself, and a grant serves it as part of the folder.
- **Writes to a mount are kept until a clean end.** A writable mount holds a run's changes until the program exits cleanly. A trap, a cancel, or running out of fuel throws the changes away.
- **No shared path, and no writable way around a read-only grant.** Two grants or mounts at the same sandbox path are refused before the run starts. So is a read-only grant whose folder is the folder of a writable grant or inside it, and a writable grant that reaches the store, the folder where wasiverse keeps its programs, or a compiled-module cache. A read-only grant of the store is allowed.

## Imports From Stored Files

With `local_imports` off, wasiverse puts no stored folder on a Python program's import path. The one exception is a script that is itself a folder or a zip. It runs with itself first on the path and is read with its bytecode files, as CPython reads it.

With `local_imports` on, the files beside the program are code, as the program file already is. Every folder outside the import path the run started with, and outside the folders under those entries, is then read from `.py` source alone. That covers the program's folder, its packages, a script that is a folder, and a folder the program adds to `sys.path` itself. A bytecode file in `__pycache__`, or a lone `.pyc`, is never loaded. The code that runs is the source a reader sees. The standard library, the `import_path` entries, and the folders under them are read as before, bytecode included. A zip archive is one stored file and is read as CPython reads it. A module kept only as a `.pyc` outside `import_path` does not import. The program writes no bytecode.

The sandbox, the limits, and the grants are the same with the switch on or off. The switch is how you get the source-only rule for stored code. Turn it on only where whoever names the program may trust the files in its folder.

## A Call's Environment

A run's environment is part of its program. `PERL5LIB`, `PERLLIB`, and `PERL5OPT` load Perl code, and `HOME` names a folder that jq searches for modules. An application that passes a caller's variables to a run passes these with them.

## Limits

Every run has bounds, enforced in Rust.

- **Fuel and deadlines.** Wasmtime counts instructions as fuel and stops a runaway loop at an exact count. A deadline is enforced by interrupting the program, even while it sleeps or waits on a tool. A module with a WebAssembly `start` function has its fuel set before that function runs.
- **Memory, output, and files.** Each program's memory is capped by a limiter that refuses growth past `memory_bytes`. Standard output and standard error are each kept up to `output_bytes`, from the start or from the end. File calls and open files are counted exactly.
- **Repeatable runs.** A determinism setting replaces the random bytes and clocks a program sees with a seeded ChaCha20 stream and virtual clocks. It can also sort folder listings, normalize file times, and make NaN values the same on every processor. A run with the same seed and the same input then behaves the same way.

## Downloads and the Cache

- **Pinned digests.** Every file of every program is pinned by SHA-256 in the catalogue built into each package. A download is checked against its pin before it enters the store.
- **A private cache.** Compiled native modules are loaded only from a private folder that belongs to your user, and wasiverse checks that the folder is not a link and that no one else can write it. On Linux and macOS, no one else may read it either. A folder that fails the check is not used, and each module is compiled in memory. The command prints one warning line that says so. A catalogue file you supply cannot write into the shared system cache. A module you pass to `run_wasm` is compiled in memory and never written to disk.
- **Release provenance.** Each release builds the programs twice, on Linux x86-64 and aarch64, and requires the same bytes from both. It runs the download checks and the programs' own test suites before it publishes anything. Every release file carries a GitHub build attestation. After it publishes, the release reads back PyPI's PEP 740 provenance, npm's SLSA provenance and SHA-512 integrity, and the exact SHA-256 of each crate on crates.io, which must match the attested file.

## In One Line

A program can call only the functions wasiverse supplies, reach only the folders you grant, and use only the resources you allow, and every file it runs was checked against a pinned digest.
