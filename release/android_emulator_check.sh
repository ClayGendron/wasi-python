#!/bin/sh
# Runs the Android x86-64 command on an emulator, as a phone runs it from a shell.
#
#     sh release/android_emulator_check.sh <bare binary> [<folder of the release's jq files>]
#
# The binary goes to /data/local/tmp by adb, where a shell user may run programs, and the program
# store and the compiled-module cache sit beside it. With a folder, `download jq --from` reads
# jq's files from it (pushed first), else from the catalogue's release. Then `run jq -n 1` must
# print 1, and a run with `--json` must report `compiled` 0: the module came precompiled for
# android-x86_64 and was loaded, not compiled on the device.
set -eu

bin="$1"
from="${2:-}"
dev=/data/local/tmp/wasiverse-check
envs="WASIVERSE_ARTIFACTS=$dev/store WASIVERSE_CACHE=$dev/cache"

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

adb wait-for-device
adb shell "rm -rf $dev && mkdir -p $dev/store $dev/cache $dev/release"
adb push "$bin" "$dev/wasiverse"
adb shell "chmod 755 $dev/wasiverse"
adb shell "$dev/wasiverse --version" || fail "the command did not start"
if [ -n "$from" ]; then
  for f in "$from"/*; do
    adb push "$f" "$dev/release/"
  done
  adb shell "$envs $dev/wasiverse download jq --from $dev/release" || fail "download jq --from failed"
else
  adb shell "$envs $dev/wasiverse download jq" || fail "download jq failed"
fi
out="$(adb shell "$envs $dev/wasiverse run jq -n 1" | tr -d '\r')"
[ "$out" = "1" ] || fail "run jq -n 1 printed '$out'"
json="$(adb shell "$envs $dev/wasiverse run --json jq -n 1" | tr -d '\r')"
echo "$json"
echo "$json" | grep -Eq '"compiled": ?0[,}]' || fail "the precompiled module was compiled again"
echo "ok: on the emulator the command downloads jq, runs it, and loads it precompiled"
