# wasiverse

Run WebAssembly programs such as Python, jq and ripgrep in a sandbox, from Rust or with the `wasiverse` command. The program sees only the folders and limits you give it.

```toml
[dependencies]
wasiverse = "0.1"
```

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

A library call never downloads by itself: `download` fetches a program once, checks it against its pinned SHA-256, and keeps it for every later run. `run` of a program not downloaded returns `Error::NotInstalled`. The engine underneath is `wasiverse::core`.

The crate also builds the `wasiverse` command, which downloads a program the first time it runs it:

```sh
cargo install wasiverse
wasiverse run jq -n '[1,2]|add'
```

```text
3
```

`cargo binstall wasiverse` installs the release's prebuilt binary instead of building it.

The default `cli` feature builds the command. A library that leaves it out picks what it needs; `download` fetches programs and `cranelift` compiles them:

```toml
[dependencies]
wasiverse = { version = "0.1", default-features = false, features = ["cranelift", "download"] }
```

- Install on every platform: https://claygendron.github.io/wasi-python/wasiverse/install/
- From Rust and the command: https://claygendron.github.io/wasi-python/wasiverse/
- The command: https://claygendron.github.io/wasi-python/wasiverse/cli/
- Source: https://github.com/ClayGendron/wasi-python

Licensed under the Apache License 2.0.
