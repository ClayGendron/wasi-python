#!/usr/bin/env bash
# Download and SHA-256 verify all pinned non-Python guest sources and the build host's own tools
# into downloads/, unpacking host tools strictly under build/tools/ (never into the system).
#
#   guests/download.sh               every pin this build host needs
#   guests/download.sh <name>        one pin, by its name in guests/SHA256SUMS
#   guests/download.sh --host-tools  print the wasi-sdk and binaryen this host uses, and stop
#
# The build hosts are arm64 macOS, arm64 Linux, and x86_64 Linux, the same three as Python's.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PINS="$REPO_ROOT/guests/SHA256SUMS"
DOWNLOADS="$REPO_ROOT/downloads"
TOOLS="$REPO_ROOT/build/tools"

filter="${1:-}"

host="$(uname -s)-$(uname -m)"
case "$host" in
  Darwin-arm64)
    WASI_SDK_TAR="wasi-sdk-34.0-arm64-macos.tar.gz"
    WASI_SDK_DIR="wasi-sdk-34.0-arm64-macos"
    BINARYEN_TAR="binaryen-version_133-arm64-macos.tar.gz"
    ;;
  Linux-aarch64|Linux-arm64)
    WASI_SDK_TAR="wasi-sdk-34.0-arm64-linux.tar.gz"
    WASI_SDK_DIR="wasi-sdk-34.0-arm64-linux"
    BINARYEN_TAR="binaryen-version_133-aarch64-linux.tar.gz"
    ;;
  Linux-x86_64|Linux-amd64)
    WASI_SDK_TAR="wasi-sdk-34.0-x86_64-linux.tar.gz"
    WASI_SDK_DIR="wasi-sdk-34.0-x86_64-linux"
    BINARYEN_TAR="binaryen-version_133-x86_64-linux.tar.gz"
    ;;
  Darwin-x86_64)
    echo "guests/download.sh: Intel macOS is not a build host; use arm64 macOS, arm64 Linux, or x86_64 Linux" >&2
    exit 1
    ;;
  *)
    echo "guests/download.sh: $host is not a build host; use arm64 macOS, arm64 Linux, or x86_64 Linux" >&2
    exit 1
    ;;
esac

if [ "$filter" = "--host-tools" ]; then
  echo "$WASI_SDK_TAR"
  echo "$BINARYEN_TAR"
  exit 0
fi

mkdir -p "$DOWNLOADS" "$TOOLS" "$REPO_ROOT/build/guests" "$REPO_ROOT/build/logs"

# The SHA-256 of a file: sha256sum on Linux, shasum on macOS. Both print the digest first.
sha256_hex() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

verify_hash() {
  local want="$1" path="$2"
  local got
  got="$(sha256_hex "$path")"
  if [ "$got" != "$want" ]; then
    echo "SHA-256 mismatch for $path: expected $want, got $got" >&2
    exit 1
  fi
}

while read -r want name url; do
  [ -z "${want:-}" ] && continue
  case "$want" in \#*) continue ;; esac
  # The release's test images and tools are pinned here too; release/release_pins.py reads them.
  case "$url" in docker://*) continue ;; esac
  case "$name" in node-v*|bun-v*|cpython-*|android-sysimg-*) continue ;; esac
  if [ -n "$filter" ]; then
    [ "$name" = "$filter" ] || continue
  else
    # Skip host-tool tarballs targeting a different CPU architecture and optional cross-compile SDKs.
    case "$name" in
      wasi-sdk-34.0-*.tar.gz) [ "$name" = "$WASI_SDK_TAR" ] || continue ;;
      binaryen-version_133-*.tar.gz) [ "$name" = "$BINARYEN_TAR" ] || continue ;;
      android-ndk-*.zip) continue ;;
    esac
  fi
  dest="$DOWNLOADS/$name"
  if [ -f "$dest" ]; then
    verify_hash "$want" "$dest"
  else
    tmp="$dest.tmp.$$"
    curl --fail --location --silent --show-error \
      --proto '=https' --proto-redir '=https' --tlsv1.2 \
      "$url" -o "$tmp"
    verify_hash "$want" "$tmp"
    mv "$tmp" "$dest"
  fi
done <"$PINS"

# Unpack host build tools strictly under build/tools/ and expose arch-agnostic symlinks.
if [ -z "$filter" ] || [ "$filter" = "$WASI_SDK_TAR" ]; then
  if [ ! -x "$TOOLS/$WASI_SDK_DIR/bin/clang" ]; then
    tar -C "$TOOLS" -xzf "$DOWNLOADS/$WASI_SDK_TAR"
  fi
  ln -sfn "$WASI_SDK_DIR" "$TOOLS/wasi-sdk"
fi

if [ -z "$filter" ] || [ "$filter" = "$BINARYEN_TAR" ]; then
  if [ ! -x "$TOOLS/binaryen-version_133/bin/wasm-opt" ]; then
    tar -C "$TOOLS" -xzf "$DOWNLOADS/$BINARYEN_TAR"
  fi
  ln -sfn "binaryen-version_133" "$TOOLS/binaryen"
fi

if [ -z "$filter" ] || [ "$filter" = "byacc-v2_0_20220114.tar.gz" ]; then
  if [ ! -x "$TOOLS/byacc/yacc" ]; then
    rm -rf "$TOOLS/byacc-src" "$TOOLS/byacc"
    mkdir -p "$TOOLS/byacc-src" "$TOOLS/byacc"
    tar -C "$TOOLS/byacc-src" --strip-components=1 -xzf "$DOWNLOADS/byacc-v2_0_20220114.tar.gz"
    (cd "$TOOLS/byacc-src" && ./configure --quiet && make -j2 -s yacc)
    cp "$TOOLS/byacc-src/yacc" "$TOOLS/byacc/yacc"
  fi
fi

echo "guests/download.sh: verified all requested pins for $host."
