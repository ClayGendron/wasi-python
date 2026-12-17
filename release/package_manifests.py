"""Write the Homebrew formula, the winget manifest and the Scoop manifest for one release.

    python3 -I release/package_manifests.py <version> <ARCHIVE_SHA256SUMS> <out>

It reads the release's archive names from `release/archives.py` and their SHA-256 digests from
`ARCHIVE_SHA256SUMS`, and writes five files:

    <out>/wasiverse.rb                                    Homebrew: macOS, Linux (glibc)
    <out>/winget/ClayGendron.Wasiverse.yaml               winget: the version file
    <out>/winget/ClayGendron.Wasiverse.installer.yaml     winget: the x64 and arm64 zips
    <out>/winget/ClayGendron.Wasiverse.locale.en-US.yaml  winget: the default locale
    <out>/wasiverse.json                                  Scoop: 64bit and arm64

Every address names the release's own tag, `wasiverse-v<version>`. Homebrew's `livecheck` and
Scoop's `checkver` read the repository's tags and keep those that start `wasiverse-v`, since the
repository's other tags are another product's. Scoop reads the first page of the repository's
tags only, so a run of other tags after the last wasiverse one hides it from Scoop's check; the
bucket's automatic updates are the owner's to watch. The release attaches these files; putting
them in a tap, in winget's repository or in a Scoop bucket is done by hand. An archive the sums
lack makes it fail, naming each one, and write nothing. Standard library only.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import re
import sys
from pathlib import Path
from types import ModuleType

HERE = Path(__file__).resolve().parent
REPOSITORY = "https://github.com/ClayGendron/wasi-python"
HOMEPAGE = "https://claygendron.github.io/wasi-python/wasiverse/"
DESCRIPTION = "Run WebAssembly programs such as Python, jq and ripgrep in a sandbox"
LICENSE = "Apache-2.0"
PUBLISHER = "Clay Gendron"
IDENTIFIER = "ClayGendron.Wasiverse"
WINGET_SCHEMA = "1.6.0"
TAG_REGEX = r"^wasiverse-v(\d+(?:\.\d+)*)$"
# Anchored to the tag's link and its closing quote, so `wasiverse-v0.3.0-rc1` is not read as 0.3.0.
SCOOP_REGEX = r"/releases/tag/wasiverse-v([\d.]+)\""

# (Homebrew's outer block, its inner block, the Rust target) per archive the formula names.
BREW = (
    ("on_macos", "on_arm", "aarch64-apple-darwin"),
    ("on_macos", "on_intel", "x86_64-apple-darwin"),
    ("on_linux", "on_arm", "aarch64-unknown-linux-gnu"),
    ("on_linux", "on_intel", "x86_64-unknown-linux-gnu"),
)
# (winget's architecture, Scoop's architecture, the Rust target).
WINDOWS = (
    ("x64", "64bit", "x86_64-pc-windows-msvc"),
    ("arm64", "arm64", "aarch64-pc-windows-msvc"),
)


def _archives() -> ModuleType:
    spec = importlib.util.spec_from_file_location("archives", HERE / "archives.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules.setdefault("archives", module)
    spec.loader.exec_module(module)
    return module


VERSION = re.compile(r"[0-9A-Za-z][0-9A-Za-z.+-]*")
NAME = re.compile(r"[0-9A-Za-z][0-9A-Za-z._+-]*")
DIGEST = re.compile(r"[0-9a-f]{64}")


def check(version: str, digests: dict[str, tuple[str, str]]) -> None:
    """Refuse a version, an archive name or a digest outside its own pattern: each is written
    into a quoted string of Ruby, YAML or JSON, so a quote or a line break must not reach it."""
    if not VERSION.fullmatch(version):
        raise ValueError(f"{version!r} is not a version")
    for name, digest in digests.values():
        if not NAME.fullmatch(name) or not DIGEST.fullmatch(digest):
            raise ValueError(f"{name!r} {digest!r} is not an archive name and its SHA-256")


def download_url(version: str, name: str) -> str:
    return f"{REPOSITORY}/releases/download/wasiverse-v{version}/{name}"


def homebrew(version: str, digests: dict[str, tuple[str, str]]) -> str:
    """The formula; `digests` maps a target to its archive's name and SHA-256."""
    check(version, digests)
    out = [
        "# The wasiverse command, from the release's archives. Written by the release.",
        "class Wasiverse < Formula",
        f'  desc "{DESCRIPTION}"',
        f'  homepage "{HOMEPAGE}"',
        f'  version "{version}"',
        f'  license "{LICENSE}"',
        "",
        "  livecheck do",
        f'    url "{REPOSITORY}.git"',
        "    strategy :git",
        f"    regex(/{TAG_REGEX}/)",
        "  end",
    ]
    for outer in ("on_macos", "on_linux"):
        out += ["", f"  {outer} do"]
        for o, inner, target in BREW:
            if o != outer:
                continue
            name, digest = digests[target]
            out += [
                f"    {inner} do",
                f'      url "{download_url(version, name)}"',
                f'      sha256 "{digest}"',
                "    end",
            ]
        out.append("  end")
    out += [
        "",
        "  def install",
        '    bin.install "wasiverse"',
        "  end",
        "",
        "  test do",
        '    assert_match version.to_s, shell_output("#{bin}/wasiverse --version")',
        "  end",
        "end",
    ]
    return "\n".join(out) + "\n"


