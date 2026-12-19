"""What PyPI serves for a release's wheel, read back after the upload.

    python3 -I release/pypi_readback.py check --sums release-assets/SHA256SUMS \
        --repository <owner>/<repo> --version <version> --url-out <file>
    python3 -I release/pypi_readback.py rehearse --url-out <file>

`check` finds the one wheel SHA256SUMS names and requires two answers from PyPI: the JSON API lists
that file alone for the version, with that SHA-256, at an address on files.pythonhosted.org, and
the Integrity API holds its provenance with at least one attestation whose publisher is this
repository's wasi-python-release.yml in the pypi environment. A file uploaded without its
attestation has no provenance, and PyPI's page then warns that it was lost. Another file under the
version, beside the wheel or in its place, is never "not there yet": it fails. On success it writes
the wheel's address on PyPI to the --url-out file, and the signature check that follows verifies
the bytes at that address, so it never looks the file up again in a page that can lag the JSON API.
The command-line verifier prints OK for a provenance with no attestation and does not check the
workflow, so this check comes first and the signature check after it.

PyPI's APIs can lag an upload by a few seconds, so an answer that says something is not there
yet (a 404, or no file listed) is asked again, TRIES times in all, WAIT seconds apart: a bounded
read of this project's own upload, once per release. Anything else fails at once: an answer that
is there and wrong (another digest, another file, another publisher), and a host that is down or
will not answer, which is never retried on a timer. Every request times out after TIMEOUT seconds.

`rehearse` runs the same check on a wheel already released with provenance, so a run that never
uploads still proves that the read-back works before a tag needs it. Standard library only; it
exits 0 with one line when everything holds, and 1 with one line naming what does not.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import time
from collections.abc import Callable
from typing import Any
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

PROJECT = "wasi-python"
WORKFLOW = "wasi-python-release.yml"
ENVIRONMENT = "pypi"
TRIES = 6
WAIT = 30
TIMEOUT = 30
INTEGRITY_ACCEPT = "application/vnd.pypi.integrity.v1+json, application/json"
FILES_HOST = "https://files.pythonhosted.org/packages/"
# A released wheel whose provenance names this repository, release.yml and the pypi environment.
REHEARSAL_VERSION = "0.1.1"
REHEARSAL_WHEEL = "wasi_python-0.1.1-py3-none-any.whl"
REHEARSAL_SHA256 = "191f22a3320a71e471ad202c7e98d60ed4c647f0ba3866a20d96dc29a1715547"
# The file that signed 0.1.8 and every release before it: its name is in their provenance for good.
REHEARSAL_WORKFLOW = "release.yml"
REHEARSAL_REPOSITORY = "ClayGendron/wasi-python"

Fetch = Callable[[str], tuple[int, bytes]]


class Missing(Exception):
    """PyPI does not hold it yet; asked again."""


class Wrong(Exception):
    """PyPI holds something other than the release's; never asked again."""


def fetch_url(url: str) -> tuple[int, bytes]:
    """The status and body of a GET, an HTTP error as its status, a failed connection as 0."""
    request = Request(
        url,
        headers={
            "Accept": INTEGRITY_ACCEPT,
            "User-Agent": "wasi-python-release-readback",
        },
    )
    try:
        with urlopen(request, timeout=TIMEOUT) as response:
            return response.status, response.read()
    except HTTPError as error:
        return error.code, b""
    except (URLError, TimeoutError, OSError):
        return 0, b""


def one_wheel(sums: str) -> tuple[str, str]:
    """The one wheel SHA256SUMS names, as (file name, SHA-256)."""
    wheels = []
    for line in sums.splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[1].endswith(".whl"):
            wheels.append((parts[1].lstrip("*"), parts[0].lower()))
    if len(wheels) != 1:
        raise Wrong(f"SHA256SUMS names {len(wheels)} wheels, not one")
    return wheels[0]


