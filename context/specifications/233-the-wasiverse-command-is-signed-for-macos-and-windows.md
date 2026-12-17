# 233: The wasiverse command is signed for macOS and Windows

- **Status:** drafted 2026-12-17 from the owner's ruling "Sign from the first release" (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)") and the review before the build of 231 (`../reviews/231-the-wasiverse-release-publishes-every-world-with-its-proofs-spec-2026-12-17.md`, findings 1 to 3), which covers this specification; split from 231 for length. Not built.
- **Owner:** Clay Gendron
- **Kind:** the release recipe (constitution §5.6): the sign jobs of `.github/workflows/wasiverse-release.yml`, files under `release/signing/`, their checks under `tests_wasiverse/`. No change to `crates/`, `python/` or any guest. Not structural.
- **Depends on:** 231 (its build, sign and pack path, and the owner's list before the first tag).
- **Research it stands on:** Wasmtime 51.0.1's source in cargo's registry cache on this machine (READ, cited in Decision 2); the review above (INFERRED there: Apple's, Microsoft's and the CA/Browser Forum's rules, to be read against their documentation when built).

## Decisions

1. **What is signed.** The macOS `wasiverse` of both macOS rows: Developer ID Application, the hardened runtime (`codesign --options runtime`), a secure timestamp, and notarized. The Windows `wasiverse.exe` of both rows: Authenticode with an RFC 3161 timestamp. Signed once, the same bytes travel in the archive, the wheel, the npm platform package and the bare asset (231 Decision 2). Not signed: the `.node` addons and `_native`. A signed Node or Python loads them, and npm and pip set no quarantine flag or Mark of the Web on them (INFERRED); on macOS arm64 the linker's ad-hoc signature stays on them. Windows 11's Smart App Control may judge unsigned DLLs whatever their origin (INFERRED); if a device shows it, signing them is a later specification. Linux, Android and the crates are not signed.
2. **The macOS command is entitled to make the code it compiles executable.** Wasmtime 51 maps code memory without `MAP_JIT`: private anonymous read-write memory in `Mmap::new` (`wasmtime-51.0.1/src/runtime/vm/sys/unix/mmap.rs:45-55`), or a private read-write copy of a `.cwasm` in `Mmap::from_file` (`mmap.rs:86-101`); `make_executable` then turns the text read-execute by `mprotect` (`mmap.rs:139`, `:167`, `:183`), called from `CodeMemory::publish` (`src/runtime/code_memory.rs:418-459`). The crate's source names `MAP_JIT` nowhere (READ). Under the hardened runtime, `com.apple.security.cs.allow-jit` admits only `MAP_JIT` mappings, so the command needs `com.apple.security.cs.allow-unsigned-executable-memory` (INFERRED, Apple's hardened-runtime documentation), for a compile and for a precompiled load alike. It is the one key of `release/signing/wasiverse.entitlements`. Before anything is packed, each macOS row runs its signed binary on a real program, the x86-64 one on 231's Intel runner: `run jq -n 1` from nothing with `compiled == 1`, then with a precompiled module with `compiled == 0`. A red one stops the release.
3. **The sign jobs build nothing.** Each runs after the build rows, names `environment: signing`, checks out only `release/signing/`, holds `contents: read` (and `id-token: write` only if the Windows service signs in by OIDC), runs no third-party build script, downloads each unsigned binary, checks its digest against the build row's, signs, verifies, and uploads the signed binary for 231's pack job.
   - macOS: one job on an arm64 macOS runner signs both macOS binaries with Apple's `codesign` and `xcrun notarytool`, in a temporary keychain deleted at the end. Notarizing takes a zip, so the job zips the signed binary with `ditto -c -k` for submission only, runs `notarytool submit --wait`, and reads the log. No ticket can be stapled to a bare binary or a `.tar.gz`, so Gatekeeper fetches it online at the first launch of a quarantined copy, and an offline first launch of a browser download is refused (INFERRED); `install.md` says so.
   - Windows: one job on a Windows runner calls `release/signing/sign_windows.py <service>`, the one place that knows the service (Decision 4), so the workflow does not change with the owner's choice.
4. **Windows: the service that holds the key is the owner's choice.** A publicly trusted code-signing key must live in hardware since June 2023 (INFERRED, the CA/Browser Forum's baseline), so no `.pfx` sits in a secret. Neither an EV nor an OV certificate gives SmartScreen reputation at once, so the first releases may still warn (INFERRED).
   - (a) Microsoft's Trusted Signing, recommended: no stored key; the job's OIDC token signs in to Azure, and Microsoft issues short-lived certificates. The owner needs an Azure subscription, a Trusted Signing account with the identity validation Microsoft runs (open to some countries only, INFERRED), a certificate profile, a federated credential for this repository's `signing` environment, and the profile-signer role for it.
   - (b) A certificate authority's cloud HSM (DigiCert KeyLocker, SSL.com eSigner): the owner buys an OV certificate held there; its API credentials are secrets; the CA's signing tool is pinned by SHA-256.
   - (c) Azure Key Vault, HSM-backed, with a CA's certificate made inside it and AzureSignTool pinned by SHA-256: the owner needs the vault, the certificate, and a federated credential.
