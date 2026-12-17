"""Sign the Windows commands with the signing service the owner chose.

    python -I release/signing/sign_windows.py <service> --tools <folder> [--pins <file>]
        [--signtool <signtool.exe>] <file>...

A publicly trusted code-signing key lives in hardware, so no key file sits in a secret: a service
holds the key and signs. The workflow calls this one script with the service named by the
repository variable `WASIVERSE_WINDOWS_SIGNING_SERVICE`, so it does not change with the choice:

    trusted-signing   Microsoft's Trusted Signing. `signtool.exe` from the runner's Windows SDK
                      signs through Microsoft's client library (`Azure.CodeSigning.Dlib.dll`, from
                      its NuGet package, pinned), which signs in with the job's OIDC token as the
                      federated credential's workload identity. RFC 3161 timestamp from Microsoft.
    ca-cloud-hsm      A certificate authority's cloud HSM, through that authority's own signing
                      tool, pinned. Which authority is the owner's choice, so its tool is pinned,
                      and its command line written, when that choice is made.
    azure-key-vault   Azure Key Vault holding a certificate authority's certificate, through
                      AzureSignTool, pinned; the job's OIDC token is exchanged for a Key Vault
                      access token. RFC 3161 timestamp.

Each service's command runs with that service's secrets alone: the other services' secrets, the
macOS ones and the runner's OIDC request token are removed from its environment. Every secret is
read from this process's environment, where the job's `env:` puts it; none is printed, and a
token is masked in the log before it is used. The OIDC token file and the signing metadata live
in a temporary folder removed when the signing ends.

Every tool downloaded is pinned in `release/signing/SHA256SUMS` (`<sha256>  <name>  <https
address>`), checked before use, and kept in `--tools`; a file already there with another digest
is refused. A service whose tool has no pin there fails, in one line naming the pin the owner
must supply, before anything is signed. An unknown service and an empty secret fail too.

Standard library only, and Python 3.9 or later, as the runner's own Python runs it from a checkout
of this folder alone.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile
import zipfile
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from types import ModuleType
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
PINS = HERE / "SHA256SUMS"
DIGEST = re.compile(r"[0-9a-f]{64}")
TIMEOUT = 120
TRUSTED_SIGNING_CLIENT = "microsoft.trusted.signing.client.1.0.95.nupkg"
CA_SIGNING_TOOL = "ca-signing-tool"
AZURE_SIGN_TOOL = "AzureSignTool-x64.exe"
# Microsoft's timestamp authority, the one its Trusted Signing client documents.
TRUSTED_SIGNING_TIMESTAMP = "http://timestamp.acs.microsoft.com"
# A public RFC 3161 timestamp authority for a Key Vault certificate; the certificate
# authority that issued the certificate may name its own, which then replaces this.
KEY_VAULT_TIMESTAMP = "http://timestamp.digicert.com"
OIDC_AUDIENCE = "api://AzureADTokenExchange"
AUTHORITY = "https://login.microsoftonline.com"
KEY_VAULT_SCOPE = "https://vault.azure.net/.default"
LOOPBACK = ("127.0.0.1", "localhost", "::1")
# What the owner supplies for a tool not yet pinned, by the tool's name in the pins file.
OWNER_SUPPLIES = {
    CA_SIGNING_TOOL: (
        "the owner chooses the certificate authority and supplies its signing tool's https "
        "address and SHA-256 there, with the tool's command line in sign_windows.py"
    ),
    AZURE_SIGN_TOOL: (
        "the owner supplies the https address and SHA-256 of AzureSignTool's x64 release "
        "executable there, read from its release page"
    ),
}
REQUEST_VARIABLES = ("ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_ID_TOKEN_REQUEST_TOKEN")


class SigningError(Exception):
    """The signing cannot go on; the message says why in one line."""


def _secrets_module() -> ModuleType:
    spec = importlib.util.spec_from_file_location("check_secrets", HERE / "check_secrets.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


SECRETS = _secrets_module()


def pin(name: str, text: str, where: str = "release/signing/SHA256SUMS") -> tuple[str, str]:
    """(digest, address) of one name in the pins file."""
    found = []
    for line in text.splitlines():
        parts = line.split()
        if len(parts) >= 3 and not parts[0].startswith("#") and parts[1] == name:
            found.append((parts[0], parts[2]))
    if not found:
        hint = OWNER_SUPPLIES.get(name, "the owner supplies its https address and SHA-256 there")
        raise SigningError(f"{where} pins no {name}: {hint}")
    if len(found) > 1:
        raise SigningError(f"{where} pins {name} {len(found)} times, not once")
    digest, address = found[0]
    if not DIGEST.fullmatch(digest):
        raise SigningError(f"{where} gives {name} no SHA-256: {digest!r}")
    if not address.startswith("https://"):
        raise SigningError(f"{where} gives {name} an address that is not https: {address!r}")
    return digest, address


def tool(name: str, text: str, tools: Path, where: str) -> Path:
    """The pinned file `name` in `tools`, downloaded over https and checked when absent."""
    digest, address = pin(name, text, where)
    dest = tools / name
    if dest.is_file():
        got = hashlib.sha256(dest.read_bytes()).hexdigest()
        if got != digest:
            raise SigningError(f"{dest} has SHA-256 {got}; its pin gives {digest}")
        return dest
    request = Request(address, headers={"User-Agent": "wasiverse-release"})
    with urlopen(request, timeout=TIMEOUT) as response:
        if not str(response.geturl()).startswith("https://"):
            raise SigningError(f"{name} was redirected off https: {response.geturl()}")
        data = response.read()
    got = hashlib.sha256(data).hexdigest()
    if got != digest:
        raise SigningError(f"{name} downloaded with SHA-256 {got}; its pin gives {digest}")
    tools.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
    dest.chmod(0o755)
    return dest


def checked_url(url: str) -> str:
    """`url` when it is https, or http to a loopback address."""
    parts = urlsplit(url)
    if parts.scheme == "https" or (parts.scheme == "http" and parts.hostname in LOOPBACK):
        return url
    raise SigningError(f"refusing a token address that is not https: {url!r}")


def mask(value: str) -> None:
    """Ask the runner to hide `value` wherever the log would show it."""
    print(f"::add-mask::{value}", flush=True)


def read_json(request: Request) -> dict[str, object]:
    with urlopen(request, timeout=TIMEOUT) as response:
        doc = json.loads(response.read().decode("utf-8"))
    if not isinstance(doc, dict):
        raise SigningError(f"{request.full_url} answered with no JSON object")
    return doc


def github_oidc_token(environ: dict[str, str]) -> str:
    """The job's OIDC token for Microsoft's token exchange."""
    url = environ.get("ACTIONS_ID_TOKEN_REQUEST_URL", "")
    bearer = environ.get("ACTIONS_ID_TOKEN_REQUEST_TOKEN", "")
    if not url or not bearer:
        raise SigningError("the job has no OIDC token to request: it needs id-token: write")
    joiner = "&" if "?" in url else "?"
    full = checked_url(f"{url}{joiner}audience={quote(OIDC_AUDIENCE, safe='')}")
    doc = read_json(Request(full, headers={"Authorization": f"bearer {bearer}"}))
    token = doc.get("value")
    if not isinstance(token, str) or not token:
        raise SigningError("the OIDC token request answered with no token")
    mask(token)
    return token


def key_vault_access_token(environ: dict[str, str], assertion: str) -> str:
    """A Key Vault access token for the federated credential, given the job's OIDC token."""
    authority = environ.get("AZURE_AUTHORITY_HOST", "").strip() or AUTHORITY
    tenant = quote(environ["AZURE_TENANT_ID"], safe="")
    url = checked_url(f"{authority.rstrip('/')}/{tenant}/oauth2/v2.0/token")
    form = {
        "client_id": environ["AZURE_CLIENT_ID"],
        "scope": KEY_VAULT_SCOPE,
        "grant_type": "client_credentials",
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion,
    }
    body = urlencode(form).encode("utf-8")
    headers = {"Content-Type": "application/x-www-form-urlencoded"}
    doc = read_json(Request(url, data=body, headers=headers, method="POST"))
    token = doc.get("access_token")
    if not isinstance(token, str) or not token:
        raise SigningError("Microsoft's token endpoint answered with no access token")
    mask(token)
    return token


