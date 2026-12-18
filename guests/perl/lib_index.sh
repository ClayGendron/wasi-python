#!/bin/sh
# Generate C source holding the sorted case-folded index of the Perl library directory.
set -eu
fail() { echo "lib_index.sh: $*" >&2; exit 1; }
[ $# -eq 2 ] || fail "usage: lib_index.sh <library folder> <out.c>"
[ -d "$1" ] || fail "$1 is not a folder"
out_dir=$(cd "$(dirname "$2")" && pwd) || fail "output parent directory missing"
out="$out_dir/$(basename "$2")"
cd "$1"

[ -z "$(find . ! -type f ! -type d)" ] || fail "$1 holds non-file/dir entries"
[ -z "$(find . -mindepth 1 -type d -empty)" ] || fail "$1 holds an empty folder"
[ -z "$(find . -mindepth 1 -name "$(printf '*\n*')")" ] || fail "name holds a newline"
if find . -mindepth 1 | grep -q "[[:space:][:cntrl:]\\\\'\"]"; then
    fail "name holds whitespace, control char, quote, or backslash"
fi
same=$(find . -mindepth 1 | sed 's|^\./||' | LC_ALL=C awk '{ print tolower($0) }' | LC_ALL=C sort | uniq -d)
[ -z "$same" ] || fail "case-colliding names in $1: $(printf '%s\n' "$same" | head -n 1)"
tab=$(printf '\t')
names=$(find . -mindepth 1 | sed 's|^\./||' | LC_ALL=C awk '{ print tolower($0) "\t" $0 }' \
    | LC_ALL=C sort -t "$tab" -k1,1 | cut -f2)
[ -n "$names" ] || fail "$1 holds nothing to index"
count=$(printf '%s\n' "$names" | wc -l | tr -d ' ')
# sha256sum on Linux, shasum on macOS; both print the digest first.
if command -v sha256sum >/dev/null 2>&1; then sum="sha256sum"; else sum="shasum -a 256"; fi
hex=$(printf '%s\n' "$names" | $sum | cut -d' ' -f1)

{
    echo "/* Sorted library index relative to /usr/local/lib/perl5. */"
    echo '#include "wasi-perl-lib-index.h"'
    echo
    echo "static const char *const names[] = {"
    printf '%s\n' "$names" | sed 's/.*/    "&",/'
    echo "};"
    echo
    echo "const struct wasi_perl_lib_index wasi_perl_lib_index = {"
    echo "    $count,"
    echo "    names,"
    echo "    \"wasi-perl-lib-index-sha256:$hex\","
    echo "};"
} >"$out.tmp"
mv "$out.tmp" "$out"
