"""Deterministically package runtime, upstream, Rust crate, and CPAN LICENSES into a zip bundle."""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import tarfile
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
COMMON_LICENSES = REPO_ROOT / "guests" / "common" / "LICENSES"
FIXED_DATE = (2026, 1, 1, 0, 0, 0)

_NOTICE_PREFIXES = ("license", "licence", "copying", "notice", "copyright", "unlicense", "artistic")


def _is_notice_filename(name: str) -> bool:
    low = name.lower()
    if any(low.startswith(p) for p in _NOTICE_PREFIXES):
        return True
    return low in ("readme", "readme.md", "readme.txt", "meta.json", "meta.yml")


def _elected_spdx_note(expr: str) -> str:
    if "GPL" in expr and "Apache-2.0" in expr:
        return f"Apache-2.0 (elected from {expr}; zero GPL)"
    if "Artistic-1.0-Perl" in expr:
        return f"Artistic-1.0-Perl (elected from {expr}; zero GPL)"
    return expr


def _collect_cargo_notices(manifest_path: Path) -> list[tuple[str, bytes]]:
    proc = subprocess.run(
        [
            "cargo",
            "metadata",
            "--manifest-path",
            str(manifest_path),
            "--filter-platform",
            "wasm32-wasip1",
            "--format-version",
            "1",
            "--locked",
        ],
        cwd=manifest_path.parent,
        capture_output=True,
        text=True,
        check=True,
    )
    meta = json.loads(proc.stdout)
    entries: list[tuple[str, bytes]] = []
    inventory_lines = ["# Third-party Rust crates resolved for wasm32-wasip1\n"]
    seen_pkgs: set[tuple[str, str]] = set()
    for pkg in sorted(meta.get("packages", []), key=lambda p: (p["name"], p["version"])):
        key = (pkg["name"], pkg["version"])
        if key in seen_pkgs:
            continue
        seen_pkgs.add(key)
        lic = pkg.get("license") or pkg.get("license_file") or "UNKNOWN"
        inventory_lines.append(f"{pkg['name']} {pkg['version']}: {_elected_spdx_note(lic)}\n")
        pkg_dir = Path(pkg["manifest_path"]).parent
        if not pkg_dir.is_dir():
            continue
        for child in sorted(pkg_dir.iterdir()):
            if not child.is_file():
                continue
            low = child.name.lower()
            if any(low.startswith(p) for p in _NOTICE_PREFIXES):
                arc = f"crates/{pkg['name']}-{pkg['version']}/{child.name}"
                entries.append((arc, child.read_bytes()))
    entries.append(("THIRD-PARTY-CRATES.txt", "".join(inventory_lines).encode("utf-8")))
    return entries


def _collect_cpan_notices(
    downloads_dir: Path, cpan_xs_file: Path, cpan_pure_file: Path
) -> list[tuple[str, bytes]]:
    tarballs: list[str] = []
    for list_file in (cpan_xs_file, cpan_pure_file):
        for raw in list_file.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            tarballs.append(line.split()[0])
    entries: list[tuple[str, bytes]] = []
    inv = [
        "# Bundled CPAN distributions (electing Artistic-1.0-Perl / MIT; zero GPL)\n",
    ]
    for tb_name in sorted(set(tarballs)):
        tb_path = downloads_dir / tb_name
        inv.append(f"{tb_name}: Artistic-1.0-Perl / MIT elected\n")
        dist_stem = tb_name.removesuffix(".tar.gz").removesuffix(".tgz")
        with tarfile.open(tb_path, "r:*") as tf:
            for member in sorted(tf.getmembers(), key=lambda m: m.name):
                if not member.isfile():
                    continue
                parts = Path(member.name).parts
                if len(parts) != 2:
                    continue
                fname = parts[1]
                if _is_notice_filename(fname):
                    fh = tf.extractfile(member)
                    if fh is not None:
                        entries.append((f"cpan/{dist_stem}/{fname}", fh.read()))
    entries.append(("CPAN-LICENSES.txt", "".join(inv).encode("utf-8")))
    return entries


def pack_notices(
    guest: str,
    out_zip: Path,
    *,
    include_rust: bool = False,
    cargo_manifest: Path | None = None,
    perl_cpan: tuple[Path, Path, Path] | None = None,
) -> dict[str, object]:
    guest_dir = REPO_ROOT / "guests" / guest / "LICENSES"
    if not guest_dir.is_dir():
        raise FileNotFoundError(f"missing {guest_dir}")
    entries: dict[str, bytes] = {}
    for p in sorted(COMMON_LICENSES.iterdir()):
        if not p.is_file():
            continue
        if p.name.startswith("rust-std-") and not include_rust:
            continue
        entries[f"runtime/{p.name}"] = p.read_bytes()
    for p in sorted(guest_dir.rglob("*")):
        if p.is_file():
            rel = p.relative_to(guest_dir).as_posix()
            entries[f"{guest}/{rel}"] = p.read_bytes()
    if cargo_manifest is not None:
        for arc, data in _collect_cargo_notices(cargo_manifest):
            entries[arc] = data
    if perl_cpan is not None:
        for arc, data in _collect_cpan_notices(*perl_cpan):
            entries[arc] = data
    out_zip.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for arcname in sorted(entries):
            zi = zipfile.ZipInfo(arcname, date_time=FIXED_DATE)
            zi.external_attr = 0o644 << 16
            zf.writestr(zi, entries[arcname])
    raw = out_zip.read_bytes()
    return {
        "path": str(out_zip),
        "size_bytes": len(raw),
        "sha256": hashlib.sha256(raw).hexdigest(),
        "file_count": len(entries),
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Pack deterministic guest licence notices zip.")
    ap.add_argument("guest")
    ap.add_argument("out_zip", type=Path)
    ap.add_argument("--rust", action="store_true")
    ap.add_argument("--cargo-manifest", type=Path, default=None)
    ap.add_argument(
        "--perl-cpan",
        nargs=3,
        metavar=("DOWNLOADS_DIR", "CPAN_XS", "CPAN_PURE"),
        type=Path,
        default=None,
    )
    ns = ap.parse_args()
    info = pack_notices(
        ns.guest,
        ns.out_zip,
        include_rust=ns.rust,
        cargo_manifest=ns.cargo_manifest,
        perl_cpan=tuple(ns.perl_cpan) if ns.perl_cpan else None,
    )
    print(json.dumps(info))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
