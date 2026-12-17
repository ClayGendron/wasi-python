"""install.ps1, run as a user runs it on Windows: against a made-up release on a loopback server
that counts every request. It installs the command and the command runs; it stops before
unpacking on any digest it cannot match; a copy cut short runs nothing. These need PowerShell on
Windows, and skip, naming `pwsh`, where it is absent."""

from __future__ import annotations

import platform
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

from tests_wasiverse._fixtures import REPO_ROOT
from tests_wasiverse._install import GuestServer, built_command, clean_env, serving, version_line
from tests_wasiverse.test_install_sh import (
    INSTALL_VARIABLES,
    archives,
    crate_version,
    publish,
    renderer,
    sha256,
    sums_text,
)

SCRIPT = REPO_ROOT / "release" / "install" / "install.ps1"
PWSH = shutil.which("pwsh")

pytestmark = [
    pytest.mark.skipif(PWSH is None, reason="pwsh is absent"),
    pytest.mark.skipif(
        sys.platform != "win32", reason="install.ps1 installs the Windows command; run on Windows"
    ),
]


def windows_target() -> str:
    machine = platform.machine().lower()
    return (
        "aarch64-pc-windows-msvc" if machine in ("arm64", "aarch64") else "x86_64-pc-windows-msvc"
    )


class Release:
    """A release of this tree's version holding a real zip of the built command, served with
    install.ps1 rendered for it."""

    def __init__(self, tmp: Path) -> None:
        a = archives()
        self.tmp = tmp
        self.version = crate_version()
        self.target = windows_target()
        self.cmd = built_command()
        self.name = a.archive_name(self.version, self.target)
        self.archive = a.make_archive(
            self.target,
            self.cmd.read_bytes(),
            (REPO_ROOT / "LICENSE").read_bytes(),
            (REPO_ROOT / "crates" / "wasiverse" / "README.md").read_bytes(),
            b"third-party notices\n",
        )
        self.digest = sha256(self.archive)
        text = renderer().render(
            SCRIPT.read_text(encoding="utf-8"),
            "install.ps1",
            self.version,
            [(self.name, self.digest)],
        )
        self.script = tmp / "install.ps1"
        self.script.write_text(text, encoding="utf-8")
        self.dest = tmp / "bin"
        self.files = {self.name: self.archive, "SHA256SUMS": sums_text([(self.name, self.digest)])}

    def env(self) -> dict[str, str]:
        return {k: v for k, v in clean_env().items() if k not in INSTALL_VARIABLES}

    def install(
        self, script: Path | None = None
    ) -> tuple[subprocess.CompletedProcess[str], GuestServer]:
        served = publish(self.tmp / "served", self.files)
        with serving(served, f"wasiverse-v{self.version}") as server:
            assert PWSH
            done = subprocess.run(
                [PWSH, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"]
                + ["-File", str(script or self.script)]
                + ["-BaseUrl", server.url, "-InstallDir", str(self.dest)],
                env=self.env(),
                capture_output=True,
                text=True,
                stdin=subprocess.DEVNULL,
            )
        return done, server


@pytest.fixture
def release(tmp_path: Path) -> Release:
    return Release(tmp_path)


def test_it_installs_the_command_and_the_command_runs(release: Release) -> None:
    done, server = release.install()
    assert done.returncode == 0, done.stderr
    tag = f"wasiverse-v{release.version}"
    assert server.paths == [f"/{tag}/{release.name}", f"/{tag}/SHA256SUMS"]
    assert f"sha256: {release.digest} (verified against this script's digests)" in done.stdout
    assert sorted(p.name for p in release.dest.iterdir()) == [
        "LICENSE",
        "README.md",
        "THIRD-PARTY-NOTICES.md",
        "wasiverse.exe",
    ]
    ran = subprocess.run(
        [str(release.dest / "wasiverse.exe"), "--version"],
        capture_output=True,
        stdin=subprocess.DEVNULL,
    )
    assert (ran.returncode, ran.stdout) == (0, version_line(release.cmd))


def _stopped(done: subprocess.CompletedProcess[str], release: Release) -> None:
    assert done.returncode != 0
    assert "nothing was installed" in done.stdout + done.stderr
    assert not release.dest.exists()


def test_one_changed_byte_stops_it(release: Release) -> None:
    changed = bytearray(release.archive)
    changed[len(changed) // 2] ^= 0x01
    release.files[release.name] = bytes(changed)
    done, _ = release.install()
    _stopped(done, release)
    assert sha256(bytes(changed)) in done.stdout + done.stderr


def test_a_missing_line_in_sha256sums_stops_it(release: Release) -> None:
    release.files["SHA256SUMS"] = b""
    done, _ = release.install()
    _stopped(done, release)
    assert f"has no line for {release.name}" in done.stdout + done.stderr


def test_sha256sums_that_disagrees_with_the_script_stops_it(release: Release) -> None:
    swapped = archives().make_archive(release.target, b"MZ not the command", b"", b"", b"")
    release.files[release.name] = swapped
    release.files["SHA256SUMS"] = sums_text([(release.name, sha256(swapped))])
    done, _ = release.install()
    _stopped(done, release)
    assert "and this script gives " + release.digest in done.stdout + done.stderr


@pytest.mark.parametrize("fraction", [0.2, 0.5, 0.8, 0.95])
def test_a_script_cut_mid_line_runs_nothing(release: Release, fraction: float) -> None:
    # The way a user runs it: the text is read whole and handed to Invoke-Expression.
    text = release.script.read_text(encoding="utf-8")
    cut = release.tmp / "cut.txt"
    cut.write_text(text[: int(len(text) * fraction)], encoding="utf-8")
    served = publish(release.tmp / "served", release.files)
    with serving(served, f"wasiverse-v{release.version}") as server:
        assert PWSH
        done = subprocess.run(
            [PWSH, "-NoProfile", "-NonInteractive", "-Command"]
            + [f"Get-Content -Raw -LiteralPath '{cut}' | Invoke-Expression"],
            env={
                **release.env(),
                "WASIVERSE_INSTALL_BASE_URL": server.url,
                "WASIVERSE_INSTALL_DIR": str(release.dest),
            },
            capture_output=True,
            text=True,
            stdin=subprocess.DEVNULL,
        )
    assert done.returncode != 0
    assert server.hits == 0
    assert not release.dest.exists()
