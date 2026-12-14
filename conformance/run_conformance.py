"""Four-host conformance runner proving Rust, Python, Node 22, and Bun 1.2 parity.

Compiles ``conformance/fixtures/*.wat`` into a temporary directory at runtime (zero
tracked ``.wasm`` binaries), runs every case in ``conformance/cases.json`` across
all four hosts, validates expected outputs, and asserts exact byte-for-byte parity
on ``exit_code``, ``stdout_b64``, ``stderr_b64``, ``trapped``, and ``fuel_used``.
"""

from __future__ import annotations

import base64
import json
import os
import subprocess
import tempfile
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
CONFORMANCE_DIR = REPO_ROOT / "conformance"
FIXTURES_DIR = CONFORMANCE_DIR / "fixtures"
CASES_PATH = CONFORMANCE_DIR / "cases.json"


def _run_rust_driver(wasm_dir: Path) -> list[dict[str, Any]]:
    env = dict(os.environ)
    env.setdefault("CARGO_BUILD_JOBS", "2")
    proc = subprocess.run(
        [
            "cargo",
            "run",
            "--quiet",
            "-p",
            "wasiverse-core",
            "--example",
            "conformance_driver",
            "--",
            "--compile-dir",
            str(FIXTURES_DIR),
            "--wasm-dir",
            str(wasm_dir),
            "--cases",
            str(CASES_PATH),
        ],
        cwd=REPO_ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(proc.stdout)


class _MemProvider:
    def __init__(self, files: dict[str, bytes]) -> None:
        self._files = {f"/{k.lstrip('/')}": v for k, v in files.items()}

    def stat(self, path: str) -> Any:
        import wasiverse

        norm = "/" + path.lstrip("/") if path else "/"
        if norm == "/":
            return wasiverse.Stat(kind="directory", size=0)
        if norm in self._files:
            return wasiverse.Stat(kind="file", size=len(self._files[norm]))
        raise FileNotFoundError(norm)

    def list(self, path: str) -> list[str]:
        norm = "/" + path.lstrip("/") if path else "/"
        if norm != "/":
            raise FileNotFoundError(norm)
        return sorted(k.lstrip("/") for k in self._files)

    def read(self, path: str) -> bytes:
        norm = "/" + path.lstrip("/") if path else "/"
        if norm not in self._files:
            raise FileNotFoundError(norm)
        return self._files[norm]


def _run_python_host(wasm_dir: Path, suite: dict[str, Any]) -> list[dict[str, Any]]:
    import wasiverse

    results: list[dict[str, Any]] = []
    for case in suite["cases"]:
        stem = Path(case["fixture"]).stem
        wasm_bytes = (wasm_dir / f"{stem}.wasm").read_bytes()
        door_cfg = case.get("host_door") or {}
        door_enabled = bool(door_cfg.get("enabled", False))
        door_mode = door_cfg.get("mode", "")

        mounts = [
            wasiverse.Mount(
                _MemProvider(
                    {rel: base64.b64decode(b64) for rel, b64 in (m.get("files") or {}).items()}
                ),
                m["guest_path"],
                writable=bool(m.get("writable", False)),
            )
            for m in (case.get("mounts") or [])
        ]

        det = case.get("determinism")
        det_cfg: wasiverse.DeterminismConfig | None = None
        if det:
            det_cfg = wasiverse.DeterminismConfig(
                seed=bytes.fromhex(det["seed_hex"]) if det.get("seed_hex") else None,
                realtime_start_ns=det.get("realtime_start_ns")
                if det.get("virtual_clock")
                else None,
                monotonic_start_ns=det.get("monotonic_start_ns")
                if det.get("virtual_clock")
                else None,
                tick_per_call_ns=int(det.get("tick_per_call_ns", 0)),
            )

        def _host_cb(frame: bytes, mode: str = door_mode) -> bytes:
            if mode == "prefix_pong":
                return b"pong:" + frame
            raise RuntimeError("simulated host fault")

        cancel_ev = None
        if case.get("pre_cancel"):
            import threading

            cancel_ev = threading.Event()
            cancel_ev.set()

        completed = wasiverse.run_wasm(
            wasm_bytes,
            argv=case.get("args") or [case["id"]],
            env=case.get("env") or {},
            stdin=base64.b64decode(case["stdin_b64"]) if case.get("stdin_b64") else b"",
            fuel=case.get("fuel_limit"),
            host=_host_cb if door_enabled else None,
            mounts=mounts,
            determinism=det_cfg,
            cancel=cancel_ev,
        )
        results.append(
            {
                "id": case["id"],
                "exit_code": completed.exit_code,
                "trapped": completed.trapped,
                "stdout_b64": base64.b64encode(completed.stdout).decode("ascii"),
                "stderr_b64": base64.b64encode(completed.stderr).decode("ascii"),
                "fuel_used": completed.fuel_used,
            }
        )
    return results


def _run_js_host(runtime: str, wasm_dir: Path) -> list[dict[str, Any]]:
    proc = subprocess.run(
        [
            runtime,
            str(CONFORMANCE_DIR / "node_driver.mjs"),
            "--wasm-dir",
            str(wasm_dir),
            "--cases",
            str(CASES_PATH),
        ],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(proc.stdout)


def _check_expected(case: dict[str, Any], host: str, row: dict[str, Any]) -> None:
    exp = case["expected"]
    if "exit_code" in exp and row["exit_code"] != exp["exit_code"]:
        raise AssertionError(
            f"{host}/{case['id']}: exit_code {row['exit_code']} != {exp['exit_code']}"
        )
    if "trapped" in exp and row["trapped"] != exp["trapped"]:
        raise AssertionError(
            f"{host}/{case['id']}: trapped {row['trapped']!r} != {exp['trapped']!r}"
        )
    if exp.get("trapped_non_null") and not row["trapped"]:
        raise AssertionError(
            f"{host}/{case['id']}: expected non-null trapped, got {row['trapped']!r}"
        )
    if "stdout_b64" in exp and row["stdout_b64"] != exp["stdout_b64"]:
        raise AssertionError(
            f"{host}/{case['id']}: stdout_b64 {row['stdout_b64']!r} != {exp['stdout_b64']!r}"
        )
    if "stderr_b64" in exp and row["stderr_b64"] != exp["stderr_b64"]:
        raise AssertionError(
            f"{host}/{case['id']}: stderr_b64 {row['stderr_b64']!r} != {exp['stderr_b64']!r}"
        )
    if "fuel_used" in exp and row["fuel_used"] != exp["fuel_used"]:
        raise AssertionError(
            f"{host}/{case['id']}: fuel_used {row['fuel_used']!r} != {exp['fuel_used']!r}"
        )


def main() -> int:
    suite = json.loads(CASES_PATH.read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory(prefix="wasiverse-conformance-") as tmp:
        wasm_dir = Path(tmp)
        by_host = {
            "rust": _run_rust_driver(wasm_dir),
            "python": _run_python_host(wasm_dir, suite),
            "node": _run_js_host("node", wasm_dir),
            "bun": _run_js_host("bun", wasm_dir),
        }

    cases = suite["cases"]
    for idx, case in enumerate(cases):
        baseline = by_host["rust"][idx]
        for host, rows in by_host.items():
            row = rows[idx]
            _check_expected(case, host, row)
            for field in ("id", "exit_code", "trapped", "stdout_b64", "stderr_b64", "fuel_used"):
                if row[field] != baseline[field]:
                    raise AssertionError(
                        f"parity mismatch on {case['id']}.{field}: "
                        f"rust={baseline[field]!r} vs {host}={row[field]!r}"
                    )

    print(
        f"CONFORMANCE PASS: {len(cases)} cases verified identically across "
        "rust, python, node, and bun (including exact fuel_used)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