def _yaml(kind: str, lines: list[str]) -> str:
    head = f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{WINGET_SCHEMA}"
    return "\n".join([head + ".schema.json", "", *lines]) + "\n"


def winget(version: str, digests: dict[str, tuple[str, str]]) -> dict[str, str]:
    """The three files of the winget manifest, by file name."""
    check(version, digests)
    ids = [f"PackageIdentifier: {IDENTIFIER}", f"PackageVersion: {version}"]
    installers = []
    for arch, _, target in WINDOWS:
        name, digest = digests[target]
        installers += [
            f"  - Architecture: {arch}",
            f"    InstallerUrl: {download_url(version, name)}",
            f"    InstallerSha256: {digest.upper()}",
        ]
    return {
        f"{IDENTIFIER}.yaml": _yaml(
            "version",
            [
                *ids,
                "DefaultLocale: en-US",
                "ManifestType: version",
                f"ManifestVersion: {WINGET_SCHEMA}",
            ],
        ),
        f"{IDENTIFIER}.installer.yaml": _yaml(
            "installer",
            [
                *ids,
                "InstallerType: zip",
                "NestedInstallerType: portable",
                "NestedInstallerFiles:",
                "  - RelativeFilePath: wasiverse.exe",
                "    PortableCommandAlias: wasiverse",
                "Installers:",
                *installers,
                "ManifestType: installer",
                f"ManifestVersion: {WINGET_SCHEMA}",
            ],
        ),
        f"{IDENTIFIER}.locale.en-US.yaml": _yaml(
            "defaultLocale",
            [
                *ids,
                "PackageLocale: en-US",
                f"Publisher: {PUBLISHER}",
                "PackageName: wasiverse",
                f"PackageUrl: {HOMEPAGE}",
                f"License: {LICENSE}",
                f"LicenseUrl: {REPOSITORY}/blob/main/LICENSE",
                f"ShortDescription: {DESCRIPTION}.",
                "Moniker: wasiverse",
                "Tags:",
                "  - webassembly",
                "  - wasi",
                "  - sandbox",
                "ManifestType: defaultLocale",
                f"ManifestVersion: {WINGET_SCHEMA}",
            ],
        ),
    }


def scoop(version: str, digests: dict[str, tuple[str, str]]) -> str:
    """The Scoop manifest. Its `autoupdate` addresses are the archive names with Scoop's
    `$version` in place of the version."""
    check(version, digests)
    arch = {}
    auto = {}
    for _, scoop_arch, target in WINDOWS:
        name, digest = digests[target]
        arch[scoop_arch] = {"url": download_url(version, name), "hash": digest}
        auto[scoop_arch] = {"url": download_url("$version", f"wasiverse-$version-{target}.zip")}
    manifest = {
        "version": version,
        "description": DESCRIPTION + ".",
        "homepage": HOMEPAGE,
        "license": LICENSE,
        "architecture": arch,
        "bin": "wasiverse.exe",
        "checkver": {"url": f"{REPOSITORY}/tags", "regex": SCOOP_REGEX},
        "autoupdate": {
            "architecture": auto,
            "hash": {"url": f"{REPOSITORY}/releases/download/wasiverse-v$version/SHA256SUMS"},
        },
    }
    return json.dumps(manifest, indent=4) + "\n"


def manifests(version: str, sums_text: str) -> dict[str, str]:
    """Every file to write, by its path under the output folder."""
    archives = _archives()
    sums = archives.read_sums(sums_text)
    targets = [t for _, _, t in BREW] + [t for _, _, t in WINDOWS]
    pairs = archives.needed_sums(sums, version, targets)
    digests = dict(zip(targets, pairs, strict=True))
    files = {"wasiverse.rb": homebrew(version, digests)}
    files.update({f"winget/{n}": text for n, text in winget(version, digests).items()})
    files["wasiverse.json"] = scoop(version, digests)
    return files


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("version")
    parser.add_argument("sums", type=Path, help="the release's ARCHIVE_SHA256SUMS")
    parser.add_argument("out", type=Path, help="folder for the manifests")
    ns = parser.parse_args(argv)
    try:
        files = manifests(ns.version, ns.sums.read_text(encoding="utf-8"))
    except (ValueError, OSError) as e:
        print(f"package_manifests: {e}", file=sys.stderr)
        return 1
    for rel, text in files.items():
        path = ns.out / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        print(path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
