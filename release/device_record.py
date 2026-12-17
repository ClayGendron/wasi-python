"""Compare a tag's Android files with the owner's record of the files that ran on a device.

    python3 -I release/device_record.py --tag <tag> --records <folder> --sums <SHA256SUMS>
        [--summary <file>]

No runner here is an arm64 Android device, so the owner installs a dispatch run's Android
archive and npm packages on one and commits what ran as `<folder>/<tag>.toml`:

    dispatch_run = 12345678901
    device = "Pixel 8, Android 15, Termux 0.118"
    date = 2026-12-20

    [[file]]
    name = "wasiverse-0.1.0-aarch64-linux-android.tar.gz"
    sha256 = "<64 hex digits>"

The tag's run then reads the record and prints, for each Android file the release carries (every
name in SHA256SUMS that holds `-linux-android` or `native-android-`), whether its SHA-256 is the
one the record gives: `equal`, `different`, or `not in the device record`; and each recorded file
the release does not carry. With no record it prints `no device record for <tag>`. A tag's build
repeats the dispatch run's on the same runner image, toolchain, paths and SOURCE_DATE_EPOCH, so
the bytes are likely the same, but nothing promises it: a difference is printed, never failed.
This script exits 0 in every case, a record it cannot read included. Each line also goes to
`--summary` (the run's summary page) when given. Standard library only.
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from pathlib import Path

ANDROID = re.compile(r"-linux-android|native-android-")
DIGEST = re.compile(r"[0-9a-f]{64}")


def android_files(sums: str) -> dict[str, str]:
    """Every Android file a release's SHA256SUMS lists, with its SHA-256."""
    out = {}
    for line in sums.splitlines():
        parts = line.split()
        if len(parts) == 2 and ANDROID.search(parts[1]):
            out[parts[1].lstrip("*")] = parts[0].lower()
    return out


def read_record(path: Path) -> tuple[dict[str, str], str]:
    """The record's files with their SHA-256, and a line naming the run and the device."""
    doc = tomllib.loads(path.read_text(encoding="utf-8"))
    files: dict[str, str] = {}
    entries = doc.get("file") or []
    if not isinstance(entries, list):
        raise ValueError("`file` is not a list of [[file]] tables")
    for entry in entries:
        if not isinstance(entry, dict):
            raise ValueError("a `file` entry is not a table")
        name, digest = str(entry.get("name", "")), str(entry.get("sha256", "")).lower()
        if not name or not DIGEST.fullmatch(digest):
            raise ValueError(f"a [[file]] entry needs a name and a 64-digit sha256: {entry}")
        files[name] = digest
    if not files:
        raise ValueError("the record lists no [[file]]")
    about = (
        f"dispatch run {doc.get('dispatch_run', '?')}, {doc.get('device', 'device not named')}, "
        f"{doc.get('date', 'no date')}"
    )
    return files, about


def compare(tag: str, records: Path, sums: str) -> list[str]:
    """The lines the run prints for `tag`."""
    path = records / f"{tag}.toml"
    if not path.is_file():
        return [f"no device record for {tag}"]
    try:
        recorded, about = read_record(path)
    except (ValueError, tomllib.TOMLDecodeError, OSError) as error:
        return [f"the device record for {tag} could not be read: {path}: {error}"]
    lines = [f"device record for {tag}: {about}"]
    release = android_files(sums)
    for name, digest in sorted(release.items()):
        if name not in recorded:
            lines.append(f"{name}: not in the device record")
        elif recorded[name] == digest:
            lines.append(f"{name}: equal ({digest})")
        else:
            lines.append(
                f"{name}: different (this release {digest}, the device ran {recorded[name]})"
            )
    for name in sorted(set(recorded) - set(release)):
        lines.append(f"{name}: in the device record, not in this release")
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--tag", required=True)
    parser.add_argument("--records", type=Path, required=True)
    parser.add_argument("--sums", type=Path, required=True)
    parser.add_argument("--summary", type=Path)
    ns = parser.parse_args(argv)
    try:
        sums = ns.sums.read_text(encoding="utf-8")
    except OSError as error:
        sums = ""
        print(f"SHA256SUMS could not be read: {error}")
    lines = compare(ns.tag, ns.records, sums)
    for line in lines:
        print(line)
    if ns.summary:
        with ns.summary.open("a", encoding="utf-8") as handle:
            handle.write("### Android files and the device record\n\n")
            handle.writelines(f"- {line}\n" for line in lines)
    return 0


if __name__ == "__main__":
    sys.exit(main())
