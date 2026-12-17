"""The signing of the macOS and Windows commands, checked here with no certificate, no macOS and no
Windows: the entitlements file, the secrets check, the Windows signer against a stand-in signer for
each service, the notarization check against a made-up notary log, the signature judgement against
made-up `codesign` output, and the macOS signing script against stand-in Apple tools."""

from __future__ import annotations

import hashlib
import http.server
import importlib.util
import json
import os
import plistlib
import stat
import subprocess
import sys
import threading
import urllib.parse
import zipfile
from collections.abc import Iterator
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
    done = run("check_secrets.py", "--ref", ref, "--summary", str(summary), env=clean_env())
    assert done.returncode == 0, done.stdout + done.stderr
    text = summary.read_text(encoding="utf-8")
    assert text.count("unsigned: a dispatch run publishes nothing") == 3


def test_a_tag_names_the_platform_whose_secrets_it_checks() -> None:
    done = run("check_secrets.py", "--ref", TAG, env=clean_env())
    assert done.returncode == 1
    assert "--platform" in done.stderr


def test_the_secrets_check_prints_no_value() -> None:
    values = {name: f"value-of-{name}" for name in MACOS_SECRETS}
    values["APPLE_TEAM_ID"] = ""
    done = run("check_secrets.py", "--ref", TAG, "--platform", "macos", env=clean_env(**values))
    assert done.returncode == 1
    assert "value-of-" not in done.stdout + done.stderr


# The Windows signer, against a stand-in signer for each service

PINS = SIGNING / "SHA256SUMS"
CLIENT = "microsoft.trusted.signing.client.1.0.95.nupkg"
FAKE_SIGNER = """#!{python}
import json, os, sys
record = {{"argv": sys.argv[1:], "env": {{k: v for k, v in os.environ.items() if k in {names}}}}}
argv = sys.argv[1:]
if "/dmdf" in argv:
    path = argv[argv.index("/dmdf") + 1]
    record["metadata_path"] = path
    record["metadata"] = json.load(open(path, encoding="utf-8"))
token_file = os.environ.get("AZURE_FEDERATED_TOKEN_FILE")
if token_file:
    record["token_file"] = token_file
    record["token"] = open(token_file, encoding="utf-8").read()
with open(os.environ["FAKE_SIGNER_RECORD"], "a", encoding="utf-8") as handle:
    handle.write(json.dumps(record) + "\\n")
with open(argv[-1], "ab") as signed:
    signed.write(b"signed")
"""


def fake_signer(path: Path) -> Path:
    names = sorted({*EVERY_SECRET, "AZURE_FEDERATED_TOKEN_FILE"})
    path.write_text(FAKE_SIGNER.format(python=sys.executable, names=names), encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


def pin_line(path: Path, name: str) -> str:
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    return f"{digest}  {name}  https://example.invalid/{name}\n"


class Identity(http.server.BaseHTTPRequestHandler):
    """GitHub's OIDC token endpoint and Microsoft's token endpoint, on a loopback address."""

    seen: list[dict[str, str]] = []

    def do_GET(self) -> None:  # noqa: N802
        query = urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query)
        self.seen.append(
            {
                "kind": "oidc",
                "auth": self.headers.get("Authorization", ""),
                **{k: v[0] for k, v in query.items()},
            }
        )
        self._answer({"value": "github-oidc-token"})

    def do_POST(self) -> None:  # noqa: N802
        length = int(self.headers.get("Content-Length", "0"))
        form = urllib.parse.parse_qs(self.rfile.read(length).decode("utf-8"))
        self.seen.append({"kind": "token", "path": self.path, **{k: v[0] for k, v in form.items()}})
        self._answer({"access_token": "key-vault-access-token", "token_type": "Bearer"})

    def _answer(self, body: dict[str, str]) -> None:
        data = json.dumps(body).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args: object) -> None:
        pass


@pytest.fixture
def identity() -> Iterator[tuple[str, list[dict[str, str]]]]:
    Identity.seen = []
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Identity)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_address[1]}", Identity.seen
    finally:
        server.shutdown()
        server.server_close()


def every_secret_set(service: str) -> dict[str, str]:
    values = {name: f"value-of-{name}" for name in EVERY_SECRET}
    values[SERVICE_VARIABLE] = service
    return values


