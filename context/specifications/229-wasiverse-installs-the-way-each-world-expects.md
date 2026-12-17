# 229: Wasiverse installs the way each world expects

- **Status:** drafted 2026-12-17; reviewed before the build in two rounds (`../reviews/229-wasiverse-installs-the-way-each-world-expects-spec-2026-12-17.md`) and revised to it and to the owner's answers (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)"). Built and reviewed 2026-12-17 on `claude/gracious-thompson-oz1qg2` (see Landing notes); not yet merged into `wasiverse-build`.
- **Owner:** Clay Gendron
- **Kind:** packaging and the command; the release workflow is 231's, the installers 232's. Not structural: no `unsafe`, no new `wasiverse-core` dependency, no global state; no guest, artifact set or build recipe changes, so the review above suffices.
- **Depends on:** specifications 219, 220, 221, 224 and 227, built. 230, 231 and 232 depend on this one.
- **Research it stands on:** `../research/2026-12-17-how-wasiverse-installs-everywhere.md` (EXECUTED: the journeys, the shared store, the packages' contents; section 9 adds the review's facts).

## Decisions

1. **One command, the real binary, in every world.** The crate `wasiverse` has the binary `wasiverse` with `required-features = ["cli"]`; `cli = ["download", "cranelift", "os-fs"]` is a default feature; the crate forwards the core's features. Its library holds `pub use wasiverse_core as core;`; 230 adds the front door. Turned down: the command inside the addon or extension, which lost output and needs `unsafe` for a pipe's flags (the review, findings 1 and 2).
2. **npm and Bun start the binary.** Each platform package holds `wasiverse.node` and `bin/wasiverse` and sets `"preferUnplugged": true`, so Yarn's Plug'n'Play unpacks it where it can be spawned (READ, not run). The musl packages are `@wasiverse/native-linux-x86_64-musl` and `@wasiverse/native-linux-aarch64-musl`, with `"libc": ["musl"]`. The root's `"bin": { "wasiverse": "bin/wasiverse.cjs" }` resolves the platform package, starts the binary by `spawnSync` with inherited streams, and ends with its status, or by the signal that killed it. It reads no standard stream, prints nothing, and runs under Node and Bun. No install script.
3. **pip, uv and pipx install the binary as a script.** The wheel carries it in `.data/scripts/`, so `wasiverse` lands on the path, as ruff's does: `[tool.maturin] data = "wasiverse.data"`, the build first copying the binary to `python/wasiverse.data/scripts/` (EXECUTED by the review with a probe wheel). `[project.scripts]` and `wasiverse-py` go. `python -m wasiverse` finds the binary through the distribution's `RECORD` (`importlib.metadata.files("wasiverse")`), which covers every install scheme. On POSIX it execs it; on Windows it ignores Ctrl-C while the child runs and exits with the child's status. `wasiverse.cli` stays for the parity checks. About 7 MB more per install, accepted. *Amended by 231's build:* the wheel receives its binary from `release/pack_wheel.py`, which 229's build wrote, not from maturin's `data` folder; 231's `pack` job calls it on every row with the same bytes as the row's archive.
4. **cargo.** `cargo binstall wasiverse` reads `[package.metadata.binstall]`: `pkg-url = "{ repo }/releases/download/wasiverse-v{ version }/wasiverse-{ version }-{ target }.tar.gz"`, the suffix written out, `bin-dir = "{ bin }{ binary-ext }"`, `pkg-fmt = "tgz"`, and an override per Windows target whose `pkg-url` ends in `.zip`, with `pkg-fmt = "zip"`. No URL a package or page names uses `releases/latest`, which is wasi-python's release (232 Decision 1). binstall checks no attestation; `install.md` says how to verify by hand.
5. **The command behaves one way.** Asked-for help goes to standard output, exit 0; bare `wasiverse` and usage errors print it to standard error, exit 2. `run <program> [args…]`: the positional is a catalogue name or alias, a file is given by `--wasm`, and every word after the program goes to the guest. `download <program>…` takes names by position; with none it lists the catalogue, exit 2. `--version` prints the version, target and catalogue tag. `packages [--json]` lists the Python set's packages.
6. **Every byte of output arrives, or the command says not.** It flushes both streams before it ends, on every path. A failed write of guest output prints `error: writing the program's output failed: <reason>` and exits 1. A broken pipe (`… | head -1`) ends the command quietly with status 1, as Unix tools do. Rust's standard library counts a write to a closed fd 1 as done, so such a run exits with the guest's status. On Windows a reader that has gone gives the same broken-pipe error and the same quiet exit, and there is no `/dev/full` (INFERRED from the standard library's error mapping; *amended by 231's build:* read before a tag by `release/check_broken_pipe.py` in `wasiverse-ci.yml`'s Windows leg, and again on the packed `.exe` in the release's `test-hosted` job).
7. **Standard input stays whole bytes.** A terminal is not read (`run.rs:281`); closed or empty input gives no bytes; an open pipe is read to its end before the guest starts, even if the guest reads none (the owner, 2026-12-16).
8. **The command downloads a missing program, then runs it; a library never does.** `wasiverse run <program>` with the program absent prints on standard error `wasiverse: <program> is not downloaded; fetching <n> files, <size> from <host>` before the first request (294 MiB for `python`), fetches, checks each file's pin, prints `wasiverse: verified <program>`, and runs; on a terminal it shows a percentage on one line. `--no-download` or `WASIVERSE_NO_DOWNLOAD=1` turns this off: then, and offline, it prints `error: <program> is not downloaded and could not be fetched (<reason>); run 'wasiverse download <program>', or 'wasiverse download --from <folder> <program>' without a network` and exits 3. A download streams to a temporary file with a unique name in the destination folder, hashes as it writes, and renames it into place once its pin matches; a compressed file is unpacked only after its compressed pin has matched (every one in the built-in catalogue has that pin; one named by `--manifest` without it is unpacked unchecked, as before); a second run that finds the file checks it and uses it. A library call makes no request; it fails naming `wasiverse download <program>`.
9. **One store and one cache, as today.** `$WASIVERSE_ARTIFACTS`, `$WASIVERSE_CACHE`, else the platform's folders. A new `$WASIVERSE_BASE_URL` names a mirror for every download, under `--base-url`'s rule (`https://` or loopback). Files are checked on download and when a run finds them.
10. **Offline machines use a folder.** `download --from <folder>` (Python: `download(..., from_dir=)`) reads the release's assets by name from a folder, checks the pins, opens no socket. No package carries a guest.
11. **Every package has a page and its licence.** Each published crate, npm package and the wheel gain `README.md` and a byte copy of `LICENSE`. Crates set `readme`, `homepage`, `documentation`, `keywords`, `categories` and `rust-version`, the graph's highest (1.97.0 today), which one CI job builds with. `wasiverse-py` gains `publish = false`. `pyproject.toml` and `package.json` gain their licence, page and URL fields.
12. **Every binary package carries its third-party notices.** `release/third_party_notices.py` walks `cargo metadata --offline --filter-platform <target>` from the binary's crate with its build's features, once per binary (the command, `_native`, the addon). Texts come from each package's licence files, else from committed texts under `release/licences/` hashed in that folder's `SHA256SUMS` (11 crates today; not in `downloads/SHA256SUMS`, which the Python set copies into its `MANIFEST`); the C code of `aws-lc-sys`, `ring` and `zstd-sys` adds its notices by path; Rust's standard library is added. It fails on a crate it cannot place or a licence outside constitution §4.12.
13. **A README's first example runs.** The first example of `python/README.md` and `crates/wasiverse/README.md` runs in a test against a loopback server.
14. **An unsupported platform is told so.** The Node loader throws `ERR_WASIVERSE_UNSUPPORTED_PLATFORM`: `wasiverse has no native package for <os> <arch> (<libc>). Supported: <list>. See <site>/wasiverse/install/`; a supported platform missing its package is told which to install. musl is told by `process.report`'s `glibcVersionRuntime`, else `/lib/ld-musl-<arch>.so.1`. pip's own "no matching distribution" stands; `docs/wasiverse/install.md` lists platforms and the `cargo install` route.

