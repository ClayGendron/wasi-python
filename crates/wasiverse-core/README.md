# wasiverse-core

The engine of wasiverse. It runs WebAssembly programs in a sandbox on Wasmtime as a step machine the host drives. It has grants, mounts, limits, sessions, and snapshots, and a store of pinned programs it can download and verify.

Most programs want the `wasiverse` crate, which carries this one as `wasiverse::core`, or the `wasiverse` command.

- Install on every platform: https://claygendron.github.io/wasiverse/install/
- Source: https://github.com/ClayGendron/wasiverse

Licensed under the Apache License 2.0.
