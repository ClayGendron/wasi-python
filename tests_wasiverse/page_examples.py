"""What the checks that run a documentation page's examples share: the page's code blocks with
the output block after each, the mask that hides a fuel count, and a store holding this tree's
own build of the programs an example runs.

A fuel count varies a little from run to run. The pages show one, and no check reads it.
"""

from __future__ import annotations

import hashlib
import re
import subprocess
from pathlib import Path

from conformance.programs import stage_argv

from tests_wasiverse._install import built_command
from tests_wasiverse.first_examples import command_env, stage

FENCE = re.compile(r"^( *)```(\S*)\s*$")

# A fuel count as the pages print it: a number of instructions, or of millions of them.
FUEL = re.compile(r"[\d.,_]+ (?:million instructions|fuel)")


def blocks(text: str) -> list[tuple[str, str]]:
    """(language, body) of every fenced block, in order. A block indented under a tab keeps its
    lines without the indent its fence has."""
    found = []
    lines = text.splitlines(keepends=True)
    i = 0
    while i < len(lines):
        m = FENCE.match(lines[i])
        if not m:
            i += 1
            continue
        indent = len(m[1])
        body = []
        i += 1
        while i < len(lines) and lines[i].strip() != "```":
            body.append(lines[i][indent:] if lines[i].strip() else "\n")
            i += 1
        found.append((m[2], "".join(body)))
        i += 1
    return found


def code_with_output(text: str, lang: str) -> list[tuple[str, str | None]]:
    """(code, output) of each `lang` block, where the output is the `text` block right after it,
    or `None` when another block or none follows."""
    found = blocks(text)
    return [
        (code, found[i + 1][1] if i + 1 < len(found) and found[i + 1][0] == "text" else None)
        for i, (kind, code) in enumerate(found)
        if kind == lang
    ]


def fingerprint(code: str) -> str:
    """A short digest of a block, which the check that runs it records."""
    return hashlib.sha256(code.encode()).hexdigest()[:12]


def masked(text: str) -> str:
    """`text` with each fuel count replaced by one word."""
    return FUEL.sub("FUEL", text)


def store_of(tmp_path: Path, programs: tuple[str, ...], catalogue: Path | None) -> Path:
    """A store holding `programs` from this tree's build, pinned as `catalogue` says, or as the
    built-in catalogue does when it is `None`. Python's set is linked, under either."""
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
