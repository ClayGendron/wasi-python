#!/usr/bin/env bash
# Reproducibly build sed.wasm (FreeBSD sed 14.2.0) for wasm32-wasip1.
set -euo pipefail

export SOURCE_DATE_EPOCH=1767225600
export LC_ALL=C
export TZ=UTC
export ZERO_AR_DATE=1

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SDK="$REPO_ROOT/build/tools/wasi-sdk"
DOWNLOADS="$REPO_ROOT/downloads"
RECIPES="$REPO_ROOT/guests/sed/recipes"
PATCHES="$REPO_ROOT/guests/sed/patches"
OUT_DIR="$REPO_ROOT/build/guests"
mkdir -p "$OUT_DIR"

build_one() {
  local workdir="$1"
  rm -rf "$workdir"
  mkdir -p "$workdir"
  for f in compile.c defs.h extern.h main.c misc.c process.c POSIX; do
    cp "$DOWNLOADS/freebsd-sed-14.2.0-$f" "$workdir/$f"
  done
  (
    cd "$workdir"
    for p in "$PATCHES"/*.patch; do
      [ -f "$p" ] || continue
      patch --batch --forward -p1 --fuzz=0 -i "$p" >/dev/null
    done
    python3 -I "$REPO_ROOT/guests/verify_patches.py" --tree sed "$workdir"

    local cflags=(
      --target=wasm32-wasip1
      "--sysroot=$SDK/share/wasi-sysroot"
      -O2
      -D_WASI_EMULATED_GETPID
      -D_WASI_EMULATED_MMAN
      "-I$RECIPES/include"
      -include "$RECIPES/wasi_sed_compat.h"
      "-ffile-prefix-map=$workdir=/sed-src"
      "-ffile-prefix-map=$RECIPES=/sed-recipes"
      "-fmacro-prefix-map=$workdir=/sed-src"
      "-fmacro-prefix-map=$RECIPES=/sed-recipes"
      "-ffile-prefix-map=$REPO_ROOT/guests/common=/wasiverse-common"
    )
    local srcs=(compile.c main.c misc.c process.c)
    local objs=()
    for s in "${srcs[@]}"; do
      local o="${s%.c}.o"
      "$SDK/bin/clang" "${cflags[@]}" -c "$s" -o "$o"
      objs+=("$o")
    done
    "$SDK/bin/clang" --target=wasm32-wasip1 "--sysroot=$SDK/share/wasi-sysroot" -O2 \
      "-I$RECIPES/include" \
      "-ffile-prefix-map=$RECIPES=/sed-recipes" \
      "-fmacro-prefix-map=$RECIPES=/sed-recipes" \
      -c "$RECIPES/wasi_err.c" -o wasi_err.o
    objs+=(wasi_err.o)
    # The working-directory step every guest takes before main: the function and its constructor.
    "$SDK/bin/clang" "${cflags[@]}" -c "$REPO_ROOT/guests/common/start_dir.c" -o start_dir.o
    "$SDK/bin/clang" "${cflags[@]}" -DWASIVERSE_START_DIR_CONSTRUCTOR \
      -c "$REPO_ROOT/guests/common/start_dir.c" -o start_dir_ctor.o
    objs+=(start_dir.o start_dir_ctor.o)
    "$SDK/bin/clang" --target=wasm32-wasip1 "--sysroot=$SDK/share/wasi-sysroot" \
      --no-wasm-opt -Wl,--strip-all -Wl,-z,stack-size=1048576 \
      "${objs[@]}" -lwasi-emulated-getpid -lwasi-emulated-mman -o "$workdir/sed.wasm"
  )
}

build_one "$OUT_DIR/sed-a"
build_one "$OUT_DIR/sed-b"
cmp "$OUT_DIR/sed-a/sed.wasm" "$OUT_DIR/sed-b/sed.wasm" || {
  echo "REPRODUCIBILITY FAILURE: sed-a/sed.wasm != sed-b/sed.wasm" >&2
  exit 1
}
cp "$OUT_DIR/sed-a/sed.wasm" "$OUT_DIR/sed.wasm"
rm -rf "$OUT_DIR/sed-a" "$OUT_DIR/sed-b"

"$REPO_ROOT/target/release/guest_tool" inspect "$OUT_DIR/sed.wasm" false
"$REPO_ROOT/target/release/guest_tool" zstd19 "$OUT_DIR/sed.wasm" "$OUT_DIR/sed.wasm.zst"
uv run --no-sync python "$REPO_ROOT/guests/common/pack_notices.py" sed "$OUT_DIR/sed-notices.zip"
echo "sed: reproducible build, validate_imports(false), zstd-19, and notices OK."
