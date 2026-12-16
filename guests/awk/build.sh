#!/usr/bin/env bash
# Reproducibly build awk.wasm (onetrueawk 20261106, zero upstream source patches) for wasm32-wasip1.
set -euo pipefail

export SOURCE_DATE_EPOCH=1767225600
export LC_ALL=C
export TZ=UTC
export ZERO_AR_DATE=1

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SDK="$REPO_ROOT/build/tools/wasi-sdk"
YACC="$REPO_ROOT/build/tools/byacc/yacc"
TARBALL="$REPO_ROOT/downloads/onetrueawk-20261106.tar.gz"
RECIPES="$REPO_ROOT/guests/awk/recipes"
OUT_DIR="$REPO_ROOT/build/guests"
mkdir -p "$OUT_DIR"

build_one() {
  local workdir="$1"
  rm -rf "$workdir"
  mkdir -p "$workdir"
  tar -C "$workdir" --strip-components=1 -xzf "$TARBALL"
  python3 -I "$REPO_ROOT/guests/verify_patches.py" --tree awk "$workdir"
  (
    cd "$workdir"
    "$YACC" -d -b awkgram awkgram.y
    cc -O2 -o maketab maketab.c
    ./maketab awkgram.tab.h >proctab.c

    local cflags=(
      --target=wasm32-wasip1
      "--sysroot=$SDK/share/wasi-sysroot"
      -O2
      -mllvm -wasm-enable-sjlj
      -mllvm -wasm-use-legacy-eh=false
      -D_WASI_EMULATED_SIGNAL
      "-I$RECIPES/include"
      "-ffile-prefix-map=$workdir=/awk-src"
      "-ffile-prefix-map=$RECIPES=/awk-recipes"
      "-fmacro-prefix-map=$workdir=/awk-src"
      "-fmacro-prefix-map=$RECIPES=/awk-recipes"
      "-ffile-prefix-map=$REPO_ROOT/guests/common=/wasiverse-common"
    )
    local srcs=(awkgram.tab.c b.c main.c parse.c proctab.c tran.c lib.c run.c lex.c math.c)
    local objs=()
    for s in "${srcs[@]}"; do
      local o="${s%.c}.o"
      "$SDK/bin/clang" "${cflags[@]}" -c "$s" -o "$o"
      objs+=("$o")
    done
    "$SDK/bin/clang" "${cflags[@]}" -c "$RECIPES/wasi_stubs.c" -o wasi_stubs.o
    objs+=(wasi_stubs.o)
    # The working-directory step every guest takes before main: the function and its constructor.
    "$SDK/bin/clang" "${cflags[@]}" -c "$REPO_ROOT/guests/common/start_dir.c" -o start_dir.o
    "$SDK/bin/clang" "${cflags[@]}" -DWASIVERSE_START_DIR_CONSTRUCTOR \
      -c "$REPO_ROOT/guests/common/start_dir.c" -o start_dir_ctor.o
    objs+=(start_dir.o start_dir_ctor.o)
    "$SDK/bin/clang" --target=wasm32-wasip1 "--sysroot=$SDK/share/wasi-sysroot" \
      --no-wasm-opt -Wl,--strip-all -Wl,-z,stack-size=1048576 \
      "${objs[@]}" -lsetjmp -lwasi-emulated-signal -lm -o "$workdir/awk.wasm"
  )
}

build_one "$OUT_DIR/awk-a"
build_one "$OUT_DIR/awk-b"
cmp "$OUT_DIR/awk-a/awk.wasm" "$OUT_DIR/awk-b/awk.wasm" || {
  echo "REPRODUCIBILITY FAILURE: awk-a/awk.wasm != awk-b/awk.wasm" >&2
  exit 1
}
cp "$OUT_DIR/awk-a/awk.wasm" "$OUT_DIR/awk.wasm"
rm -rf "$OUT_DIR/awk-a" "$OUT_DIR/awk-b" "$OUT_DIR/awk-a.wasm" "$OUT_DIR/awk-b.wasm"

"$REPO_ROOT/target/release/guest_tool" inspect "$OUT_DIR/awk.wasm" false
"$REPO_ROOT/target/release/guest_tool" zstd19 "$OUT_DIR/awk.wasm" "$OUT_DIR/awk.wasm.zst"
uv run --no-sync python "$REPO_ROOT/guests/common/pack_notices.py" awk "$OUT_DIR/awk-notices.zip"
echo "awk: reproducible build, validate_imports(false), zstd-19, and notices OK."
