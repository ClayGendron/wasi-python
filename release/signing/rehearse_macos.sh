#!/bin/sh
# A dispatch's rehearsal of the signed macOS run, with no certificate and no secret:
#
#     sh release/signing/rehearse_macos.sh <control> <entitled> <summary file> [<jq files folder>]
#
# Both commands are the unsigned build signed ad hoc with the hardened runtime; <entitled> also
# carries the entitlement, <control> does not. The entitled command runs first, downloading jq's
# files once, and must pass run_signed.sh, or this exits 1. The control then runs on copies of
# the same files, so a download cannot fail it alone; it is expected to fail when it runs jq,
# since without the entitlement the engine may not make its code executable. What the pair shows
# goes on the summary page, and only a control that failed running jq says the entitlement is
# what lets the engine run. A control that ran clean, or failed before it ran jq, shows nothing
# about the entitlement; that is said and is not a failure.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
control="$1"
entitled="$2"
summary="$3"
from="${4:-}"
shared="$(mktemp -d)"
trap 'rm -rf "$shared"' EXIT

say() {
  echo "$*"
  echo "$*" >> "$summary"
}

echo "the command signed ad hoc with the hardened runtime and the entitlement:"
if ! sh "$here/run_signed.sh" --keep "$shared/jq" "$entitled" "$from"; then
  say "rehearsal: the command signed ad hoc with its entitlement failed to compile or load jq"
  exit 1
fi
echo "the control, signed ad hoc with the hardened runtime and no entitlement:"
status=0
sh "$here/run_signed.sh" --ready "$shared/jq" "$control" || status=$?
case "$status" in
  0)
    say "rehearsal: the control without the entitlement ran clean, so the hardened runtime was not enforced on an ad-hoc signature; this rehearsal shows nothing about the entitlement" ;;
  3)
    say "rehearsal: the control without the entitlement failed running jq and the entitled command passed: the entitlement is what lets the engine make its code executable" ;;
  *)
    say "rehearsal: the control failed before it ran jq; this rehearsal shows nothing about the entitlement" ;;
esac