def child_environment(service: str, environ: dict[str, str]) -> dict[str, str]:
    """This process's environment less every signing secret, then the service's own."""
    dropped = set(SECRETS.EVERY_SECRET) | set(REQUEST_VARIABLES)
    env = {k: v for k, v in environ.items() if k not in dropped}
    for name in SECRETS.WINDOWS[service]:
        env[name] = environ[name]
    return env


def find_signtool() -> Path:
    """The newest x64 `signtool.exe` of the runner's Windows 10 SDK, 10.0.22621 or later, as
    Microsoft's client library needs."""
    base = os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")
    root = Path(base) / "Windows Kits" / "10" / "bin"

    def version(path: Path) -> tuple[int, ...]:
        return tuple(int(x) for x in path.parent.parent.name.split(".") if x.isdigit())

    found = sorted(root.glob("10.*/x64/signtool.exe"), key=version)
    if not found or version(found[-1]) < (10, 0, 22621):
        raise SigningError(f"no signtool.exe of SDK 10.0.22621 or later under {root}")
    return found[-1]


@contextmanager
def private_folder() -> Iterator[Path]:
    """A temporary folder under the runner's own, removed when the signing ends."""
    base = os.environ.get("RUNNER_TEMP") or None
    with tempfile.TemporaryDirectory(prefix="wasiverse-signing-", dir=base) as folder:
        yield Path(folder)


