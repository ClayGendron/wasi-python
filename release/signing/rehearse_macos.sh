#!/bin/sh
# A dispatch's rehearsal of the signed macOS run, with no certificate and no secret:
#
#     sh release/signing/rehearse_macos.sh <control> <entitled> <summary file> [<jq files folder>]
#
# Both commands are the unsigned build signed ad hoc with the hardened runtime; <entitled> also
# carries the entitlement, <control> does not. The control runs first and is expected to fail,
# since without the entitlement the engine may not make its code executable. Then the entitled
# command must pass run_signed.sh, or this exits 1. What the pair shows goes on the summary page:
# if the control ran clean, the hardened runtime was not enforced on the ad-hoc signature and the
# rehearsal shows nothing about the entitlement, which is said and is not a failure.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
control="$1"
entitled="$2"
summary="$3"
from="${4:-}"

say() {
  echo "$*"
  echo "$*" >> "$summary"
}

control_ran=no
echo "the control, signed ad hoc with the hardened runtime and no entitlement:"
if sh "$here/run_signed.sh" "$control" "$from"; then
  control_ran=yes
fi
echo "the command signed ad hoc with the hardened runtime and the entitlement:"
if ! sh "$here/run_signed.sh" "$entitled" "$from"; then
  say "rehearsal: the command signed ad hoc with its entitlement failed to compile or load jq"
  exit 1
fi
if [ "$control_ran" = yes ]; then
  say "rehearsal: the control without the entitlement ran clean, so the hardened runtime was not enforced on an ad-hoc signature; this rehearsal shows nothing about the entitlement"
else
  say "rehearsal: the control without the entitlement failed and the entitled command passed: the entitlement is what lets the engine make its code executable"
fi