## The platform contract

Every row is a published platform, alike in every user-facing word. "Checked by" says where its tests run (231).

| Target | Archive | Wheel | npm package | Checked by |
|---|---|---|---|---|
| Linux glibc 2.28+ x86-64, aarch64 | yes | yes | yes | hosted runners; AlmaLinux 8 |
| Linux musl 1.2+ x86-64, aarch64 | yes | yes | yes (new) | Alpine by `docker run` |
| macOS x86-64, aarch64 | yes | yes | yes | Intel and arm64 runners |
| Windows x86-64, aarch64 | yes | yes | yes | hosted runners |
| Android x86-64 | yes | later | yes | emulator, on dispatch |
| Android aarch64 | yes | later | yes | the owner, on a device, from a dispatch run's files |

Android: the archive runs in Termux (`install.sh` knows it, 232), linked for 16 KB pages; `pkg install rust` then `cargo install wasiverse` is documented; Termux's Node gets `@wasiverse/native-android-aarch64` and `-x86_64` with `"os": ["android"]`. Python on Android is a later specification, once the wheel tag Termux's CPython accepts is read: the owner runs on a device `python -c "import sys, sysconfig; print(sys.version, sys.platform, sysconfig.get_platform())"` and `python -m pip debug --verbose` ("Compatible tags"). An app's own library route is out: from API 29 an app cannot run a downloaded executable, and JNI is a product of its own.