def signer_setup(tmp_path: Path, service: str) -> tuple[Path, Path, list[str]]:
    """(pins file, tools folder, extra arguments) with a stand-in for the service's tool."""
    tools = tmp_path / "tools"
    tools.mkdir()
    pins = tmp_path / "SHA256SUMS"
    extra: list[str] = []
    if service == "trusted-signing":
        client = tools / CLIENT
        with zipfile.ZipFile(client, "w") as z:
            z.writestr("bin/x64/Azure.CodeSigning.Dlib.dll", b"the client library")
            z.writestr("bin/x64/Azure.CodeSigning.Dlib.runtimeconfig.json", b"{}")
            z.writestr("bin/x86/Azure.CodeSigning.Dlib.dll", b"the other architecture")
        pins.write_text(pin_line(client, CLIENT), encoding="utf-8")
        extra = ["--signtool", str(fake_signer(tmp_path / "signtool"))]
    else:
        name = {"ca-cloud-hsm": "ca-signing-tool", "azure-key-vault": "AzureSignTool-x64.exe"}
        tool = fake_signer(tools / name[service])
        pins.write_text(pin_line(tool, name[service]), encoding="utf-8")
    return pins, tools, extra


@pytest.mark.parametrize("service", sorted(WINDOWS_SECRETS))
def test_each_service_signs_with_its_own_secrets_alone(
    service: str, tmp_path: Path, identity: tuple[str, list[dict[str, str]]]
) -> None:
    url, seen = identity
    pins, tools, extra = signer_setup(tmp_path, service)
    record = tmp_path / "record.jsonl"
    files = [tmp_path / "x64" / "wasiverse.exe", tmp_path / "arm64" / "wasiverse.exe"]
    for f in files:
        f.parent.mkdir()
        f.write_bytes(b"MZ unsigned")
    env = clean_env(
        **every_secret_set(service),
        FAKE_SIGNER_RECORD=str(record),
        ACTIONS_ID_TOKEN_REQUEST_URL=f"{url}/oidc?api-version=2.0",
        ACTIONS_ID_TOKEN_REQUEST_TOKEN="runner-request-token",
        AZURE_AUTHORITY_HOST=url,
        RUNNER_TEMP=str(tmp_path),
    )
    args = [service, "--pins", str(pins), "--tools", str(tools), *extra, *map(str, files)]
    done = run("sign_windows.py", *args, env=env)
    assert done.returncode == 0, done.stdout + done.stderr
    calls = [json.loads(line) for line in record.read_text(encoding="utf-8").splitlines()]
    assert [c["argv"][-1] for c in calls] == [str(f) for f in files]
    for f in files:
        assert f.read_bytes() == b"MZ unsigned" + b"signed"
    own = set(WINDOWS_SECRETS[service])
    for call in calls:
        text = json.dumps(call)
        for name in EVERY_SECRET:
            assert (f"value-of-{name}" in text) == (name in own), (service, name)
        assert "runner-request-token" not in text
    first = calls[0]
    argv = first["argv"]
    if service == "trusted-signing":
        assert argv[:2] == ["sign", "/v"]
        assert argv[argv.index("/fd") + 1] == "SHA256"
        assert argv[argv.index("/td") + 1] == "SHA256"
        assert argv[argv.index("/tr") + 1] == "http://timestamp.acs.microsoft.com"
        assert Path(argv[argv.index("/dlib") + 1]).name == "Azure.CodeSigning.Dlib.dll"
        assert first["metadata"] == {
            "Endpoint": "value-of-TRUSTED_SIGNING_ENDPOINT",
            "CodeSigningAccountName": "value-of-TRUSTED_SIGNING_ACCOUNT",
            "CertificateProfileName": "value-of-TRUSTED_SIGNING_PROFILE",
        }
        assert first["token"] == "github-oidc-token"
        # The token and the metadata do not outlive the signing.
        assert not Path(first["token_file"]).exists()
        assert not Path(first["metadata_path"]).exists()
    elif service == "azure-key-vault":
        assert argv[0] == "sign"
        assert argv[argv.index("-kvu") + 1] == "value-of-AZURE_KEY_VAULT_URL"
        assert argv[argv.index("-kvc") + 1] == "value-of-AZURE_KEY_VAULT_CERTIFICATE"
        assert argv[argv.index("-kva") + 1] == "key-vault-access-token"
        assert argv[argv.index("-fd") + 1] == "sha256"
        assert argv[argv.index("-td") + 1] == "sha256"
        assert argv[argv.index("-tr") + 1].startswith("http")
    else:
        assert argv[0] == "sign"
    oidc = [s for s in seen if s["kind"] == "oidc"]
    tokens = [s for s in seen if s["kind"] == "token"]
    if service == "ca-cloud-hsm":
        assert seen == []
    else:
        assert oidc and all(s["auth"] == "bearer runner-request-token" for s in oidc)
        assert all(s["audience"] == "api://AzureADTokenExchange" for s in oidc)
    if service == "azure-key-vault":
        assert len(tokens) == 1
        assert tokens[0]["path"] == "/value-of-AZURE_TENANT_ID/oauth2/v2.0/token"
        assert tokens[0]["client_id"] == "value-of-AZURE_CLIENT_ID"
        assert tokens[0]["client_assertion"] == "github-oidc-token"
        assert tokens[0]["grant_type"] == "client_credentials"
        assert tokens[0]["scope"] == "https://vault.azure.net/.default"
    else:
        assert tokens == []


