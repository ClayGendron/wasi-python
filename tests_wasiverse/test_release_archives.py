"""The release's archive names and contents: one name per platform the command is published for,
an archive that holds the command and its three papers at its top level and nothing else, made
the same way every time, and binstall's address that names the same files."""

from __future__ import annotations

import importlib.util
import io
import sys
import tarfile
import tomllib
import zipfile
from pathlib import Path
from types import ModuleType

import pytest

from tests_wasiverse._fixtures import REPO_ROOT

ARCHIVES = REPO_ROOT / "release" / "archives.py"
VERSION = "1.2.3"
MEMBERS = ["wasiverse", "LICENSE", "README.md", "THIRD-PARTY-NOTICES.md"]
CONTRACT = {
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
    "x86_64-linux-android",
    "aarch64-linux-android",
}


def load(path: Path, name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def archives() -> ModuleType:
    return load(ARCHIVES, "archives")


def test_one_archive_and_one_binary_name_per_contract_row() -> None:
    a = archives()
    assert set(a.TARGETS) == CONTRACT
    names = [a.archive_name(VERSION, t) for t in a.TARGETS]
    binaries = [a.binary_name(VERSION, t) for t in a.TARGETS]
    assert len(set(names) | set(binaries)) == 2 * len(CONTRACT)
    for t in a.TARGETS:
        windows = t.endswith("-windows-msvc")
        ext = ".zip" if windows else ".tar.gz"
        assert a.archive_name(VERSION, t) == f"wasiverse-{VERSION}-{t}{ext}"
        assert a.binary_name(VERSION, t) == f"wasiverse-{VERSION}-{t}" + (".exe" if windows else "")
    with pytest.raises(ValueError):
        a.archive_name(VERSION, "riscv64gc-unknown-linux-gnu")
    with pytest.raises(ValueError):
        a.archive_name("1.2.3/../x", "x86_64-unknown-linux-gnu")


def _papers(folder: Path) -> dict[str, Path]:
    files = {
        "binary": folder / "built-binary",
        "license": folder / "LICENSE.txt",
        "readme": folder / "readme-source.md",
        "notices": folder / "notices-source.md",
    }
    for key, path in files.items():
        path.write_bytes(f"{key} bytes\n".encode())
    files["binary"].chmod(0o600)
    return files


def _members(data: bytes, name: str) -> list[tuple[str, int, bytes]]:
    if name.endswith(".zip"):
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            return [(i.filename, (i.external_attr >> 16) & 0o7777, z.read(i)) for i in z.infolist()]
    out = []
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as t:
        for m in t.getmembers():
            assert m.isfile(), m.name
            f = t.extractfile(m)
            assert f is not None
            out.append((m.name, m.mode, f.read()))
    return out


@pytest.mark.parametrize("target", ["x86_64-unknown-linux-gnu", "aarch64-pc-windows-msvc"])
def test_an_archive_holds_the_four_files_at_its_root(tmp_path: Path, target: str) -> None:
    a = archives()
    files = _papers(tmp_path)
    out = tmp_path / "out"
    code = a.main(
        ["pack", "--version", VERSION, "--target", target, "--out", str(out)]
        + [f"--{key}={path}" for key, path in files.items()]
    )
    assert code == 0
    name = a.archive_name(VERSION, target)
    assert sorted(p.name for p in out.iterdir()) == [name]
    data = (out / name).read_bytes()
    exe = ".exe" if target.endswith("-windows-msvc") else ""
    got = _members(data, name)
    assert [m[0] for m in got] == [MEMBERS[0] + exe, *MEMBERS[1:]]
    assert [m[2] for m in got] == [b"binary bytes\n", b"license bytes\n"] + [
        b"readme bytes\n",
        b"notices bytes\n",
    ]
    assert [m[1] for m in got] == [0o755, 0o644, 0o644, 0o644]

    # No time of packing reaches the bytes: the gzip header carries no time and no name (its
    # flags byte is 0 and its MTIME field zero), and every member carries one fixed time.
    if name.endswith(".tar.gz"):
        assert data[:3] == b"\x1f\x8b\x08"
        assert data[3] == 0 and data[4:8] == b"\0\0\0\0"
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as t:
            assert {m.mtime for m in t.getmembers()} == {315532800}
            assert {(m.uid, m.gid, m.uname, m.gname) for m in t.getmembers()} == {(0, 0, "", "")}
    else:
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            assert {i.date_time for i in z.infolist()} == {(1980, 1, 1, 0, 0, 0)}

    # The same inputs give the same bytes, whenever and wherever they are packed.
    for path in files.values():
        path.touch()
    again = tmp_path / "again"
    a.main(
        ["pack", "--version", VERSION, "--target", target, "--out", str(again)]
        + [f"--{key}={path}" for key, path in files.items()]
    )
    assert (again / name).read_bytes() == data


def test_binstalls_address_names_each_archive() -> None:
    a = archives()
    meta = tomllib.loads((REPO_ROOT / "crates" / "wasiverse" / "Cargo.toml").read_text())
    binstall = meta["package"]["metadata"]["binstall"]
    overrides = binstall.get("overrides", {})
    repo = "https://github.com/ClayGendron/wasi-python"
    for t in a.TARGETS:
        row = {**binstall, **overrides.get(t, {})}
        url = (
            row["pkg-url"]
            .replace("{ repo }", repo)
            .replace("{ version }", VERSION)
            .replace("{ target }", t)
        )
        assert url == f"{repo}/releases/download/wasiverse-v{VERSION}/{a.archive_name(VERSION, t)}"
        assert row["pkg-fmt"] == ("zip" if t.endswith("-windows-msvc") else "tgz")
    assert set(overrides) == {t for t in a.TARGETS if t.endswith("-windows-msvc")}
