# What counting fuel on every call costs

- **Status:** executed (unmetered vs metered complete, 2026-12-13; `wasiverse-core` `fuel_async_yield_interval` slice sweep complete, 2026-12-14).
- **Owner:** Clay Gendron
- **Researcher:** an agent (Antigravity)
- **Blocks:** the first compiled module the wasiverse release ships, and the fuel row of the core's first specification ([the plan](2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md), R8 and milestone W1).
- **Stands on:** the owner's ruling of 2026-12-13 that every call counts fuel and each program has one compiled module ([decisions.md](../decisions.md)); [the scope of 0.2.0](2026-11-17-the-scope-of-0-2-0.md), which measured the metered module's compile and size but not its speed against the unmetered one on wasmtime 51.
- **Evidence:** `2026-12-13-what-counting-fuel-on-every-call-costs/bench_fuel.py` and `2026-12-13-what-counting-fuel-on-every-call-costs/output.json`.
- **Machine:** Linux x86_64, 2 vCPU, 7.8 GiB RAM, Python 3.12.16, `wasmtime` 51.0.0, pinned `wasi-python` 0.1.8 `python-snapshot.wasm` (118,592,564 bytes, `sha256` verified via release tarball `643b8c25f532ddfdeb078aba2f23082a8d26847ec0f0852e14e8188296f3a332`). Compare wall-clock times only within this memo.

Labels: **EXECUTED**, run here with the command and output recorded beside this memo; **READ**, read from a cited document; **INFERRED**, derived from the executed figures.

## The short version

1. Compiling the 0.1.8 `python-snapshot.wasm` with `consume_fuel = True` makes the `.cwasm` file **1.194×** larger (`385.9 MB` vs `323.2 MB`), takes **1.455×** longer to compile on 2 vCPUs (`151.0 s` vs `103.8 s`), and raises peak compile RSS by **1.199×** (`2.99 GiB` vs `2.50 GiB`) (**EXECUTED**).
2. Warm runtime overhead across the four reference jobs is **4.6% to 14.7%** (`1.046×` empty call, `1.053×` numpy sum, `1.139×` pandas groupby, `1.147×` scikit-learn Ridge fit) (**EXECUTED**).
3. The owner's ruling (always metered, one compiled module, `fuel_limit = None` default) stands; this overhead is modest and removes the two-engine, two-`.cwasm` duplication of `wasi-python` (**INFERRED**).

## The experiment

Command (**EXECUTED**):

```bash
uv run python context/research/2026-12-13-what-counting-fuel-on-every-call-costs/bench_fuel.py > context/research/2026-12-13-what-counting-fuel-on-every-call-costs/output.json
```

Each mode ran in an isolated Python subprocess with an empty guarded cache (`build/bench-cache`, mode `0700`), compiling `python-snapshot.wasm` once on the cold call and measuring peak RSS via `resource.getrusage(RUSAGE_SELF).ru_maxrss` and `.cwasm` size on disk. Each of the four jobs then ran 1 warmup call followed by 3 timed calls, reporting the median wall time and the exact `fuel_used` counter on the metered engine.

## Results (EXECUTED)

### Compile cost and compiled module size

| Mode | `.cwasm` size (bytes) | Size ratio | Cold compile + first call (s) | Peak RSS (KiB) |
|---|---:|---:|---:|---:|
| Unmetered (`consume_fuel = False`) | 323,221,280 (308.2 MiB) | 1.000× | 103.805 | 2,618,704 (2.50 GiB) |
| Metered (`consume_fuel = True`) | 385,877,200 (368.0 MiB) | 1.194× | 151.006 | 3,138,884 (2.99 GiB) |

### Warm job runtimes

| Job | Unmetered median (s) | Metered median (s) | Ratio (metered / unmetered) | Metered `fuel_used` |
|---|---:|---:|---:|---:|
| `empty_call` (`-c pass`) | 0.0325 | 0.0340 | 1.046× | 37,813,178 |
| `numpy_sum` (1,000,000 `float64`) | 0.4677 | 0.4923 | 1.053× | 833,970,677 |
| `pandas_groupby` (100,000 rows, 100 groups) | 2.3022 | 2.6214 | 1.139× | 4,829,792,250 |
| `sklearn_fit` (`Ridge` on 2,000×30) | 7.2097 | 8.2667 | 1.147× | 15,330,735,196 |

### Step-machine `fuel_slice` sweep (`wasiverse-core`, 2026-12-14)

EXECUTED with `CARGO_BUILD_JOBS=2 cargo test -p wasiverse-core --release --test python_snapshot_e2e fuel_slice_sweep_measurement -- --ignored --nocapture` against pinned v0.1.8 `python-snapshot.wasm` (portable `.cwasm` cached on disk, `import numpy as np; print(int(np.arange(100000, dtype=np.int64).sum()))`, median of 3 warm runs per slice):

| `fuel_slice` | Median (ms) | Fiber yields | `fuel_used` | Overhead vs `100_000_000` |
|---:|---:|---:|---:|---:|
| 100,000 | 301.87 | 8,067 | 810,766,150 | +4.47% |
| 1,000,000 | 293.54 | 810 | 810,766,150 | +1.59% |
| 10,000,000 | 296.31 | 81 | 810,766,150 | +2.54% |
| 100,000,000 | 288.96 | 8 | 810,766,150 | baseline |

## Where it stopped

Both the `wasmtime` 51.0.0 metered-versus-unmetered pass and the `wasiverse-core` fiber `fuel_slice` sweep are executed. `fuel_used` is invariant across all four slice sizes (`810,766,150`), and the default `fuel_slice = 10_000_000` yields every ~3.6 ms with 2.54% median overhead over `100_000_000`.

## One line

Counting fuel on every call adds 19.4% to the compiled `python-snapshot.wasm` `.cwasm` size and 4.6% to 14.7% to warm execution time, while `wasiverse-core`'s default `fuel_slice = 10_000_000` adds 2.54% over `100_000_000` with invariant instruction accounting.
