# wasiverse

The `wasiverse` command runs WebAssembly programs such as Python, jq and ripgrep in a sandbox.
A program not downloaded yet is fetched from the release, checked against its pinned SHA-256 and
kept for every later run.

```sh
cargo install wasiverse
wasiverse run jq -n '[1,2]|add'
```

```text
3
```

`cargo binstall wasiverse` installs the release's prebuilt binary instead of building it.

As a library, the crate gives the engine underneath the command as `wasiverse::core`. Turn off
the default `cli` feature to leave out the command's download client and compiler choice:

```toml
[dependencies]
wasiverse = { version = "0.1", default-features = false, features = ["cranelift"] }
```

- Install on every platform: https://claygendron.github.io/wasi-python/wasiverse/install/
- The command: https://claygendron.github.io/wasi-python/wasiverse/cli/
- Source: https://github.com/ClayGendron/wasi-python

Licensed under the Apache License 2.0.
