"""The conformance suite's catalogue-program cases never report a pass over nothing. Where CI
requires them, a Python set not staged or an absent surface fails the run, naming it. A program
this tree has not built is skipped by name, and fails instead where `WASIVERSE_REQUIRE_BUILT_GUESTS`
says every guest was just built, as in the release's job that runs them on the guests it built."""

from __future__ import annotations

import importlib.util
from pathlib import Path
from types import ModuleType

import pytest

from tests_wasiverse._fixtures import REPO_ROOT, REQUIRE_BUILT_GUESTS

ALL = ["python", "node", "bun", "command", "rust"]


def _programs() -> ModuleType:
    path = REPO_ROOT / "conformance" / "programs.py"
    spec = importlib.util.spec_from_file_location("conformance_programs", path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _one_missing_program(monkeypatch: pytest.MonkeyPatch) -> ModuleType:
    """The module with one program, whose file is missing; nothing is built and no surface runs."""
    module = _programs()
    monkeypatch.delenv(module.REQUIRE, raising=False)
    monkeypatch.setattr(module, "expected", lambda: {})
    monkeypatch.setattr(module, "built_command", lambda: Path("wasiverse"))
    monkeypatch.setattr(module, "_surfaces", lambda command, store: {})
    monkeypatch.setattr(module, "programs", lambda: [{"name": "demo"}])
    monkeypatch.setattr(module, "missing_files", lambda name: [f"build/guests/{name}.wasm"])
    return module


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


def test_a_program_not_built_is_skipped_by_name(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.delenv(REQUIRE_BUILT_GUESTS, raising=False)
    assert _one_missing_program(monkeypatch).run_program_cases() == 0
    assert "skip demo: this tree has not built build/guests/demo.wasm" in capsys.readouterr().out


def test_where_the_guests_were_just_built_a_missing_one_fails(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv(REQUIRE_BUILT_GUESTS, "1")
    module = _one_missing_program(monkeypatch)
    with pytest.raises(AssertionError, match="program demo: build/guests/demo.wasm is missing"):
        module.run_program_cases()
