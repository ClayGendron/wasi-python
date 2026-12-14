# Wasiverse guest catalog measurements (Milestone W5)

- **Status:** executed, 2026-12-14.
- **Owner:** Clay Gendron
- **Specification:** `context/specifications/221-wasiverse-guest-catalog.md`
- **Host environment:** Linux x86_64 (`ubuntu-24.04` devbox), `wasi-sdk 34.0`, `binaryen 133`, Rust `1.100.0` (`wasm32-wasip1`), Wasmtime `51.0.1`.

## Summary

All eight non-Python guest programs (`awk`, `sed`, `utils`, `sqlite3`, `rg`, `jq`, `perl`, and `js`) built bit-for-bit reproducibly across two distinct build directories (`build/guests/<name>-a` versus `build/guests/<name>-b`), passed strict two-channel import validation (`wasiverse_core::imports::validate_imports`), passed permissive SPDX licence auditing across all four Rust graphs including patched `rg` and `jq` tarballs (`uv run --no-sync python guests/check_licenses.py --require-downloads`), passed `--fuzz=0` patch verification (`guests/verify_patches.py`), bundled complete runtime, third-party Rust crate, and CPAN notice archives (`*-notices.zip`), and passed end-to-end functional, upstream/conformance/differential-oracle, sandbox-refusal, canonical Host Door, reactor execution, and deterministic-replay verification inside `wasiverse` (`uv run --no-sync python guests/verify_all.py`, EXECUTED).

## Measured guest artefacts (EXECUTED)

Command: `uv run --no-sync python guests/verify_all.py` (EXECUTED, 2026-12-14). Every `.wasm` binary below was byte-compared (`cmp`) across two separate build directories before `zstd -19` compression and SHA-256 hashing via `target/release/examples/guest_tool`.

| Guest | Version | Raw `.wasm` bytes | `zstd -19` bytes | Notices `.zip` bytes (files) | Imports | Host Door (`wasiverse_host::call` + `host_alloc`) | Carried patches | Replay ref `fuel_used` | Verification slice (EXECUTED) |
|---|---|---|---|---|---|---|---|---|---|
| `awk` (`onetrueawk`) | `20261106` | `287,371` | `77,727` | `91,060` (`10`) | 17 | no | 0 | `91,604` | `testdir/p.*`: 49 pass / 9 excluded |
| `sed` (FreeBSD) | `14.2.0` | `131,147` | `44,535` | `91,768` (`10`) | 20 | no | 1 | `52,676` | BSD/POSIX regress: 22 pass |
| `utils` (`wasiverse-utils`) | `0.1.0` | `195,062` | `69,668` | `301,998` (`49`) | 20 | no | 0 | `43,351` | 16 cmds + native diff + symlink: 12 pass |
| `sqlite3` (SQLite) | `3.54.1` | `1,809,541` | `571,026` | `90,244` (`10`) | 27 | no | 0 | `408,275` | SQL CTE/win/STRICT + 4 refusals: 10 pass |
| `rg` (`ripgrep`) | `16.0.0` | `2,225,494` | `639,844` | `578,234` (`136`) | 22 | no | 1 | `3,807,079` | Native `rg` flags + `--json`: 10 pass |
| `jq` (`jaq`) | `3.2.0` | `3,033,770` | `681,060` | `836,360` (`164`) | 21 | no | 1 | `4,555,965` | 9 formats + 25 `jq` filters: 29 pass |
| `perl` (command) | `5.42.3` | `8,675,833` | `2,108,681` | `252,122` (`29`) | 34 | yes | 0 | `1,601,877` | `oneliner_cases.toml`: 226/226; `t/base/*.t`: 8 pass / 1 excluded |
| `perl-reactor` (reactor) | `5.42.3` | `8,678,483` | `2,109,605` | shared with `perl` | 34 | yes | 0 | `1,598,980` | `Entrypoint::ReactorRun` + Host Door + RO/escape + replay |
| `js` (QuickJS-ng + OXC + SQLite) | `0.1.0` | `4,520,087` | `1,271,175` | `1,236,507` (`243`) | 29 | yes | 0 | `35,219,728` | ES2023/Web/Node/Bun + SQLite/hooks: 31 pass |

Additional reproducible support artefact (EXECUTED): `perl-lib.zip` = `23,478,030` bytes (`sha256: afe34ed3215382b1b00a1dd060c5e9df1c99467cc24855c9b2b041f76075b138`), deterministic zip timestamps (`2026-01-01T00:00:00`), identical across `perl-a` and `perl-b`.

Total compressed (`zstd -19`) payload across the eight primary `.wasm` binaries (`awk`, `sed`, `utils`, `sqlite3`, `rg`, `jq`, `perl`, `js`): `5,463,716` bytes (`5.21 MiB`; `7,573,321` bytes / `7.22 MiB` including `perl-reactor.wasm`).

## Carried upstream patches (EXECUTED)

Command: `uv run --no-sync python guests/verify_patches.py` (EXECUTED, 2026-12-14). Five of eight guests carry zero upstream source patches (`awk`, `utils`, `sqlite3`, `perl`, `js`). Three guests carry one minimal patch each, every one accompanied by an upstream pull request draft under `context/upstream/wasiverse-patches/` and verified by `patch --batch --forward -p1 --fuzz=0` onto freshly unpacked SHA-256-verified upstream source:

