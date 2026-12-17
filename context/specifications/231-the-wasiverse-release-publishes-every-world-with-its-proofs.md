# 231: The wasiverse release publishes every world with its proofs

- **Status:** drafted 2026-12-17; the release-workflow part of specification 229 as drafted, reviewed before the build on 2026-12-17 (`../reviews/229-wasiverse-installs-the-way-each-world-expects-spec-2026-12-17.md`, findings 4, 5, 8, 9, 12 and 18); split out and revised to it and to the owner's answers of the same day (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)"). It needs its own review before it is built: it changes the release recipe and what a release publishes (constitution §5.6). That review also reads 232's Decisions 1 to 5, the install scripts a user runs as `curl … | sh`. Not built.
- **Owner:** Clay Gendron
- **Kind:** the release recipe: `.github/workflows/wasiverse-release.yml`, new scripts under `release/`, and their checks under `tests_wasiverse/`. No change to `crates/`, `python/` or any guest. Not structural.
- **Depends on:** specifications 229 (the crate `wasiverse`, the packages' contents, the contract table), 232 (the install scripts and manifests it attests and attaches), 227 (the glibc floor check) and 228 as built.
- **Research it stands on:** `../research/2026-12-17-how-wasiverse-installs-everywhere.md`, sections 4 and 9 (READ: the release matrix, its gates and publish jobs; EXECUTED by the review: the crate glob that picks the wrong file).

## Decisions

1. **One function names every archive.** `release/archives.py` gives `archive_name(version, target)`, `wasiverse-<version>-<rust-target>.tar.gz` or `.zip` for Windows targets, and the list of targets from the contract table. The build step, the attest step's subject list, the binstall check (229 Decision 4) and 232's generators all call it.
2. **The build rows are the contract's rows.** Eight hosted rows as today, plus `aarch64-linux-android` and `x86_64-linux-android` built on Linux with the pinned NDK r27c and Cranelift on. Each row builds the command, packs its archive (binary, `LICENSE`, `README.md`, `THIRD-PARTY-NOTICES.md`), builds the wheel with the binary in its scripts folder (229 Decision 3), and builds the addon and assembles its npm platform package with the binary. The two musl rows now build the addon too, with `-C target-feature=-crt-static` given to the addon's build alone; the command in the same package stays static. Android builds no wheel (229's contract).
3. **Android is linked and checked like a phone loads it.** Both Android rows link with `-C link-arg=-Wl,-z,max-page-size=16384`; a step reads every `LOAD` segment's alignment with the NDK's `llvm-readelf -l` and fails below `0x4000`.
4. **The release precompiles for Android too.** The precompile job's target list gains `aarch64-linux-android` and `x86_64-linux-android`; its command is already built with `all-arch`, which is what Wasmtime needs to compile for another triple (READ, the job). The manifest's platform keys `android-aarch64` and `android-x86_64` (already in `current_host_platform`, READ) receive their pins. Why: a first run on a phone should not compile Python. That a module precompiled this way loads on a device with `compiled == 0` is the owner's device check (Decision 7).
5. **Each row's tests run where the row can run.** As today on the hosted rows, with Bun added by `bunx --bun` wherever Node runs. musl: `docker run` of Alpine 3 on both Linux runners, not a job `container:` (an arm64 runner cannot run JavaScript actions in Alpine), running the command's, the wheel's and the addon's tests. The glibc floor: beside 227's symbol check, one `docker run` of AlmaLinux 8 runs the same tests. macOS x86-64: on GitHub's Intel macOS runner (its label to be confirmed against GitHub's list when built), no longer cross-built only. Android x86-64: on dispatch, an emulator with KVM on `ubuntu-24.04` pushes the archive's binary by `adb`, runs `wasiverse download jq --from` and `wasiverse run jq -n 1`, and loads a precompiled module with `compiled == 0`. On the Windows rows, a run piped to a reader that has exited is checked to print nothing and exit 1, as 229 Decision 6 says; the first release run's result is written into that decision.
6. **The glibc floor check and the post-publish confirmation read the binary from its archive.** The binary inside each archive is also an attestation subject, so `gh attestation verify` works on an installed `wasiverse`.
7. **A dispatch run builds every file without publishing, for the owner's device.** `workflow_dispatch` keeps building and attesting nothing for a registry; its run's artifacts hold the Android archives and npm packages. The owner installs them on a device and records the dispatch run's id and the SHA-256 of each archive and npm tarball that ran there. The record lives in the release pull request's description and in the landing notes of the specification the release lands. The tag's run compares each of its Android files with the recorded digest and prints, per file, whether they are equal, in the run's summary. A difference is written into the release's record, not a red run: a rebuild is not promised to give the same bytes. No tag waits on a mechanism: the owner pushes the tag, and the owner tests.
8. **Every published file carries every proof; the expected sets come from the package files.** Attested and verified before publishing, listed in `SHA256SUMS`, and read back after: each archive and the binary inside it, `install.sh`, `install.ps1` and the three package-manager manifests (232), each wheel (PEP 740 read back), each npm package, the musl and Android platform packages included (SLSA provenance read back), and each crate (crates.io's checksum read back). The npm set is the root's `optionalDependencies` plus the root; the crate set is `wasiverse-manifest`, `wasiverse-wasi-p1`, `wasiverse-core`, `wasiverse`, in that order, read from `cargo metadata`; the wheel set is the built rows. 232's `release/render_install_scripts.py` writes the archives' digests into `install.sh` and `install.ps1` after the archives exist and before the attest step, so the attested scripts are the published ones. No wasiverse release has run, so no earlier proof is dropped.
9. **Each crate's tarball is named exactly.** `<crate>-<version>.crate`, the version read from `cargo metadata`. A missing file stops the release. The glob `<crate>-*.crate`, which after the rename finds `wasiverse-core-…` when `wasiverse-…` is missing, goes (the review, finding 4, EXECUTED).
10. **The publish and read-back loops become scripts.** `release/npm_release.py`, `release/crates_release.py` and a wasiverse mode of `release/pypi_readback.py`, each with `publish`, `readback` and `rehearse`. `rehearse` runs against a base URL, so a test points it at a loopback server answering in npm's, crates.io's and PyPI's shapes. The workflow calls them with the derived sets.
11. **Signing for macOS and Windows: not now.** Without it, an archive a browser downloads on macOS is quarantined, and Gatekeeper refuses its binary until `xattr -d com.apple.quarantine wasiverse` is run; Windows SmartScreen warns on the `.exe` from a browser. `curl`, the install scripts, Homebrew, npm, pip and cargo set no quarantine flag (INFERRED), so they meet none of this. `install.md` says both and that the archives are attested.
12. **A wasiverse release is never GitHub's "latest".** wasi-python's releases (`v*`, `release.yml`) hold that name, so the wasiverse release is created with "latest" off (`gh release create --latest=false`). Every URL that names a wasiverse file names its `wasiverse-v<version>` tag (232 Decision 1).

## Intent

A tagged release publishes every package of every platform in the contract, each with the proofs every other carries, and nothing a check has not seen.

## Design

```
build-runners       10 rows -> archive, wheel, npm platform package, .node, .crate (linux-x86_64)
                    android rows: NDK r27c, 16 KB pages checked
precompile-cwasm    + aarch64-linux-android, x86_64-linux-android
tests               hosted; docker run alpine (musl); docker run almalinux:8 (floor); Intel mac; emulator (dispatch)
stage2-attest       subjects: archives, binaries in them, wheels, .node, npm tarballs, .crate, install.*, manifests
publish-*           release/npm_release.py, release/crates_release.py, release/pypi_readback.py (sets from package files)
```

## Scope

In scope: the workflow's build, test, attest and publish jobs for Decisions 1 to 10 and 12; the scripts; their checks. Out: signing and notarizing (Decision 11 and the owner's choice); pushing to a Homebrew tap or to winget's or Scoop's repositories (232: the owner's); arm64 Android in CI.

## Build order

Last of 229 to 232, after its own review. 1, then 10 (scripts and their tests, independent of the YAML), then the workflow's edits.

What can be built and checked here with no release run: Decisions 1, 9 and 10 and their tests; the workflow's structure as parsed YAML. What only a release run shows: every row's build and tests, the attestations, the read-backs against the real registries, the emulator, and the owner's device run.

## Acceptance criteria

1. `archive_name` gives one name per contract row; the workflow's archive step, the attest subjects, binstall's `pkg-url` (229) and 232's generators all match its output for every target. A check parses the workflow as YAML and the crate's `Cargo.toml`.
2. Each script's `rehearse` passes against a loopback server answering in its registry's shape, and fails, naming the package, on a wrong checksum, a missing provenance and a missing package. Each failure seen first.
3. The crate script picks `<crate>-<version>.crate` exactly and stops when `wasiverse-<version>.crate` is absent while `wasiverse-core-<version>.crate` is present.
4. The npm set read from the root's `optionalDependencies` holds the ten platform packages and the root; a package added to the root without a build row fails the check.
5. Parsed as YAML: every publish job `needs` the job that verifies the attestations; it calls the scripts with the derived sets; the musl tests run by `docker run`; the Android rows link with the page-size flag and run the alignment step; the precompile list holds both Android triples; the renderer runs after the archive steps and before the attest step; the release is created with "latest" off; the tag's summary compares the Android digests.
6. The alignment step fails on a binary linked here with `-z max-page-size=4096` and passes on one linked with `16384` (no NDK needed; EXECUTED by the review with `rustc` and `llvm-readelf`).
7. `uv run --no-sync pytest tests_wasiverse -q` and the lint tier stay green.

## The owner's choices

1. **Signing and notarizing.** (a) Not now: `install.md` gives the quarantine line and the attestation check (recommended while no release has run); (b) notarize the macOS binaries and sign the Windows ones, which needs the owner's Apple and code-signing accounts and certificates.

## Landing notes

Not landed.