def _json(status: int, body: bytes, what: str) -> dict:
    # Only a 404 means "not there yet". A host that is down, or answers anything else, fails at
    # once: the read is not retried against an outage, and pypi-verify is re-run alone later.
    if status == 404:
        raise Missing(f"{what} answered 404")
    if status != 200:
        raise Wrong(f"{what} answered {status or 'no connection'}")
    try:
        return json.loads(body)
    except ValueError as error:
        raise Missing(f"{what} answered with no JSON") from error


def _same(a: object, b: str) -> bool:
    return isinstance(a, str) and a.casefold() == b.casefold()


def _address(entry: dict, wheel: str) -> str:
    """The wheel's address on PyPI's file host, as the JSON API gives it, or Wrong. Only PyPI's
    own shape is taken: two, two and sixty hex digits of the file's hash, then its name."""
    url = entry.get("url")
    shape = rf"{re.escape(FILES_HOST)}[0-9a-f]{{2}}/[0-9a-f]{{2}}/[0-9a-f]{{60}}/{re.escape(wheel)}"
    if not isinstance(url, str) or not re.fullmatch(shape, url):
        raise Wrong(f"PyPI gives {wheel} the address {url!r}, not one on files.pythonhosted.org")
    return url


def judge_once(
    fetch: Fetch,
    version: str,
    wheel: str,
    sha256: str,
    repository: str,
    workflow: str = WORKFLOW,
) -> tuple[str, str]:
    """One reading of both APIs: (a line saying what holds, the wheel's address), or Missing, or
    Wrong."""
    files = _json(*fetch(f"https://pypi.org/pypi/{PROJECT}/{version}/json"), "the JSON API")
    names = [str(f.get("filename")) for f in files.get("urls", [])]
    if not names:
        raise Missing(f"PyPI lists no file for {version}")
    others = sorted(n for n in names if n != wheel)
    if others:
        raise Wrong(f"PyPI lists {', '.join(others)} for {version}, beside or in place of {wheel}")
    if len(names) != 1:
        raise Wrong(f"PyPI lists {wheel} {len(names)} times for {version}")
    entry = files["urls"][0]
    served = str(entry.get("digests", {}).get("sha256", "")).lower()
    if served != sha256:
        raise Wrong(f"PyPI serves {wheel} with SHA-256 {served}, not the release's {sha256}")
    address = _address(entry, wheel)
    url = f"https://pypi.org/integrity/{PROJECT}/{version}/{wheel}/provenance"
    provenance = _json(*fetch(url), "the Integrity API")
    bundles = provenance.get("attestation_bundles") or []
    if not bundles:
        raise Missing(f"PyPI holds no provenance for {wheel}")
    for bundle in bundles:
        publisher = bundle.get("publisher") or {}
        if (
            _same(publisher.get("kind"), "GitHub")
            and _same(publisher.get("repository"), repository)
            and _same(publisher.get("workflow"), workflow)
            and _same(publisher.get("environment"), ENVIRONMENT)
            and bundle.get("attestations")
        ):
            line = f"ok: {wheel} on PyPI has the release's SHA-256 and provenance from {repository}"
            return line, address
    publishers = [bundle.get("publisher") for bundle in bundles]
    raise Wrong(
        f"{wheel}'s provenance names {publishers}, not {repository} {workflow} in {ENVIRONMENT} "
        "with an attestation"
    )


