# 229: Wasiverse installs the way each world expects

- **Status:** drafted 2026-12-17; reviewed before the build on 2026-12-17 (`../reviews/229-wasiverse-installs-the-way-each-world-expects-spec-2026-12-17.md`); revised to it and to the owner's answers of the same day (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)"). Not built.
- **Owner:** Clay Gendron
- **Kind:** packaging and the command; the release workflow is 231's, the installers 232's. Not structural by `AGENTS.md`: no `unsafe`, nothing added to `wasiverse-core`'s dependencies, no global state. No guest, artifact set or build recipe changes, so the review above stands and no second one is needed before the build.
- **Depends on:** specifications 219, 220, 221, 224 and 227, built. 230, 231 and 232 depend on this one.
- **Research it stands on:** `../research/2026-12-17-how-wasiverse-installs-everywhere.md` (EXECUTED: the journeys, the shared store, the packages' contents; section 9 adds the review's facts).

## Decisions

1. **One command, the real binary, in every world.** The crate `wasiverse` has the binary `wasiverse` with `required-features = ["cli"]`; `cli = ["download", "cranelift", "os-fs"]` is a default feature; the crate forwards `cranelift`, `pooling`, `cache`, `download`, `os-fs` and `all-arch` to `wasiverse-core`. Its library target holds only `pub use wasiverse_core as core;` here; 230 adds the front door. Why: one binary, one behaviour. Turned down: the command inside the addon or extension, which lost output (the review, finding 1) and needs `unsafe` for a pipe's flags (finding 2).
2. **npm and Bun start the binary.** Each platform package holds `wasiverse.node` and `bin/wasiverse` (`.exe` on Windows). The root's `"bin": { "wasiverse": "bin/wasiverse.cjs" }` resolves the platform package, starts the binary by `spawnSync` with inherited streams, and ends with its status; a child killed by a signal ends the shim by that signal. The shim reads no standard stream and prints nothing first. It runs under Node and Bun. No install script.
3. **pip, uv and pipx install the binary as a script.** The wheel carries it in `.data/scripts/`, so `wasiverse` lands on the path, as ruff's does: `[tool.maturin] data = "wasiverse.data"`, the build first copying the binary to `python/wasiverse.data/scripts/` (maturin 1.16.0 handles a data folder's `scripts`, EXECUTED from its strings). `[project.scripts]` and `wasiverse-py` go. `python -m wasiverse` finds the binary in `sysconfig.get_path("scripts")`, then the user scheme's, and execs it on POSIX, or runs it and exits with its status on Windows. The module `wasiverse.cli` stays for the legacy parity checks. About 7 MB more per install, accepted.
4. **cargo.** `cargo install wasiverse` and `cargo add wasiverse`. `cargo binstall wasiverse` reads `[package.metadata.binstall]`: `pkg-url = "{ repo }/releases/download/wasiverse-v{ version }/wasiverse-{ version }-{ target }{ archive-suffix }"`, `bin-dir = "{ bin }{ binary-ext }"`, `pkg-fmt = "tgz"`, a `zip` override for Windows. 231 makes the archives. binstall checks no attestation; `install.md` says how to verify by hand.
5. **The command behaves one way.** Asked-for help goes to standard output, exit 0; bare `wasiverse` and usage errors print help to standard error, exit 2; the subcommand list keeps its indentation. `run <program> [args…]`: the positional is a catalogue name or alias, a file is given by `--wasm`, and every word after the program goes to the guest. `download <program>…` takes names by position; with none it lists the catalogue, exit 2. `--version` prints the version, the Rust target and the catalogue's tag. `packages [--json]` lists the Python set's packages.
6. **Every byte of output arrives, or the command says not.** It flushes both streams before it ends, on every path. A failed write of guest output prints `error: writing the program's output failed: <reason>` and exits 1.
7. **Standard input stays whole bytes.** A terminal is not read (`run.rs:281`); closed or empty input gives no bytes; an open pipe is read to its end before the guest starts, even if the guest reads none, because the owner ruled on 2026-12-16 that input is handed over whole.
8. **The command downloads a missing program, then runs it; a library never does.** `wasiverse run <program>` with the program absent prints on standard error `wasiverse: <program> is not downloaded; fetching <n> files, <size> from <host>` before the first request (about 294 MiB for `python`), fetches, checks each file against its pin, prints `wasiverse: verified <program>`, and runs; on a terminal it shows a percentage on one line. `--no-download` or `WASIVERSE_NO_DOWNLOAD=1` turns this off: then, and offline, it prints `error: <program> is not downloaded and could not be fetched (<reason>); run 'wasiverse download <program>', or add '--from <folder>' without a network` and exits 3. A download streams to a temporary file and hashes as it writes. A library call makes no request; it fails naming `wasiverse download <program>`. The owner chose "Command downloads, then runs".
9. **One store and one cache, as today.** `$WASIVERSE_ARTIFACTS`, `$WASIVERSE_CACHE`, else the platform's folders. A new `$WASIVERSE_BASE_URL` names a mirror for every download, under `--base-url`'s rule (`https://` or loopback). Files are checked on download and when a run finds them.
10. **Offline machines use a folder.** `download --from <folder>` (Python: `download(..., from_dir=)`) reads the release's assets by name from a folder, checks the pins, opens no socket. No package carries a guest.
11. **Every package has a page and its licence.** Each published crate (`wasiverse-manifest`, `wasiverse-wasi-p1`, `wasiverse-core`, `wasiverse`), the npm root and platform packages, and the wheel gain `README.md` and a byte copy of `LICENSE`. Crates set `readme`, `homepage`, `documentation`, `keywords`, `categories` and `rust-version`, the highest `rust-version` in the crate's graph (1.97.0 today, EXECUTED by the review), which one CI job builds with. `wasiverse-py` gains `publish = false`. `pyproject.toml` gains `readme`, `license = "Apache-2.0"`, `license-files`, classifiers and URLs; `package.json` gains `homepage`, `bugs`, `keywords`.
12. **Every binary package carries its third-party notices.** `release/third_party_notices.py` walks `cargo metadata --offline --filter-platform <target>` from the binary's crate with its build's features, once per binary (the command, `_native`, the addon). Texts come from each package's licence files, else from committed texts under `release/licences/` hashed in `downloads/SHA256SUMS` (11 Wasmtime and Cranelift crates need this today); the C code of `aws-lc-sys`, `ring` and `zstd-sys` adds its notices by path; Rust's standard library is added. It fails on a crate it cannot place or a licence outside constitution §4.12.
13. **A README's first example runs.** The first example of `python/README.md` and `crates/wasiverse/README.md` runs in a test, as the manuals' do, against a loopback server named by `$WASIVERSE_BASE_URL`.
14. **An unsupported platform is told so.** The Node loader throws `ERR_WASIVERSE_UNSUPPORTED_PLATFORM`: `wasiverse has no native package for <os> <arch> (<libc>). Supported: <list>. See <site>/wasiverse/install/`; a supported platform missing its package is told which to install. musl is told from glibc by `process.report.getReport().header.glibcVersionRuntime`, else `/lib/ld-musl-<arch>.so.1`. pip's own "no matching distribution" stands; `docs/wasiverse/install.md` lists platforms and the `cargo install` route.

