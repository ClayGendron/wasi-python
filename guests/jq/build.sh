#!/usr/bin/env bash
# Reproducibly build jq.wasm (jaq v3.2.0 + 1 WASI patch) for wasm32-wasip1.
set -euo pipefail

export SOURCE_DATE_EPOCH=1767225600
export LC_ALL=C
export TZ=UTC
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=2

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TARBALL="$REPO_ROOT/downloads/jaq-v3.2.0.tar.gz"
OUT_DIR="$REPO_ROOT/build/guests"
mkdir -p "$OUT_DIR"

build_one() {
  local workdir="$1"
  rm -rf "$workdir"
  mkdir -p "$workdir/src" "$workdir/target"
  tar -C "$workdir/src" --strip-components=1 -xzf "$TARBALL"
  for p in "$REPO_ROOT/guests/jq/patches/"*.patch; do
    [ -e "$p" ] || continue
    patch -d "$workdir/src" --batch --forward -p1 --fuzz=0 -i "$p"
  done
  python3 -I "$REPO_ROOT/guests/verify_patches.py" --tree jq "$workdir/src"
  (
    cd "$workdir/src"
    uv run --no-sync python -c "
import sys
from pathlib import Path
sys.path.insert(0, '$REPO_ROOT/guests')
import check_licenses
errs = check_licenses.check_rust_manifest(Path('$workdir/src/Cargo.toml'))
if errs:
    raise SystemExit('\n'.join(errs))
"
    CARGO_PROFILE_RELEASE_OPT_LEVEL=3 \
      CARGO_PROFILE_RELEASE_LTO=true \
      CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
      CARGO_PROFILE_RELEASE_PANIC=abort \
      CARGO_PROFILE_RELEASE_STRIP=symbols \
      RUSTFLAGS="--remap-path-prefix=$workdir/src=/jaq-src --remap-path-prefix=$HOME=/home/build" \
      CARGO_TARGET_DIR="$workdir/target" \
      cargo build --target wasm32-wasip1 --release --locked --no-default-features -p jaq --bin jaq
  )
}

build_one "$OUT_DIR/jq-a"
build_one "$OUT_DIR/jq-b"
cmp "$OUT_DIR/jq-a/target/wasm32-wasip1/release/jaq.wasm" \
    "$OUT_DIR/jq-b/target/wasm32-wasip1/release/jaq.wasm" || {
  echo "REPRODUCIBILITY FAILURE: jq-a != jq-b" >&2
  exit 1
}
cp "$OUT_DIR/jq-a/target/wasm32-wasip1/release/jaq.wasm" "$OUT_DIR/jq.wasm"
uv run --no-sync python "$REPO_ROOT/guests/common/pack_notices.py" jq "$OUT_DIR/jq-notices.zip" --rust --cargo-manifest "$OUT_DIR/jq-a/src/Cargo.toml"
rm -rf "$OUT_DIR/jq-a" "$OUT_DIR/jq-b"

"$REPO_ROOT/target/release/examples/guest_tool" inspect "$OUT_DIR/jq.wasm" false
"$REPO_ROOT/target/release/examples/guest_tool" zstd19 "$OUT_DIR/jq.wasm" "$OUT_DIR/jq.wasm.zst"
echo "jq: reproducible build, licences, validate_imports(false), zstd-19, and notices OK."