def check(
    sums: str,
    repository: str,
    version: str,
    *,
    workflow: str = WORKFLOW,
    fetch: Fetch = fetch_url,
    sleep: Callable[[float], object] = time.sleep,
    out: Callable[[str], object] = print,
    keep: Callable[[str], object] = lambda _: None,
) -> int:
    """0 when PyPI serves the release's wheel alone with its provenance, else 1, with one line.
    On 0, `keep` is given the wheel's address on PyPI's file host."""
    try:
        wheel, sha256 = one_wheel(sums)
    except Wrong as error:
        out(f"FAIL: {error}")
        return 1
    for attempt in range(1, TRIES + 1):
        try:
            line, address = judge_once(fetch, version, wheel, sha256, repository, workflow)
            keep(address)
            out(line)
            return 0
        except Wrong as error:
            out(f"FAIL: {error}")
            return 1
        except Missing as error:
            if attempt == TRIES:
                out(f"FAIL: after {TRIES} tries, {error}")
                return 1
            out(f"try {attempt} of {TRIES}: {error}; again in {WAIT} seconds")
            sleep(WAIT)
    return 1  # not reached: the loop returns on its last try


def rehearse(
    *,
    fetch: Fetch = fetch_url,
    sleep: Callable[[float], object] = time.sleep,
    out: Callable[[str], object] = print,
    keep: Callable[[str], object] = lambda _: None,
) -> int:
    """The check on a released wheel that carries provenance."""
    sums = f"{REHEARSAL_SHA256}  {REHEARSAL_WHEEL}\n"
    return check(
        sums,
        REHEARSAL_REPOSITORY,
        REHEARSAL_VERSION,
        workflow=REHEARSAL_WORKFLOW,
        fetch=fetch,
        sleep=sleep,
        out=out,
        keep=keep,
    )


def _writer(path: str) -> Callable[[str], object]:
    def keep(address: str) -> None:
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(address + "\n")

    return keep


def main(argv: list[str]) -> int:
    if argv[:1] == ["wasiverse"]:
        return wasiverse_main(argv[1:])
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    one = sub.add_parser("check")
    one.add_argument("--sums", required=True)
    one.add_argument("--repository", required=True)
    one.add_argument("--version", required=True)
    one.add_argument("--url-out", required=True)
    again = sub.add_parser("rehearse")
    again.add_argument("--url-out", required=True)
    args = parser.parse_args(argv)
    keep = _writer(args.url_out)
    if args.command == "rehearse":
        return rehearse(keep=keep)
    with open(args.sums, encoding="utf-8") as handle:
        sums = handle.read()
    return check(sums, args.repository, args.version, keep=keep)


# The wasiverse release.
#
#     python3 -I release/pypi_readback.py wasiverse publish --dir <assets> --sums <SHA256SUMS>
#         --version <version>
#     python3 -I release/pypi_readback.py wasiverse readback --sums <SHA256SUMS>
#         --repository <owner>/<repo> --version <version> --url-out <file>
#     python3 -I release/pypi_readback.py wasiverse rehearse
#
# The wasiverse project publishes one wheel per platform its release builds, each with its PEP
# 740 attestation (`<wheel>.publish.attestation`) beside it. `publish` asks PyPI which files the
# version already holds: a wheel held with the attested SHA-256 is skipped, one held with another
# stops the run naming both, a file PyPI lists that the release did not build stops it too, and
# every other wheel is uploaded with its attestation by `uv publish` through trusted publishing.
# `readback` requires PyPI to list exactly the release's wheels for the version, each with its
# SHA-256 at an address on files.pythonhosted.org, and each with provenance from this
# repository's release.yml in the pypi environment; it writes the addresses, one per
# line, for the signature check that follows. `rehearse` runs both against a stand-in for PyPI on
# a loopback address, and the cases that must fail (a wrong digest, a wheel with no provenance, a
# wheel missing, a wheel held with other bytes) or be skipped (one held with the same bytes).

WASIVERSE_PROJECT = "wasiverse"
WASIVERSE_WORKFLOW = "release.yml"
WASIVERSE_REHEARSAL_REPOSITORY = "ClayGendron/wasiverse"
PYPI = "https://pypi.org"
ATTESTATION = ".publish.attestation"


