# Install wasiverse

wasiverse is one native command, `wasiverse`, and a library for Python, Node, Bun and Rust. Every route below installs the same command. Pick the one your project already uses.

## Platforms

| Platform | Release archive | Python wheel | npm package |
|---|---|---|---|
| Linux x86-64 and aarch64, glibc 2.28 or later | yes | yes | `@wasiverse/native-linux-x86_64`, `-aarch64` |
| Linux x86-64 and aarch64, musl 1.2 or later | yes | yes | `@wasiverse/native-linux-x86_64-musl`, `-aarch64-musl` |
| macOS x86-64 and aarch64 | yes | yes | `@wasiverse/native-macos-x86_64`, `-aarch64` |
| Windows x86-64 and aarch64 | yes | yes | `@wasiverse/native-windows-x86_64`, `-aarch64` |
| Android x86-64 and aarch64 | yes | no | `@wasiverse/native-android-x86_64`, `-aarch64` |

On another platform that Rust and Wasmtime support, build the command from source with `cargo install wasiverse`.

## Install script

On Linux, macOS and Android (Termux), one line installs the command from the release archive for your machine.

```sh
curl -LsSf https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0/install.sh | sh
```

On Windows, run this in PowerShell.

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0/install.ps1 | iex"
```

The script checks the archive's SHA-256 against the release's `SHA256SUMS` and against the digests written into the script. It unpacks nothing until both match. It prints the platform, the address, the digest and which check it made.

It needs no root and no administrator. It installs `wasiverse` into `~/.local/bin`, into `$PREFIX/bin` in Termux, and into `%LOCALAPPDATA%\Programs\wasiverse\bin` on Windows. It changes no shell file. When the folder is not on your path, it says how to add it. On Windows, `-AddToPath` adds it to your user path and keeps the path's other entries as they are.

Each release's script installs that release. For another version, use that release's script: change the version in the address.

| `install.sh` | `install.ps1` | What it does |
|---|---|---|
| `--to <folder>` | `-InstallDir <folder>` | Installs into another folder. `WASIVERSE_INSTALL_DIR` does the same. |
| `--version <v>` | `-Version <v>` | Installs version `<v>`, checked against that release's `SHA256SUMS` alone. |
| `--base-url <url>` | `-BaseUrl <url>` | Downloads from a mirror that holds each release's files under its tag. It must be `https://`, or `http://` on a loopback address. `WASIVERSE_INSTALL_BASE_URL` does the same. |
| `--allow-unverified-mirror` | `-AllowUnverifiedMirror` | Lets a mirror serve a version other than the script's own. Its only check is then the mirror's own `SHA256SUMS`, so it is refused without this. |
| `--print-target` | | Prints the archive's platform for this machine and stops. |

Options follow `sh -s --` in a pipe. PowerShell takes them through a script block.

```sh
curl -LsSf https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0/install.sh | sh -s -- --to ~/bin
```

```powershell
$url = "https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0/install.ps1"
& ([scriptblock]::Create((irm $url))) -Version <v>
```

To check the script before you run it, download it and verify its attestation.

```sh
curl -LsSfO https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0/install.sh
gh attestation verify install.sh --repo ClayGendron/wasiverse
sh install.sh
```

## Homebrew, winget and Scoop

Each release attaches three package manifests. Each names that release's archives and their SHA-256 digests.

- `wasiverse.rb` is a Homebrew formula for the macOS and Linux (glibc) archives. It is for a Homebrew tap.
- `ClayGendron.Wasiverse.yaml`, `ClayGendron.Wasiverse.installer.yaml` and `ClayGendron.Wasiverse.locale.en-US.yaml` are a winget manifest for the Windows archives. They are for winget's package repository.
- `wasiverse.json` is a Scoop manifest for the Windows archives.

Scoop installs from the manifest's address.

```powershell
scoop install https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0/wasiverse.json
```

## Python

```sh
pip install wasiverse
uv tool install wasiverse
pipx install wasiverse
```

The wheel puts the `wasiverse` command on your path. `python -m wasiverse` runs the same command. The library is `import wasiverse`; see [Python API](python.md).