Out: iOS (no executable memory); 32-bit hosts (no Cranelift backend); riscv64, s390x, ppc64le, the BSDs (`cargo install`); the browser; PyPy and free-threaded CPython; CPython before 3.11, Node before 22.

## Intent

Any world's install gives the same `wasiverse run jq …`, with the guests in one place.

## Design

```
npm/<platform>/    wasiverse.node, bin/wasiverse[.exe], README.md, LICENSE, THIRD-PARTY-NOTICES.md
wheel              wasiverse-<v>.data/scripts/wasiverse[.exe]
```

## Scope

In: Decisions 1 to 14; the rename's reach (READ: 29 lines in the manifests, the lock, both wasiverse workflows, `release/ci_classifier.py` and four test files); publish order `wasiverse-manifest`, `wasiverse-wasi-p1`, `wasiverse-core`, `wasiverse`; the forbidden-crate check on `cargo tree -p wasiverse --features cli`; `install.md` and an install line atop the four wasiverse pages. Out: the release workflow (231), installers (232), front doors (230), pruning old store folders, an sdist.

## Build order

1. The rename, features, Decisions 5 to 10 (first).
2. Then, in parallel: the npm shim, loader and packages; the wheel's script.
3. Independent: pages, licences, metadata, notices, `install.md`.

Every criterion runs here, offline, against a loopback server.

## Acceptance criteria

