# How wasiverse installs, everywhere

- **Status:** research, 2026-12-17. A review of what a developer meets when they install wasiverse in each of the worlds it serves, at the owner's request of 2026-12-17. Specifications 229 and 230 follow from it. It commits the project to nothing beyond them.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), a fresh sub-agent of session https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; it wrote none of the code it reviews.
- **Stands on:** the owner's words of 2026-12-17 (below); the owner's rulings on wasiverse of 2026-12-13 in [decisions.md](../decisions.md) ("Delivery: fetched from the GitHub release", "Platforms: everything wasmtime-py covers", Android "if it can be done reliably and efficiently in CI/CD"); [Android in the release](2026-12-13-android-in-the-release.md); specifications 217 to 221 and 227; the three release reviews of 2026-12-14 in `context/reviews/`.
- **Sources:** branch `spec/229-install` at `0a2ef96` (2026-12-17), made from `claude/gracious-thompson-oz1qg2`. Run on Linux x86-64 (glibc) with Node 22.23.5, Bun 1.4.4, uv, and the tools the main tree had already built: the CLI `target/debug/wasiverse` (built 10:40 that day), the wheel `build/wheels/wasiverse-0.1.0-cp311-abi3-manylinux_2_38_x86_64.whl` and the addon `crates/wasiverse-node/wasiverse.node`. Guests were served from the main tree's `build/guests` by a loopback server on `127.0.0.1`; no request left the machine. Nothing was published and no registry was asked anything.

Labels: **EXECUTED** means run here, with the words a user would see quoted. **READ** means read in the named file. **INFERRED** means reasoned from the two, or from the author's knowledge of other projects, which was not checked here.

## The owner's words

"I want to make sure that wasiverse is comparable with node bun npm crates rust and python and pip with a cli that downloads the binaries. The CICD won't run yet, but all the things to make the installation a good dev experience should be built and designed now. Additionally, we should have great cross platform support for Mac, windows, Linux, android, etc"

## The short version

The engine is good and the store is shared. The front door is missing in two of three worlds. Five gaps matter most.

