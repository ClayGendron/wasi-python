"""The Rust page's examples are code that runs. Each Rust block on the page is a file the crate
compiles, its example `rust_page` runs that file by name, and what it prints is the page's
output block. The page shows `Wasiverse::new()`, and the file writes
`Wasiverse::with_options(page_options())`, the same front door with a catalogue the caller may
name. That one call is the only difference allowed.

The runs need the programs this tree builds and the staged Python set. Where the switch that
pins the catalogue to the built programs is on, the examples run against that catalogue.
"""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

import pytest
from conformance.programs import catalogue_for_built, stage_argv

from tests_wasiverse._fixtures import REPO_ROOT, TEST_CACHE_DIR
from tests_wasiverse._install import built_command, built_example, clean_env, serving
from tests_wasiverse.first_examples import command_env, missing_files, stage
from tests_wasiverse.test_front_pages import examples, fenced_blocks

PAGE = REPO_ROOT / "docs" / "wasiverse" / "rust.md"
SOURCES = REPO_ROOT / "crates" / "wasiverse" / "examples" / "rust_page"
AS_SHOWN = "Wasiverse::new()"
AS_TESTED = "Wasiverse::with_options(page_options())"

# Each example by its file's name, in the page's order, with the programs it runs.
EXAMPLES = {
    "download_then_run": ("jq",),
    "standard_input": ("python",),
    "grants": ("python",),
    "tools": ("python",),
    "sessions": ("python",),
}

# The files the grants example reads, under the folder it runs in.
GRANTED = {"data/sales.csv": "region,amount\neast,165\nwest,80\n"}

# A fuel count, which varies a little from run to run; the page shows one and no check reads it.
FUEL = re.compile(r"\d[\d,_]* fuel")


def as_shown(name: str) -> str:
    """The example's file as the page shows it."""
    source = (SOURCES / f"{name}.rs").read_text(encoding="utf-8")
    assert source.count(AS_TESTED) == 1, f"{name}.rs opens its front door {AS_TESTED} once"
    return source.replace(AS_TESTED, AS_SHOWN)


def page_examples(text: str) -> list[tuple[str, str]]:
    """(code, output) of each Rust block on the page that an output block follows."""
    return [(code, output) for lang, code, output in examples(text) if lang == "rust"]


def test_every_rust_block_on_the_page_is_a_tested_file() -> None:
    text = PAGE.read_text(encoding="utf-8")
    blocks = [code for lang, code in fenced_blocks(text) if lang == "rust"]
    files = sorted(p.stem for p in SOURCES.glob("*.rs"))
    assert files == sorted(EXAMPLES), "each file under rust_page/ is one of EXAMPLES"
    assert blocks == [as_shown(name) for name in EXAMPLES]
    assert len(page_examples(text)) == len(EXAMPLES), "each Rust block has its output"


def test_a_changed_block_is_caught() -> None:
    text = PAGE.read_text(encoding="utf-8")
    changed = text.replace("RunOptions::default()", "RunOptions::new()", 1)
    blocks = [code for lang, code in fenced_blocks(changed) if lang == "rust"]
    assert blocks != [as_shown(name) for name in EXAMPLES]


def test_the_example_runner_names_every_example() -> None:
    runner = (SOURCES.parent / "rust_page.rs").read_text(encoding="utf-8")
    for name in EXAMPLES:
        assert f'include!("rust_page/{name}.rs");' in runner, name
        assert f'"{name}" => {name}::run(),' in runner, name


def _store(tmp_path: Path, programs: tuple[str, ...], catalogue: Path | None) -> Path:
    """A store holding `programs` from this tree's build, pinned as `catalogue` says."""
    store = tmp_path / "store"
    command = built_command()
    for program in programs:
        if catalogue is None or program == "python":
            stage(command, store, program)
            continue
        argv = stage_argv(command, store, program, catalogue)
        done = subprocess.run(
            argv, env=command_env(), capture_output=True, stdin=subprocess.DEVNULL
        )
        assert done.returncode == 0, done.stderr.decode()
    return store


@pytest.mark.parametrize("name", list(EXAMPLES))
def test_each_example_prints_what_the_page_says(name: str, tmp_path: Path) -> None:
    programs = EXAMPLES[name]
    missing = [f for program in programs for f in missing_files(program)]
    if missing:
        pytest.skip(f"not built or staged: {', '.join(missing)}")
    shown = dict(page_examples(PAGE.read_text(encoding="utf-8")))
    output = shown[as_shown(name)]
    catalogue = catalogue_for_built(tmp_path)
    store = _store(tmp_path, programs, catalogue)
    work = tmp_path / "work"
    for path, body in GRANTED.items():
        (work / path).parent.mkdir(parents=True, exist_ok=True)
        (work / path).write_text(body, encoding="utf-8")
    (work / "out").mkdir()
    exe = built_example("rust_page")
    with serving() as server:
        env = clean_env(
            WASIVERSE_BASE_URL=server.url,
            WASIVERSE_ARTIFACTS=str(store),
            WASIVERSE_CACHE=str(TEST_CACHE_DIR),
        )
        if catalogue is not None:
            env["WASIVERSE_PAGE_CATALOGUE"] = str(catalogue)
        done = subprocess.run(
            [str(exe), name], env=env, capture_output=True, cwd=work, stdin=subprocess.DEVNULL
        )
        assert done.returncode == 0, done.stderr.decode()
        assert FUEL.sub("N fuel", done.stdout.decode()) == FUEL.sub("N fuel", output)
        assert server.hits == 0
    if name == "grants":
        assert (work / "out" / "total.txt").read_text(encoding="utf-8") == "245"