## The platform contract

Every row is a published platform, in every user-facing word alike. "Checked by" records where its tests run (231 builds them).

| Target | Archive | Wheel | npm package | Checked by |
|---|---|---|---|---|
| Linux glibc 2.28+ x86-64, aarch64 | yes | yes | yes | hosted runners; AlmaLinux 8 |
| Linux musl 1.2+ x86-64, aarch64 | yes | yes | yes (new) | Alpine by `docker run` |
| macOS x86-64, aarch64 | yes | yes | yes | Intel and arm64 runners |
| Windows x86-64, aarch64 | yes | yes | yes | hosted runners |
| Android x86-64 | yes | later | yes | emulator, on dispatch |
| Android aarch64 | yes | later | yes | the owner, on a device, from a dispatch run's files |

Android: the archive runs in Termux (`install.sh` knows it, 232), linked for 16 KB pages; `pkg install rust` then `cargo install wasiverse` is documented; Termux's Node gets `@wasiverse/native-android-aarch64` and `-x86_64` with `"os": ["android"]`. Python in Termux or inside an app is a later specification, once the wheel tag Termux's CPython accepts is read on a device: the owner runs there `python -c "import sys, sysconfig; print(sys.version, sys.platform, sysconfig.get_platform())"` and `python -m pip debug --verbose` ("Compatible tags"). An app's own library route (Kotlin, Java) is out: an app targeting API 29 or later cannot run a downloaded executable, and a JNI binding is a product of its own.

