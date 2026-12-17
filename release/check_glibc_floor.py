"""Check that Linux files run on an old glibc, reading what each file itself requires.

    python3 -I release/check_glibc_floor.py [--floor 2.28] FILE...

A program linked against glibc lists, in its version-needs section, every glibc symbol version it
calls (GLIBC_2.17, GLIBC_2.34 and so on). It loads on a system whose glibc is at least the newest
of those, and on no older one. This script reads that list from each file and fails when any
version is newer than the floor. A file with no list needs no glibc (a static file) and passes.
A file that is not an ELF file, or whose list cannot be read, is refused: it never passes.

A wheel (a name ending in .whl) is a zip. Its platform tag must claim the floor or an older glibc
(manylinux_2_28_x86_64 claims 2.28), every library inside must fit under both that claim and the
floor, and each library's machine must match the tag's architecture. A tag that claims more than
its libraries give is a wheel that fails to load where pip installs it.

The flag a build passes says what was asked for; the file says what was built, and the binary and
the Node addon carry no tag to state their floor. Standard library only, so it runs wherever the
release runs Python; it exits 0 when every file holds and 1 with one line per failing file.
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path

DEFAULT_FLOOR = (2, 28)
ELF_MAGIC = b"\x7fELF"
SHT_GNU_VERNEED = 0x6FFFFFFE
GLIBC_VERSION = re.compile(r"GLIBC_(\d+(?:\.\d+)+)")
# The wheel tag's architecture names and the ELF machine number each one must carry.
MACHINES = {"x86_64": 62, "aarch64": 183, "i686": 3, "armv7l": 40, "ppc64le": 21, "s390x": 22}
# The old manylinux names, with the glibc each one stands for.
LEGACY_TAGS = {"manylinux1": (2, 5), "manylinux2010": (2, 12), "manylinux2014": (2, 17)}
WHEEL_NAME = re.compile(r"^[^-]+-[^-]+(?:-\d[^-]*)?-[^-]+-[^-]+-(?P<plat>[^-]+)\.whl$")
LIBRARY = re.compile(r"\.so(?:\.\d+)*$")

Version = tuple[int, ...]


class Refused(Exception):
    """The file cannot be read as what it claims to be."""


@dataclass(frozen=True)
class Needs:
    """What one ELF file requires: its machine and every glibc symbol version it names."""

    machine: int
    versions: frozenset[Version]

    @property
    def newest(self) -> Version | None:
        return max(self.versions) if self.versions else None


def show(version: Version) -> str:
    return ".".join(str(part) for part in version)


def parse_version(text: str) -> Version:
    parts = text.split(".")
    if len(parts) < 2 or not all(part.isdigit() for part in parts):
        raise argparse.ArgumentTypeError(f"not a glibc version: {text!r}")
    return tuple(int(part) for part in parts)


def _cstring(data: bytes, offset: int) -> str:
    end = data.find(b"\0", offset)
    if offset >= len(data) or end < 0:
        raise Refused("a version name runs past the end of the file")
    return data[offset:end].decode("ascii", "replace")


def read_needs(data: bytes) -> Needs:
    """Read the machine and the GLIBC_x.y versions an ELF file's version-needs section names."""
    if data[:4] != ELF_MAGIC:
        raise Refused("not an ELF file")
    if len(data) < 64 or data[4] not in (1, 2) or data[5] not in (1, 2):
        raise Refused("an ELF header this script cannot read")
    wide = data[4] == 2
    order = "<" if data[5] == 1 else ">"
    try:
        machine = struct.unpack_from(order + "H", data, 18)[0]
        if wide:
            (shoff,) = struct.unpack_from(order + "Q", data, 40)
            shentsize, shnum = struct.unpack_from(order + "HH", data, 58)
            section = order + "IIQQQQIIQQ"
        else:
            (shoff,) = struct.unpack_from(order + "I", data, 32)
            shentsize, shnum = struct.unpack_from(order + "HH", data, 46)
            section = order + "IIIIIIIIII"
        if shoff == 0 or shnum == 0:
            raise Refused("no section headers, so its glibc needs cannot be read")
        headers = [struct.unpack_from(section, data, shoff + i * shentsize) for i in range(shnum)]
        versions: set[Version] = set()
        for header in headers:
            if header[1] != SHT_GNU_VERNEED:
                continue
            offset, link, count = header[4], header[6], header[7]
            strings = headers[link][4]
            for _ in range(count):
                _, aux_count, _, aux, step = struct.unpack_from(order + "HHIII", data, offset)
                at = offset + aux
                for _ in range(aux_count):
                    _, _, _, name, aux_step = struct.unpack_from(order + "IHHII", data, at)
                    found = GLIBC_VERSION.fullmatch(_cstring(data, strings + name))
                    if found:
                        versions.add(parse_version(found.group(1)))
                    at += aux_step
                offset += step
    except (struct.error, IndexError) as exc:
        raise Refused(f"a damaged ELF file ({exc})") from exc
    return Needs(machine=machine, versions=frozenset(versions))


