#!/bin/sh
# Signs and notarizes the macOS commands with Apple's own tools, in four steps the signing job runs
# one by one:
#
#     sh release/signing/sign_macos.sh keychain <keychain>
#     sh release/signing/sign_macos.sh sign <keychain> <entitlements> <file>...
#     sh release/signing/sign_macos.sh notarize <file> <notary log to write>
#     sh release/signing/sign_macos.sh cleanup <keychain>
#
# keychain: a new keychain with a random password, holding the Developer ID Application
# certificate from APPLE_DEVELOPER_ID_P12 (base64) and APPLE_DEVELOPER_ID_P12_PASSWORD, unlocked
# for codesign and put on the user's search list.
# sign: each file with that identity (the one of team APPLE_TEAM_ID), the hardened runtime, a
# secure timestamp and the entitlements; then verified strictly and judged.
# notarize: the signed file, zipped for submission only, sent to Apple's notary service with the
# App Store Connect key (APPLE_NOTARY_KEY_P8 in base64, APPLE_NOTARY_KEY_ID,
# APPLE_NOTARY_ISSUER_ID), waited for; Apple's log is kept, even for a refused submission, and the
# file's CDHash must be in it.
# cleanup: deletes the keychain; the job runs it whatever happened before.
#
# The certificate and the key are written only into a temporary folder that each step removes on
# exit, and no secret is printed.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
  echo "ERROR: $*" >&2
  exit 1
}

need() {
  for name; do
    eval "value=\${$name:-}"
    # shellcheck disable=SC2154
    [ -n "$value" ] || fail "the secret $name is empty"
  done
}

judge() {
  python3 -I "$here/check_signature.py" "$@"
}

make_keychain() {
  kc="$1"
  need APPLE_DEVELOPER_ID_P12 APPLE_DEVELOPER_ID_P12_PASSWORD
  password="$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')"
  echo "::add-mask::$password"
  printf '%s' "$APPLE_DEVELOPER_ID_P12" | base64 --decode > "$tmp/developer-id.p12"
  security create-keychain -p "$password" "$kc"
  security set-keychain-settings -lut 21600 "$kc"
  security unlock-keychain -p "$password" "$kc"
  security import "$tmp/developer-id.p12" -k "$kc" -f pkcs12 \
    -P "$APPLE_DEVELOPER_ID_P12_PASSWORD" -T /usr/bin/codesign
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$kc" > /dev/null
  # The new keychain goes first on the search list, before the ones already there.
  security list-keychains -d user | sed -e 's/^[[:space:]]*"//' -e 's/"$//' > "$tmp/keychains"
  set -- "$kc"
  while IFS= read -r existing; do
    [ -n "$existing" ] && set -- "$@" "$existing"
  done < "$tmp/keychains"
  security list-keychains -d user -s "$@"
  echo "a temporary keychain holds the Developer ID certificate"
}

sign_files() {
  kc="$1"
  entitlements="$2"
  shift 2
  need APPLE_TEAM_ID
  identity="$(security find-identity -v -p codesigning "$kc" \
    | awk -v team="($APPLE_TEAM_ID)\"" '/"Developer ID Application: / && index($0, team) { print $2; exit }')"
  [ -n "$identity" ] || fail "the keychain holds no Developer ID Application identity of the team"
  for f; do
    codesign --force --options runtime --timestamp --entitlements "$entitlements" \
      --keychain "$kc" --sign "$identity" "$f"
    codesign --verify --strict --verbose=2 "$f"
    codesign -dvvv "$f" > "$tmp/codesign.txt" 2>&1
    judge codesign "$tmp/codesign.txt" --team-id "$APPLE_TEAM_ID"
    echo "signed $f"
  done
}

notarize() {
  f="$1"
  log="$2"
  need APPLE_NOTARY_KEY_P8 APPLE_NOTARY_KEY_ID APPLE_NOTARY_ISSUER_ID
  printf '%s' "$APPLE_NOTARY_KEY_P8" | base64 --decode > "$tmp/notary-key.p8"
  # The notary service takes a zip; the zip is for the submission only, and the release carries
  # the signed file itself. No ticket can be stapled to a bare binary.
  zip="$tmp/$(basename "$f").zip"
  ditto -c -k --keepParent "$f" "$zip"
  # A refused submission must not end the step before Apple's log, which says why, is kept: the
  # status is held, the log fetched whenever a submission id came back, and then the step fails.
  submitted=0
  xcrun notarytool submit "$zip" --key "$tmp/notary-key.p8" \
    --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID" \
    --wait --output-format json > "$tmp/submission.json" || submitted=$?
  id="$(judge submission "$tmp/submission.json")" || id=""
  if [ -n "$id" ]; then
    mkdir -p "$(dirname "$log")"
    xcrun notarytool log "$id" "$log" --key "$tmp/notary-key.p8" \
      --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID"
  fi
  [ -n "$id" ] || fail "notarytool submit exited $submitted for $f with no submission id, so no log could be fetched"
  [ "$submitted" -eq 0 ] || fail "notarytool submit exited $submitted for $f; Apple's log is $log"
  codesign -dvvv "$f" > "$tmp/codesign.txt" 2>&1
  judge notarized --log "$log" "$tmp/codesign.txt"
  echo "notarized $f; Apple's log is $log"
}

cleanup() {
  kc="$1"
  security delete-keychain "$kc" 2> /dev/null || true
  rm -f "$kc"
  echo "the temporary keychain is deleted"
}

[ "$#" -ge 2 ] || fail "usage: sign_macos.sh keychain|sign|notarize|cleanup <arguments>"
step="$1"
shift
case "$step" in
  keychain) make_keychain "$1" ;;
  sign) sign_files "$@" ;;
  notarize) notarize "$1" "$2" ;;
  cleanup) cleanup "$1" ;;
  *) fail "unknown step $step" ;;
esac
