"""Shared pytest fixtures for the wasiverse Python binding parity suite."""

from __future__ import annotations

import os
from collections.abc import Iterator
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[1]
TEST_CACHE_DIR = REPO_ROOT / "build" / "wasiverse-test-cache"
TEST_ARTIFACTS_DIR = REPO_ROOT / "build" / "artifacts"


@pytest.fixture(autouse=True)
def _wasiverse_test_env(monkeypatch: pytest.MonkeyPatch) -> Iterator[None]:
    """Point tests at the pre-warmed local cache and restore defaults/clock after each test."""
    TEST_CACHE_DIR.mkdir(parents=True, exist_ok=True)
    try:
        os.chmod(TEST_CACHE_DIR, 0o700)
    except OSError:
        pass
    monkeypatch.setenv("WASIVERSE_CACHE", str(TEST_CACHE_DIR))
    monkeypatch.setenv("WASIVERSE_ARTIFACTS", str(TEST_ARTIFACTS_DIR))

    import wasiverse
    from wasiverse._process import process

    saved_defaults = wasiverse.defaults()
    saved_clock = process().clock
    try:
        yield
    finally:
        wasiverse.set_defaults(saved_defaults)
        process().clock = saved_clock


@pytest.fixture
def artifacts_ready() -> Path:
    if not (TEST_ARTIFACTS_DIR / "python-snapshot.wasm").is_file():
        pytest.skip("build/artifacts/python-snapshot.wasm not present")
    return TEST_ARTIFACTS_DIR


# The two recipe files whose bytes decide how the Python guest starts a run: its argument
# handling and its entry points. A staged set records the SHA-256 of each in its MANIFEST.
PYTHON_START_RECIPES = ("recipes/reactor_bootstrap.py", "recipes/reactor_main.c")
# Set to "1" where the staged Python set is built from this tree, as the pull-request workflow
# does: there a set from other start recipes is a broken pipeline, and the skip is a failure.
REQUIRE_TREE_SET = "WASIVERSE_REQUIRE_TREE_PYTHON_SET"


def python_set_predates_tree(manifest: Path, tree: Path = REPO_ROOT) -> str | None:
    """Say why the Python set beside `manifest` was not built from this tree's start recipes, or
    return `None` when its MANIFEST records the same SHA-256 for both as the files here."""
    import hashlib

    recorded: dict[str, str] = {}
    if manifest.is_file():
        for line in manifest.read_text(encoding="utf-8").splitlines():
            parts = line.split()
            if len(parts) == 3 and parts[0] == "recipe" and parts[2] in PYTHON_START_RECIPES:
                recorded[parts[2]] = parts[1]
    for rel in PYTHON_START_RECIPES:
        here = hashlib.sha256((tree / rel).read_bytes()).hexdigest()
        if recorded.get(rel) != here:
            return (
                f"the staged Python set was built from another {rel} than this tree's; "
                "a Python set built from this tree, staged in its place, runs this test"
            )
    return None


def require_python_from_this_tree(manifest: Path = TEST_ARTIFACTS_DIR / "MANIFEST") -> None:
    """Skip, with the reason, unless the staged Python set was built from this tree's start
    recipes: a check of how the guest starts means nothing on a set built from other ones. Where
    the environment requires the tree's own set, the same reason fails the test instead."""
    reason = python_set_predates_tree(manifest)
    if reason is None:
        return
    if os.environ.get(REQUIRE_TREE_SET) == "1":
        pytest.fail(reason, pytrace=False)
    pytest.skip(reason)


@pytest.fixture
def python_from_this_tree(artifacts_ready: Path) -> Path:
    """The staged Python set, when it was built from this tree's start recipes; else a skip."""
    require_python_from_this_tree(artifacts_ready / "MANIFEST")
    return artifacts_ready
