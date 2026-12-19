"""Judge one `wasiverse run --json jq -n 1` by the JSON the command prints.

    python3 -I release/signing/judge_run.py --compiled <n> --loaded <n> <file>

The run must have exited 0 and printed `1` and a newline, and its counters must say how the
module came to run: `stats.compiled`, the modules compiled from WebAssembly in this process, and
`stats.loaded_from_cache`, the precompiled programs loaded from the compile cache. A run from an
empty cache compiles once and loads nothing; a run whose cache holds jq's precompiled module
compiles nothing and loads it once. The JSON is read as JSON, so its layout and its escapes do
not matter. Prints the judged values; anything else exits 1, naming what it found. Standard
library only, and
Python 3.9 or later, as a runner's own Python runs it.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path


class Refused(Exception):
    """The run is not the one asked for."""


def judge(text: str, compiled: int, loaded: int) -> str:
    try:
        row = json.loads(text)
    except ValueError as error:
        raise Refused(f"the command printed no JSON: {error}: {text[:200]!r}") from error
    if not isinstance(row, dict):
        raise Refused("the command printed JSON that is not an object")
    stats = row.get("stats")
    if not isinstance(stats, dict):
        raise Refused(f"the run reports no stats: {row}")
    found = {
        "exit_code": row.get("exit_code"),
        "stdout": row.get("stdout"),
        "compiled": stats.get("compiled"),
        "loaded": stats.get("loaded_from_cache"),
    }
    want = {"exit_code": 0, "stdout": "1\n", "compiled": compiled, "loaded": loaded}
    if found != want:
        raise Refused(
            f"the run gave {found}; a good run gives {want} (stderr: {row.get('stderr')!r})"
        )
    return f"exit 0, printed 1, compiled {compiled}, loaded {loaded}"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--compiled", type=int, required=True)
    parser.add_argument("--loaded", type=int, required=True)
    parser.add_argument("output", type=Path)
    ns = parser.parse_args(argv)
    try:
        print(judge(ns.output.read_text(encoding="utf-8"), ns.compiled, ns.loaded))
    except (Refused, OSError) as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
