# 233: The wasiverse command is signed for macOS and Windows

- **Status:** drafted 2026-12-17 from the owner's ruling "Sign from the first release" (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)"); split from 231 for length; reviewed before the build in two rounds with 231 (`../reviews/231-the-wasiverse-release-publishes-every-world-with-its-proofs-spec-2026-12-17.md`, findings 1 to 3 and 24 to 26) and revised to it. Not built.
- **Owner:** Clay Gendron
- **Kind:** the release recipe (constitution §5.6): the sign jobs of `.github/workflows/wasiverse-release.yml`, files under `release/signing/`, their checks under `tests_wasiverse/`; and the owner's steps before the first tag, for every part of the release. No change to `crates/`, `python/` or any guest. Not structural.
- **Depends on:** 231 (its build, sign and pack path, and its lanes).
- **Research it stands on:** Wasmtime 51.0.1's source in cargo's registry cache (READ, Decision 2); the review above. Apple's, Microsoft's, npm's and the CA/Browser Forum's rules are INFERRED, to be read against their documentation when built.

## Decisions

1. **What is signed.** The macOS `wasiverse` of both macOS rows: Developer ID Application, the hardened runtime (`codesign --options runtime`), a secure timestamp, and notarized. The Windows `wasiverse.exe` of both rows: Authenticode with an RFC 3161 timestamp. Signed once, the same bytes travel in the archive, the wheel, the npm platform package and the bare asset (231 Decision 2). Not signed: the `.node` addons and `_native`. A signed Node or Python loads them, and npm and pip set no quarantine flag or Mark of the Web on them (INFERRED); on macOS arm64 the linker's ad-hoc signature stays on them. Windows 11's Smart App Control may judge unsigned DLLs (INFERRED); if a device shows it, signing them is a later specification. Linux, Android and the crates are not signed.
2. **The macOS command is entitled to make the code it compiles executable.** Wasmtime 51 maps code memory without `MAP_JIT`: private anonymous read-write memory in `Mmap::new` (`wasmtime-51.0.1/src/runtime/vm/sys/unix/mmap.rs:45-55`), or a private read-write copy of a `.cwasm` in `Mmap::from_file` (`mmap.rs:86-101`); `make_executable` then turns the text read-execute by `mprotect` (`mmap.rs:139`, `:167`, `:183`), called from `CodeMemory::publish` (`src/runtime/code_memory.rs:418-459`). The crate names `MAP_JIT` nowhere (READ). Under the hardened runtime, `com.apple.security.cs.allow-jit` admits only `MAP_JIT` mappings, so the command needs `com.apple.security.cs.allow-unsigned-executable-memory` (INFERRED, Apple's documentation), for a compile and a precompiled load alike. It is the one key of `release/signing/wasiverse.entitlements`. Before anything is packed, each macOS row runs its signed binary: `run jq -n 1` from nothing with `compiled == 1`, then precompiled with `compiled == 0`. The x86-64 run, on 231's Intel runner, needs no secret and does not name `signing`. A red one stops the release.
3. **The sign jobs build nothing.** Each runs after the build rows, names `environment: signing`, checks out only `release/signing/`, holds `contents: read` (and `id-token: write` only if the Windows service signs in by OIDC), runs no third-party build script, downloads each unsigned binary, checks its digest against the build row's, signs, verifies, and uploads the signed binary. On a tag, 231's pack job needs each sign job's result to be `success`, not merely not `failure`, so a skipped sign job packs nothing; on a dispatch, pack takes the unsigned binaries.
   - macOS: one job on an arm64 macOS runner signs both binaries with Apple's `codesign` and `xcrun notarytool`, in a temporary keychain deleted at the end. Notarizing takes a zip, so the job zips the signed binary with `ditto -c -k` for submission only, runs `notarytool submit --wait`, and keeps `notarytool log`'s output as a run artifact. No ticket can be stapled to a bare binary or a `.tar.gz`, so Gatekeeper fetches it online at the first launch of a quarantined copy, and an offline first launch of a browser download is refused (INFERRED); `install.md` says so.
   - Windows: one job on a Windows runner calls `release/signing/sign_windows.py <service>`, the one place that knows the service (Decision 4), so the workflow does not change with the owner's choice.
4. **Windows: the service that holds the key is the owner's choice.** A publicly trusted code-signing key must live in hardware since June 2023 (INFERRED, the CA/Browser Forum's baseline), so no `.pfx` sits in a secret. Neither an EV nor an OV certificate gives SmartScreen reputation at once, so the first releases may still warn (INFERRED).
   - (a) Microsoft's Trusted Signing, recommended: no stored key; the job's OIDC token signs in to Azure, and Microsoft issues short-lived certificates. The owner needs an Azure subscription, a Trusted Signing account with Microsoft's identity validation (open to some countries only, INFERRED), a certificate profile, a federated credential whose subject is `repo:ClayGendron/wasiverse:environment:signing`, and the profile-signer role for it.
   - (b) A certificate authority's cloud HSM (DigiCert KeyLocker, SSL.com eSigner): the owner buys an OV certificate held there; its API credentials are secrets; the CA's signing tool is pinned by SHA-256.
   - (c) Azure Key Vault, HSM-backed, with a CA's certificate made inside it and AzureSignTool pinned by SHA-256: the owner needs the vault, the certificate, and a federated credential as in (a).
