"""Which crate may do what: the engine and the system-call layer link no network client, and
only the catalogue's store downloads."""

from __future__ import annotations

import re
import subprocess
import tomllib
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[1]

# Crates that open network connections, by any route a Rust program commonly takes.
NETWORK_CLIENTS = frozenset(
    {
        "ureq",
        "reqwest",
        "hyper",
        "hyper-util",
        "curl",
        "isahc",
        "attohttpc",
        "rustls",
        "native-tls",
        "openssl",
        "socket2",
        "mio",
        "tokio",
    }
)


def features(package: str) -> str:
    """Every feature of `package` but `all-arch`, which only adds Wasmtime's other targets."""
    manifest = tomllib.loads((REPO_ROOT / "crates" / package / "Cargo.toml").read_text())
    return ",".join(sorted(f for f in manifest.get("features", {}) if f != "all-arch"))


def linked_crates(package: str) -> set[str]:
    """The names of every crate `package` links in a normal build, with its features on."""
    tree = subprocess.run(
        [
            "cargo",
            "tree",
            "-p",
            package,
            "-e",
            "normal",
            "--features",
            features(package),
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--offline",
        ],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return {line.split()[0] for line in tree.splitlines() if line.strip()}


@pytest.mark.parametrize("package", ["wasiverse-core", "wasiverse-wasi-p1"])
def test_the_engine_and_the_system_calls_link_no_network_client(package: str) -> None:
    linked = linked_crates(package)
    assert package in linked
    assert linked & NETWORK_CLIENTS == set()


def test_the_catalogues_store_is_what_downloads() -> None:
    assert "ureq" in linked_crates("wasiverse-catalog")


# The bindings and the command are to be clients of the front door, `wasiverse`, alone. Where one
# still reaches past it, into the crates below, each use is listed here by the file that makes
# it. The list may only shrink: a new use fails, and so does a use that is gone but still listed,
# so the list always shows how far the line still is.
LOWER_CRATES = ("wasiverse_core", "wasiverse_catalog", "wasiverse_manifest", "wasiverse_wasi_p1")
CLIENTS = {
    "the Python binding": "crates/wasiverse-py",
    "the Node binding": "crates/wasiverse-node",
    "the command": "crates/wasiverse/src/cli",
}
STILL_REACHING_PAST: dict[str, dict[str, list[str]]] = {
    "the Node binding": {
        "wasiverse_core": [
            "crates/wasiverse-node/Cargo.toml",
            "crates/wasiverse-node/src/process.rs",
        ],
    },
    "the Python binding": {
        "wasiverse_catalog": [
            "crates/wasiverse-py/Cargo.toml",
            "crates/wasiverse-py/src/front.rs",
            "crates/wasiverse-py/src/lib.rs",
        ],
        "wasiverse_core": [
            "crates/wasiverse-py/Cargo.toml",
            "crates/wasiverse-py/src/convert.rs",
            "crates/wasiverse-py/src/front.rs",
            "crates/wasiverse-py/src/front_session.rs",
            "crates/wasiverse-py/src/lib.rs",
            "crates/wasiverse-py/src/snapshot.rs",
        ],
        "wasiverse_manifest": [
            "crates/wasiverse-py/Cargo.toml",
            "crates/wasiverse-py/src/front.rs",
            "crates/wasiverse-py/src/lib.rs",
        ],
        "wasiverse_wasi_p1": [
            "crates/wasiverse-py/Cargo.toml",
            "crates/wasiverse-py/src/convert.rs",
        ],
    },
    "the command": {
        "wasiverse_catalog": [
            "crates/wasiverse/src/cli/compile.rs",
            "crates/wasiverse/src/cli/download.rs",
            "crates/wasiverse/src/cli/packages.rs",
            "crates/wasiverse/src/cli/run.rs",
            "crates/wasiverse/src/cli/verify.rs",
        ],
        "wasiverse_core": [
            "crates/wasiverse/src/cli/args.rs",
            "crates/wasiverse/src/cli/compile.rs",
            "crates/wasiverse/src/cli/download.rs",
            "crates/wasiverse/src/cli/main.rs",
            "crates/wasiverse/src/cli/run.rs",
            "crates/wasiverse/src/cli/verify.rs",
        ],
        "wasiverse_manifest": [
            "crates/wasiverse/src/cli/args.rs",
            "crates/wasiverse/src/cli/catalog.rs",
            "crates/wasiverse/src/cli/compile.rs",
            "crates/wasiverse/src/cli/download.rs",
            "crates/wasiverse/src/cli/main.rs",
        ],
    },
}


def direct_uses(folder: str) -> dict[str, list[str]]:
    """For each lower crate, the files under `folder` that name it, and the client's own
    Cargo.toml when it depends on it."""
    root = REPO_ROOT / folder
    uses: dict[str, list[str]] = {}
    for path in sorted(root.rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        for crate in LOWER_CRATES:
            if re.search(rf"\b{crate}\b", text):
                uses.setdefault(crate, []).append(path.relative_to(REPO_ROOT).as_posix())
    manifest = root / "Cargo.toml"
    if manifest.is_file():
        dependencies = tomllib.loads(manifest.read_text(encoding="utf-8")).get("dependencies", {})
        for crate in LOWER_CRATES:
            if crate.replace("_", "-") in dependencies:
                uses.setdefault(crate, []).append(manifest.relative_to(REPO_ROOT).as_posix())
    return {crate: sorted(files) for crate, files in sorted(uses.items())}


@pytest.mark.parametrize("client", sorted(CLIENTS))
def test_the_bindings_and_the_command_reach_past_the_front_door_no_further(client: str) -> None:
    found = direct_uses(CLIENTS[client])
    listed = STILL_REACHING_PAST.get(client, {})
    new = {c: sorted(set(f) - set(listed.get(c, []))) for c, f in found.items()}
    gone = {c: sorted(set(f) - set(found.get(c, []))) for c, f in listed.items()}
    new = {c: f for c, f in new.items() if f}
    gone = {c: f for c, f in gone.items() if f}
    assert not new, f"{client} reaches past the front door in new places: {new}"
    assert not gone, f"{client} no longer reaches these; take them off the list: {gone}"
