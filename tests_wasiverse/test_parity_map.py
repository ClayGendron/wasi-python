"""Parity map coverage, public API surface lock, and structural/zero-clock hygiene tests."""

from __future__ import annotations

import ast
import json
import tomllib
from pathlib import Path

import wasiverse
import wasiverse.tools as wv_tools

REPO_ROOT = Path(__file__).resolve().parents[1]
TESTS_DIR = Path(__file__).resolve().parent
PYTHON_PKG_DIR = REPO_ROOT / "python" / "wasiverse"


def _accepted_checks() -> dict[str, object]:
    accepted_path = REPO_ROOT.joinpath("context", "progress", "accepted.json")
    data = json.loads(accepted_path.read_text(encoding="utf-8"))
    checks = data["checks"]
    assert isinstance(checks, dict)
    return checks


def test_parity_map_covers_every_accepted_check_with_closed_categories() -> None:
    parity_data = tomllib.loads((TESTS_DIR / "parity_map.toml").read_text(encoding="utf-8"))
    closed = set(parity_data["meta"]["closed_categories"])
    assert closed == {
        "ported",
        "legacy_runner_internal",
        "upstream_release_tier",
        "build_recipe_only",
    }
    mappings = parity_data["mappings"]
    assert mappings

    for entry in mappings:
        cat = entry["category"]
        assert cat in closed, f"unknown parity category {cat!r}"
        assert entry.get("reason", "").strip(), f"missing reason for {entry['prefix']}"
        if cat == "ported":
            targets = entry.get("targets", [])
            assert targets, f"ported mapping {entry['prefix']} must name target test file(s)"
            for rel in targets:
                assert (REPO_ROOT / rel).is_file(), f"missing ported target file {rel}"

    checks = _accepted_checks()
    assert len(checks) >= 2400

    unmapped: list[str] = []
    for key in sorted(checks):
        matched = [m for m in mappings if key.startswith(m["prefix"])]
        if len(matched) != 1:
            unmapped.append(f"{key} (matched {len(matched)} rules)")
    assert not unmapped, f"unmapped or ambiguously mapped checks: {unmapped[:10]}"


def test_public_api_matches_snapshot() -> None:
    text = (TESTS_DIR / "public_api.txt").read_text(encoding="utf-8")
    lines = [ln.rstrip() for ln in text.splitlines() if ln.strip()]

    section = ""
    exports: list[str] = []
    defaults_map: dict[str, str] = {}
    stats_keys: list[str] = []
    errno_map: dict[str, int] = {}
    tool_symbols: list[str] = []

    for ln in lines:
        if ln in (
            "exports:",
            "defaults:",
            "stats_keys:",
            "errno_members:",
            "module wasiverse.tools",
        ):
            section = ln
            continue
        if ln.startswith("module wasiverse") or ln.startswith("command "):
            section = ""
            continue
        if not ln.startswith("  "):
            continue
        item = ln.strip()
        if section == "exports:":
            exports.append(item)
        elif section == "defaults:":
            k, _, v = item.partition(" = ")
            defaults_map[k] = v
        elif section == "stats_keys:":
            stats_keys.append(item)
        elif section == "errno_members:":
            k, _, v = item.partition(" = ")
            errno_map[k] = int(v)
        elif section == "module wasiverse.tools":
            tool_symbols.append(item.split(" = ")[0])

    assert sorted(wasiverse.__all__) == sorted(exports)
    for name in exports:
        assert hasattr(wasiverse, name), f"wasiverse missing export {name}"

    d = wasiverse.defaults()
    for field_name, raw_val in defaults_map.items():
        actual = getattr(d, field_name)
        assert str(actual) == raw_val, f"Defaults.{field_name}: got {actual!r}, want {raw_val!r}"

    actual_errno = {m.name: int(m.value) for m in wasiverse.Errno}
    assert actual_errno == errno_map

    assert wv_tools.PROTOCOL == 1
    for sym in tool_symbols:
        assert hasattr(wv_tools, sym), f"wasiverse.tools missing {sym}"

    actual_stats = wasiverse.stats()
    assert sorted(actual_stats.keys()) == sorted(stats_keys)


def test_python_package_structure_and_zero_wall_clock_test_rules() -> None:
    """Enforce size/function ceilings, isolated locks, no OS branches, and zero test sleeps."""
    for py_file in sorted(PYTHON_PKG_DIR.glob("*.py")):
        src = py_file.read_text(encoding="utf-8")
        line_count = len(src.splitlines())
        assert line_count <= 1500, f"{py_file.name} has {line_count} lines (> 1500 ceiling)"
        tree = ast.parse(src, filename=str(py_file))
        for node in ast.walk(tree):
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                assert node.end_lineno is not None
                fn_len = node.end_lineno - node.lineno + 1
                assert fn_len <= 80, f"{py_file.name}:{node.lineno} {node.name} is {fn_len} lines"
            if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name):
                if (node.value.id, node.attr) in {
                    ("sys", "platform"),
                    ("os", "name"),
                    ("platform", "system"),
                }:
                    raise AssertionError(
                        f"forbidden OS branch {node.value.id}.{node.attr} in {py_file.name}"
                    )
        if py_file.name != "_process.py":
            for stmt in tree.body:
                if isinstance(stmt, (ast.Assign, ast.AnnAssign)) and stmt.value is not None:
                    for sub in ast.walk(stmt.value):
                        if (
                            isinstance(sub, ast.Call)
                            and isinstance(sub.func, ast.Attribute)
                            and isinstance(sub.func.value, ast.Name)
                            and sub.func.value.id == "threading"
                            and sub.func.attr
                            in {"Lock", "RLock", "Event", "Condition", "Semaphore"}
                        ):
                            msg = f"module-level threading.{sub.func.attr} in {py_file.name}"
                            raise AssertionError(msg)

    # Verify tests_wasiverse never calls time.sleep for wall-clock timing assertions.
    for test_file in sorted(TESTS_DIR.glob("test_*.py")):
        if test_file.name == "test_parity_map.py":
            continue
        src = test_file.read_text(encoding="utf-8")
        assert "time.sleep(" not in src, f"forbidden wall-clock time.sleep in {test_file.name}"
