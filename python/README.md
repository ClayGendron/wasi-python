# wasiverse

wasiverse ships command-line programs such as Python, JavaScript, Perl, jq, and awk compiled to WebAssembly, and runs them in a sandbox for AI agents inside your application's process. A program has no network or file access beyond what you grant, and it stops at the memory, compute, and time limits you set.

## Install

```sh
pip install wasiverse
```

The wheel also puts the `wasiverse` command on your path.

## The First Program

This example downloads Python, checks it against its pinned SHA-256, and runs a program. It sums a year of daily sales by quarter with NumPy and pandas. `run` never downloads. Call `download` first.

```python
import wasiverse

code = """
import numpy as np
import pandas as pd

days = pd.date_range("2026-01-01", periods=365)
sales = pd.Series(np.random.default_rng(7).poisson(40, 365), index=days)
print(sales.resample("QE").sum().to_frame("total"))
"""

wasiverse.download("python")
done = wasiverse.run("python", ["-c", code])
print(done.stdout.decode(), end="")
```

```text
            total
2026-03-31   3632
2026-06-30   3606
2026-09-30   3764
2026-12-31   3651
```

## Learn More

- [The documentation](https://claygendron.github.io/wasiverse/) explains how the sandbox works and what each program can do.
- [Python](https://claygendron.github.io/wasiverse/python/) is the guide to this package, from grants and limits to tools and sessions.
- [Install](https://claygendron.github.io/wasiverse/install/) covers every platform and how to check a download.
- [The source](https://github.com/ClayGendron/wasiverse) is on GitHub.

wasiverse is licensed under the Apache License 2.0. The wheel's `THIRD-PARTY-NOTICES.md` holds the licences of the code compiled into it.
