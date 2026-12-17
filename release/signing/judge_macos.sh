#!/bin/sh
# Judges a macOS command's signature and notarization, as a reader can:
#
#     sh release/signing/judge_macos.sh <command> <Apple's notary log for it> <team id>
#
# `codesign --verify --strict` must pass; `codesign -dvvv` must show a Developer ID Application
# signer of the team the release names, the hardened runtime and a secure timestamp; and the command's CDHash must be
# in the notary log's tickets, which is what shows these bytes were notarized, since no ticket is
# stapled to a bare binary. `spctl`'s answer is printed and not judged: on a binary outside an app
# it may say the code is not an app, whatever its notarization.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
cmd="$1"
log="$2"
team="${3:-}"
[ -n "$team" ] || { echo "ERROR: no team id to judge the signer by" >&2; exit 1; }
out="$(mktemp)"
trap 'rm -f "$out"' EXIT

codesign --verify --strict --verbose=2 "$cmd"
codesign -dvvv "$cmd" > "$out" 2>&1
cat "$out"
python3 -I "$here/check_signature.py" codesign "$out" --team-id "$team"
python3 -I "$here/check_signature.py" notarized --log "$log" "$out"
echo "spctl's answer, printed and not judged:"
spctl --assess --type execute -vv "$cmd" 2>&1 || true
echo "the signature and the notarization of $cmd are judged good"
