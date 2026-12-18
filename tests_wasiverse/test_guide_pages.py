"""The Python examples of the guide pages are code that runs. These pages teach a task from
start to end: an agent loop, a run that fails, the choice of a run or a session, and a service in
production. Each Python block runs as the page shows it, and what it prints is the page's output
block after it, with fuel counts masked.

A page's blocks run in order in one process. A block that starts with its own imports starts a
new script; a block that uses names an earlier one made goes on from it, as a reader would run
them. Each block is listed here with a digest of its text. A changed block fails the check that
reads the page until it is listed again, which is when it is run again.

The runs need the programs this tree builds and the staged Python set, and they are skipped
where those are absent.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from tests_wasiverse._fixtures import REPO_ROOT
from tests_wasiverse.first_examples import missing_files
from tests_wasiverse.page_examples import (
    BLOCK_DRIVER,
    code_with_output,
    fingerprint,
    masked,
    program_failure,
    run_python,
)

DOCS = REPO_ROOT / "docs" / "wasiverse"

NEW, AFTER = "new", "after"

# Each page's Python blocks in order: the digest of the block's text, whether it starts a new
# script or goes on from the one before, and why it is not run, when it is not.
PAGES: dict[str, list[tuple[str, str, str | None]]] = {
    "run-or-session.md": [
        ("d72ab50efbbe", NEW, None),
        ("f524b9167f81", AFTER, None),
        ("da7bbeebcdf2", AFTER, None),
        ("f62183ef8eaf", AFTER, None),
        ("0f11f4315afd", AFTER, None),
    ],
    "agent-loop.md": [
        ("82a8d3db3f3e", NEW, None),
        ("7ab75a42b99e", AFTER, None),
        ("9413673a197e", AFTER, None),
        ("dea34db7ca93", AFTER, None),
        ("4ffb9e00136c", AFTER, None),
        ("cf101d8bafaf", AFTER, None),
        ("cf101d8bafaf", AFTER, None),
        ("4bcc5d2a10ad", AFTER, None),
        ("75b000d1f6d9", AFTER, None),
        ("93d239bff780", AFTER, None),
        ("cf101d8bafaf", AFTER, None),
        ("a3c0d9465212", AFTER, None),
        ("f6ecc24b0c89", AFTER, None),
    ],
    "when-a-run-fails.md": [
        ("ea4ef34426b2", NEW, None),
        ("284f01319c23", NEW, None),
        ("9d09dc89a215", NEW, None),
        ("cbd95c56df32", NEW, None),
        ("3f2076af650c", NEW, None),
        ("43fc742c6e74", NEW, None),
        ("19aaaa6ca295", NEW, None),
    ],
    "production.md": [
        ("fe026b7f9b7c", NEW, None),
        ("047459f4dbe2", NEW, None),
        ("176d3e23eaca", NEW, None),
        ("fa363d92a0d3", AFTER, None),
        ("467f3e863508", AFTER, None),
        ("1b2c89d235c6", AFTER, None),
        ("9d4cdb1c362e", NEW, None),
        ("e9effb73af3d", AFTER, None),
    ],
}

# The programs each page's blocks run.
PROGRAMS: dict[str, tuple[str, ...]] = {
    "run-or-session.md": ("python",),
    "agent-loop.md": ("python",),
    "when-a-run-fails.md": ("python", "js", "perl"),
    "production.md": ("python", "jq"),
}


def page_blocks(page: str) -> list[tuple[str, str | None]]:
    return code_with_output((DOCS / page).read_text(encoding="utf-8"), "python")


def test_every_python_block_on_the_pages_is_listed() -> None:
    for page, listed in PAGES.items():
        found = [fingerprint(code) for code, _ in page_blocks(page)]
        assert found == [digest for digest, _, _ in listed], page


def test_every_block_not_run_says_why_and_has_no_output() -> None:
    for page, listed in PAGES.items():
        for (_, output), (_, _, why) in zip(page_blocks(page), listed, strict=True):
            if why is not None:
                assert why and output is None, page


def test_every_guide_page_is_in_the_nav() -> None:
    nav = (REPO_ROOT / "mkdocs.yml").read_text(encoding="utf-8")
    for page in PAGES:
        assert f": {page}\n" in nav, page


def run_page(page: str, tmp_path: Path) -> list[dict[str, str | None]]:
    """Run every block of `page` that is run, in order, and return what each printed."""
    work = tmp_path / "work"
    work.mkdir()
    plan = [
        {"name": f"{page} block {i + 1}", "code": code, "fresh": mode == NEW}
        for i, ((code, _), (_, mode, why)) in enumerate(
            zip(page_blocks(page), PAGES[page], strict=True)
        )
        if why is None
    ]
    done = run_python(tmp_path, PROGRAMS[page], BLOCK_DRIVER, json.dumps(plan).encode(), work)
    return json.loads(done.stdout)


@pytest.mark.parametrize("page", list(PAGES))
def test_each_block_prints_what_the_page_says(page: str, tmp_path: Path) -> None:
    missing = [f for program in PROGRAMS[page] for f in missing_files(program)]
    if missing:
        pytest.skip(f"not built or staged: {', '.join(missing)}")
    ran = iter(run_page(page, tmp_path))
    for i, ((_, output), (_, _, why)) in enumerate(
        zip(page_blocks(page), PAGES[page], strict=True)
    ):
        if why is not None:
            continue
        got = next(ran)
        assert got["error"] is None, f"{page} block {i + 1}:\n{got['error']}"
        if output is not None:
            assert masked(str(got["stdout"])) == masked(output), f"{page} block {i + 1}"
        else:
            assert program_failure(got) is None, f"{page} block {i + 1}: {program_failure(got)}"
