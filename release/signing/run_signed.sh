#!/bin/sh
# Runs a signed macOS command as a user would, before anything is packed from it.
#
#     sh release/signing/run_signed.sh <signed command> [<folder of the release's jq files>]
#
# Under the hardened runtime a process may not make writable memory executable without its
# entitlement, and the engine does exactly that for the code it compiles and for the precompiled
# code it loads. So the command downloads jq (from the folder when given, else from the
# catalogue's release), runs `jq -n 1` with an empty module cache, which must compile it
# (`compiled` 1), and again with the cache the download filled, which must load it precompiled
# (`compiled` 0). Either run failing stops the release.
set -eu

bin="$1"
from="${2:-}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

mkdir -p "$work/store" "$work/cache" "$work/empty"
chmod 700 "$work/cache" "$work/empty"
"$bin" --version || fail "the signed command did not start"
if [ -n "$from" ]; then
  "$bin" download jq --from "$from" --dir "$work/store" --cache-dir "$work/cache" \
    || fail "download jq --from failed"
else
  "$bin" download jq --dir "$work/store" --cache-dir "$work/cache" || fail "download jq failed"
fi

compiled="$("$bin" run --no-download --dir "$work/store" --cache-dir "$work/empty" --json jq -n 1)" \
  || fail "the signed command could not compile and run jq"
echo "$compiled"
echo "$compiled" | grep -q '"stdout":"1\\n"' || fail "jq -n 1 did not print 1 when compiled"
echo "$compiled" | grep -Eq '"compiled": ?1[,}]' || fail "the run did not compile jq"

loaded="$("$bin" run --no-download --dir "$work/store" --cache-dir "$work/cache" --json jq -n 1)" \
  || fail "the signed command could not load the precompiled jq"
echo "$loaded"
echo "$loaded" | grep -q '"stdout":"1\\n"' || fail "jq -n 1 did not print 1 when precompiled"
echo "$loaded" | grep -Eq '"compiled": ?0[,}]' || fail "the precompiled jq was compiled again"
echo "ok: the signed command compiles jq and loads it precompiled"
