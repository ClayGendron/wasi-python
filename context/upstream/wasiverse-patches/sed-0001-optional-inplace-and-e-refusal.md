# Upstream patch note: FreeBSD sed optional-arg `-i` and sandbox refusal of `e`

- **Target upstream:** `freebsd/freebsd-src` (`usr.bin/sed`, `release/14.2.0` commit `c8918d6c7412fce87922e9bd7e4f5c7d7ca96eb7`)
- **Patch file:** `guests/sed/patches/0001-optional-inplace-and-e-refusal.patch`
- **Status:** carried locally (downstream WASI sandbox UX adaptation; not proposed for FreeBSD base merge because FreeBSD intentionally preserves historical BSD `-i` argument semantics)

## Motivation

1. Support GNU-style `-i 's/a/b/' file` and `-i.bak 's/a/b/' file` alongside BSD `-i '' 's/a/b/' file` so cross-platform one-liners edit granted files cleanly in-place without consuming the script expression as a backup suffix.
2. Emit an explicit non-trapping sandbox refusal diagnostic when scripts attempt the GNU `e` command or substitute `e` flag (`sed: command 'e' is not available in the sandbox`).
