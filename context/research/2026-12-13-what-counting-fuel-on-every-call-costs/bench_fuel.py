"""Benchmark consume_fuel=False vs consume_fuel=True on v0.1.8 python-snapshot.wasm."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
ARTIFACTS = REPO / "build" / "artifacts"
SNAPSHOT = ARTIFACTS / "python-snapshot.wasm"
BENCH_CACHE = REPO / "build" / "bench-cache"

JOBS: dict[str, list[str]] = {
    "empty_call": ["-c", "pass"],
    "numpy_sum": [
        "-c",
        "import numpy as np; a = np.arange(1_000_000, dtype=np.float64); print(float(a.sum()))",
    ],
    "pandas_groupby": [
        "-c",
        (
            "import numpy as np, pandas as pd; "
            "n = 100_000; "
            "df = pd.DataFrame({'k': np.arange(n) % 100, 'v': np.arange(n, dtype=np.float64)}); "
            "print(float(df.groupby('k')['v'].sum().sum()))"
        ),
    ],
    "sklearn_fit": [
        "-c",
        (
            "import numpy as np; from sklearn.linear_model import Ridge; "
            "rng = np.random.default_rng(0); "
            "X = rng.standard_normal((2000, 30)); y = X @ np.arange(30) + 0.1; "
            "m = Ridge(alpha=1.0).fit(X, y); print(round(float(m.score(X, y)), 6))"
        ),
    ],
}


def run_mode(metered: bool, cache_dir: Path) -> dict[str, object]:
    """Compile once into cache_dir, record compile metrics and .cwasm size, then time all 4 jobs."""
    env = os.environ.copy()
    env["WASI_PYTHON_ARTIFACTS"] = str(ARTIFACTS)
    env["WASI_PYTHON_CACHE"] = str(cache_dir)
    fuel_arg = "100_000_000_000" if metered else "None"
    code = f"""
import json, resource, statistics, time, wasi_python
from pathlib import Path
from wasi_python import _artifacts, _engines

cache = Path({str(cache_dir)!r})
before_files = set(cache.glob("*.cwasm"))
found = _artifacts.artifacts()

# Measure cold compile + serialize + store into cache
t0 = time.perf_counter()
res0 = wasi_python.run(["-c", "pass"], fuel={fuel_arg}, snapshot=True, deadline_s=180.0)
cold_total_s = time.perf_counter() - t0
assert res0.exit_code == 0, f"cold call failed: {{res0!r}}"
peak_rss_kib = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss

after_files = set(cache.glob("*.cwasm"))
new_files = sorted(after_files - before_files)
cwasm_bytes = new_files[0].stat().st_size if new_files else None
if cwasm_bytes is None:
    # Already cached in a prior run; locate matching flavor
    flavor = "fuel" if {metered!r} else "plain"
    matches = [p for p in after_files if f"-{{flavor}}-" in p.name]
    cwasm_bytes = matches[0].stat().st_size if matches else None

jobs = {JOBS!r}
out = {{}}
for name, argv in jobs.items():
    w = wasi_python.run(argv, fuel={fuel_arg}, snapshot=True, deadline_s=180.0)
    assert w.exit_code == 0, f"warmup {{name}} failed: {{w!r}}"
    times = []
    fuel_used = None
    stdout = ""
    for _ in range(3):
        t_start = time.perf_counter()
        res = wasi_python.run(argv, fuel={fuel_arg}, snapshot=True, deadline_s=180.0)
        dt = time.perf_counter() - t_start
        assert res.exit_code == 0, f"run {{name}} failed: {{res!r}}"
        times.append(round(dt, 4))
        fuel_used = res.fuel_used
        stdout = res.stdout.strip().decode("utf-8", errors="replace")
    out[name] = {{
        "median_s": round(statistics.median(times), 4),
        "runs_s": times,
        "fuel_used": fuel_used,
        "stdout": stdout,
    }}

print(json.dumps({{
    "metered": {metered!r},
    "cold_compile_and_first_call_s": round(cold_total_s, 3),
    "peak_rss_kib": peak_rss_kib,
    "cwasm_bytes": cwasm_bytes,
    "stats": wasi_python.stats(),
    "jobs": out,
}}))
"""
    proc = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        env=env,
    )
    if proc.returncode != 0:
        sys.stderr.write(f"--- metered={metered} FAILED (rc={proc.returncode}) ---\n")
        sys.stderr.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        sys.exit(proc.returncode)
    return json.loads(proc.stdout.strip())


def main() -> None:
    BENCH_CACHE.mkdir(parents=True, exist_ok=True)
    os.chmod(BENCH_CACHE, 0o700)
    # Remove old files so cold compile is genuinely measured each run
    for p in BENCH_CACHE.glob("*.cwasm"):
        p.unlink()

    unmetered = run_mode(False, BENCH_CACHE)
    metered = run_mode(True, BENCH_CACHE)

    ratios = {}
    for name in JOBS:
        u = unmetered["jobs"][name]["median_s"]
        m = metered["jobs"][name]["median_s"]
        ratios[name] = round(m / u, 3) if u else None

    u_bytes = unmetered["cwasm_bytes"]
    m_bytes = metered["cwasm_bytes"]
    size_ratio = round(m_bytes / u_bytes, 3) if (u_bytes and m_bytes) else None

    result = {
        "snapshot_bytes": SNAPSHOT.stat().st_size,
        "unmetered": unmetered,
        "metered": metered,
        "cwasm_size_ratio": size_ratio,
        "runtime_ratios_metered_over_unmetered": ratios,
    }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
