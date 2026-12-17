"""The conformance suite's catalogue-program cases never report a pass over nothing, and where CI
requires them, a Python set not staged or an absent surface fails the run, naming it."""

from __future__ import annotations

import importlib.util
from pathlib import Path
from types import ModuleType

import pytest

from tests_wasiverse._fixtures import REPO_ROOT

ALL = ["python", "node", "bun", "command", "rust"]


def _programs() -> ModuleType:
    path = REPO_ROOT / "conformance" / "programs.py"
    spec = importlib.util.spec_from_file_location("conformance_programs", path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_no_program_run_reads_skipped_and_names_why() -> None:
    line = _programs().summary([], ["python", "jq"], ALL)
    assert line.startswith("PROGRAMS SKIPPED"), line
    assert "PASS" not in line
    assert "python" in line and "jq" in line


def test_some_run_and_some_skipped_says_how_many_of_each() -> None:
    line = _programs().summary(["python"], ["jq", "sed"], ALL)
    assert line.startswith("PROGRAMS PASS: 1 programs (python)"), line
    assert "2 skipped (jq, sed)" in line
    whole = _programs().summary(["python", "jq"], [], ALL)
    assert "skipped" not in whole


def test_where_required_python_not_staged_or_a_surface_absent_fails_naming_it(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    mod = _programs()
    monkeypatch.delenv(mod.REQUIRE, raising=False)
    assert mod.required_missing(["python"], ALL[:1]) is None
    monkeypatch.setenv(mod.REQUIRE, "1")
    why = mod.required_missing(["python", "jq"], ALL)
    assert why is not None and "Python" in why
    why = mod.required_missing(["jq"], ["python", "command", "rust"])
    assert why is not None and "node, bun" in why
    assert mod.required_missing(["jq"], ALL) is None
