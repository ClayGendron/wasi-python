#!/bin/sh
# Puts the emulator's system image, pinned by SHA-256 in guests/SHA256SUMS and verified when it
# was fetched, where the SDK keeps the one the emulator action installed, so the emulator boots
# the pinned bytes whichever revision the SDK manager chose.
#
#     sh release/android_system_image.sh <system image zip> <api level> <arch>
set -eu

zip="$1"
api="$2"
arch="$3"
sdk="${ANDROID_SDK_ROOT:-${ANDROID_HOME:?the Android SDK is not set}}"
parent="$sdk/system-images/android-$api/default"
[ -d "$parent/$arch" ] || { echo "FAIL: no system image at $parent/$arch" >&2; exit 1; }
rm -rf "${parent:?}/$arch"
unzip -q "$zip" -d "$parent"
[ -f "$parent/$arch/system.img" ] || { echo "FAIL: the pinned zip holds no $arch/system.img" >&2; exit 1; }
echo "system image: $(basename "$zip") at $parent/$arch"