1. `cargo package --list` of each published crate lists `README.md` and `LICENSE`; every other crate says `publish = false`.
2. `npm pack --dry-run --json`: the root holds `bin/wasiverse.cjs`, `README.md`, `LICENSE`; a platform package holds those two, `THIRD-PARTY-NOTICES.md`, `wasiverse.node`, `bin/wasiverse`.
3. The wheel holds `.data/scripts/wasiverse`, `LICENSE` and `THIRD-PARTY-NOTICES.md` in `.dist-info/licenses/`, a `METADATA` with README and URLs, and no entry point.
4. Installed offline with a dead loopback registry, by `npx --offline wasiverse`, by `bunx --bun wasiverse` (the shim asserting `process.versions.bun`), and with Node off `PATH`: `--version` prints the binary's line; `run jq -n '[1,2]|add'` prints `3`; `{"a":1}` piped to `run jq .a` prints `1`; `run jq -j -n '"x"'` prints exactly `x`; 1 MiB read slowly through a pipe arrives whole; a child killed by SIGTERM ends the shim by SIGTERM. Input is closed unless piped.
5. Criterion 4 again from the wheel's `wasiverse` and `python -m wasiverse` in a fresh `uv venv`, and from the binary.
6. `--help` and each `<subcommand> --help` give the same bytes from the binary, the shim and `python -m wasiverse`; bare `wasiverse` exits 2, help on standard error.
7. With jq absent, `run jq -n 1` prints Decision 8's two lines, makes exactly jq's requests (counted on the server) and prints `1`. With `--no-download`, `WASIVERSE_NO_DOWNLOAD=1`, or the server down, it prints Decision 8's error, exits 3, and the count does not move. `run python` prints the set's size before its first request. Python's `run(..., program="jq")` raises naming `wasiverse download jq`, count 0.
8. With standard output on `/dev/full`, a run prints Decision 6's error and exits 1; with standard output a pipe whose reader has exited, it prints nothing and exits 1; with fd 1 closed, it exits with the guest's status.
9. `download --from <folder>` installs jq with no request; one changed byte is refused naming both digests. `$WASIVERSE_BASE_URL` serves `download("jq")`; a non-loopback `http://` value is refused.
10. The loader's message is one function, tested for every row and out-of-contract platform.
11. Decision 13's examples print what is written beneath them.
12. Each `LICENSE` equals the root's. The notices' crate list equals the walk for each of the three binaries; a crate without text, or with an unapproved licence, fails it.
13. `rust-version` equals the graph's highest; a CI job builds with it.
14. `cargo package --workspace --offline`, then `cargo install --path` of the unpacked `wasiverse` tarball, passes criterion 4's commands (slow tier, run here once).
15. `tests_wasiverse`, the lint tier, `cargo test`, `cargo clippy` and the Node and Bun tests stay green.

## The owner's choices

None open; the owner's answers are in `../decisions.md` (the first run, Android, the names, how npm and pip carry the command). More installers: 232. Signing: 231.

## Landing notes

Built on 2026-12-17 on `claude/gracious-thompson-oz1qg2`. Not yet merged into `wasiverse-build`.