def trusted_signing_client(text: str, tools: Path, where: str) -> Path:
    """Microsoft's x64 client library, unpacked from its pinned NuGet package."""
    package = tool(TRUSTED_SIGNING_CLIENT, text, tools, where)
    out = tools / "trusted-signing-client"
    out.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(package) as z:
        for member in z.namelist():
            if member.startswith("bin/x64/") and not member.endswith("/"):
                # Each file by its own name in one folder, so no member can write elsewhere.
                (out / Path(member).name).write_bytes(z.read(member))
    dlib = out / "Azure.CodeSigning.Dlib.dll"
    if not dlib.is_file():
        raise SigningError(f"{TRUSTED_SIGNING_CLIENT} holds no bin/x64/Azure.CodeSigning.Dlib.dll")
    return dlib


def run_signer(argv: list[str], env: dict[str, str], target: Path) -> None:
    done = subprocess.run(argv, env=env, check=False)
    if done.returncode != 0:
        raise SigningError(f"signing {target} failed with exit status {done.returncode}")
    print(f"signed {target}", flush=True)


def sign(service: str, files: list[Path], ns: argparse.Namespace, env: dict[str, str]) -> None:
    text = ns.pins.read_text(encoding="utf-8")
    where = str(ns.pins)
    child = child_environment(service, env)
    if service == "ca-cloud-hsm":
        # The authority's tool reads its credentials from these names in its environment; its
        # arguments are the chosen tool's own, written here when it is pinned.
        signer = tool(CA_SIGNING_TOOL, text, ns.tools, where)
        for target in files:
            run_signer([str(signer), "sign", str(target)], child, target)
        return
    if service == "azure-key-vault":
        signer = tool(AZURE_SIGN_TOOL, text, ns.tools, where)
        access = key_vault_access_token(env, github_oidc_token(env))
        for target in files:
            argv = [str(signer), "sign", "-kvu", env["AZURE_KEY_VAULT_URL"]]
            argv += ["-kvc", env["AZURE_KEY_VAULT_CERTIFICATE"], "-kva", access]
            argv += ["-tr", KEY_VAULT_TIMESTAMP, "-td", "sha256", "-fd", "sha256", str(target)]
            run_signer(argv, child, target)
        return
    dlib = trusted_signing_client(text, ns.tools, where)
    signtool = ns.signtool or find_signtool()
    token = github_oidc_token(env)
    with private_folder() as folder:
        token_file = folder / "federated-token"
        token_file.write_text(token, encoding="utf-8")
        token_file.chmod(0o600)
        metadata = folder / "metadata.json"
        doc = {
            "Endpoint": env["TRUSTED_SIGNING_ENDPOINT"],
            "CodeSigningAccountName": env["TRUSTED_SIGNING_ACCOUNT"],
            "CertificateProfileName": env["TRUSTED_SIGNING_PROFILE"],
        }
        metadata.write_text(json.dumps(doc), encoding="utf-8")
        metadata.chmod(0o600)
        # The client library signs in through the Azure SDK's credential chain, whose workload
        # identity reads the tenant, the client and this token file.
        child["AZURE_FEDERATED_TOKEN_FILE"] = str(token_file)
        for target in files:
            argv = [str(signtool), "sign", "/v", "/fd", "SHA256"]
            argv += ["/tr", TRUSTED_SIGNING_TIMESTAMP, "/td", "SHA256"]
            argv += ["/dlib", str(dlib), "/dmdf", str(metadata), str(target)]
            run_signer(argv, child, target)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("service")
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--tools", type=Path, required=True)
    parser.add_argument("--pins", type=Path, default=PINS)
    parser.add_argument("--signtool", type=Path)
    ns = parser.parse_args(argv)
    env = dict(os.environ)
    try:
        if ns.service not in SECRETS.WINDOWS:
            known = ", ".join(sorted(SECRETS.WINDOWS))
            raise SigningError(f"unknown Windows signing service {ns.service!r}; one of {known}")
        empty = SECRETS.empty(SECRETS.WINDOWS[ns.service], env)
        if empty:
            raise SigningError(f"{ns.service} needs these empty secrets: {', '.join(empty)}")
        for target in ns.files:
            if not target.is_file():
                raise SigningError(f"no file to sign at {target}")
        sign(ns.service, list(ns.files), ns, env)
    except SigningError as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
