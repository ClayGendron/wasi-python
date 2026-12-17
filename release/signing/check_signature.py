"""Judge a macOS command's signature and its notarization from what Apple's tools print.

    python3 -I release/signing/check_signature.py codesign <codesign -dvvv output> [--team-id <id>]
    python3 -I release/signing/check_signature.py notarized --log <notary log> <codesign output>
    python3 -I release/signing/check_signature.py submission <notarytool's JSON answer>

`codesign` passes when the first `Authority=` line is `Developer ID Application: <name> (<team>)`,
`TeamIdentifier=` is that team (and `--team-id`'s, when given), the code directory's flags are
exactly `flags=0x10000(runtime)` (the hardened runtime, and not an ad-hoc or linker signature),
and a `Timestamp=` line shows a secure timestamp, not only a `Signed Time=`.

`notarized` passes when Apple's notary log says `Accepted` and one of its `ticketContents` holds
the command's `CDHash`. No ticket can be stapled to a bare binary, so the log the signing job
keeps is what shows that these bytes, and no others, were notarized. `spctl` is not judged here:
on a binary outside an app it may answer that the code is not an app, whatever its notarization.

`submission` prints the submission's id, so its log can be fetched whatever its status.

Each judged line is printed; a failure names what it found on standard error and exits 1.
Standard library only, and Python 3.9 or later, as a runner's own Python runs it.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

AUTHORITY = re.compile(r"Developer ID Application: .+ \(([A-Z0-9]{10})\)")
TEAM = re.compile(r"[A-Z0-9]{10}")
RUNTIME = "flags=0x10000(runtime)"
HASH = re.compile(r"[0-9a-f]{40}([0-9a-f]{24})?")


class Refused(Exception):
    """The signature or the notarization is not what a release carries."""


def fields(text: str) -> dict[str, list[str]]:
    """Every `key=value` line, each key's values in order."""
    out: dict[str, list[str]] = {}
    for line in text.splitlines():
        key, sep, value = line.strip().partition("=")
        if sep:
            out.setdefault(key, []).append(value.strip())
    return out


def judge_codesign(text: str, team_id: str | None) -> list[str]:
    found = fields(text)
    authority = (found.get("Authority") or ["none"])[0]
    m = AUTHORITY.fullmatch(authority)
    if not m:
        raise Refused(f"the signer is not a Developer ID Application certificate: {authority}")
    team = (found.get("TeamIdentifier") or ["none"])[0]
    if not TEAM.fullmatch(team) or team != m.group(1):
        raise Refused(f"TeamIdentifier={team} is not the signer's team {m.group(1)}")
    if team_id is not None and team != team_id:
        raise Refused(f"TeamIdentifier={team} is not the team the release signs with")
    directory = next((line for line in text.splitlines() if line.startswith("CodeDirectory ")), "")
    if RUNTIME not in directory.split():
        raise Refused(f"the code directory is not signed for the hardened runtime: {directory}")
    if not found.get("Timestamp"):
        raise Refused("the signature carries no secure timestamp")
    return [f"Authority={authority}", f"TeamIdentifier={team}", RUNTIME, "Timestamp present"]


def cdhash(text: str) -> str:
    values = fields(text).get("CDHash") or []
    if len(values) != 1 or not HASH.fullmatch(values[0].lower()):
        raise Refused(f"codesign printed no single CDHash: {values}")
    return values[0].lower()


def judge_notarized(log_text: str, codesign_text: str) -> list[str]:
    want = cdhash(codesign_text)
    try:
        log = json.loads(log_text)
    except ValueError as error:
        raise Refused(f"the notary log is not JSON: {error}") from error
    if not isinstance(log, dict):
        raise Refused("the notary log is not a JSON object")
    status = log.get("status")
    if status != "Accepted":
        raise Refused(f"the notary log's status is {status!r}, not 'Accepted'")
    tickets = log.get("ticketContents") or []
    held = [str(t.get("cdhash", "")).lower() for t in tickets if isinstance(t, dict)]
    if want not in held:
        raise Refused(f"the notary log's tickets hold no CDHash {want}; they hold {held}")
    return [f"CDHash={want} is in the notary log, status Accepted"]


def submission_id(text: str) -> str:
    doc = json.loads(text)
    ident = doc.get("id") if isinstance(doc, dict) else None
    if not isinstance(ident, str) or not ident:
        raise Refused(f"notarytool answered with no submission id: {text.strip()}")
    print(f"notarytool: submission {ident}, status {doc.get('status')}", file=sys.stderr)
    return ident


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="mode", required=True)
    one = sub.add_parser("codesign")
    one.add_argument("output", type=Path)
    one.add_argument("--team-id")
    two = sub.add_parser("notarized")
    two.add_argument("output", type=Path)
    two.add_argument("--log", type=Path, required=True)
    three = sub.add_parser("submission")
    three.add_argument("output", type=Path)
    ns = parser.parse_args(argv)
    try:
        text = ns.output.read_text(encoding="utf-8")
        if ns.mode == "submission":
            print(submission_id(text))
            return 0
        if ns.mode == "codesign":
            lines = judge_codesign(text, ns.team_id)
        else:
            lines = judge_notarized(ns.log.read_text(encoding="utf-8"), text)
    except (Refused, OSError, ValueError) as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 1
    for line in lines:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