- **Commits:** `b3e6a78` (the rename and the command), `5c75478` (the wheel carries the command), `121759f` (the npm shim and ten platform packages), `5b31aa4` (the checks and the CI edits), `4abccf8` (the pages), `bcd80c5` (the packed-crate install check), `2588616` (one Node check), `16313bd` (the review's fix round) and `306513c` (the code owner's: the stale-install guard is imported where it is used, so the suite gains no conftest file and the judge's own files do not change).
- **Review:** `context/reviews/229-wasiverse-installs-the-way-each-world-expects-pr-2026-12-17.md`, by an agent that did not write the change. Round 1 said "Does not land yet": three Mediums and seven Lows. Round 2 says "Lands": findings 1 to 9 fixed in code, 10 answered here, and one new Low (11) answered in Decision 8's text.
  - Medium 1: the streaming download gave bytes to the zstd decoder before their compressed pin was checked, where the base checked first. Now the wire bytes go to a first temporary file, the pin is checked, and only then is that file unpacked into a second one; a unit test counts decoder runs.
  - Medium 2: with an older wheel installed, three checks would have asked github.com for a release. That happened once during the build: the connection failed at the proxy and no request completed. Now those checks use a made-up catalogue with a dead loopback address, and a guard fails first, naming the stale install.
  - Medium 3: the checks of the wheel's and the npm package's command needed the built jq, which no pull request job has, so CI would have skipped them. They now run on a small echo guest under a made-up manifest. Lost with that move: those route checks no longer run a real pinned program from the built-in catalogue. The first run of real jq and the READMEs' first examples still need the built guests; 231 Decision 5 names the release's built-guest step as their closer.
- **Departures from the text, each judged right by the review (finding 10):**
  - Decision 12: a binary's crates come from `cargo tree -e normal,no-proc-macro` for that binary, because `cargo metadata` resolves features across the whole workspace and would name twenty crates that are not linked; `cargo metadata` still gives each crate's licence. Three committed texts (MIT, Apache-2.0 WITH LLVM-exception, Unicode-3.0) serve the eight crates that ship none.
  - Criterion 14: the four published crates are packed by name, since `--workspace` fails on an example's path dependency, and the check is opt-in by `WASIVERSE_SLOW=1` (about seven minutes).
  - Decision 14: the loader has a second code, `ERR_WASIVERSE_NATIVE_PACKAGE_MISSING`, for a supported machine whose platform package is absent. Both codes are on the exported `ERROR_CODES` and typed.
  - Decision 2: the shim ignores SIGINT while the child runs (the child decides), retries once after `chmod` on `EACCES`, and exits `128+n` when re-raising the child's signal does not end it.
  - Decision 3: `python -m wasiverse` chooses exec or run-and-wait by the command's `.exe` suffix. The package may hold no test of the operating system; the suffix is the platform's choice under another name, and it is allowed here.
- **Run on GitHub:** run 50075030197 on `e7696a8`, the first for these commits: eleven jobs green (the three Rust workspace legs, conformance, the Node and Bun binding, the guests, the command's delivery, the declared `rust-version` build, the Python set) and one red, the Python binding job, in `test_python_download_delivers_python_set_and_precompiled_zero_compile_load`: `size mismatch for 'python-MANIFEST': expected 66893 bytes, got 67213`. Cause: `5c75478` pinned the three committed licence texts in `downloads/SHA256SUMS`, and the Python set copies every line of that list into its `MANIFEST`, so the set CI builds from the tree grew by three lines and no longer matched its pins. Fixed in `c859899` (the coordinating session's): the pins sit in `release/licences/SHA256SUMS`, the downloads list is byte for byte `dcdf39c`'s again, and a check holds that no committed text is named among the downloads. Reviewed by a fresh sub-agent (the build review's last section, "Lands", three Lows: 12, the check's name rule is looser than a comparison of digests, left as it is because the Python binding job's own size check is the backstop; 13, the pin list's path is read at import, noted for whoever next edits that test; 14, this line). The next run, 50082619819 on `45d3e68`, is green in all thirteen jobs, the Python binding job among them. The release workflow has never run. Run here, by the code owner on `16313bd`: `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` exit 0; ruff, `mypy --strict python/wasiverse` and the lint tier (14 passed) clean; `tests_wasiverse` with the tree's Python set 534 passed and 1 skipped (504 passed before this change; the skip is the opt-in crate check, which the builder ran green); the Node and Bun tests green; with `build/guests` moved aside the four install files give 27 passed and 3 skipped, each skip naming jq.
- **The pull request's new CI steps, tried here by the code owner:** `cargo zigbuild --release --locked --target x86_64-unknown-linux-gnu.2.28 -p wasiverse` builds, the floor check reads `GLIBC_2.28` as its newest symbol, and `release/third_party_notices.py` runs under the system's Python. Not tried: the new `rust-version` job (this machine's toolchain is already 1.97.0, the declared version), and each job as a runner runs it.
- **Sizes, local release builds:** the wheel 7,337,408 bytes before and 14,083,457 with the command (19,320,672 bytes unpacked) inside; the Linux x86-64 npm package 11,892,865 bytes packed.
- **Not run anywhere:** macOS, Windows, musl and Android; any registry (every install used local tarballs, the local wheel and loopback servers); the terminal's percentage line, which has no check.
- **Known gaps:** a download stopped by Ctrl-C leaves its temporary files until a later download of the same program finds them a day old. Windows's broken-pipe answer (Decision 6) is read in `wasiverse-ci.yml`'s Windows leg, before a tag, since 231's build; until that leg's first run it is unread.
- **Left for 231 in the release workflow, which this build renamed and did not repair:** the `.crate` glob that also matches `wasiverse-core-*`; the npm publish loop, which meets ten platform folders and expects seven packages; the release's wheels, which get no `pack_wheel.py` step and no notices file; and `check_glibc_floor.py`, which reads only `.so` members, so the command inside a wheel is floor-checked before packing.
- **Addresses:** every page and package here names `ClayGendron/wasi-python`. The owner ruled on 2026-12-17 that the repository becomes `ClayGendron/wasiverse` before anything is published; specification 234 moves the addresses.