5. **The secrets live in one environment, deployed from publishing tags only.** `signing` deploys from `wasiverse-v*` and `sec-runner-*` tags (231 Decision 12). It holds `APPLE_DEVELOPER_ID_P12` (base64), `APPLE_DEVELOPER_ID_P12_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY_P8` (base64), `APPLE_NOTARY_KEY_ID` and `APPLE_NOTARY_ISSUER_ID`, and for Windows, by the choice: (a) `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_SUBSCRIPTION_ID`, `TRUSTED_SIGNING_ENDPOINT`, `TRUSTED_SIGNING_ACCOUNT`, `TRUSTED_SIGNING_PROFILE`; (b) `WINDOWS_SIGNING_API_KEY`, `WINDOWS_SIGNING_CREDENTIAL`, `WINDOWS_SIGNING_CERTIFICATE_ID`; (c) `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_KEY_VAULT_URL`, `AZURE_KEY_VAULT_CERTIFICATE`. Only the sign jobs name the environment. On such a tag, `release/signing/check_secrets.py` names every empty secret and fails: the run is red and nothing publishes, never an unsigned release. A dispatch run skips the sign jobs, and its summary says `unsigned: a dispatch run publishes nothing`, so the owner's Android test needs no certificate.
6. **The release checks every signature, and a reader can too.** After publishing, the confirmation job reads the archives' binaries. macOS: `codesign --verify --strict` and `codesign -dvvv` (Authority `Developer ID Application: …`, the team id, `flags=0x10000(runtime)`) are judged; notarization is judged by the binary's `CDHash` equalling one in the `ticketContents` of the notary log the sign job kept. `spctl --assess --type execute -vv` is printed, not judged: on a bare binary it may answer that the code "does not seem to be an app" (INFERRED); the first tag's answer goes in the landing notes. Windows: `Get-AuthenticodeSignature` (`Status: Valid`, the signer). Any judged answer other than these is red. `install.md` gives the same lines.

## What the owner does before the first tag

These are the owner's, run in this order, top to bottom; no workflow and no agent runs one (`AGENTS.md`: permission grants and accounts are the owner's). Each `gh` line is run with the `!` prefix. Each step says what it grants; none grants more than the release needs, except the npm token, said at step 7.