1. **The command `wasiverse` exists in one world only.** `cargo install wasiverse-cli` would give a binary named `wasiverse` (READ, `crates/wasiverse-cli/Cargo.toml`). `pip install wasiverse` gives `wasiverse-py`, with other flags and other output (EXECUTED). `npx wasiverse` and `bunx wasiverse` answer "could not determine executable to run" (EXECUTED). Yet the Python library's own error tells the user to run `wasiverse download --programs jq`, a command the wheel does not install (EXECUTED).
2. **Node and Bun cannot run a catalogue program, download one, list the catalogue or read a manual.** The package runs only a module the caller reads from disk (EXECUTED: its exports). Python has all of these; the CLI has all but sessions.
3. **No package carries a README or a licence.** Not the five crates, not the npm root or platform package, not the wheel (EXECUTED: `cargo package --list`, `npm pack`, the wheel's file list). The wheel's `METADATA` has no description and no project links. Apache-2.0 asks for a copy of the licence with every copy, and the compiled MIT crates inside each binary ask for their notices; none ships.
4. **Some platforms the docs promise are not built or tested.** Node has no musl package, and a musl user is told a glibc package is missing (READ, `index.cjs`). macOS x86-64 and both musl rows are built but never tested (READ, the release matrix). Android is a `cargo check` without the compiler, which could run nothing (READ). Bun is tested on Linux x86-64 only (READ).
5. **There is no install section anywhere.** No page under `docs/wasiverse/` says `pip install`, `npm install` or `cargo install` (READ). The release workflow has never run, so nothing is published yet (READ, the 2026-12-14 reviews), and no check installs a packed package the way a user will.

## 1. The journeys, one by one

Each journey is told as a user meets it: the command, what arrives, the page, the first program, the guests, offline, and an unsupported platform.

### npm with Node

- **Command:** `npm install wasiverse`. No page says so: the docs name the package but give no install line (READ, `docs/wasiverse/node.md`).
- **What arrives:** the root package, 6 files, 10.7 kB packed, 46.2 kB unpacked: `index.cjs`, `index.mjs`, `index.d.ts`, `lib/errors.cjs`, `lib/mounts.cjs`, `package.json` (EXECUTED, `npm pack`). Plus one of six optional platform packages, `@wasiverse/native-<os>-<arch>`, holding `wasiverse.node`: 4.9 MB packed, 14.0 MB unpacked for Linux x86-64 (EXECUTED). No `bin`, so no console command (READ, `package.json`).
- **Registry page:** no README, so npm shows an empty page; no LICENSE file in either tarball; `license`, `repository`, `engines: node >=22` and `types` are set; no `homepage`, `bugs` or `keywords` (READ, EXECUTED).
- **First program:** works when the caller has a `.wasm` file. Installed offline from the two tarballs, the docs' example shape ran jq and printed `0 3` (EXECUTED). There is no way to name a catalogue program.
- **Guests:** none. The package cannot download, so a Node user must carry `jq.wasm` by hand or install another tool (READ, the exports; EXECUTED, `Object.keys(require("wasiverse"))` lists `Engine`, `StepMachine`, `Session`, `Mount`, `HandleMount`, `ERROR_CODES`, `runWasm`, `runWasmAsync`, `openSession`, `stats`, `setWarningHandler`, `resetStatsForTest`).
- **Offline, without the platform package:** `npm install --offline` of the root alone succeeded silently, skipping the optional package (EXECUTED: "added 1 package"). The failure comes later, at `new Engine()`, not at `require` (EXECUTED): `ERR_WASIVERSE_RUNTIME Failed to load native wasiverse addon (checked ./wasiverse.node and @wasiverse/native-linux-x86_64): Cannot find module '@wasiverse/native-linux-x86_64'`.
- **Unsupported platform:** the same words with another package name. With `process.platform` set to `android` the message names `@wasiverse/native-android-x86_64`; with `process.arch` set to `riscv64` it names `@wasiverse/native-linux-riscv64` (EXECUTED). On musl Linux the key is still `linux-x86_64`, because the loader never asks which libc it runs on, so the user is told the glibc package is missing (READ, `resolvePlatformKey` in `index.cjs`). Nothing says which platforms exist.

### npm with Bun

- **Command:** `bun add wasiverse`, `bunx wasiverse`.
- **What arrives:** the same two packages. `bun add` of the root tarball asked the registry for the manifests of all six platform packages, not only its own, before skipping them (EXECUTED: six "ConnectionRefused downloading package manifest" warnings against the dead loopback registry).
- **First program:** the same script ran under Bun 1.4.4 and printed `0 3` (EXECUTED). The N-API addon loads in Bun unchanged.
- **The command:** `bunx wasiverse --help` answered `error: could not determine executable to run for package wasiverse` (EXECUTED).
- **Tested where:** Bun 1.2.14 on Linux x86-64 in pull-request CI only; the release runs `node --test` and never Bun (READ, both workflows). The docs promise "Bun 1.2+" with no platform limit (READ, `node.md`).

### cargo, as a library

- **Command:** `cargo add wasiverse-core` (the name is not obvious; the docs do not say it; READ).
- **What arrives:** source. `wasiverse-manifest`, `wasiverse-wasi-p1`, `wasiverse-core` and `wasiverse-cli` publish; `wasiverse-node` and `wasiverse-tools` say `publish = false`; `wasiverse-py` says neither, has no description, and so `cargo package` warns and would pack it (EXECUTED; the release publishes only the four, READ).
- **Registry page:** no README in any package, so crates.io and docs.rs show only the description line. No `homepage`, `documentation`, `keywords`, `categories` or `rust-version` in any manifest (READ, all eight `Cargo.toml`). The workspace's edition 2024 needs Rust 1.85 at least; the release builds with 1.100.0; the real minimum is unmeasured (READ, INFERRED).
- **First program:** `wasiverse-core` has `SandboxEngine::run_wasm`, sessions, snapshots, `ArtifactStore::download_program` and the embedded catalogue (READ, `lib.rs`, `artifacts.rs`). It has no call that runs a catalogue program by name: that logic, which picks the snapshot or plain file, mounts the Python stdlib zip and chooses the entry point, lives in the CLI's `run.rs` and again in Python's `_runner.py` (READ). A Rust user rebuilds it.
- **Default features:** `cranelift`, `pooling`, `cache`, `download`, `os-fs`. `download` brings `ureq` with rustls and `zstd` (READ).

### cargo, as a tool

- **Command:** `cargo install wasiverse-cli`. The binary is `wasiverse` (READ, `[[bin]] name`). A user who types `cargo install wasiverse` gets nothing, or someone else's crate.
- **cargo binstall:** no `[package.metadata.binstall]`, and the release's binaries are bare files named `wasiverse-<platform>` (for example `wasiverse-linux-x86_64`), not the archives binstall looks for by default (READ, the release's build step). So `cargo binstall` would fall back to building from source (INFERRED).
- **Help:** `wasiverse` alone prints the usage on standard error and exits 2; `--help` prints it on standard error and exits 0; the subcommand list loses its indentation because a Rust string continuation eats the leading spaces (EXECUTED: 0 bytes on standard output, 651 on standard error).
- **First program:** `wasiverse run --program jq -- -n 1` with nothing downloaded says, and exits 3: `Error: program 'jq' is not staged (artifact download or verification failed: missing artifact 'jq.wasm.zst' at '…/.local/share/wasiverse/artifacts/wasiverse-v0.1.0/jq/jq.wasm': No such file or directory (os error 2)); install it first with: wasiverse download --programs jq` (EXECUTED). `wasiverse run jq` is refused: `error: unknown option 'jq' for run (use `--` before guest args)` (EXECUTED).
- **Download:** `wasiverse download --programs jq --base-url http://127.0.0.1:18765` printed `verified jq`, wrote two files and exited 0; a second run made no request (EXECUTED, the server's log). A tampered file was refused with both digests named, exit 1; a dead server gave `HTTP fetch failed … Connection refused`, exit 1 (EXECUTED). With no program named, it prints the catalogue and exits 2 (EXECUTED). The whole file is held in memory before it is written, capped at 512 MiB, with no progress shown (READ, `artifacts.rs`); the Python set is about 294 MiB.

### pip and uv, as a library

- **Command:** `pip install wasiverse`, `uv add wasiverse`.
- **What arrives:** one abi3 wheel for CPython 3.11 and later, 7.3 MB, holding `_native.abi3.so` (19.7 MB), 18 Python files, a type stub, `py.typed`, a CycloneDX SBOM, and no licence file (EXECUTED, the local wheel). Installed into a fresh `uv venv --offline`: 20 MB (EXECUTED).
- **Registry page:** `METADATA` is 235 bytes: name, version, summary, author, `License: Apache-2.0`, `Requires-Python`. No description, so PyPI would show "The author of this package has not provided a project description"; no project links; no classifiers (EXECUTED; the PyPI wording INFERRED).
- **First program:** `wasiverse.run(["-c", "print(1)"])` with nothing downloaded raised `ArtifactsMissing: program 'python' needs MANIFEST, SHA256SUMS, python-snapshot.wasm, python-stdlib.zip, not found; install it with `wasiverse download --programs python` or set $WASIVERSE_ARTIFACTS or $WASI_PYTHON_ARTIFACTS` (EXECUTED). The command it names is not on the user's path.
- **Download:** `wasiverse.download("jq")` and `wasiverse-py download --programs jq --base-url …` fetched, verified and printed each file's path (EXECUTED). With no program named, `wasiverse-py download` fetches Python, where the CLI lists the catalogue and exits 2 (EXECUTED both). `catalog()`, `manual()`, `packages()`, sessions and snapshots are all there (READ, `public_api.txt`).
- **Unsupported platform:** asked for a wheel for musl aarch64, musl x86-64 or macOS arm64 against a folder holding only the Linux x86-64 wheel, uv answered "requirements are unsatisfiable" with the hint "Wheels are available for `wasiverse` (v0.1.0) on the following platform: `manylinux_2_38_x86_64`" (EXECUTED, `uv pip install --dry-run --offline --python-platform`). pip says "No matching distribution found" (INFERRED). No sdist is published, so nothing falls back to a source build (READ, the PyPI job stages wheels alone). An abi3 wheel loads on neither PyPy nor free-threaded CPython (INFERRED).

### pip, uv and pipx, as a tool

- **Command:** `pipx install wasiverse`, `uv tool install wasiverse`, `uvx wasiverse`.
- **What arrives:** one console script, `wasiverse-py` (READ, `pyproject.toml`; EXECUTED, the venv's `bin/`). `uvx wasiverse` would look for a command named `wasiverse` in the package and find none (INFERRED from uv's rule that the command defaults to the package's name).
- **Behaviour:** `wasiverse-py` has `run`, `packages` and `download`; no `catalog`, `manual`, `compile` or `verify` (EXECUTED: `unknown command 'catalog'`, exit 2). It prints help on standard output; the CLI on standard error. It writes one JSON line per run; the CLI writes the guest's output. Its grant flag is `--grant GUEST=HOST`; the CLI's is `--grant host:guest` (READ). Its exit codes are 0, 1, 2 and 130; the CLI's are 0, 1, 2, 3 and 125 or the guest's own (READ). Two tools, one name apart, behave differently.
- **Why it is named so:** "named `wasiverse-py` so the standalone Rust CLI owns the `wasiverse` command name cleanly" (READ, `cli.py`'s docstring). The module is also the carrier of the legacy parity checks, which import it as `wasi_python.cli` (READ, `tests_wasiverse/run_legacy_parity.py`).

### The bare binary from the GitHub release

- **What the release would hold:** `wasiverse-<platform>` and `wasiverse-<platform>.exe` for eight rows, each attested, listed in `SHA256SUMS` (READ, the build and attest jobs). A bare executable: no archive, no licence, no README beside it. Release CLI 19.2 MB on Linux x86-64 (EXECUTED, `stat` of `target/release/wasiverse`).
- **Platforms:** the six desktop rows plus `linux-x86_64-musl` and `linux-aarch64-musl` (READ).
- **Install:** the user downloads, renames, marks executable and moves it onto the path by hand. No install script and no package manager formula exist (READ).

## 2. Where the guests go

The CLI and the Python library share one store. A download by either is found by the other (EXECUTED: jq downloaded by the CLI ran from Python and showed as `installed` in `catalog()`; jq downloaded by `wasiverse-py` passed `wasiverse verify`).

- **The store:** `$WASIVERSE_ARTIFACTS`, else `~/.local/share/wasiverse/artifacts` (or `$XDG_DATA_HOME/wasiverse/artifacts`) on Linux, `~/Library/Application Support/wasiverse/artifacts` on macOS, `%LOCALAPPDATA%\wasiverse\artifacts` on Windows; under it, `<release_tag>/<program>/<file>` (READ, `platform/{mod,posix,windows}.rs`; EXECUTED on Linux).
- **The compiled-module cache:** `$WASIVERSE_CACHE`, else `~/.cache/wasiverse`, `~/Library/Caches/wasiverse`, `%LOCALAPPDATA%\wasiverse\cache`. The first run of jq compiled it there: 10.7 MB, with a BLAKE3 sidecar (EXECUTED). The manifest on this branch pins no precompiled module, so every first run compiles; the release generates the pins for six desktop platforms (READ).
- **Verified when:** on download against the SHA-256 the package embeds (and the compressed digest for `.zst` assets), and again when a run finds the file (READ, `artifacts.rs`, `_artifacts.py`; EXECUTED, the tampered download).
- **Node:** joins nothing, since it cannot download or name a program.
- **Versions side by side:** each release tag gets its own folder, so the store grows by up to 300 MB a release and nothing removes an old one (READ, INFERRED).
- **Offline and air-gapped:** `--dir` and `$WASIVERSE_ARTIFACTS` point at any folder, so a store made with `download --dir` on a connected machine can be copied (READ, INFERRED). `--base-url` takes an `https://` mirror or a loopback address (READ, `validate_download_url`). There is no way to load the release's files from a local folder, and no environment variable for a mirror, so a library call cannot be pointed at one without code (READ).
- **Android:** the store's default needs `HOME` or a passwd entry; an Android app has neither, so the user must pass a folder (READ, INFERRED). Termux sets `HOME` (INFERRED).

## 3. Parity of the libraries and the CLI

What each surface can do today (READ, the public API files and the source; the Node row EXECUTED for its exports).

| Operation | Python | Node and Bun | Rust (`wasiverse-core`) | CLI |
|---|---|---|---|---|
| Run a module the caller holds | `run_wasm` | `runWasm` | `SandboxEngine::run_wasm` | `run --wasm` |
| Run a catalogue program by name | `run(program=)` | lacks | lacks (in the CLI only) | `run --program` |
| Async | `run_async`, `run_wasm_async` | `runWasmAsync` | step machine, by design | by design |
| Sessions | `Session` (Python guest) | `openSession` (a module) | `Session::open` | by design |
| Snapshots | `make_snapshot`, `Snapshot` | `checkpoint` only | `snapshot` module | by design |
| Grants and mounts | both | both | both | grants only |
| Working directory | `cwd=` | `cwd` | `cwd` module | `--cwd` |
| Limits | all | all | all | all |
| Download | `download()` | lacks | `ArtifactStore` | `download` |
| Catalogue | `catalog()` | lacks | manifest data, no `installed` | `catalog` |
| Manual | `manual()` | lacks | `CatalogManifest::manual` | `manual` |
| Packages of the Python set | `packages()` | lacks | lacks | lacks |
| Stats | `stats()` | `stats()` | `process().stats` | `--json` |
| Errors | typed exceptions | `ERR_WASIVERSE_*` codes | `CoreError` | exit codes |
| Tools over the door | `tools` | lacks | the door, raw | lacks |

The first program cannot be the same in spirit across the four, because Node and Rust lack the second row and the download row.

## 4. The platform matrix today

Read from `.github/workflows/wasiverse-release.yml` (the `build-runners` matrix, its test gate `if: matrix.is_cross != 'true' && matrix.is_musl != 'true'`, and the publish jobs) and `wasiverse-ci.yml`. "Built" means the release builds it; "tested" names where its tests run; "published" means the release is written to publish it. The release has never run, so nothing in this table has been built by it or published (READ).

| Target | CLI | Wheel | Node addon | Crates (source) |
|---|---|---|---|---|
| Linux glibc x86-64 (floor 2.28) | built, tested (release; CI), release asset | built, smoke-tested (release), full suite (CI), PyPI | built, Node tested (release), Node and Bun (CI), npm | packed here; CI tests on Ubuntu; crates.io |
| Linux glibc aarch64 | built, tested (release, arm runner), asset | built, smoke (release), PyPI | built, Node tested (release), npm | not tested by CI |
| Linux musl x86-64 | built, not tested, asset | built (`musllinux_1_2`), not tested, PyPI | not built | not tested |
| Linux musl aarch64 | built, not tested, asset | built, not tested, PyPI | not built | not tested |
| macOS x86-64 | cross-built on an arm64 runner, not tested, asset | same, PyPI | same, npm | not tested |
| macOS aarch64 | built, tested (release), asset | built, smoke, PyPI | built, Node tested, npm | CI tests on macos-15 |
| Windows x86-64 | built, tested (release), asset | built, smoke, PyPI | built, Node tested, npm | CI tests on windows-2025 |
| Windows aarch64 | built, tested (release, windows-11-arm), asset | built, smoke, PyPI | built, Node tested, npm | not tested by CI |
| Android aarch64, x86-64 | `cargo check` of `wasiverse-core` without Cranelift, on dispatch only | neither | neither | neither |

Facts behind the Android row (READ): the job passes `--no-default-features --features "pooling,cache,os-fs"`, so the checked core has no compiler; the release precompiles modules for the six desktop platforms only; so an Android host built that way could run no program. The memo of 2026-12-13 records that every host crate, the Python binding included, cross-compiled for both Android targets with NDK r27c and API 26, and that Wasmtime's check of a compiled module compares architecture and operating system but not the environment, so a Linux module of the same architecture would pass the check; it was never run on a device. `host_target_triple` and `current_host_platform` already name both Android targets (READ, `lib.rs`, the manifest crate).

### The "etc" weighed

- **Linux musl, every package:** in. The CLI and wheel are built already; Node lacks only its two packages and a libc check in the loader.
- **Android:** the owner's ruling wants it if it is reliable in CI. arm64 Android cannot be run on GitHub's hosted runners; an x86-64 emulator with KVM can (READ, the 2026-12-13 memo). Termux's Node reports `process.platform === "android"`, and npm reads `android` in a package's `os` field (INFERRED). Whether Termux's Python accepts any published wheel tag must be verified; PEP 738's `android_*` tags are for Python embedded in an app (INFERRED).
- **iOS:** out. Apps may not map memory executable, so Cranelift cannot run; Wasmtime's Pulley interpreter is a possible later route, unmeasured for fuel and deadlines (INFERRED).
- **32-bit hosts (armv7, i686, Windows x86):** out. Cranelift has no 32-bit ARM or x86 backend that Wasmtime ships as supported (INFERRED; verify against Wasmtime 51's platform page).
- **riscv64, s390x, ppc64le Linux:** out for now. Cranelift has riscv64 and s390x backends, but there is no hosted runner and Wasmtime's tier for them must be checked (INFERRED). `cargo install` from source is the path.
- **FreeBSD and other BSDs:** out for now. The posix seam has Linux and macOS branches only for ACL checks (READ, `fd_has_posix_acl`), and there is no hosted runner. Source build, unverified.
- **WebAssembly in a browser:** out by nature. Wasiverse is a host for WebAssembly; the browser already is one, and a browser build would need the whole WASI layer in JavaScript.
- **Free-threaded CPython and PyPy:** out while the wheel is abi3 (INFERRED).
- **Glibc older than 2.28:** out by the owner's ruling of 2026-12-16.

## 5. How comparable tools ship (INFERRED; not checked here)

- **esbuild, Biome, SWC, Turbo:** a root npm package with a `bin` that is a small JavaScript file. Each platform is its own package listed in `optionalDependencies` with `os`, `cpu` and, for Linux, `libc`. The shim resolves its platform package and spawns the binary with inherited standard streams, or, in esbuild's case, can exec it directly. No install script runs; package managers that refuse scripts still work.
- **ruff, uv:** maturin builds a wheel per platform that carries the binary in the wheel's scripts folder, so `pip install ruff` puts `ruff` on the path and `uvx ruff` works. The same binary ships as archives on the GitHub release with an install script.
- **napi-rs projects:** platform packages named per target, musl among them, and a loader that reads `process.report` to tell musl from glibc.
- **cargo-binstall:** reads `[package.metadata.binstall]` (`pkg-url`, `bin-dir`, `pkg-fmt`, per-target overrides) and fetches the archive from the release. Archives commonly hold the binary, the licence and the README.
- **wasmtime-py:** ten wheels, two of them Android `android_26` (READ, the 2026-12-13 memo).

## 6. Cross-compilation here

The machine has two Rust targets installed: `wasm32-wasip1` and `x86_64-unknown-linux-gnu` (EXECUTED, `rustup target list --installed`). So `cargo check --target` for musl or Android is not possible here without installing a target, which this phase does not do. A build phase needs `rustup target add` for `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `aarch64-linux-android` and `x86_64-linux-android`, a musl linker (`musl-tools`, or zig as the glibc rows already use), and the pinned NDK r27c for Android (already pinned in `guests/SHA256SUMS`, READ). The Node addon for musl needs a musl-built cdylib; Rust's musl target links statically by default, which a `cdylib` loaded by Node cannot use, so it builds with `-C target-feature=-crt-static` (INFERRED; the napi-rs projects do this).

## 7. What could not be run here

- `cargo install` and `cargo binstall` (a full release build of Wasmtime would compete with the other agent for memory, and binstall is not installed).
- Any registry page, any `npm publish --dry-run` against a registry, any name's availability.
- macOS, Windows, musl, Android and arm64 hosts.
- The release workflow itself.

## 8. What follows

Specification 229 makes the install the same in every world: one command named `wasiverse`, one store, the registry pages, the platform contract and the checks that install packed packages here. Specification 230 makes the first program the same in each library: Node and Rust gain the catalogue, downloads and runs by name.

## 9. After the review and the owner's answers (2026-12-17)

The review before the build (`../reviews/229-wasiverse-installs-the-way-each-world-expects-spec-2026-12-17.md`) ran probes this memo did not. Its facts, as it reports them, and what they changed:

- **The command does not flush.** `run.rs` writes the guest's output with `write_all` and ignores the result. A binary is flushed by Rust's runtime at exit; a library called from Node, Bun or CPython is not, so output after the last newline was lost (EXECUTED by the review: a small `cdylib` called from CPython and Bun printed only its first line). This, with the next fact, turned the design from the command run inside the bindings to the real binary in every package (specification 229, Decision 1).
- **Node sets O_NONBLOCK on shared pipes.** Once `process.stdout` or `process.stdin` is touched, fd 1 and fd 0 gain the flag on the open file the pipeline shares (EXECUTED by the review). Clearing it from Rust would need `unsafe` outside the audited seam.
- **`bunx` honours the shebang.** With `#!/usr/bin/env node` and Node installed, `bunx` runs the bin under Node; `bunx --bun` runs it under Bun (EXECUTED by the review). A Bun check must say `--bun`.
- **11 crates in the command's graph ship no licence file.** Of 159 registry crates walked from the command for Linux x86-64, 11 Wasmtime and Cranelift crates carry no licence file in their package; two expressions use the old `MIT/Apache-2.0` forms; `aws-lc-sys`, `ring` and `zstd-sys` compile C with notices in their sources; Rust's standard library is in no `Cargo.lock` (EXECUTED by the review, `cargo metadata --offline`). Notices need a committed source of texts (229, Decision 12).
- **The crate file glob picks the wrong file after the rename.** `ls <crate>-*.crate | head -n 1` with `crate=wasiverse` finds `wasiverse-core-…` when `wasiverse-…` is missing (EXECUTED by the review). Crate files are named exactly (231, Decision 9).
- **The highest `rust-version` in the graph is 1.97.0** (Wasmtime 51), not the release's 1.100.0 (EXECUTED by the review).
- **maturin 1.16.0 handles a data folder's `scripts`.** Its binary holds the strings "No such data directory", `.data` and the wheel `scripts` directory rules (EXECUTED here, `strings` of `build/maturin-venv/bin/maturin`). That is how the wheel carries the command (229, Decision 3).
- **`pwsh` is absent here; `docker` is present** (EXECUTED, `which`). The install script for Windows is tested in CI, or skips here naming `pwsh`.

The owner then answered (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)"): the command downloads a missing program and runs it, while a library never downloads; Android's command-line binaries are published like every platform's, with no word calling them experimental or untested, and the owner tests them on a device; install scripts and package managers are designed now (specification 232); and npm, crates.io and PyPI each answered "not found" for `wasiverse` on 2026-12-17. The release workflow's part moved to specification 231.