def test_an_unknown_service_signs_nothing(tmp_path: Path) -> None:
    target = tmp_path / "wasiverse.exe"
    target.write_bytes(b"MZ unsigned")
    done = run("sign_windows.py", "pfx", "--tools", str(tmp_path), str(target), env=clean_env())
    assert done.returncode != 0
    assert "pfx" in done.stderr
    for known in WINDOWS_SECRETS:
        assert known in done.stderr
    assert target.read_bytes() == b"MZ unsigned"


@pytest.mark.parametrize("service", sorted(WINDOWS_SECRETS))
def test_an_empty_secret_signs_nothing(service: str, tmp_path: Path) -> None:
    pins, tools, extra = signer_setup(tmp_path, service)
    target = tmp_path / "wasiverse.exe"
    target.write_bytes(b"MZ unsigned")
    values = every_secret_set(service)
    values[WINDOWS_SECRETS[service][-1]] = ""
    args = [service, "--pins", str(pins), "--tools", str(tools), *extra, str(target)]
    done = run("sign_windows.py", *args, env=clean_env(**values))
    assert done.returncode != 0
    assert WINDOWS_SECRETS[service][-1] in done.stderr
    assert target.read_bytes() == b"MZ unsigned"


def test_the_pins_file_pins_the_trusted_signing_client_and_says_what_the_owner_supplies(
    tmp_path: Path,
) -> None:
    signer = load("sign_windows")
    text = PINS.read_text(encoding="utf-8")
    digest, address = signer.pin(CLIENT, text)
    assert len(digest) == 64 and int(digest, 16) >= 0
    want = "https://api.nuget.org/v3-flatcontainer/microsoft.trusted.signing.client/1.0.95/"
    assert address == want + CLIENT
    # The other two services' tools are not pinned yet: a tag that chose one fails with one line
    # naming the pin the owner must supply, before it signs anything.
    for service, name in (
        ("ca-cloud-hsm", "ca-signing-tool"),
        ("azure-key-vault", "AzureSignTool"),
    ):
        target = tmp_path / "wasiverse.exe"
        target.write_bytes(b"MZ unsigned")
        args = [service, "--pins", str(PINS), "--tools", str(tmp_path / "tools"), str(target)]
        done = run("sign_windows.py", *args, env=clean_env(**every_secret_set(service)))
        assert done.returncode != 0
        lines = done.stderr.strip().splitlines()
        assert len(lines) == 1, done.stderr
        assert name in lines[0] and "SHA-256" in lines[0] and "owner" in lines[0]
        assert target.read_bytes() == b"MZ unsigned"


def test_a_tool_whose_digest_differs_from_its_pin_is_refused(tmp_path: Path) -> None:
    pins, tools, _ = signer_setup(tmp_path, "azure-key-vault")
    (tools / "AzureSignTool-x64.exe").write_bytes(b"other bytes")
    target = tmp_path / "wasiverse.exe"
    target.write_bytes(b"MZ unsigned")
    args = ["azure-key-vault", "--pins", str(pins), "--tools", str(tools), str(target)]
    done = run("sign_windows.py", *args, env=clean_env(**every_secret_set("azure-key-vault")))
    assert done.returncode != 0
    assert "SHA-256" in done.stderr
    assert target.read_bytes() == b"MZ unsigned"