0. **The repository's name.** The owner renames this repository to `ClayGendron/wasiverse` (on GitHub: Settings, General, Repository name), by their choice of 2026-12-17 (`../decisions.md`, the section on the README and the repository's new name); every later step names it so. No wasi-python `v*` tag is pushed from `main` between the rename and the merge of `wasiverse-build`, since `main`'s documentation workflow would publish wasi-python's site at the new address. Grants nothing: GitHub redirects the old name's addresses to the new one.
1. **Accounts and keys, off GitHub.** Apple: a Developer ID Application certificate exported as `cert.p12` with a password, and an App Store Connect API key, `AuthKey_<id>.p8`, with its key id and issuer id (https://developer.apple.com/account, https://appstoreconnect.apple.com/access/integrations/api). Windows: the service chosen at Decision 4; for (a) or (c), the federated credential with the subject Decision 4 names. Grants nothing on GitHub.
2. **Make the environments that have no tag rules yet.** For each of `npm`, `crates` and `signing`: `gh api -X PUT repos/ClayGendron/wasiverse/environments/<env> -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'`. If `npm` or `crates` exists, read it first (`gh api repos/ClayGendron/wasiverse/environments/<env>`) and send its reviewers in the same `PUT`, which may clear what it omits (INFERRED). Grants nothing: with custom rules and none listed, no ref deploys (INFERRED). `release` and `pypi` already take custom rules (`v*`, `../decisions.md`).
3. **Tag rules, one per lane and environment it deploys through.** `wasiverse-v*` and `sec-runner-*` on `release`, `pypi`, `npm`, `crates` and `signing`; `sec-guest-*` on `release` only. Each pair: `gh api -X POST repos/ClayGendron/wasiverse/environments/<env>/deployment-branch-policies -f name='<pattern>' -f type=tag` (eleven lines). Grants: a tag of that pattern may deploy through that environment, no other ref.
4. **Signing secrets.** `base64 < cert.p12 | tr -d '\n' | gh secret set APPLE_DEVELOPER_ID_P12 --env signing`; `base64 < AuthKey_<id>.p8 | tr -d '\n' | gh secret set APPLE_NOTARY_KEY_P8 --env signing`; `gh secret set <NAME> --env signing` (it prompts) for `APPLE_DEVELOPER_ID_P12_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER_ID` and the chosen Windows option's names (Decision 5). Then `gh variable set WASIVERSE_WINDOWS_SIGNING_SERVICE --body <trusted-signing|ca-cloud-hsm|azure-key-vault>`. Grants: the sign jobs, on those two tag patterns, may read them.
5. **PyPI.** A pending trusted publisher at https://pypi.org/manage/account/publishing/: project `wasiverse`, owner `ClayGendron`, repository `wasiverse`, workflow `wasiverse-release.yml`, environment `pypi`. Grants: that workflow, in that environment, may create and upload to `wasiverse` alone; no stored token.
6. **npm organization.** Create `wasiverse` at https://www.npmjs.com/org/create, which claims the scope `@wasiverse`. Grants nothing to the workflow.
7. **npm token, just before the tag.** A granular access token (https://www.npmjs.com/settings/<user>/tokens) with read and write on all packages and on the `wasiverse` organization, expiring in 7 days: it must create the unscoped root `wasiverse` and every `@wasiverse/*` package, and a granular token can name only packages that exist (INFERRED, npm's rules as changed in 2025). Then `gh secret set NPM_TOKEN --env npm`. Grants: publishing any package of the owner's account for 7 days, through `npm` on those tags only; the one grant wider than the release needs, kept short, and replaced by trusted publishing once each name exists (231 Scope). Tick "bypass 2FA" if npm requires it for CI, and revoke the token once the first publish reads back.
8. **crates.io token.** At https://crates.io/settings/tokens/new: scopes `publish-new` and `publish-update`, crate scope `wasiverse*`, expiring in 30 days; then `gh secret set CARGO_REGISTRY_TOKEN --env crates`. Grants: publishing the crates named `wasiverse*` and no other, until it expires.
9. **The Homebrew tap.** `gh repo create ClayGendron/homebrew-wasiverse --public` (232 Decision 7). Grants nothing to the workflow.
10. **Read back.** For each environment, `gh api repos/ClayGendron/wasiverse/environments/<env>/deployment-branch-policies` and `gh secret list --env <env>`; the ids go in the landing notes.
11. **Turn publishing on, last.** `gh variable set ENABLE_WASIVERSE_PUBLISH --body true`. Grants: a tag's run may publish; until it is set, a tag builds, attests and skips every publish job.
12. **Tag a commit on `main`.** A publishing tag must be an ancestor of `main`, or the plan job refuses it: `git tag wasiverse-v<version> <commit on main>`, then `git push origin wasiverse-v<version>`.

## Intent

The command a browser downloads on macOS or Windows opens without a warning a user must work around, and it is the same bytes every other route installs.

## Design

```
build -> sign-macos (arm64, signing: codesign, notarytool, log kept) -> signed runs -> pack
      -> sign-windows (signing: sign_windows.py <service>) -> pack -> ... -> confirmation
```

## Scope

In: Decisions 1 to 6 and the owner's steps. Out: signing the `.node` addons and `_native`; signing on Linux or Android; a third-party signer for macOS.

## Build order

With 231, after the owner has chosen the Windows service. Checked here with no certificate: criteria 1 to 4. Only a tag's run shows the signatures, the notarization and the entitlement on a real run; its id goes in the landing notes.

## Acceptance criteria

1. `release/signing/wasiverse.entitlements` parses as a property list holding exactly `com.apple.security.cs.allow-unsigned-executable-memory`, true.
2. `check_secrets.py`, given a tag and one empty secret, names every empty one and exits non-zero; given a dispatch, prints the unsigned line and exits 0. The `CDHash` check passes on a made-up log holding the hash and fails on one that does not. Each seen failing first.
3. `sign_windows.py <service>` calls its service's command with that service's secrets alone, for each of (a), (b) and (c), against a fake signer; an unknown service fails.
4. Parsed as YAML: the sign jobs name `signing`, run no `cargo`, `maturin` or `npm`, check out only `release/signing/`, and hold `contents: read`; the x86-64 signed-binary run names no environment; on a tag, pack needs each sign job's result `success`; the confirmation judges Decision 6's checks and prints `spctl`.
5. `uv run --no-sync pytest tests_wasiverse -q` and the lint tier stay green.

## The owner's choices

1. **The Windows signing service.** (a) Microsoft's Trusted Signing (recommended: no stored key, nothing bought from a CA, OIDC); (b) a CA's cloud HSM; (c) Azure Key Vault with a CA's certificate. Decision 4 says what each needs.

## Landing notes

Not landed.