| Guest | Patch | SHA-256 | Reason |
|---|---|---|---|
| `sed` | `guests/sed/patches/0001-optional-inplace-and-e-refusal.patch` | `db50d174512458c8fa8e9c20fe552fe75421a040499c7b058aefe0a9d64365dc` | GNU optional-argument `-i` compatibility and trap-free refusal of `e` and `s///e` shell execution |
| `rg` | `guests/rg/patches/0001-wasi-single-thread-and-subprocess-refusal.patch` | `c0ceacdf65914536c8de85bcbd30d0eeaf8c983b17c4a8d371101d68a9ac2661` | Single-threaded directory walk clamp on WASI and trap-free refusal of `--pre` and `-z`/`--search-zip` |
| `jq` | `guests/jq/patches/0001-wasi-skip-dirs-repl-history.patch` | `7fa27d093696a9c7052a7ebf31211d8422aaf6b107fe7ce1277f2cf65dd1d511` | Target-gate unused `dirs` REPL-history crate out of `target_os = "wasi"` builds so transitive `MPL-2.0` `option-ext` is never compiled into `jq.wasm` |

## Key engineering findings discovered during execution

1. **Automated licence auditing caught `MPL-2.0` inside `jaq 3.2.0` (EXECUTED):** `guests/check_licenses.py` rejected `jaq 3.2.0` on first run because `jaq` depended unconditionally on `dirs 7.0 -> dirs-sys 0.5 -> option-ext 0.2.0` (`MPL-2.0`) solely for one REPL history path lookup (`jaq/src/funs.rs:61`), which always returns `None` on WASI. Target-gating `dirs` under `[target.'cfg(not(target_os = "wasi"))'.dependencies]` kept upstream `Cargo.lock` intact, removed all three unused crates from the `wasm32-wasip1` graph, and brought `jq.wasm` to 100% permissive licences. Every Rust guest notice zip (`utils`, `rg`, `jq`, `js`) now bundles all resolved `wasm32-wasip1` crate notices and `THIRD-PARTY-CRATES.txt` (explicitly electing `Apache-2.0` for `self_cell 1.3.0`), and `perl-notices.zip` bundles all five CPAN tarballs' licence files and `CPAN-LICENSES.txt`.
2. **OXC `0.72` versus `0.162` compatibility (EXECUTED):** `oxc_transformer 0.72.3` failed to compile against newer `oxc-browserslist 2.3.1` (`Version(u16, ...)`). Pinning `oxc_* = "0.162"` in `guests/js/Cargo.toml` resolved cleanly under `--locked`, passed `guests/check_licenses.py js`, and produced `js.wasm` at `4.31 MiB` raw / `1.21 MiB` `zstd -19` with zero upstream QuickJS-ng patches.
3. **QuickJS-ng exception and SQLite bridge safety (EXECUTED):** Initial `guests/js` testing showed `JS_ThrowInternalError` bypassing JS `try { call("x") } catch (e)`. Switching Host Door `-1`/`-2` and WASI errors to `JS_ThrowPlainError` made them standard catchable JS `Error` instances while keeping `JS_SetMaxStackSize(rt, 2 MiB)` recursion overflows as catchable `RangeError` with zero WebAssembly traps. In `sqlite_bridge.c`, separating owned `JS_ToCString` pointers from static `":memory:"` and guarding `(double)(int64_t)d == d` with `isfinite(d)` and exact `int64_t` range bounds prevents both `.rodata` corruption on `Symbol()` paths and `i64.trunc_f64_s` Wasm traps on `1e20`/`NaN`/`Infinity` SQLite bindings.
4. **Perl `xs_init` linkage, direct reactor execution, and `/usr/local/lib` mount reservation (EXECUTED):** In generated `perlmain.o`, `xs_init` has internal (`static`) linkage, so `--wrap=xs_init` cannot intercept it; wrapping external `perl_parse` via a trampoline registers `Host::Door::call` cleanly in both command and reactor builds with zero upstream Perl patches. Adding an un-prepared single-shot path in `wasi-reactor.c` lets `perl-reactor.wasm` execute directly under `Entrypoint::ReactorRun` (`_initialize` then `run`, replay `1,598,980` fuel) while keeping Wizer's `prepare()` fast path intact (`supports_snapshots = false` in `manifests/artifacts.toml` until core wires zero-arg `prepare()`). In `wasiverse.run_wasm`, relaxing Python's `/usr/local/lib` reservation (`reserve_stdlib=False`) and adding strict-bool `allow_host_door=False` allowed `perl` and `js` to test `DOOR_NO_HOST (-1)` cleanly while preserving Python's reservation and untrusted defaults.
5. **Captured stdio `FileType::CharacterDevice` versus `isatty()` (OBSERVED during `sqlite3`, `jq`, and `rg` testing):** `wasiverse-wasi-p1` currently reports stdio file descriptors 0/1/2 as `FileType::CharacterDevice`, causing `isatty()` / Rust `IsTerminal` in guests to see captured pipes as TTYs (emitting ANSI color in `jq` unless `NO_COLOR=1` and prompting in `sqlite3` unless `-batch`). Switching captured stdio pipes to `FileType::Unknown` (matching `wasmtime-wasi`) is tracked for Milestone W6 alongside the final wheel and Node binding rebuild.