5. **The secrets live in one environment, deployed from `wasiverse-v*` tags only.** `signing` holds `APPLE_DEVELOPER_ID_P12` (base64), `APPLE_DEVELOPER_ID_P12_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY_P8` (base64), `APPLE_NOTARY_KEY_ID` and `APPLE_NOTARY_ISSUER_ID`, and for Windows, by the choice: (a) `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_SUBSCRIPTION_ID`, `TRUSTED_SIGNING_ENDPOINT`, `TRUSTED_SIGNING_ACCOUNT`, `TRUSTED_SIGNING_PROFILE`; (b) `WINDOWS_SIGNING_API_KEY`, `WINDOWS_SIGNING_CREDENTIAL`, `WINDOWS_SIGNING_CERTIFICATE_ID`; (c) `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_KEY_VAULT_URL`, `AZURE_KEY_VAULT_CERTIFICATE`. Only the sign jobs name the environment. On a tag, `release/signing/check_secrets.py` names every empty secret and fails: the run is red and nothing publishes, never an unsigned release. A dispatch run skips the sign jobs; its macOS and Windows files are unsigned and its summary says `unsigned: a dispatch run publishes nothing`, so the owner's Android test needs no certificate. The owner makes the environment and adds the secrets (231, "What the owner does before the first tag").
6. **The release checks every signature, and a reader can too.** After publishing, the confirmation job reads the archives' binaries: on macOS `codesign --verify --strict`, `codesign -dv --verbose=4` (Authority `Developer ID Application: …`, the team id, `flags=0x10000(runtime)`) and `spctl --assess --type execute -vv` (`source=Notarized Developer ID`); on Windows `Get-AuthenticodeSignature` (`Status: Valid`, the signer). Any other answer is red. `install.md` gives the same lines.

## Intent

The command a browser downloads on macOS or Windows opens without a warning a user must work around, and it is the same bytes every other route installs.

## Design

```
build rows -> sign-macos (arm64 runner, signing env: codesign, notarytool, signed-binary run)
           -> sign-windows (Windows runner, signing env: sign_windows.py <service>)
           -> 231's pack -> ... -> confirmation (codesign, spctl, Get-AuthenticodeSignature)
release/signing/   wasiverse.entitlements, check_secrets.py, sign_windows.py
```

## Scope

In: Decisions 1 to 6. Out: signing the `.node` addons and `_native`; signing on Linux or Android; any third-party signer for macOS (Apple's tools only).

## Build order

With 231, after the owner has chosen the Windows service. Checked here with no certificate: the entitlements file, the secrets check, `sign_windows.py` against a fake signer, and the job graph as parsed YAML. Only a tag's run shows the signatures, the notarization and the entitlement on a real run; its id goes in the landing notes.

## Acceptance criteria

1. `release/signing/wasiverse.entitlements` parses as a property list holding exactly `com.apple.security.cs.allow-unsigned-executable-memory`, true.
2. `check_secrets.py`, given a tag and one empty secret, names every empty one and exits non-zero; given a dispatch, prints the unsigned line and exits 0. Each seen failing first.
3. `sign_windows.py <service>` calls its service's command with that service's secrets alone, for each of (a), (b) and (c), against a fake signer; an unknown service fails.
4. Parsed as YAML: the sign jobs name `signing`, run no `cargo`, `maturin` or `npm`, check out only `release/signing/`, and hold `contents: read`; the macOS signed-binary run comes before pack; pack reads the signed binaries on the macOS and Windows rows; the confirmation runs Decision 6's checks.
5. `uv run --no-sync pytest tests_wasiverse -q` and the lint tier stay green.

## The owner's choices

1. **The Windows signing service.** (a) Microsoft's Trusted Signing (recommended: no stored key, nothing to buy from a CA, OIDC); (b) a CA's cloud HSM; (c) Azure Key Vault with a CA's certificate. Decision 4 says what each needs.

## Landing notes

Not landed.
