"""Check that the signing secrets are there before a tag signs anything.

    python3 -I release/signing/check_secrets.py --ref <GITHUB_REF> [--platform macos|windows]
        [--summary <file>]

On a tag (`--ref` starting `refs/tags/`), which needs `--platform`, every secret the platform's
signing needs must be set and not blank in the environment this runs in, where the job's `env:`
puts them from the `signing` environment. Every empty one is named on its own line and the exit
status is 1: the run is red and nothing is published, never an unsigned release. A secret's value
is never printed.

Two repository variables say whose signature a release carries, so that every job after the
signing can judge it: `WASIVERSE_APPLE_TEAM_ID`, the Apple team id, and `WASIVERSE_WINDOWS_SIGNER`,
the Windows signing certificate's common name. Both are public, as every signature shows them. On a
tag the platform's variable must be set, and for macOS it must equal the `APPLE_TEAM_ID` secret;
when they differ the script says so and prints neither.

macOS needs Apple's Developer ID certificate and its password, the team id, and the App Store
Connect API key with its key id and issuer id. Windows needs the secrets of one signing service,
named by the repository variable `WASIVERSE_WINDOWS_SIGNING_SERVICE`, which the job puts in its
environment under the same name: `trusted-signing` (Microsoft's Trusted Signing),
`ca-cloud-hsm` (a certificate authority's cloud HSM) or `azure-key-vault` (Azure Key Vault with
a certificate authority's certificate). An empty or unknown service is named and fails too. No
certificate authority is chosen yet, so `ca-cloud-hsm` fails in one line before anything else: its
tool, its pin and its command line are added by a reviewed change once one is.

Any other ref is a dispatch run, which signs nothing and publishes nothing: the script prints
`unsigned: a dispatch run publishes nothing` (and appends it to `--summary`, the run's summary
page) and exits 0. Standard library only, and Python 3.9 or later, as a runner's own Python runs
it from a checkout of this folder alone.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

UNSIGNED = "unsigned: a dispatch run publishes nothing"
SERVICE_VARIABLE = "WASIVERSE_WINDOWS_SIGNING_SERVICE"
TEAM_VARIABLE = "WASIVERSE_APPLE_TEAM_ID"
SIGNER_VARIABLE = "WASIVERSE_WINDOWS_SIGNER"
# A service whose secret names are known but which no tag can sign with yet, and why.
UNCHOSEN = {
    "ca-cloud-hsm": (
        "ca-cloud-hsm cannot sign: the certificate authority is not chosen, so its signing tool, "
        "its pin and its command line are not written; a reviewed change adds them"
    ),
}
MACOS = (
    "APPLE_DEVELOPER_ID_P12",
    "APPLE_DEVELOPER_ID_P12_PASSWORD",
    "APPLE_TEAM_ID",
    "APPLE_NOTARY_KEY_P8",
    "APPLE_NOTARY_KEY_ID",
    "APPLE_NOTARY_ISSUER_ID",
)
WINDOWS = {
    "trusted-signing": (
        "AZURE_TENANT_ID",
        "AZURE_CLIENT_ID",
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
EVERY_SECRET = tuple(sorted(set(MACOS).union(*WINDOWS.values())))


class SigningSetupError(Exception):
    """The signing cannot start: a service is not named, or a secret is empty."""


def windows_service(environ: dict[str, str]) -> str:
    """The Windows signing service the owner chose, or an error naming the variable."""
    service = environ.get(SERVICE_VARIABLE, "").strip()
    if service not in WINDOWS:
        shown = repr(service) if service else "empty"
        known = ", ".join(sorted(WINDOWS))
        raise SigningSetupError(
            f"the repository variable {SERVICE_VARIABLE} is {shown}; it must name one of {known}"
        )
    if service in UNCHOSEN:
        raise SigningSetupError(UNCHOSEN[service])
    return service


def needed(platform: str, environ: dict[str, str]) -> tuple[str, ...]:
    """The secrets the platform's signing reads."""
    if platform == "macos":
        return MACOS
    return WINDOWS[windows_service(environ)]


def empty(names: tuple[str, ...], environ: dict[str, str]) -> list[str]:
    return [name for name in names if not environ.get(name, "").strip()]


def identity_problems(platform: str, environ: dict[str, str]) -> list[str]:
    """What is wrong with the variables that name the release's signer; never their values."""
    variable = TEAM_VARIABLE if platform == "macos" else SIGNER_VARIABLE
    value = environ.get(variable, "").strip()
    if not value:
        return [f"the repository variable {variable} is empty"]
    secret = environ.get("APPLE_TEAM_ID", "").strip()
    if platform == "macos" and secret and value != secret:
        return [f"the repository variable {variable} and the secret APPLE_TEAM_ID differ"]
    return []


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--ref", required=True)
    parser.add_argument("--platform", choices=("macos", "windows"))
    parser.add_argument("--summary", type=Path)
    ns = parser.parse_args(argv)
    if not ns.ref.startswith("refs/tags/"):
        print(UNSIGNED)
        if ns.summary:
            with ns.summary.open("a", encoding="utf-8") as handle:
                handle.write(f"{UNSIGNED}\n")
        return 0
    tag = ns.ref[len("refs/tags/") :]
    if ns.platform is None:
        print(f"ERROR: {tag} is a tag; --platform names whose secrets to check", file=sys.stderr)
        return 1
    environ = dict(os.environ)
    try:
        missing = empty(needed(ns.platform, environ), environ)
    except SigningSetupError as error:
        print(f"ERROR: {error}; {tag} signs nothing and publishes nothing", file=sys.stderr)
        return 1
    problems = [f"the secret {name} is empty in the environment signing" for name in missing]
    problems += identity_problems(ns.platform, environ)
    for problem in problems:
        print(f"ERROR: {problem}", file=sys.stderr)
    if problems:
        print(f"ERROR: {tag} signs nothing and publishes nothing", file=sys.stderr)
        return 1
    print(f"every {ns.platform} signing secret is set for {tag}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
