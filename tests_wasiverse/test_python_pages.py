"""The Python examples of the documentation pages are code that runs. Each Python block on these
pages runs as the page shows it, and what it prints is the page's output block after it, with
fuel counts masked.

A page's blocks run in order in one process. A block that starts with its own imports starts a
new script; a block that uses names an earlier one made goes on from it, as a reader would run
them. Each block is listed here with a digest of its text. A changed block fails the check that
reads the page until it is listed again, which is when it is run again.

The runs need the programs this tree builds and the staged Python set. Where the switch that
pins the catalogue to the built programs is on, the library is given that catalogue before the
first block runs, as the conformance suite gives it.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import pytest
from conformance.programs import catalogue_for_built

from tests_wasiverse._fixtures import GUESTS_DIR, REPO_ROOT, TEST_CACHE_DIR
from tests_wasiverse._install import clean_env, serving
from tests_wasiverse.first_examples import missing_files
from tests_wasiverse.page_examples import code_with_output, fingerprint, masked, store_of

DOCS = REPO_ROOT / "docs" / "wasiverse"

NEW, AFTER = "new", "after"

# Each page's Python blocks in order: the digest of the block's text, whether it starts a new
# script or goes on from the one before, and why it is not run, when it is not.
PAGES: dict[str, list[tuple[str, str, str | None]]] = {
    "index.md": [
        ("3646f3ab4ad9", NEW, None),
    ],
    "python.md": [
        ("17bfc841c656", NEW, None),
        ("d873fbee57a5", AFTER, None),
        ("d706cd3f8aa2", NEW, None),
        ("58f9ecb69f80", NEW, None),
        ("50e2a6754526", AFTER, None),
        ("05377d9c7294", NEW, None),
        ("0c57392e37ac", NEW, None),
        ("708bb892ebcc", NEW, None),
        ("670accec6d5a", AFTER, "it keeps programs in a folder on the reader's machine"),
    ],
    "python-packages.md": [
        ("7933af5f3d14", NEW, None),
        ("74df38b8d375", AFTER, None),
        ("dd8c4c5a8b01", NEW, None),
        ("05d04da1be74", AFTER, None),
    ],
    "sandbox.md": [
        ("7d2a786ba3a6", NEW, None),
        ("7b50ca6e3346", AFTER, None),
        ("3f182fa3b807", NEW, None),
        ("92aa32784f2b", NEW, None),
        ("8b4e523a99f7", NEW, None),
    ],
    "tools.md": [
        ("983a4f18ee4f", NEW, None),
        ("0368c856d401", AFTER, None),
        ("23974ed76749", AFTER, None),
        ("7aa50bf13b8d", AFTER, None),
    ],
    "sessions.md": [
        ("8f840fa8e15c", NEW, None),
        ("80b8d663fd66", NEW, None),
        ("af544a79712e", NEW, None),
        ("0131c8c91d1d", NEW, None),
        ("e1edc680d9ce", AFTER, None),
        ("22868c3c796d", AFTER, None),
        ("83670e822325", NEW, None),
        ("d30070ed4a82", NEW, None),
    ],
}

# The programs each page's blocks run.
PROGRAMS: dict[str, tuple[str, ...]] = {
    "index.md": ("python",),
    "python.md": ("python", "jq"),
    "python-packages.md": ("python",),
    "sandbox.md": ("python",),
    "tools.md": ("python",),
    "sessions.md": ("python", "js", "perl"),
}

# The files a page's blocks read that no block of the page writes, under the folder they run in.
GIVEN: dict[str, dict[str, str]] = {
    "python.md": {"data/sales.csv": "region,amount\neast,165\nwest,80\n", "out/.keep": ""},
}

# Gives the library the catalogue at `path` in place of its own, for the process, as it reads
# its own and as its downloads check against.
PINNED = r"""
import types
from wasiverse import _artifacts as _a
_text = open({path!r}, encoding="utf-8").read()
_real = _a.process
_a.process = lambda: types.SimpleNamespace(
    load_native=lambda: types.SimpleNamespace(native_catalog_manifest_toml=lambda: _text)
)
_pinned = _a._parse_catalog()
_a.process = _real
_a._catalog = lambda: _pinned
import functools
from wasiverse import _download as _d
_d.fetch = functools.partial(_d.fetch, manifest={path!r})
"""

# Installs the programs other than Python from this tree's build, under the catalogue in force.
INSTALL = r"""
import wasiverse as _w
_w.download({programs!r}, from_dir={guests!r})
"""

DRIVER = r"""
import contextlib, io, json, sys, traceback
plan = json.loads(sys.stdin.read())
results = []
ns = {}
for step in plan:
    if step["fresh"]:
        ns = {"__name__": "__main__"}
    out = io.StringIO()
    error = None
    try:
        with contextlib.redirect_stdout(out):
            exec(compile(step["code"], step["name"], "exec"), ns)
    except BaseException:
        error = traceback.format_exc()
    results.append({"stdout": out.getvalue(), "error": error})
sys.__stdout__.write(json.dumps(results))
"""


def page_blocks(page: str) -> list[tuple[str, str | None]]:
    return code_with_output((DOCS / page).read_text(encoding="utf-8"), "python")


def test_every_python_block_on_the_pages_is_listed() -> None:
    for page, listed in PAGES.items():
        found = [fingerprint(code) for code, _ in page_blocks(page)]
        assert found == [digest for digest, _, _ in listed], page


def test_a_changed_block_is_caught() -> None:
    code, _ = page_blocks("python.md")[0]
    assert fingerprint(code + "\n") != PAGES["python.md"][0][0]


def test_every_block_not_run_says_why_and_has_no_output() -> None:
    for page, listed in PAGES.items():
        for (_, output), (_, _, why) in zip(page_blocks(page), listed, strict=True):
            if why is not None:
                assert why and output is None, page


def run_page(page: str, tmp_path: Path) -> list[dict[str, str | None]]:
    """Run every block of `page` that is run, in order, and return what each printed."""
    catalogue = catalogue_for_built(tmp_path)
    store = store_of(tmp_path, ("python",), catalogue)
    work = tmp_path / "work"
    work.mkdir()
    for path, body in GIVEN.get(page, {}).items():
        (work / path).parent.mkdir(parents=True, exist_ok=True)
        (work / path).write_text(body, encoding="utf-8")
    plan = [
        {"name": f"{page} block {i + 1}", "code": code, "fresh": mode == NEW}
        for i, ((code, _), (_, mode, why)) in enumerate(
            zip(page_blocks(page), PAGES[page], strict=True)
        )
        if why is None
    ]
    prelude = "" if catalogue is None else PINNED.format(path=str(catalogue))
    others = [p for p in PROGRAMS[page] if p != "python"]
    if others:
        prelude += INSTALL.format(programs=others, guests=str(GUESTS_DIR))
    with serving() as server:
        env = clean_env(
            WASIVERSE_BASE_URL=server.url,
            WASIVERSE_ARTIFACTS=str(store),
            WASIVERSE_CACHE=str(TEST_CACHE_DIR),
        )
        done = subprocess.run(
            [sys.executable, "-c", prelude + DRIVER],
            input=json.dumps(plan).encode(),
            env=env,
            capture_output=True,
            cwd=work,
        )
        assert done.returncode == 0, done.stderr.decode()[-2000:]
        assert server.hits == 0, server.paths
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
