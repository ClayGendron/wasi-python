# wasiverse

wasiverse ships command-line programs such as Python, JavaScript, Perl, jq, and awk compiled to WebAssembly, and runs them in a sandbox for AI agents inside your application's process. A program has no network or file access beyond what you grant, and it stops at the memory, compute, and time limits you set.

## Install

```sh
npm install wasiverse
```

The package works in Node 22 and later and in Bun 1.2 and later. npm installs one platform package beside it, which holds the native addon and the `wasiverse` command for your machine. No install script runs.

## The First Program

This example downloads Python, checks it against its pinned SHA-256, and runs a program. It sums a year of daily sales by quarter with NumPy and pandas. `runAsync` never downloads. Call `download` first.

```js
import { download, runAsync } from "wasiverse";

const code = `
import numpy as np
import pandas as pd

days = pd.date_range("2026-01-01", periods=365)
sales = pd.Series(np.random.default_rng(7).poisson(40, 365), index=days)
print(sales.resample("QE").sum().to_frame("total"))
`;

await download(["python"]);
const done = await runAsync("python", ["-c", code]);
process.stdout.write(done.stdout);
```

```text
            total
2026-03-31   3632
2026-06-30   3606
2026-09-30   3764
2026-12-31   3651
```

## The Command

The package also installs the `wasiverse` command, which downloads a program the first time it runs it.

```sh
npx wasiverse run jq -n '[1,2]|add'
```

Under Bun, `bunx --bun wasiverse` runs the command without Node.

## Learn More

- [The documentation](https://claygendron.github.io/wasiverse/) explains how the sandbox works and what each program can do.
- [Node and Bun](https://claygendron.github.io/wasiverse/node/) is the guide to this package, from grants and limits to tools and sessions.
- [Install](https://claygendron.github.io/wasiverse/install/) covers every platform and how to check a download.
- [The command](https://claygendron.github.io/wasiverse/cli/) describes `wasiverse` and its options.
- [The source](https://github.com/ClayGendron/wasiverse) is on GitHub.

wasiverse is licensed under the Apache License 2.0.