## Node and Bun

```sh
npm install wasiverse
npx wasiverse run jq -n '[1,2]|add'
```

npm installs one platform package beside `wasiverse`, chosen by your operating system, processor and C library. It holds the native addon and the command. No install script runs.

Under Bun, run `bunx --bun wasiverse`. Without `--bun`, Bun hands the command to Node when Node is installed. The library is `import { Engine } from "wasiverse"`; see [Node and Bun API](node.md).

## Rust

```sh
cargo install wasiverse
```

This builds the command from source with Rust 1.97 or later. `cargo binstall wasiverse` downloads the release's prebuilt archive instead. binstall checks no attestation. To check one by hand, follow the release archive steps below.

As a library, add `wasiverse` to `Cargo.toml` with `default-features = false` to leave out the command.

## Release archives

Each release attaches one archive per platform, named for its version and target. Name the version in the address. The repository's latest release may be another product's.

```sh
base=https://github.com/ClayGendron/wasiverse/releases/download/wasiverse-v0.1.0
archive=wasiverse-0.1.0-x86_64-unknown-linux-gnu.tar.gz
curl -fLO "$base/$archive"
curl -fLO "$base/SHA256SUMS"
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify "$archive" --repo ClayGendron/wasiverse
tar -xzf "$archive"
```

Windows archives end in `.zip`. The command, `wasiverse`, sits at the archive's top level; put it anywhere on your path.

## Signatures

The macOS and Windows commands are signed. Every route installs the same signed bytes.

On macOS, `wasiverse` is signed with a Developer ID certificate, for the hardened runtime, and notarized by Apple. A bare command cannot carry Apple's ticket. So when a browser has downloaded it, macOS checks the notarization online the first time it opens. Offline, that first launch is refused.

```sh
codesign --verify --strict wasiverse
codesign -dvvv wasiverse
spctl --assess --type execute -vv wasiverse
```

`codesign -dvvv` shows `Authority=Developer ID Application: …`, a `TeamIdentifier` and `flags=0x10000(runtime)`. The release refuses a command whose `TeamIdentifier` is not the project's Apple team. `spctl` may answer that the code does not seem to be an app, since the command is not inside one.

On Windows, `wasiverse.exe` carries an Authenticode signature with a timestamp.

```powershell
Get-AuthenticodeSignature .\wasiverse.exe
```

It shows `Status` `Valid` and the signer. The release refuses a command signed by any name but the project's. SmartScreen may still warn about a new release until the release has a reputation.

The Linux and Android commands are not signed. `SHA256SUMS` and the attestation check them, as they check every file.

## Android

In Termux, the release archive for `aarch64-linux-android` or `x86_64-linux-android` runs as it is. To build from source instead, run `pkg install rust` and then `cargo install wasiverse`. Termux's Node installs the Android npm package with `npm install wasiverse`.

## The first run

A program's files are not part of any package. The command fetches a program the first time it runs it, checks each file against the SHA-256 the release pins, and keeps it for later runs.

```text
$ wasiverse run jq -n '[1,2]|add'
wasiverse: jq is not downloaded; fetching 2 files, 1.4 MiB from github.com
wasiverse: verified jq
3
```

The libraries never fetch during a run. In Python, call `wasiverse.download("jq")` first, or run `wasiverse download jq`.

- `wasiverse download jq python` fetches programs ahead of time. `wasiverse download` alone lists the catalogue.
- `--no-download`, or `WASIVERSE_NO_DOWNLOAD=1`, turns first-run fetching off. A missing program then exits with status 3 and says how to get it.
- `WASIVERSE_BASE_URL` names a mirror for every download. It must be `https://`, or `http://` on a loopback address.
- `WASIVERSE_ARTIFACTS` names the folder programs are kept in.

## Without a network

Copy the release's files for a program into a folder on the offline machine, then install them from there. The command reads them by name, checks every pin and opens no connection.

```sh
wasiverse download --from ./release-files jq
```

In Python, `wasiverse.download("jq", from_dir="./release-files")` does the same.