# The macOS signature and its notarization, judged on made-up output

CDHASH = "0123456789abcdef0123456789abcdef01234567"
TEAM = "ABCDE12345"


def codesign_output(
    *,
    cdhash: str = CDHASH,
    flags: str = "flags=0x10000(runtime)",
    authority: str = f"Developer ID Application: Example Person ({TEAM})",
    team: str = TEAM,
    timestamp: str = "Timestamp=Dec 17, 2026 at 10:00:00 AM",
) -> str:
    """What `codesign -dvvv` prints for a signed command, in its shape."""
    return "\n".join(
        [
            "Executable=/tmp/x/wasiverse",
            "Identifier=wasiverse",
            "Format=Mach-O thin (arm64)",
            f"CodeDirectory v=20500 size=99999 {flags} hashes=3115+7 location=embedded",
            "Hash type=sha256 size=32",
            f"CandidateCDHash sha256={cdhash}",
            f"CandidateCDHashFull sha256={cdhash}{'0' * 24}",
            "Hash choices=sha256",
            f"CDHash={cdhash}",
            "Signature size=9046",
            f"Authority={authority}",
            "Authority=Developer ID Certification Authority",
            "Authority=Apple Root CA",
            timestamp,
            "Info.plist=not bound",
            f"TeamIdentifier={team}",
            "Runtime Version=15.0.0",
            "Sealed Resources=none",
            "Internal requirements count=1 size=180",
        ]
    )


def notary_log(*cdhashes: str, status: str = "Accepted") -> str:
    """Apple's notary log for one submitted zip, in its shape."""
    tickets = [
        {"path": "wasiverse.zip/wasiverse", "digestAlgorithm": "SHA-256", "cdhash": h}
        for h in cdhashes
    ]
    doc = {
        "logFormatVersion": 1,
        "jobId": "2efe2717-52ef-43a5-96dc-0797e4ca1041",
        "status": status,
        "statusSummary": "Ready for distribution",
        "archiveFilename": "wasiverse.zip",
        "ticketContents": tickets,
        "issues": None,
    }
    return json.dumps(doc)


def judge(tmp_path: Path, *args: str, out: str, log: str | None = None) -> int:
    (tmp_path / "codesign.txt").write_text(out, encoding="utf-8")
    extra: list[str] = []
    if log is not None:
        (tmp_path / "log.json").write_text(log, encoding="utf-8")
        extra = ["--log", str(tmp_path / "log.json")]
    done = run("check_signature.py", *args, *extra, str(tmp_path / "codesign.txt"), env=clean_env())
    return done.returncode


def test_the_notarization_is_judged_by_the_cdhash_in_the_log(tmp_path: Path) -> None:
    good = codesign_output()
    assert judge(tmp_path, "notarized", out=good, log=notary_log(CDHASH)) == 0
    assert judge(tmp_path, "notarized", out=good, log=notary_log(CDHASH.upper())) == 0
    assert judge(tmp_path, "notarized", out=good, log=notary_log("f" * 40, CDHASH)) == 0
    assert judge(tmp_path, "notarized", out=good, log=notary_log("f" * 40)) == 1
    assert judge(tmp_path, "notarized", out=good, log=notary_log()) == 1
    assert judge(tmp_path, "notarized", out=good, log=notary_log(CDHASH, status="Invalid")) == 1
    assert judge(tmp_path, "notarized", out=good, log="not json") == 1
    no_hash = "\n".join(x for x in good.splitlines() if not x.startswith("CDHash="))
    assert judge(tmp_path, "notarized", out=no_hash, log=notary_log(CDHASH)) == 1


