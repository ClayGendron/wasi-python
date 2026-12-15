"""Direct execution of unmodified legacy `tests/checks/` parity checks on `wasiverse`.

Runs a cross-section of untouched legacy `tests/checks/` tests (sealed isolation, hostile-guest
read-only grant enforcement, data stack, matplotlib, in-guest `_zip_directory` reader, in-guest
`Py_FinalizeEx` teardown, embedding API, results/figures, sessions, checkpoints, and starting
images) directly against the `wasiverse` Rust engine via `run_legacy_parity.py`.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parent.parent


def test_unmodified_legacy_checks_pass_on_wasiverse() -> None:
    """Execute the curated fast slice of unmodified legacy `tests/checks/` on `wasiverse`."""
    if not (REPO_ROOT / "build" / "artifacts" / "python-snapshot.wasm").is_file():
        pytest.skip("build/artifacts/python-snapshot.wasm not staged")
    proc = subprocess.run(
        [
            sys.executable,
            str(REPO_ROOT / "tests_wasiverse" / "run_legacy_parity.py"),
            "--fast",
            "--fail-on-skip",
            "-q",
            "--tb=short",
        ],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, (
        f"legacy parity suite failed on wasiverse (exit {proc.returncode}):\n"
        f"STDOUT:\n{proc.stdout[-4000:]}\nSTDERR:\n{proc.stderr[-2000:]}"
    )
    assert "passed" in proc.stdout and "failed" not in proc.stdout.splitlines()[-1], proc.stdout
