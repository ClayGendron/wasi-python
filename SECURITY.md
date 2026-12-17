# Security policy

wasiverse is a sandbox: people use it to run programs they do not trust. A way out of the sandbox, or around one of its limits, is a vulnerability.

## Reporting

Please report privately through GitHub: the **Security** tab of this repository, then **Report a vulnerability**. Do not open a public issue for a security problem.

Include what you ran, what happened, and what you expected. A reproducer that uses the `wasiverse` command, or `wasiverse.run` from Python, `run` from Node or `Wasiverse::run` from Rust, is the most useful. A fix is released as soon as it is ready, and the advisory credits you unless you ask otherwise.

## Supported versions

Only the newest release is supported. A fix goes into the next release, and older releases are not patched.

## In scope

- **The sandbox boundary.** A program that reaches a host file outside the folders it was given, the network, a host process, or host memory. The same for any way out through the WASI calls or the host door.
- **The limits.** A program that runs past its deadline, fuel, memory or output cap, or a call that keeps host resources after it ends.
- **The libraries and the command.** Anything a program does that makes a call crash the host process or return another call's result. The same for an argument that silently removes a limit or changes what the program sees.
- **Downloads.** A program file that runs without matching the SHA-256 its release pins, or a download that writes outside the store or the cache.

## Out of scope

- Disk use inside a writable folder you granted, and timing side channels. The [security model](https://claygendron.github.io/wasiverse/security/) says what is guarded.
- A bug in an upstream program or library (CPython, jaq, SQLite, Wasmtime) that does not cross the sandbox boundary. Please report it upstream; we move our pin when a fix ships.
- What an embedder's own host function does with the frames it receives.
