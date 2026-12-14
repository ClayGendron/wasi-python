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