def _common() -> Any:
    """The module the wasiverse release's publish scripts share, beside this one."""
    import importlib.util
    from pathlib import Path

    here = Path(__file__).resolve().parent
    if "publish_common" in sys.modules:
        return sys.modules["publish_common"]
    spec = importlib.util.spec_from_file_location("publish_common", here / "publish_common.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["publish_common"] = module
    spec.loader.exec_module(module)
    return module


def wasiverse_wheels(sums: str) -> dict[str, str]:
    """Every wheel SHA256SUMS names, with its SHA-256."""
    wheels = {}
    for line in sums.splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[1].endswith(".whl"):
            wheels[parts[1].lstrip("*")] = parts[0].lower()
    if not wheels:
        raise _common().Wrong("SHA256SUMS names no wheel")
    return wheels


def _listed(fetch: Fetch, index: str, version: str) -> dict[str, dict[str, Any]] | None:
    """The files PyPI lists for the version, by name; None where it lists none."""
    url = f"{index}/pypi/{WASIVERSE_PROJECT}/{version}/json"
    doc = _common().get_json_or_none(fetch, url, f"PyPI, asked for {WASIVERSE_PROJECT} {version},")
    if doc is None:
        return None
    return {str(f.get("filename")): f for f in doc.get("urls", [])}


def uv_publish(index: str) -> Callable[[Any], None]:
    """The real upload: uv sends the wheel and its attestation through trusted publishing."""
    import subprocess

    def upload(path: Any) -> None:
        command = ["uv", "publish", "--no-config", "--trusted-publishing", "always"]
        if index != PYPI:
            command += ["--publish-url", f"{index}/legacy/"]
        done = subprocess.run([*command, str(path), str(path) + ATTESTATION])
        if done.returncode != 0:
            raise _common().Wrong(f"uv publish exited {done.returncode}")

    return upload


def wasiverse_publish(
    folder: Any,
    sums: str,
    version: str,
    *,
    index: str = PYPI,
    upload: Callable[[Any], None] | None = None,
    fetch: Fetch | None = None,
    out: Callable[[str], object] = print,
) -> int:
    common = _common()
    fetch = fetch or common.fetch_url
    try:
        wheels = wasiverse_wheels(sums)
        common.attested_files(folder, sums, wheels)
        for wheel in wheels:
            if not (folder / (wheel + ATTESTATION)).is_file():
                raise common.Wrong(f"{wheel} has no {wheel + ATTESTATION} beside it")
        listed = _listed(fetch, index, version) or {}
    except common.Wrong as error:
        out(f"FAIL: {error}")
        return 1
    except common.SHAPE_ERRORS as error:
        out(f"FAIL: PyPI's list of {version}: {common._shape(error)}; nothing was published")
        return 1
    others = sorted(set(listed) - set(wheels))
    if others:
        out(f"FAIL: PyPI lists {', '.join(others)} for {version}, which this release did not build")
        return 1

    def held(wheel: str) -> str | None:
        entry = listed.get(wheel)
        return None if entry is None else str(entry.get("digests", {}).get("sha256", "")).lower()

    send = upload or uv_publish(index)
    return int(
        common.publish_each(
            list(wheels),
            held,
            lambda wheel: wheels[wheel],
            lambda wheel: send(folder / wheel),
            registry=index,
            out=out,
        )
    )


def wasiverse_judge(
    fetch: Fetch, index: str, version: str, wheels: dict[str, str], repository: str
) -> Callable[[str], str]:
    common = _common()

    def one(wheel: str) -> str:
        listed = _listed(fetch, index, version)
        if listed is None:
            raise common.Missing(f"PyPI lists no file for {WASIVERSE_PROJECT} {version}")
        others = sorted(set(listed) - set(wheels))
        if others:
            raise common.Wrong(f"PyPI lists {', '.join(others)}, which this release did not build")
        if wheel not in listed:
            raise common.Missing(f"PyPI does not list {wheel}")
        served = str(listed[wheel].get("digests", {}).get("sha256", "")).lower()
        if served != wheels[wheel]:
            raise common.Wrong(
                f"PyPI serves {wheel} with SHA-256 {served}, not the release's {wheels[wheel]}"
            )
        try:
            _address(listed[wheel], wheel)
        except Wrong as error:
            raise common.Wrong(str(error)) from error
        url = f"{index}/integrity/{WASIVERSE_PROJECT}/{version}/{wheel}/provenance"
        provenance = common.get_json(fetch, url, f"PyPI's provenance for {wheel}")
        for bundle in provenance.get("attestation_bundles") or []:
            publisher = bundle.get("publisher") or {}
            if (
                _same(publisher.get("kind"), "GitHub")
                and _same(publisher.get("repository"), repository)
                and _same(publisher.get("workflow"), WASIVERSE_WORKFLOW)
                and _same(publisher.get("environment"), ENVIRONMENT)
                and bundle.get("attestations")
            ):
                return f"ok: {wheel} on PyPI has the release's SHA-256 and provenance"
        raise common.Wrong(
            f"{wheel}'s provenance does not name {repository} {WASIVERSE_WORKFLOW} in "
            f"{ENVIRONMENT} with an attestation"
        )

    return one


def wasiverse_readback(
    sums: str,
    repository: str,
    version: str,
    *,
    index: str = PYPI,
    fetch: Fetch | None = None,
    out: Callable[[str], object] = print,
    keep: Callable[[str], object] = lambda _: None,
    wait: float = WAIT,
    sleep: Callable[[float], object] = time.sleep,
) -> int:
    common = _common()
    fetch = fetch or common.fetch_url
    try:
        wheels = wasiverse_wheels(sums)
    except common.Wrong as error:
        out(f"FAIL: {error}")
        return 1
    judge = wasiverse_judge(fetch, index, version, wheels, repository)
    code = int(common.read_back(list(wheels), judge, wait=wait, sleep=sleep, out=out))
    if code != 0:
        return code
    # Each wheel was confirmed above; its address is read from one more listing, which can still
    # fail, and then names why rather than ending in a traceback.
    try:
        listed = _listed(fetch, index, version) or {}
        keep("\n".join(str(listed[w].get("url")) for w in wheels))
    except common.Wrong as error:
        out(f"FAIL: the confirmed wheels' addresses could not be read: {error}")
        return 1
    except common.SHAPE_ERRORS as error:
        out(f"FAIL: the confirmed wheels' addresses could not be read: {common._shape(error)}")
        return 1
    return 0


def _post_like_uv(index: str, version: str) -> Callable[[Any], None]:
    """An upload in the shape of PyPI's upload API: a multipart form with the wheel, its digest
    and its attestation."""
    import hashlib
    import uuid

    def upload(path: Any) -> None:
        data = path.read_bytes()
        attestation = (path.parent / (path.name + ATTESTATION)).read_bytes()
        boundary = uuid.uuid4().hex
        fields = [
            ("name", None, WASIVERSE_PROJECT.encode()),
            ("version", None, version.encode()),
            ("filetype", None, b"bdist_wheel"),
            ("sha256_digest", None, hashlib.sha256(data).hexdigest().encode()),
            ("attestations", None, b"[" + attestation + b"]"),
            ("content", path.name, data),
        ]
        body = b""
        for name, filename, value in fields:
            disposition = f'form-data; name="{name}"'
            if filename:
                disposition += f'; filename="{filename}"'
            body += f"--{boundary}\r\nContent-Disposition: {disposition}\r\n\r\n".encode()
            body += value + b"\r\n"
        body += f"--{boundary}--\r\n".encode()
        request = Request(
            f"{index}/legacy/",
            data=body,
            method="POST",
            headers={"Content-Type": f"multipart/form-data; boundary={boundary}"},
        )
        with urlopen(request, timeout=TIMEOUT) as response:
            if response.status != 200:
                raise _common().Wrong(f"PyPI answered {response.status}")

    return upload


def wasiverse_rehearse(out: Callable[[str], object] = print) -> int:
    import tempfile
    from pathlib import Path

    common = _common()
    reg = common.sibling("loopback_registries")
    version = "0.0.0"
    names = [
        f"wasiverse-{version}-cp311-abi3-manylinux_2_28_x86_64.whl",
        f"wasiverse-{version}-cp311-abi3-macosx_11_0_arm64.whl",
        f"wasiverse-{version}-cp311-abi3-win_amd64.whl",
    ]
    ok = True
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        lines = []
        for name in names:
            data = f"a made-up wheel, {name}\n".encode()
            (folder / name).write_bytes(data)
            (folder / (name + ATTESTATION)).write_bytes(b'{"version": 1}')
            lines.append(f"{common.sha256(data)}  {name}\n")
        sums = "".join(lines)
        first = names[0]

        def case(label: str, want: int, needle: str, held: str = "", fault: str = "") -> None:
            nonlocal ok
            workflow = reg.Workflow(WASIVERSE_REHEARSAL_REPOSITORY, "")
            with reg.Loopback("pypi", workflow) as server:
                if held:
                    data = (folder / first).read_bytes() if held == "same" else b"another build"
                    server.held[(first, version)] = reg.Held(data, {"attested": True})
                if fault:
                    server.faults[first] = fault
                got_lines: list[str] = []
                got = wasiverse_publish(
                    folder,
                    sums,
                    version,
                    index=server.url,
                    upload=_post_like_uv(server.url, version),
                    out=got_lines.append,
                )
                if got == 0:
                    got = wasiverse_readback(
                        sums,
                        WASIVERSE_REHEARSAL_REPOSITORY,
                        version,
                        index=server.url,
                        out=got_lines.append,
                        wait=0,
                        sleep=lambda _: None,
                    )
                ok = common.expect(label, got, want, got_lines, needle, out) and ok

        case("every wheel published and read back", 0, f"ok: {first} on PyPI")
        case("a wheel held with the attested bytes is skipped", 0, f"skip: {first}", "same")
        case("a wheel held with other bytes stops the run", 1, f"FAIL: {first} is on", "other")
        case("PyPI serving another digest", 1, f"PyPI serves {first} with SHA-256", "", "digest")
        case("a wheel with no provenance", 1, f"PyPI's provenance for {first}", "", "provenance")
        case("a wheel missing from PyPI", 1, f"PyPI does not list {first}", "", "missing")
        # A provenance is ours only when this repository's workflow published it in its
        # environment.
        made = f"{first}'s provenance does not name"
        for fault in ("repository", "workflow", "environment"):
            case(f"a provenance from another {fault}", 1, made, "", fault)
    return 0 if ok else 1


def wasiverse_main(argv: list[str]) -> int:
    from pathlib import Path

    parser = argparse.ArgumentParser(prog="pypi_readback.py wasiverse")
    sub = parser.add_subparsers(dest="command", required=True)
    up = sub.add_parser("publish")
    up.add_argument("--dir", type=Path, required=True)
    up.add_argument("--sums", type=Path, required=True)
    up.add_argument("--version", required=True)
    up.add_argument("--index", default=PYPI)
    back = sub.add_parser("readback")
    back.add_argument("--sums", type=Path, required=True)
    back.add_argument("--repository", required=True)
    back.add_argument("--version", required=True)
    back.add_argument("--url-out", required=True)
    back.add_argument("--index", default=PYPI)
    sub.add_parser("rehearse")
    args = parser.parse_args(argv)
    if args.command == "rehearse":
        return wasiverse_rehearse()
    sums = args.sums.read_text(encoding="utf-8")
    index = args.index.rstrip("/")
    if args.command == "publish":
        return wasiverse_publish(args.dir, sums, args.version, index=index)
    return wasiverse_readback(
        sums, args.repository, args.version, index=index, keep=_writer(args.url_out)
    )


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
