"""The signing of the macOS and Windows commands, checked here with no certificate, no macOS and no
Windows: the entitlements file, the secrets check, the Windows signer against a stand-in signer for
each service, the notarization check against a made-up notary log, the signature judgement against
made-up `codesign` output, and the macOS signing script against stand-in Apple tools."""

from __future__ import annotations

import importlib.util
import os
import plistlib
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import pytest

from tests_wasiverse._fixtures import REPO_ROOT

SIGNING = REPO_ROOT / "release" / "signing"
TAG = "refs/tags/wasiverse-v0.1.0"
MACOS_SECRETS = (
    "APPLE_DEVELOPER_ID_P12",
    "APPLE_DEVELOPER_ID_P12_PASSWORD",
    "APPLE_TEAM_ID",
    "APPLE_NOTARY_KEY_P8",
    "APPLE_NOTARY_KEY_ID",
    "APPLE_NOTARY_ISSUER_ID",
)
WINDOWS_SECRETS = {
    "trusted-signing": (
        "AZURE_TENANT_ID",
        "AZURE_CLIENT_ID",
        "AZURE_SUBSCRIPTION_ID",
        "TRUSTED_SIGNING_ENDPOINT",
        "TRUSTED_SIGNING_ACCOUNT",
        "TRUSTED_SIGNING_PROFILE",
    ),
    "ca-cloud-hsm": (
        "WINDOWS_SIGNING_API_KEY",
        "WINDOWS_SIGNING_CREDENTIAL",
        "WINDOWS_SIGNING_CERTIFICATE_ID",
    ),
    "azure-key-vault": (
        "AZURE_TENANT_ID",
        "AZURE_CLIENT_ID",
        "AZURE_KEY_VAULT_URL",
        "AZURE_KEY_VAULT_CERTIFICATE",
    ),
}
SERVICE_VARIABLE = "WASIVERSE_WINDOWS_SIGNING_SERVICE"
EVERY_SECRET = sorted(set(MACOS_SECRETS).union(*WINDOWS_SECRETS.values()))


def load(name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(f"signing_{name}", SIGNING / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def clean_env(**values: str) -> dict[str, str]:
    """The test's environment with no signing secret in it, then `values`."""
    env = {k: v for k, v in os.environ.items() if k not in EVERY_SECRET and k != SERVICE_VARIABLE}
    env.update(values)
    return env


def run(script: str, *args: str, env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-I", str(SIGNING / script), *args],
        capture_output=True,
        text=True,
        env=env,
        cwd=REPO_ROOT,
    )


# The entitlements


def test_the_entitlements_hold_exactly_unsigned_executable_memory() -> None:
    # The engine maps its code read-write without MAP_JIT and then turns it read-execute, so the
    # hardened runtime must allow unsigned executable memory, and nothing else is asked for.
    doc = plistlib.loads((SIGNING / "wasiverse.entitlements").read_bytes())
    assert doc == {"com.apple.security.cs.allow-unsigned-executable-memory": True}


# The secrets check


def test_the_secrets_check_names_every_empty_macos_secret_on_a_tag(tmp_path: Path) -> None:
    values = {name: "x" for name in MACOS_SECRETS}
    values["APPLE_TEAM_ID"] = ""
    values["APPLE_NOTARY_KEY_P8"] = "  "
    done = run("check_secrets.py", "--ref", TAG, "--platform", "macos", env=clean_env(**values))
    assert done.returncode == 1, done.stdout + done.stderr
    assert "APPLE_TEAM_ID" in done.stderr
    assert "APPLE_NOTARY_KEY_P8" in done.stderr
    for name in MACOS_SECRETS:
        if name not in ("APPLE_TEAM_ID", "APPLE_NOTARY_KEY_P8"):
            assert name not in done.stderr, name
    full = run(
        "check_secrets.py",
        "--ref",
        TAG,
        "--platform",
        "macos",
        env=clean_env(**{name: "x" for name in MACOS_SECRETS}),
    )
    assert full.returncode == 0, full.stdout + full.stderr


def test_the_secrets_check_on_a_runner_lane_tag_is_the_same() -> None:
    ref = "refs/tags/sec-runner-2026-12-17"
    done = run("check_secrets.py", "--ref", ref, "--platform", "macos", env=clean_env())
    assert done.returncode == 1
    for name in MACOS_SECRETS:
        assert name in done.stderr, name


@pytest.mark.parametrize("service", ["", "trusted_signing", "pfx"])
def test_an_empty_or_unknown_windows_service_is_named_on_a_tag(service: str) -> None:
    values = {name: "x" for names in WINDOWS_SECRETS.values() for name in names}
    env = clean_env(**values, **{SERVICE_VARIABLE: service})
    done = run("check_secrets.py", "--ref", TAG, "--platform", "windows", env=env)
    assert done.returncode == 1, done.stdout + done.stderr
    assert SERVICE_VARIABLE in done.stderr
    for known in WINDOWS_SECRETS:
        assert known in done.stderr, known


@pytest.mark.parametrize("service", sorted(WINDOWS_SECRETS))
def test_each_windows_service_needs_its_own_secrets_alone(service: str) -> None:
    own = WINDOWS_SECRETS[service]
    env = clean_env(**{SERVICE_VARIABLE: service})
    done = run("check_secrets.py", "--ref", TAG, "--platform", "windows", env=env)
    assert done.returncode == 1
    named = {name for name in EVERY_SECRET if name in done.stderr}
    assert named == set(own)
    env = clean_env(**{SERVICE_VARIABLE: service}, **{name: "x" for name in own})
    done = run("check_secrets.py", "--ref", TAG, "--platform", "windows", env=env)
    assert done.returncode == 0, done.stdout + done.stderr


@pytest.mark.parametrize("ref", ["refs/heads/dev", "refs/heads/main", ""])
def test_a_dispatch_is_unsigned_and_says_so(ref: str, tmp_path: Path) -> None:
    summary = tmp_path / "summary.md"
    for platform in ("macos", "windows"):
        done = run(
            "check_secrets.py",
            "--ref",
            ref,
            "--platform",
            platform,
            "--summary",
            str(summary),
            env=clean_env(),
        )
        assert done.returncode == 0, done.stdout + done.stderr
        assert done.stdout.strip() == "unsigned: a dispatch run publishes nothing"
    text = summary.read_text(encoding="utf-8")
    assert text.count("unsigned: a dispatch run publishes nothing") == 2


def test_the_secrets_check_prints_no_value() -> None:
    values = {name: f"value-of-{name}" for name in MACOS_SECRETS}
    values["APPLE_TEAM_ID"] = ""
    done = run("check_secrets.py", "--ref", TAG, "--platform", "macos", env=clean_env(**values))
    assert done.returncode == 1
    assert "value-of-" not in done.stdout + done.stderr
