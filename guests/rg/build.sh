#!/usr/bin/env bash
# Reproducibly build rg.wasm (ripgrep 16.0.0) for wasm32-wasip1.
set -euo pipefail

export SOURCE_DATE_EPOCH=1767225600
export LC_ALL=C
export TZ=UTC
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=2

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TARBALL="$REPO_ROOT/downloads/ripgrep-16.0.0.tar.gz"
PATCHES="$REPO_ROOT/guests/rg/patches"
OUT_DIR="$REPO_ROOT/build/guests"
SDK="$REPO_ROOT/build/tools/wasi-sdk"
COMMON="$REPO_ROOT/guests/common"
mkdir -p "$OUT_DIR"
# The Rust these builds use, the release's, and a stop in one line when it is not installed.
. "$REPO_ROOT/guests/common/rust.sh"

build_one() {
  local workdir="$1"
  rm -rf "$workdir"
  mkdir -p "$workdir/src" "$workdir/target" "$workdir/start-dir"
  # The working-directory step every guest takes before main: the function and its constructor.
  local ccflags=(--target=wasm32-wasip1 "--sysroot=$SDK/share/wasi-sysroot" -O2 -Wall -Wextra -Werror
    "-ffile-prefix-map=$COMMON=/wasiverse-common")
  "$SDK/bin/clang" "${ccflags[@]}" -c "$COMMON/start_dir.c" -o "$workdir/start-dir/start_dir.o"
  "$SDK/bin/clang" "${ccflags[@]}" -DWASIVERSE_START_DIR_CONSTRUCTOR \
    -c "$COMMON/start_dir.c" -o "$workdir/start-dir/start_dir_ctor.o"
  tar -C "$workdir/src" --strip-components=1 -xzf "$TARBALL"
  (
    cd "$workdir/src"
    for p in "$PATCHES"/*.patch; do
      [ -f "$p" ] || continue
      patch --batch --forward -p1 --fuzz=0 -i "$p" >/dev/null
    done
    python3 -I "$REPO_ROOT/guests/verify_patches.py" --tree rg "$workdir/src"
    # Verify transitive crate licences against the permissive allowlist.
    uv run --no-sync python -c "
import sys
from pathlib import Path
sys.path.insert(0, '$REPO_ROOT/guests')
import check_licenses
errs = check_licenses.check_rust_manifest(Path('$workdir/src/Cargo.toml'))
if errs:
    raise SystemExit('\n'.join(errs))
"
    # ripgrep's build step asks git for the commit of the folder it is built in and puts it in
    # `rg --version`. The source is unpacked inside this repository, so git would answer with
    # this repository's commit. The ceiling hides it: rg's bytes depend on its source alone. A
    # GIT_DIR or GIT_WORK_TREE in the environment would name the repository past the ceiling, so
    # the build drops both.
    env -u GIT_DIR -u GIT_WORK_TREE \
      GIT_CEILING_DIRECTORIES="$workdir" \
      CARGO_PROFILE_RELEASE_OPT_LEVEL=z \
      CARGO_PROFILE_RELEASE_LTO=fat \
      CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
      CARGO_PROFILE_RELEASE_PANIC=abort \
      CARGO_PROFILE_RELEASE_STRIP=symbols \
      RUSTFLAGS="--remap-path-prefix=$workdir/src=/rg-src --remap-path-prefix=$HOME=/home/build -C link-arg=$workdir/start-dir/start_dir.o -C link-arg=$workdir/start-dir/start_dir_ctor.o" \
      CARGO_TARGET_DIR="$workdir/target" \
      cargo build --target wasm32-wasip1 --release --locked --bin rg
  )
}

build_one "$OUT_DIR/rg-a"
build_one "$OUT_DIR/rg-b"
cmp "$OUT_DIR/rg-a/target/wasm32-wasip1/release/rg.wasm" \
    "$OUT_DIR/rg-b/target/wasm32-wasip1/release/rg.wasm" || {
  echo "REPRODUCIBILITY FAILURE: rg-a != rg-b" >&2
  exit 1
}
cp "$OUT_DIR/rg-a/target/wasm32-wasip1/release/rg.wasm" "$OUT_DIR/rg.wasm"
uv run --no-sync python "$REPO_ROOT/guests/common/pack_notices.py" rg "$OUT_DIR/rg-notices.zip" --rust --cargo-manifest "$OUT_DIR/rg-a/src/Cargo.toml"
rm -rf "$OUT_DIR/rg-a" "$OUT_DIR/rg-b"

"$REPO_ROOT/target/release/guest_tool" inspect "$OUT_DIR/rg.wasm" false
"$REPO_ROOT/target/release/guest_tool" zstd19 "$OUT_DIR/rg.wasm" "$OUT_DIR/rg.wasm.zst"
echo "rg: reproducible build, licences, validate_imports(false), zstd-19, and notices OK."