def test_the_signature_is_judged_by_authority_team_runtime_and_timestamp(tmp_path: Path) -> None:
    assert judge(tmp_path, "codesign", out=codesign_output()) == 0
    assert judge(tmp_path, "codesign", "--team-id", TEAM, out=codesign_output()) == 0
    assert judge(tmp_path, "codesign", "--team-id", "ZZZZZ99999", out=codesign_output()) == 1
    bad = [
        codesign_output(flags="flags=0x20002(adhoc,linker-signed)"),
        codesign_output(flags="flags=0x0(none)"),
        codesign_output(authority="Apple Development: Example Person (ABCDE12345)"),
        codesign_output(team="ZZZZZ99999"),
        codesign_output(team="not set"),
        codesign_output(timestamp="Signed Time=Dec 17, 2026 at 10:00:00 AM"),
    ]
    for out in bad:
        assert judge(tmp_path, "codesign", out=out) == 1, out


# The macOS signing script, against stand-in Apple tools

FAKE_APPLE_TOOL = """#!/bin/sh
printf '%s\\n' "$(basename "$0") $*" >> "$FAKE_TOOL_LOG"
case "$(basename "$0") $1" in
  "security find-identity")
    echo '  1) 1111111111111111111111111111111111111111 "Apple Development: A (ZZZZZ99999)"'
    echo '  2) 2222222222222222222222222222222222222222 "Developer ID Application: B (ABCDE12345)"'
    echo '     2 valid identities found' ;;
  "security import")
    for a; do case "$a" in *.p12) cp "$a" "$FAKE_TOOL_DIR/imported.p12" ;; esac; done ;;
  "security list-keychains")
    echo '    "/Users/runner/Library/Keychains/login.keychain-db"' ;;
  "codesign -dvvv")
    cat "$FAKE_TOOL_DIR/codesign.txt" >&2 ;;
  "ditto -c")
    : > "$5" ;;
  "xcrun notarytool")
    case "$2" in
      submit) echo '{"id":"2efe2717-52ef-43a5","status":"Accepted","message":"ok"}' ;;
      log) cp "$FAKE_TOOL_DIR/notary-log.json" "$4" ;;
    esac ;;
esac
exit 0
"""


def apple_tools(tmp_path: Path) -> tuple[dict[str, str], Path]:
    folder = tmp_path / "fake-tools"
    folder.mkdir()
    for name in ("security", "codesign", "xcrun", "ditto"):
        path = folder / name
        path.write_text(FAKE_APPLE_TOOL, encoding="utf-8")
        path.chmod(0o755)
    (folder / "codesign.txt").write_text(codesign_output(), encoding="utf-8")
    (folder / "notary-log.json").write_text(notary_log(CDHASH), encoding="utf-8")
    log = tmp_path / "tools.log"
    env = clean_env(
        PATH=f"{folder}{os.pathsep}{os.environ['PATH']}",
        FAKE_TOOL_LOG=str(log),
        FAKE_TOOL_DIR=str(folder),
        TMPDIR=str(tmp_path),
        APPLE_DEVELOPER_ID_P12="cDEyLWJ5dGVz",
        APPLE_DEVELOPER_ID_P12_PASSWORD="value-of-p12-password",
        APPLE_TEAM_ID=TEAM,
        APPLE_NOTARY_KEY_P8="cDgtYnl0ZXM=",
        APPLE_NOTARY_KEY_ID="value-of-key-id",
        APPLE_NOTARY_ISSUER_ID="value-of-issuer-id",
    )
    return env, log


def macos(env: dict[str, str], *args: str) -> subprocess.CompletedProcess[str]:
    script = SIGNING / "sign_macos.sh"
    return subprocess.run(
        ["sh", str(script), *args], capture_output=True, text=True, env=env, cwd=REPO_ROOT
    )