Out: iOS (apps get no executable memory); 32-bit hosts (no supported Cranelift backend, to confirm on Wasmtime 51's page); riscv64, s390x, ppc64le, the BSDs (no hosted runner; `cargo install`); the browser; PyPy and free-threaded CPython (abi3); CPython before 3.11, Node before 22.

## Intent

Any world's install gives the same `wasiverse run jq …`, with the guests in one place.

## Design

```
npm/<platform>/    wasiverse.node, bin/wasiverse[.exe], README.md, LICENSE, THIRD-PARTY-NOTICES.md
wheel              wasiverse-<v>.data/scripts/wasiverse[.exe]
```

## Scope

In: Decisions 1 to 14; the rename's reach (READ, 29 lines in the root and crate `Cargo.toml`, `Cargo.lock`, both wasiverse workflows, `release/ci_classifier.py` and four files under `tests_wasiverse/`); publish order `wasiverse-manifest`, `wasiverse-wasi-p1`, `wasiverse-core`, `wasiverse`; the forbidden-crate check on `cargo tree -p wasiverse --features cli`; `install.md` and an install line atop the four wasiverse pages. Out: the release workflow (231), installers (232), front doors (230), pruning old store folders, an sdist.

## Build order

1. The rename, features, Decisions 5 to 10 (first).
2. Then, in parallel: the npm shim, loader and packages; the wheel's script.
3. Independent: pages, licences, metadata, notices, `install.md`.

Every criterion runs here (Linux x86-64), offline, against a loopback server; no release run.

## Acceptance criteria

1. `cargo package --list` of each published crate lists `README.md` and `LICENSE`; every other crate says `publish = false`.
2. `npm pack --dry-run --json`: the root holds `bin/wasiverse.cjs`, `README.md`, `LICENSE`; a platform package holds those two, `THIRD-PARTY-NOTICES.md`, `wasiverse.node`, `bin/wasiverse`.
3. The wheel holds `.data/scripts/wasiverse`, `LICENSE` and `THIRD-PARTY-NOTICES.md` in `.dist-info/licenses/`, a `METADATA` with README and URLs, and no entry point.
4. Installed offline with a dead loopback registry, by `npx --offline wasiverse`, by `bunx --bun wasiverse` (the shim asserting `process.versions.bun`), and with Node off `PATH`: `--version` prints the binary's line; `run jq -n '[1,2]|add'` prints `3`; `{"a":1}` piped to `run jq .a` prints `1`; `run jq -j -n '"x"'` prints exactly `x`; 1 MiB read slowly through a pipe arrives whole; a child killed by SIGTERM ends the shim by SIGTERM. Input is closed unless piped.
5. Criterion 4 again from the wheel's `wasiverse` and `python -m wasiverse` in a fresh `uv venv`, and from the binary.
6. `--help` and each `<subcommand> --help` give the same bytes from the binary, the shim and `python -m wasiverse`; bare `wasiverse` exits 2, help on standard error.
7. With jq absent, `run jq -n 1` prints Decision 8's two lines, makes exactly jq's requests (counted on the server) and prints `1`. With `--no-download`, `WASIVERSE_NO_DOWNLOAD=1`, or the server down, it prints Decision 8's error, exits 3, and the count does not move. `run python` prints the set's size before its first request. Python's `run(..., program="jq")` raises naming `wasiverse download jq`, count 0.
8. With standard output closed, a run prints Decision 6's error and exits 1.
9. `download --from <folder>` installs jq with no request; one changed byte is refused naming both digests. `$WASIVERSE_BASE_URL` serves `download("jq")`; a non-loopback `http://` value is refused.
10. The loader's message is one function, tested for every row and out-of-contract platform.
11. Decision 13's examples print what is written beneath them.
12. Each `LICENSE` equals the root's. The notices' crate list equals the walk for each of the three binaries; a crate without text, or with an unapproved licence, fails it.
13. `rust-version` equals the graph's highest; a CI job builds with it.
14. `cargo package --workspace --offline`, then `cargo install --path` of the unpacked `wasiverse` tarball, passes criterion 4's commands (slow tier, run here once).
15. `uv run --no-sync pytest tests_wasiverse -q`, the lint tier, `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings`, and the Node and Bun tests stay green.

## The owner's choices

None open. The first run and Android: the owner (Decision 8, the contract). The names: checked by the owner (`../decisions.md`). How npm and pip carry the command: the code's owner (Decision 1). `wasiverse-py`, guests in packages, the sdist, macOS x86-64: the drafts' recommendations stand (`../decisions.md`). More installers: 232. Signing: 231.

## Landing notes

Not landed.
