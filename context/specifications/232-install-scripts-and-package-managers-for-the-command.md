# 232: Install scripts and package managers for the command

- **Status:** drafted 2026-12-17 from the owner's answer of that day, "Scripts and package managers" (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)"), after the review before the build of 229 (`../reviews/229-wasiverse-installs-the-way-each-world-expects-spec-2026-12-17.md`) asked where more installers would go. Not built.
- **Owner:** Clay Gendron
- **Kind:** two install scripts and a generator of three package-manager manifests, under `release/install/`, with their checks under `tests_wasiverse/`, and a section of `docs/wasiverse/install.md`. They are release assets, so specification 231 attests and attaches them. No change to `crates/`, `python/` or any guest. Not structural. It changes no guest import or export, artifact set or build recipe, so it needs no review of its own before the build; 231's review reads how they are attached.
- **Depends on:** specification 229 (the command, its archives' contents) and 231's `release/archives.py` (the archive names).
- **Research it stands on:** `../research/2026-12-17-how-wasiverse-installs-everywhere.md`, sections 1 ("the bare binary") and 5 (INFERRED: how ruff, uv and Bun ship install scripts).

## Decisions

1. **`install.sh` for Linux, macOS and Termux.** A POSIX `sh` script, attached to each release, so `curl -LsSf <release>/install.sh | sh` installs that release's command. It works out the target from `uname -s` and `uname -m`; the libc from `/lib/ld-musl-*.so.1`, else `ldd --version`; Termux from `$TERMUX_VERSION` or a `$PREFIX` under `com.termux`. It maps them to a contract row by 231's names, and refuses any other with the contract's list and the `cargo install` route.
2. **It verifies before it unpacks.** It downloads the archive and the release's `SHA256SUMS`, checks the archive with `sha256sum` or `shasum -a 256`, and stops on a mismatch or a missing line, naming both digests. The script carries its own release's archive digests, written in when the release builds it, and both sources must agree. Only then does it unpack, into a temporary folder.
3. **It installs where the user can write, and never asks for root.** `$WASIVERSE_INSTALL_DIR`, else `$PREFIX/bin` in Termux, else `~/.local/bin`. It never runs `sudo` and edits no shell file. When the folder is not on `PATH`, it prints the one line that adds it.
4. **It takes a version and a mirror.** `--version <v>` installs another release, read from that release's `SHA256SUMS` alone. `--base-url <url>` or `$WASIVERSE_INSTALL_BASE_URL` names a mirror, under the command's rule: `https://`, or a loopback address. `--to <folder>` is the same as the variable. `--help` lists them.
5. **`install.ps1` for Windows.** It reads the architecture from `[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture` (x64 or Arm64), verifies the zip with `Get-FileHash` against `SHA256SUMS` and its own digests, unpacks it with `Expand-Archive` into `$env:LOCALAPPDATA\Programs\wasiverse\bin`, and needs no administrator. It adds the folder to the user's `PATH` only with `-AddToPath`; otherwise it prints the command that does. It takes `-Version`, `-BaseUrl` and `-InstallDir`.
6. **One generator writes the three manifests from a release's `SHA256SUMS`.** `release/package_manifests.py <version> <SHA256SUMS> <out>` writes:
   - a Homebrew formula, `wasiverse.rb`, with `on_macos` and `on_linux`, `on_arm` and `on_intel` blocks naming each archive and its SHA-256, `bin.install "wasiverse"`, and `test do` running `wasiverse --version`;
   - a winget manifest in three files (version, installer, default locale), `InstallerType: zip`, `NestedInstallerType: portable`, `PortableCommandAlias: wasiverse`, an installer for x64 and one for arm64 with their SHA-256;
   - a Scoop manifest, `wasiverse.json`, with `architecture` entries `64bit` and `arm64`, their `url` and `hash`, `bin: "wasiverse.exe"`, and `checkver` and `autoupdate` for the next release.
   - It fails when `SHA256SUMS` lacks an archive a manifest needs. The release attaches the generated files (231 attests them).
7. **What needs the owner is the owner's, and no workflow does it without the owner.** Creating the tap repository (`homebrew-wasiverse`) and committing the formula there; opening a pull request to winget's public repository and to Scoop's (or making a bucket of the project's own). A later specification may give a workflow a token for this, if the owner asks.
8. **The scripts are tested here, against a loopback server.** On Linux x86-64: `install.sh` installs from a made-up release served on `127.0.0.1` (a real archive of the command and its `SHA256SUMS`), and the installed `wasiverse --version` runs. The detection is one shell function that a check calls with given `uname`, libc and Termux values for every contract row and two out-of-contract ones. macOS and musl stand in through that function here, and run for real in 231's macOS and Alpine jobs. Windows: `install.ps1` runs in 231's Windows jobs; here, if `pwsh` is present, the same loopback test runs, else the check skips naming `pwsh` (it is absent on this machine, EXECUTED). Termux: the function's Termux case here, and the owner on a device.

## Intent

A user who installs tools with a script, Homebrew, winget or Scoop gets the same `wasiverse`, checked against the release's digests, without root.

## Design

```
release/install/install.sh        detect -> archive_name -> fetch archive + SHA256SUMS -> verify -> unpack -> install
release/install/install.ps1       the same for Windows
release/package_manifests.py      SHA256SUMS + version -> wasiverse.rb, winget/*.yaml, wasiverse.json
```

## Scope

In scope: Decisions 1 to 8 and the install page's section. Out: committing to the tap, winget or Scoop (the owner's); conda, Chocolatey, apt and other packagers (a later specification on request); signing (231).

## Build order

One builder, after 229's step 1 and 231's `release/archives.py`. Everything below is built and checked here with no release run, Windows excepted where `pwsh` is absent.

## Acceptance criteria

1. Against a loopback release, `install.sh --to <tmp>` installs `wasiverse` and `<tmp>/wasiverse --version` runs; no `sudo` appears in the script; it runs under `dash` and `bash`.
2. With one byte of the archive changed, or its line missing from `SHA256SUMS`, or `SHA256SUMS` and the script's own digests disagreeing, it stops before unpacking, names the digests, exits non-zero, and nothing is written to the install folder. Each case seen failing first.
3. The detection function maps each contract row (Linux glibc and musl on both architectures, macOS on both, Termux on both) to its target, and refuses `FreeBSD`, `armv7l` and `riscv64` with the contract's list.
4. `--base-url http://example.invalid` is refused; a loopback `http://` and an `https://` value are taken.
5. `install.ps1` passes criteria 1 and 2 where `pwsh` is present, else skips naming it.
6. `package_manifests.py` on a made-up release (fake archives, their real SHA-256) writes the five files equal to committed expected files; each holds every archive its platform needs with its digest; a `SHA256SUMS` missing one makes it fail.
7. The lint tier and `uv run --no-sync pytest tests_wasiverse -q` stay green.

## The owner's choices

None open. The owner chose "Scripts and package managers" on 2026-12-17; the tap and the public pull requests are the owner's to make (Decision 7).

## Landing notes

Not landed.
