# wasiverse

wasiverse ships command-line programs such as Python, JavaScript, Perl, jq, and awk compiled to WebAssembly, and runs them in a sandbox for AI agents inside your application's process. A program has no network or file access beyond what you grant, and it stops at the memory, compute, and time limits you set.

## Install

```toml
[dependencies]
wasiverse = "0.1"
```

## The First Program

This example downloads Python, checks it against its pinned SHA-256, and runs a program. It sums a year of daily sales by quarter with NumPy and pandas. `run` never downloads. Call `download` first.

```rust
use wasiverse::{RunOptions, Wasiverse};

const CODE: &str = r#"
import numpy as np
import pandas as pd

days = pd.date_range("2026-01-01", periods=365)
sales = pd.Series(np.random.default_rng(7).poisson(40, 365), index=days)
print(sales.resample("QE").sum().to_frame("total"))
"#;

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::new()?;
    wv.download(&["python"])?;
    let done = wv.run("python", &["-c", CODE], RunOptions::default())?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}
```

```text
            total
2026-03-31   3632
2026-06-30   3606
2026-09-30   3764
2026-12-31   3651
```

## The Command

The crate also builds the `wasiverse` command, which downloads a program the first time it runs it.

```sh
cargo install wasiverse
wasiverse run jq -n '[1,2]|add'
```

```text
3
```

`cargo binstall wasiverse` installs the release's prebuilt command instead of building it.

The default `cli` feature builds the command. A library that leaves it out picks the features it needs. `download` fetches programs, and `cranelift` compiles them.

```toml
[dependencies]
wasiverse = { version = "0.1", default-features = false, features = ["cranelift", "download"] }
```

## Learn More

- [The documentation](https://claygendron.github.io/wasiverse/) explains how the sandbox works and what each program can do.
- [Rust](https://claygendron.github.io/wasiverse/rust/) is the guide to this crate, from grants and limits to tools and sessions.
- [Install](https://claygendron.github.io/wasiverse/install/) covers every platform and how to check a download.
- [The command](https://claygendron.github.io/wasiverse/cli/) describes `wasiverse` and its options.
- [The source](https://github.com/ClayGendron/wasiverse) is on GitHub.

wasiverse is licensed under the Apache License 2.0.
