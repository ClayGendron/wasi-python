"""Check that Android files load on a phone whose memory pages are 16 KB.

    python3 -I release/check_page_size.py [--readelf <llvm-readelf>] [--min 0x4000] FILE...

Android devices with 16 KB pages refuse to load a program or a library whose loadable segments
are aligned to less than a page, and Google Play asks for 16 KB alignment from Android 15 on. The
release links both Android rows' command and addon with `-z max-page-size=16384`; this script
reads what was built. It runs `llvm-readelf -l` on each file and reads the alignment of every
`LOAD` segment (the last column of each line). A file with an alignment below the minimum, or
with no `LOAD` segment at all, fails, as does one `llvm-readelf` cannot read. It exits 0 when
every file holds and 1 with one line per failing file. Standard library only.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

MIN_ALIGN = 0x4000

Run = Callable[[list[str]], tuple[int, str]]


def run_readelf(command: list[str]) -> tuple[int, str]:
    done = subprocess.run(command, capture_output=True, text=True)
    return done.returncode, done.stdout + done.stderr


def load_alignments(text: str) -> list[int]:
    """The alignment of each LOAD segment in `llvm-readelf -l` output."""
    out = []
    for line in text.splitlines():
        fields = line.split()
        if fields and fields[0] == "LOAD":
            out.append(int(fields[-1], 16))
    return out


def check(files: list[Path], readelf: str, minimum: int, run: Run = run_readelf) -> list[str]:
    """One line per file that would not load with pages of `minimum` bytes; none when all do."""
    problems = []
    for path in files:
        code, text = run([readelf, "-l", "--wide", str(path)])
        if code != 0:
            problems.append(f"{path}: {readelf} could not read it: {text.strip()[:200]}")
            continue
        try:
            aligns = load_alignments(text)
        except ValueError:
            problems.append(f"{path}: a LOAD line has no alignment {readelf} printed as a number")
            continue
        if not aligns:
            problems.append(f"{path}: no LOAD segment")
            continue
        low = [a for a in aligns if a < minimum]
        if low:
            shown = ", ".join(hex(a) for a in low)
            problems.append(f"{path}: LOAD segments aligned to {shown}, below {hex(minimum)}")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--readelf", default="llvm-readelf")
    parser.add_argument("--min", default=hex(MIN_ALIGN), help="the page size, as a number")
    parser.add_argument("files", nargs="+", type=Path)
    ns = parser.parse_args(argv)
    minimum = int(ns.min, 0)
    problems = check(ns.files, ns.readelf, minimum)
    for line in problems:
        print(f"FAIL: {line}")
    if problems:
        return 1
    for path in ns.files:
        print(f"ok: {path}: every LOAD segment is aligned to at least {hex(minimum)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
