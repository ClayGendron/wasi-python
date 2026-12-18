#!/usr/bin/env bash
# Reproducibly build wasiverse-utils.wasm (16-command pure-Rust multicall binary) for wasm32-wasip1.
set -euo pipefail

export SOURCE_DATE_EPOCH=1767225600
export LC_ALL=C
export TZ=UTC
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=2

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SRC="$REPO_ROOT/guests/utils"
SDK="$REPO_ROOT/build/tools/wasi-sdk"
COMMON="$REPO_ROOT/guests/common"
OUT_DIR="$REPO_ROOT/build/guests"
mkdir -p "$OUT_DIR"
# The Rust these builds use, the release's, and a stop in one line when it is not installed.
. "$REPO_ROOT/guests/common/rust.sh"

cargo fmt --manifest-path "$SRC/Cargo.toml" -- --check
cargo clippy --manifest-path "$SRC/Cargo.toml" --target wasm32-wasip1 --locked -- -D warnings

build_one() {
  local tdir="$1"
  rm -rf "$tdir"
  mkdir -p "$tdir/start-dir"
  # The working-directory step every guest takes before main: the function and its constructor.
  local ccflags=(--target=wasm32-wasip1 "--sysroot=$SDK/share/wasi-sysroot" -O2 -Wall -Wextra -Werror
    "-ffile-prefix-map=$COMMON=/wasiverse-common")
  "$SDK/bin/clang" "${ccflags[@]}" -c "$COMMON/start_dir.c" -o "$tdir/start-dir/start_dir.o"
  "$SDK/bin/clang" "${ccflags[@]}" -DWASIVERSE_START_DIR_CONSTRUCTOR \
    -c "$COMMON/start_dir.c" -o "$tdir/start-dir/start_dir_ctor.o"
  RUSTFLAGS="--remap-path-prefix=$REPO_ROOT=/wasiverse --remap-path-prefix=$HOME=/home/build -C strip=symbols -C link-arg=$tdir/start-dir/start_dir.o -C link-arg=$tdir/start-dir/start_dir_ctor.o" \
    CARGO_TARGET_DIR="$tdir" \
    cargo build --manifest-path "$SRC/Cargo.toml" --target wasm32-wasip1 --release --locked
}

build_one "$OUT_DIR/utils-a"
build_one "$OUT_DIR/utils-b"
cmp "$OUT_DIR/utils-a/wasm32-wasip1/release/wasiverse-utils.wasm" \
    "$OUT_DIR/utils-b/wasm32-wasip1/release/wasiverse-utils.wasm" || {
  echo "REPRODUCIBILITY FAILURE: utils-a != utils-b" >&2
  exit 1
}
cp "$OUT_DIR/utils-a/wasm32-wasip1/release/wasiverse-utils.wasm" "$OUT_DIR/wasiverse-utils.wasm"
rm -rf "$OUT_DIR/utils-a" "$OUT_DIR/utils-b"

"$REPO_ROOT/target/release/guest_tool" inspect "$OUT_DIR/wasiverse-utils.wasm" false
"$REPO_ROOT/target/release/guest_tool" zstd19 "$OUT_DIR/wasiverse-utils.wasm" "$OUT_DIR/wasiverse-utils.wasm.zst"
uv run --no-sync python "$REPO_ROOT/guests/common/pack_notices.py" utils "$OUT_DIR/wasiverse-utils-notices.zip" --rust --cargo-manifest "$REPO_ROOT/guests/utils/Cargo.toml"
uv run --no-sync python "$REPO_ROOT/guests/check_licenses.py" utils
echo "utils: reproducible build, clippy, licences, validate_imports(false), zstd-19, and notices OK."
