# wasiverse-core

The engine of wasiverse: it runs WebAssembly guests in a sandbox on Wasmtime, as a step machine
the host drives, with grants, mounts, limits, sessions and snapshots, and a store of pinned
programs it can download and verify.

Most programs want the `wasiverse` crate, which carries this one as `wasiverse::core`, or the
`wasiverse` command.

- Install on every platform: https://claygendron.github.io/wasi-python/wasiverse/install/
- Source: https://github.com/ClayGendron/wasi-python

Licensed under the Apache License 2.0.