def test_the_macos_script_signs_notarizes_and_cleans_up(tmp_path: Path) -> None:
    env, log = apple_tools(tmp_path)
    keychain = tmp_path / "signing.keychain-db"
    target = tmp_path / "macos-aarch64" / "wasiverse"
    target.parent.mkdir()
    target.write_bytes(b"\xcf\xfa\xed\xfe unsigned")
    entitlements = str(SIGNING / "wasiverse.entitlements")
    notary = tmp_path / "notary" / "notary-log-macos-aarch64.json"
    steps = (
        ("keychain", str(keychain)),
        ("sign", str(keychain), entitlements, str(target)),
        ("notarize", str(target), str(notary)),
        ("cleanup", str(keychain)),
    )
    for step in steps:
        done = macos(env, *step)
        assert done.returncode == 0, (step, done.stdout + done.stderr)
    calls = log.read_text(encoding="utf-8").splitlines()
    assert (Path(env["FAKE_TOOL_DIR"]) / "imported.p12").read_bytes() == b"p12-bytes"
    sign = [c for c in calls if c.startswith("codesign --force")]
    assert sign == [
        "codesign --force --options runtime --timestamp --entitlements "
        f"{entitlements} --keychain {keychain} "
        f"--sign 2222222222222222222222222222222222222222 {target}"
    ]
    assert f"codesign --verify --strict --verbose=2 {target}" in calls
    submit = [c for c in calls if c.startswith("xcrun notarytool submit")]
    assert len(submit) == 1
    assert "--key-id value-of-key-id --issuer value-of-issuer-id --wait" in submit[0]
    assert json.loads(notary.read_text(encoding="utf-8"))["ticketContents"][0]["cdhash"] == CDHASH
    assert calls[-1] == f"security delete-keychain {keychain}"
    # The certificate and the key live only in the step's own temporary folder.
    leftovers = [p.name for p in tmp_path.iterdir() if p.name.startswith("tmp")]
    assert leftovers == []
    assert "value-of-p12-password" not in "".join(macos(env, "cleanup", str(keychain)).stdout)


def test_the_macos_script_refuses_a_log_without_the_command(tmp_path: Path) -> None:
    env, _ = apple_tools(tmp_path)
    (Path(env["FAKE_TOOL_DIR"]) / "notary-log.json").write_text(
        notary_log("f" * 40), encoding="utf-8"
    )
    target = tmp_path / "wasiverse"
    target.write_bytes(b"\xcf\xfa\xed\xfe signed")
    done = macos(env, "notarize", str(target), str(tmp_path / "log.json"))
    assert done.returncode != 0
    assert CDHASH in done.stderr


def test_a_reader_s_checks_judge_codesign_and_the_log_and_print_spctl(tmp_path: Path) -> None:
    env, _ = apple_tools(tmp_path)
    folder = Path(env["FAKE_TOOL_DIR"])
    spctl = folder / "spctl"
    spctl.write_text(
        '#!/bin/sh\necho "$1: rejected (the code is valid but does not seem to be an app)"\n'
        "exit 3\n",
        encoding="utf-8",
    )
    spctl.chmod(0o755)
    target = tmp_path / "wasiverse"
    target.write_bytes(b"\xcf\xfa\xed\xfe signed")
    good = tmp_path / "good.json"
    good.write_text(notary_log(CDHASH), encoding="utf-8")
    script = str(SIGNING / "judge_macos.sh")
    done = subprocess.run(
        ["sh", script, str(target), str(good)], capture_output=True, text=True, env=env
    )
    assert done.returncode == 0, done.stdout + done.stderr
    assert "does not seem to be an app" in done.stdout
    assert f"CDHash={CDHASH} is in the notary log" in done.stdout
    bad = tmp_path / "bad.json"
    bad.write_text(notary_log("f" * 40), encoding="utf-8")
    done = subprocess.run(
        ["sh", script, str(target), str(bad)], capture_output=True, text=True, env=env
    )
    assert done.returncode != 0
    (folder / "codesign.txt").write_text(
        codesign_output(flags="flags=0x20002(adhoc,linker-signed)"), encoding="utf-8"
    )
    done = subprocess.run(
        ["sh", script, str(target), str(good)], capture_output=True, text=True, env=env
    )
    assert done.returncode != 0


def test_the_install_page_gives_a_reader_the_same_checks() -> None:
    page = (REPO_ROOT / "docs" / "wasiverse" / "install.md").read_text(encoding="utf-8")
    lines = page.splitlines()
    for line in (
        "codesign --verify --strict wasiverse",
        "codesign -dvvv wasiverse",
        "spctl --assess --type execute -vv wasiverse",
        "Get-AuthenticodeSignature .\\wasiverse.exe",
    ):
        assert line in lines, line
    for words in ("Developer ID Application", "flags=0x10000(runtime)", "Status", "Valid"):
        assert words in page, words
    # No ticket is stapled to a bare command, so a downloaded copy's first launch checks online.
    assert "offline" in page.lower() or "without a network" in page.lower()
    assert "quarantine" not in page.lower()
