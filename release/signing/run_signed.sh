#!/bin/sh
# Runs a signed macOS command as a user would, before anything is packed from it.
#
#     sh release/signing/run_signed.sh <signed command> [<folder of the release's jq files>]
#
# Under the hardened runtime a process may not make writable memory executable without its
# entitlement, and the engine does exactly that for the code it compiles and for the precompiled
# code it loads. So the command downloads jq (from the folder when given, else from the
# catalogue's release), runs `jq -n 1` with an empty module cache, which must compile it
# (`compiled` 1, `loaded` 0), and again with the cache the download filled, which must load it
# precompiled (`compiled` 0, `loaded` 1). Each run's JSON is read by judge_run.py, as JSON.
# Either run failing stops the release.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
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

"$bin" run --no-download --dir "$work/store" --cache-dir "$work/empty" --json jq -n 1 \
  > "$work/compiled.json" || fail "the signed command could not compile and run jq"
cat "$work/compiled.json"
python3 -I "$here/judge_run.py" --compiled 1 --loaded 0 "$work/compiled.json" \
  || fail "the run from an empty cache did not compile and run jq"

"$bin" run --no-download --dir "$work/store" --cache-dir "$work/cache" --json jq -n 1 \
  > "$work/loaded.json" || fail "the signed command could not load the precompiled jq"
cat "$work/loaded.json"
python3 -I "$here/judge_run.py" --compiled 0 --loaded 1 "$work/loaded.json" \
  || fail "the run did not load jq precompiled"
echo "ok: the signed command compiles jq and loads it precompiled"
