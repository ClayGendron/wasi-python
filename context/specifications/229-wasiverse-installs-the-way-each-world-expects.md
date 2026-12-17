# 229: Wasiverse installs the way each world expects

- **Status:** drafted 2026-12-17 on `claude/gracious-thompson-oz1qg2`; not yet reviewed. It needs a review before it is built: it changes what the release publishes and the release workflow, whose proofs of origin a release must keep (constitution §5.6; `../../AGENTS.md`, "A release keeps every proof of origin").
- **Owner:** Clay Gendron
- **Kind:** packaging and delivery. The CLI crate is renamed and gains a library target; the Python and Node bindings call it; the npm, PyPI and crates.io packages gain their command, pages and licence files; the platform contract and the release workflow's edits are designed here and built last. No change to `wasiverse-core`'s behaviour, to any guest or to the artifact set's bytes. Not structural: it adds no `unsafe`, no `tokio` or `wasmtime-wasi` to the core, no `pyo3` or `napi` in `wasiverse-core`, and no global state outside the process state module.
- **Depends on:** specifications 219 (the CLI and delivery), 220 (the Node binding), 221 (the catalogue), 224 (manuals) and 227 (the glibc 2.28 floor), all built. Nothing in flight. Specification 230 depends on this one.
- **Research it stands on:** `../research/2026-12-17-how-wasiverse-installs-everywhere.md` (EXECUTED on `0a2ef96`: the journeys under npm, Bun, pip and the CLI, the shared store, the package contents; READ: the workflows' platform matrix). The owner's words of 2026-12-17, quoted there. The owner's rulings of 2026-12-13 in `../decisions.md`: guests are fetched from the GitHub release by pinned SHA-256; platforms are everything wasmtime-py covers, Android if it is reliable in CI.

## Terms

The **command** is the program a user types, `wasiverse`. A **world** is one of npm (with Node or Bun), cargo, and pip (with uv or pipx), plus the bare download from the GitHub release. A **platform package** is the npm package that holds one platform's native file. The **store** is the folder downloaded guests live in; the **cache** holds compiled modules. **Supported** means built, tested in the release and published; **experimental** means built and attached to the GitHub release only; **out** means not built, with the reason written down.

## Decisions

1. **One command, `wasiverse`, with one implementation.** The Rust CLI is the only implementation of the command in every world. The crate `wasiverse-cli` becomes the crate `wasiverse`, with its binary `wasiverse` and a library target whose `cli::main(args: Vec<OsString>) -> u8` is what `main` calls. Why: one behaviour and one help text come for free when one piece of code answers. `cargo install wasiverse` and `cargo add wasiverse` then work as a Rust user guesses, as `wasm-tools` does with one crate that is both library and binary. Turned down: keeping `wasiverse-cli` (users type `cargo install wasiverse` first), and a second implementation per world (today's `wasiverse-py` already differs in flags, output, help stream and exit codes).
2. **npm and Bun reach the command through the library's own native file.** The root package gains `"bin": { "wasiverse": "bin/wasiverse.cjs" }`. The shim loads the native addon as the library does and calls its new export `cliMain(argv)`, which runs `wasiverse::cli::main` in-process; the process exits with its code. No install script runs, so package managers that refuse scripts (pnpm, Bun by default) still work. Two things are to be verified when built: that Node leaves standard input blocking for the native reader, and that Ctrl-C ends the process; criterion 4 holds the first. Why: the addon already holds the whole engine, so the command costs about a megabyte rather than a second 19 MB binary per platform package. Turned down: the esbuild pattern of a real binary in each platform package, spawned by the shim; it is the owner's choice 2, offered below.
3. **pip, uv and pipx reach the command the same way.** The wheel's console script becomes `wasiverse = "wasiverse.__main__:main"`, and `python -m wasiverse` runs the same function. It restores the default handler for interrupts, calls `_native.cli_main(argv)` with the interpreter's lock released, and exits with its code, so Ctrl-C ends a run as it ends the binary. The console script `wasiverse-py` is removed. The module `wasiverse.cli` stays, because the legacy parity checks import it in place of `wasi_python.cli`; it is no longer a command. Why: the same reasons as Decision 2, and nothing is published yet, so no user loses a command. Turned down: shipping the binary in the wheel's scripts folder as ruff and uv do (the owner's choice 2), and keeping two commands (choice 3).
4. **cargo binstall and the bare download read one set of archives.** The release attaches `wasiverse-<version>-<rust-target>.tar.gz` (`.zip` on Windows), each holding `wasiverse` (or `wasiverse.exe`), `LICENSE`, `README.md` and `THIRD-PARTY-NOTICES.md`, in place of today's bare `wasiverse-<platform>` files. The crate `wasiverse` carries `[package.metadata.binstall]` whose `pkg-url` names exactly those archives. Why: binstall's default layout and every hand install then find the binary with its licence beside it. Turned down: bare binaries (no licence travels with them) and a hosted install script (the owner's choice 8).
5. **The command behaves one way.** Help asked for goes to standard output with exit 0; help after a usage error goes to standard error with exit 2; the subcommand list keeps its indentation. `wasiverse run <program> [args…]` takes the program by position and hands everything after it to the guest, as `npx` and `uv run` do; `--program`, `--wasm` and `--` stay. `wasiverse download <program>…` takes names by position; `--programs` and `--all` stay. `wasiverse --version` prints the version, the Rust target and the catalogue's release tag. `wasiverse packages [--json]` lists the Python set's packages, so nothing `wasiverse-py` did is lost. Every message that tells the user to download names `wasiverse download <program>`, which now exists in every world; Python's `ArtifactsMissing` message says the same.
6. **One store and one cache for every world, as today.** The CLI, Python, Node (specification 230) and Rust share `<data dir>/wasiverse/artifacts/<release tag>/<program>/` and `<cache dir>/wasiverse/`, named by `$WASIVERSE_ARTIFACTS` and `$WASIVERSE_CACHE` (EXECUTED: the CLI and Python already share them). A new `$WASIVERSE_BASE_URL` names a mirror for every download in every world, under the same rule as `--base-url` (`https://`, or a loopback address). Every file is checked against the SHA-256 the package embeds when it is downloaded and again when a run finds it, as today. Why: a guest downloaded once serves every tool on the machine, and a mirror set once serves library calls that cannot take a flag.
7. **Offline and air-gapped installs use a folder, never a bigger package.** `wasiverse download --from <folder>` (Python: `download(..., from_dir=)`) reads the release's assets by their asset names from a local folder, checks the same pins and makes no network request. A whole store made with `--dir` on a connected machine can be copied and named by `$WASIVERSE_ARTIFACTS`; the guests page says both. No package carries a guest. Why: the Python set is about 294 MiB, past PyPI's usual file limit (INFERRED; to be checked by the owner if choice 6 is taken), and the owner's ruling fetches guests from the release. Turned down: optional guest packages (the owner's choice 6).
8. **A first run never downloads by itself.** A run of a missing program fails, names the program and the command that fetches it, and makes no request. Why: a library call that reaches the network on its own is a surprise in a sandbox product and fails confusingly offline. Turned down: download on first use (the owner's choice 4).
9. **Every package shows a page and carries its licence.** Each published crate (`wasiverse-manifest`, `wasiverse-wasi-p1`, `wasiverse-core`, `wasiverse`), the npm root and each platform package, and the wheel gain a `README.md` and a copy of the root `LICENSE` in their own folder (`python/` for the wheel), held equal to the root's by a check. Each crate sets `readme`, `homepage`, `documentation` (docs.rs), `keywords`, `categories` and `rust-version`; the value of `rust-version` is the toolchain a check has built with, never a guess. `wasiverse-py` gains `publish = false` and a description. `pyproject.toml` gains `readme`, `license = "Apache-2.0"` with `license-files`, classifiers and project URLs. `package.json` gains `homepage`, `bugs` and `keywords`; each platform package's README says in one line that it is a part of `wasiverse` and is not installed directly. Each binary package (the wheel, each platform package, each CLI archive) carries `THIRD-PARTY-NOTICES.md`, generated at build by `release/third_party_notices.py` from `Cargo.lock` and the licence texts in the crates' own sources. Why: the pages are empty today (EXECUTED), and the MIT and Apache terms of the compiled crates ask for their notices with every copy.
10. **A README's first example runs.** The first fenced example of `python/README.md` and of the crate `wasiverse`'s README (the command) is run by a test, as the manuals' examples are: against jq served by a loopback server through `$WASIVERSE_BASE_URL`, its output compared exactly. The Node and Rust library examples join the test in specification 230.
11. **The platform contract is the table below.** Linux musl gains its Node packages: `@wasiverse/native-linux-x86_64-musl` and `@wasiverse/native-linux-aarch64-musl`, with `"libc": ["musl"]`, and the loader reads `process.report.getReport().header.glibcVersionRuntime` to choose between glibc and musl, falling back to the presence of `/lib/ld-musl-<arch>.so.1` where the report is not there (whether Bun provides it is to be verified when built). Android's two CLIs are built with Cranelift and attached to the release as experimental archives; no Android package goes to a registry until the owner's choice 5 says so.
12. **An unsupported platform is told so, in words.** The Node loader's error says: `wasiverse has no native package for <os> <arch> (<libc>). Supported: <list>. See <docs URL>/platforms/.`, with the code `ERR_WASIVERSE_UNSUPPORTED_PLATFORM`; when the platform is supported but its package is absent it says which package to install and that optional dependencies may have been skipped. pip's own "no matching distribution" stands, since no sdist is published (the owner's choice 7); the new page `docs/wasiverse/install.md` lists the supported platforms and the `cargo install` route for the rest.
13. **Where a platform cannot be tested in CI, a stand-in is named.** musl: the release's Linux runners run the CLI's, the wheel's and the addon's tests inside an Alpine container on both architectures. The glibc floor: beside the symbol check of specification 227, the same tests run once inside an AlmaLinux 8 container (glibc 2.28). macOS x86-64: tested on an Intel macOS runner, if GitHub offers one, else under Rosetta 2 on the arm64 runner, else written as untested (the owner's choice 9). Bun: run by the release gate wherever Node runs. Android x86-64: an emulator job with KVM runs `wasiverse download jq --from` and `wasiverse run jq` through `adb`, on dispatch only; Android aarch64 is cross-built and written as untested.
14. **Every new published file carries the proofs every other carries.** The archives, the musl platform packages, the renamed crate and the experimental Android archives are attested and verified before publishing, listed in `SHA256SUMS`, and read back after: npm's SLSA provenance for each npm package, crates.io's checksum for `wasiverse`, PyPI's PEP 740 provenance for each wheel. The sets the workflow expects are read from the package files (the root's `optionalDependencies`, the crate list, the wheel list), never counted by hand, so a package cannot be added without its read-back. No wasiverse release has run, so no earlier proof is dropped.
15. **Everything a user does is tried here before any release.** A test packs and installs each world's package the way a user will, offline and against a dead registry, and runs the command and the first example (criteria 1 to 6). What only a release run can show is written down (Scope).

## Intent

A developer installs wasiverse with the tool of their own world, types `wasiverse download jq` and `wasiverse run jq …`, and gets the same result, with the guests in one place, on every platform the table calls supported.

## Design

```
crates/wasiverse/ (was wasiverse-cli)    lib: cli::main(args) -> u8;  bin: wasiverse
crates/wasiverse-py  -> pyo3 fn cli_main(argv) -> u8          (calls wasiverse::cli::main, GIL released)
crates/wasiverse-node -> napi fn cliMain(argv) -> number      (same)
python/wasiverse/__main__.py           main(): SIGINT default; sys.exit(_native.cli_main(sys.argv[1:]))
crates/wasiverse-node/bin/wasiverse.cjs   #!/usr/bin/env node; process.exitCode = native.cliMain(argv)
release archives   wasiverse-<v>-<target>.tar.gz|zip = binary + LICENSE + README.md + THIRD-PARTY-NOTICES.md
store              $WASIVERSE_ARTIFACTS | <data>/wasiverse/artifacts/<tag>/<program>/   (unchanged)
cache              $WASIVERSE_CACHE | <cache>/wasiverse/                               (unchanged)
mirror             $WASIVERSE_BASE_URL | --base-url        offline: --from <folder>
```

### The platform contract

| Target | CLI | Wheel | Node addon | Crates | Tested by |
|---|---|---|---|---|---|
| Linux glibc x86-64, aarch64 (2.28+) | supported | supported | supported | supported | hosted runners; AlmaLinux 8 container |
| Linux musl x86-64, aarch64 | supported | supported | supported (new) | supported | Alpine container |
| macOS x86-64 | supported | supported | supported | supported | Intel runner or Rosetta 2 (choice 9) |
| macOS aarch64 | supported | supported | supported | supported | hosted runner |
| Windows x86-64, aarch64 | supported | supported | supported | supported | hosted runners |
| Android x86-64 | experimental | out | out | source only | emulator, on dispatch |
| Android aarch64 | experimental | out | out | source only | none: cross-built, untested |
| iOS | out: apps may not map executable memory, so Cranelift cannot run | | | | |
| 32-bit (armv7, i686, Windows x86) | out: no supported Cranelift backend (to be verified against Wasmtime 51's platform page) | | | | |
| riscv64, s390x, ppc64le, FreeBSD | out: no hosted runner; `cargo install` from source, unverified | | | | |
| WebAssembly in a browser | out: the browser is already a WebAssembly host | | | | |
| PyPy, free-threaded CPython, CPython < 3.11, Node < 22 | out: the wheel is abi3 for 3.11+; N-API 9 and `engines` | | | | |

Floors to be stated on the install page once read from the built files: glibc 2.28, musl 1.2, the macOS minimum Rust's targets give, Windows 10.

## Scope

In scope: the crate rename and its library target; the two binding entries and the two shims; removing the `wasiverse-py` script; the CLI's behaviour of Decision 5 and `packages`; `$WASIVERSE_BASE_URL` and `--from`; the READMEs, licence copies, metadata and notices script; the musl Node packages and the loader's platform detection and messages; `docs/wasiverse/install.md`, and an install line at the top of `index.md`, `python.md`, `node.md` and `cli.md`; the checks below; the release workflow's edits of Decisions 4, 11, 13 and 14, built last and reviewed with care.

Out of scope: the library gains of specification 230; a hosted install script, Homebrew, winget, Scoop and conda; pruning old release folders from the store (a later specification); an sdist; Android packages on any registry; promoting Android out of experimental; the names' availability on npm, crates.io and PyPI, which the owner checks (choice 1).

What only a release run can show: the registry pages as rendered, the provenance read-backs, binstall against a real release, and every row of the table but Linux glibc x86-64.

## Acceptance criteria

1. `cargo package --list` for each published crate lists `README.md` and `LICENSE`; `wasiverse-py` and the other unpublished crates say `publish = false`. A check holds both and fails on a crate added without them.
2. A packed npm root and each platform package hold `README.md` and `LICENSE`; the root holds `bin/wasiverse.cjs`; each platform package holds `THIRD-PARTY-NOTICES.md`. A check reads `npm pack --dry-run --json` for the root and for a platform package assembled with the local addon.
3. The wheel holds `LICENSE` and `THIRD-PARTY-NOTICES.md` under its `.dist-info/licenses/`, a `METADATA` with the README as its description and with project URLs, and an entry point `wasiverse` and none named `wasiverse-py`. A check reads the built wheel.
4. Installed offline into an empty project from the packed tarballs, with the registry set to a dead loopback address, `npx --offline wasiverse --version` under Node and `bunx wasiverse --version` under Bun print the binary's version line, and `wasiverse download jq` then `wasiverse run jq -n '[1,2]|add'` print `3` against the loopback guest server, and `wasiverse run jq .a` with `{"a":1}` piped to it prints `1`. The check skips with its reason where Node or Bun is absent and is required in CI.
5. Installed with `uv pip install --offline` into a fresh `uv venv`, the wheel's `wasiverse` and `python -m wasiverse` do the same as criterion 4.
6. `wasiverse --help` prints the same bytes on standard output from the binary, from the Node shim and from the Python entry; each `<subcommand> --help` too. A check compares them.
7. With nothing downloaded, `wasiverse run jq` exits 3 and its message names `wasiverse download jq`; Python's `ArtifactsMissing` names the same command. Seen failing first on today's messages.
8. `wasiverse download --from <folder>` with the pinned jq files in the folder installs them with no socket opened (the loopback server's count stays 0); with one byte changed it refuses with both digests named. `$WASIVERSE_BASE_URL` set to the loopback server serves a library `download("jq")`, and an `http://` value that is not loopback is refused.
9. The Node loader's message for an unsupported platform, and for a supported one whose package is absent, is produced by one function tested over every row of the table, musl included, with `process.platform`, `process.arch` and the libc given as arguments.
10. The first fenced example of `python/README.md` and of `crates/wasiverse/README.md` runs and prints the output written beneath it.
11. Each copy of `LICENSE` equals the root's byte for byte; `THIRD-PARTY-NOTICES.md` names every crate in the binary's dependency graph for its target with a licence and the licence's text; a check generates it here for Linux x86-64 and compares the crate list with `cargo tree -e normal --target x86_64-unknown-linux-gnu`.
12. `rust-version` in each crate equals a toolchain a CI job builds the crate with.
13. The release workflow's edits, read by a check: every archive and every npm, PyPI and crates.io package it publishes is attested and verified before publishing and read back after; the expected package sets come from the package files; the binstall `pkg-url` of each target names an archive the build step makes; the musl rows build and test the Node addon in Alpine; Android builds the CLI with default features. Each assertion is seen failing on today's workflow.
14. `cargo install --path crates/wasiverse --root <tmp> --offline --locked` installs a binary named `wasiverse` that passes criterion 4's commands (slow tier, run alone here once).
15. `uv run --no-sync pytest tests_wasiverse -q`, the lint tier, `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings` and the Node and Bun tests stay green.

## The owner's choices

Each is to be asked by AskUserQuestion, the recommendation first.

1. **The names.** (a) `wasiverse` on npm, crates.io and PyPI, with the npm scope `@wasiverse` for the platform packages (recommended); (b) another name where one is taken. Their availability was not checked here: the project asks no registry. The owner checks and claims them.
2. **How npm and pip carry the command.** (a) In-process, through the library's own native file: about 1 MB more per platform (recommended); (b) the release binary inside each platform package and wheel, as esbuild and ruff do: about 7 MB more to download and 19 MB more on disk per install, and one more attested file per platform.
3. **`wasiverse-py`.** (a) Remove the console script and keep the module `wasiverse.cli` for the parity checks (recommended); (b) keep both commands.
4. **A first run of a missing program.** (a) Fail and name the download command (recommended); (b) the command downloads on first use, the libraries do not; (c) both download.
5. **Android.** (a) Experimental CLI archives on the GitHub release, built with Cranelift, until the x86-64 emulator job passes ten runs in ten (recommended); (b) also npm packages with `"os": ["android"]` and `android_26` wheels, marked experimental; (c) out.
6. **Guests for air-gapped machines.** (a) No guest in any package: `--from` and a copied store (recommended); (b) optional guest packages for internal mirrors, the Python set split to fit the registries' file limits.
7. **An sdist on PyPI.** (a) None: an unsupported platform gets pip's "no matching distribution" and the install page (recommended); (b) publish one, so pip builds Wasmtime from source where a Rust toolchain exists.
8. **More ways to install the command.** (a) Not now (recommended); (b) an `install.sh` and `install.ps1` on the release, and later Homebrew, winget and Scoop.
9. **macOS x86-64.** (a) Test it on an Intel runner, or under Rosetta 2 if none is offered (recommended); (b) keep it built and untested, and say so.

## Build order

Builders can take these in parallel where the arrows allow.

1. The crate rename, its library target, Decision 5's behaviour and `packages`, `--from` and `$WASIVERSE_BASE_URL` (one builder; first).
2. After 1: the Python entry and the wheel's pages (one builder), and the Node shim, loader and musl packages (another builder).
3. Independent of 1: the READMEs, licence copies, metadata, the notices script and `install.md` (one builder).
4. Last, after 1 to 3: the release workflow's edits and their checks, reviewed before they are built.

## Landing notes

Not landed.