def _verdict(needs: Needs, floor: Version) -> str | None:
    newest = needs.newest
    if newest is not None and newest > floor:
        return f"needs GLIBC_{show(newest)}, above the floor {show(floor)}"
    return None


def _summary(needs: Needs) -> str:
    newest = needs.newest
    return "needs no glibc" if newest is None else f"newest GLIBC_{show(newest)}"


def _tag_claims(platform: str) -> list[tuple[Version, str]]:
    """Each manylinux tag of a wheel's platform field, as (the glibc it claims, its arch)."""
    claims = []
    for tag in platform.split("."):
        modern = re.fullmatch(r"manylinux_(\d+)_(\d+)_(\w+)", tag)
        legacy = re.fullmatch(r"(manylinux\d+)_(\w+)", tag)
        if modern:
            claims.append(((int(modern.group(1)), int(modern.group(2))), modern.group(3)))
        elif legacy and legacy.group(1) in LEGACY_TAGS:
            claims.append((LEGACY_TAGS[legacy.group(1)], legacy.group(2)))
        else:
            raise Refused(f"the platform tag {tag} names no glibc")
    return claims


def check_wheel(path: Path, floor: Version) -> str:
    """Check a wheel's tag and every library inside it; return its one OK line or raise."""
    found = WHEEL_NAME.match(path.name)
    if not found:
        raise Refused("not a wheel file name")
    claims = _tag_claims(found.group("plat"))
    try:
        with zipfile.ZipFile(path) as wheel:
            members = [m for m in wheel.namelist() if LIBRARY.search(m)]
            libraries = {m: read_needs(wheel.read(m)) for m in members}
    except zipfile.BadZipFile as exc:
        raise Refused(f"not a zip file ({exc})") from exc
    if not libraries:
        raise Refused("holds no library to check")
    for claimed, arch in claims:
        if claimed > floor:
            raise Refused(f"its tag claims glibc {show(claimed)}, above the floor {show(floor)}")
        for member, needs in libraries.items():
            if needs.machine != MACHINES.get(arch):
                raise Refused(f"{member} is ELF machine {needs.machine}, not the tag's {arch}")
            newest = needs.newest
            if newest is not None and newest > claimed:
                raise Refused(
                    f"{member} needs GLIBC_{show(newest)} but the tag claims {show(claimed)}"
                )
    lines = ", ".join(f"{m} {_summary(n)}" for m, n in sorted(libraries.items()))
    return f"tag claims {show(max(c for c, _ in claims))}; {lines}"


def check_file(path: Path, floor: Version) -> str:
    """Check one file; return the text of its OK line, or raise Refused naming what fails."""
    if path.name.endswith(".whl"):
        return check_wheel(path, floor)
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise Refused(f"cannot be read ({exc.strerror})") from exc
    needs = read_needs(data)
    failure = _verdict(needs, floor)
    if failure:
        raise Refused(failure)
    return _summary(needs)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--floor", type=parse_version, default=DEFAULT_FLOOR)
    parser.add_argument("files", nargs="+", type=Path)
    args = parser.parse_args(argv)
    failed = 0
    for path in args.files:
        try:
            print(f"OK {path}: {check_file(path, args.floor)}")
        except Refused as exc:
            print(f"FAIL {path}: {exc}")
            failed += 1
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
