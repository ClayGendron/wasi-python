# 233: The wasiverse command is signed for macOS and Windows

- **Status:** drafted 2026-12-17 from the owner's ruling "Sign from the first release" (`../decisions.md`, "How wasiverse installs, and where (2026-12-17)"); reviewed before the build in two rounds with 231 (`../reviews/231-the-wasiverse-release-publishes-every-world-with-its-proofs-spec-2026-12-17.md`, findings 1 to 3 and 24 to 26). Built 2026-12-17.
- **Owner:** Clay Gendron
- **Kind:** the release recipe (constitution §5.6): the sign jobs of `.github/workflows/wasiverse-release.yml`, files under `release/signing/`, their checks under `tests_wasiverse/`; and the owner's steps before the first tag. No change to `crates/`, `python/` or any guest. Not structural.
- **Depends on:** 231 (its build, sign and pack path, and its lanes).
- **Research it stands on:** Wasmtime 51.0.1's source in cargo's registry cache (READ, Decision 2); the review above. Vendors' rules are INFERRED.

## Decisions

1. **What is signed.** The macOS `wasiverse` of both macOS rows: Developer ID Application, the hardened runtime (`codesign --options runtime`), a secure timestamp, and notarized. The Windows `wasiverse.exe` of both rows: Authenticode with an RFC 3161 timestamp. Signed once, the same bytes travel in the archive, the wheel, the npm platform package and the bare asset (231 Decision 2). Not signed: the `.node` addons and `_native`, loaded by a signed Node or Python and left unquarantined by npm and pip (INFERRED). Linux, Android and the crates are not signed.
2. **The macOS command is entitled to make the code it compiles executable.** Wasmtime 51 maps code read-write without `MAP_JIT` (`Mmap::new` and `Mmap::from_file`, `wasmtime-51.0.1/src/runtime/vm/sys/unix/mmap.rs:45-101`) and makes it executable by `mprotect` (`mmap.rs:139-183`, from `CodeMemory::publish`); the crate names `MAP_JIT` nowhere (READ). Under the hardened runtime, `com.apple.security.cs.allow-jit` admits only `MAP_JIT` mappings, so the command needs `com.apple.security.cs.allow-unsigned-executable-memory` (INFERRED). It is the one key of `release/signing/wasiverse.entitlements`. Before anything is packed, each macOS row runs its signed binary: `run jq -n 1` from nothing, then precompiled, judged from its `--json` counters; it needs no secret and does not name `signing`. A red one stops the release. A dispatch rehearses this on ad-hoc signatures: a control without the entitlement, then the entitled command, which must pass. That an ad-hoc signature enforces the hardened runtime is INFERRED; if the control runs clean, the summary says the rehearsal shows nothing.
3. **The sign jobs build nothing.** Each names `environment: signing`, checks out only `release/signing/`, holds `contents: read` (and `id-token: write` for Windows OIDC), checks each unsigned binary's digest against its build row's, signs, verifies and uploads. On a tag, pack needs each sign job's result `success`, so a skipped one packs nothing; a dispatch packs the unsigned binaries.
   - macOS: one job on an arm64 macOS runner signs both binaries with Apple's `codesign` and `xcrun notarytool`, in a temporary keychain deleted at the end. It submits a `ditto -c -k` zip with `notarytool submit --wait` and keeps `notarytool log`'s output as a run artifact, a refused submission's too. No ticket can be stapled to a bare binary, so a quarantined copy's first launch checks online, and offline is refused (INFERRED); `install.md` says so.
   - Windows: one job on a Windows runner calls `release/signing/sign_windows.py <service>`, the one place that knows the service.
4. **Windows: the service that holds the key is the owner's choice.** A publicly trusted code-signing key must live in hardware since June 2023 (INFERRED), so no `.pfx` sits in a secret. Neither an EV nor an OV certificate gives SmartScreen reputation at once, so the first releases may still warn (INFERRED).
   - (a) Microsoft's Trusted Signing, recommended: no stored key, an OIDC sign-in, short-lived certificates. The owner needs an Azure subscription, a Trusted Signing account with Microsoft's identity validation (open to some countries only, INFERRED), a certificate profile, a federated credential whose subject is `repo:ClayGendron/wasiverse:environment:signing`, and the profile-signer role for it.
   - (b) A certificate authority's cloud HSM (DigiCert KeyLocker, SSL.com eSigner): an OV certificate held there. Refused in one line until a reviewed change pins the CA's tool and writes its command line.
   - (c) Azure Key Vault, HSM-backed, with a CA's certificate made inside it and AzureSignTool pinned by SHA-256: the owner needs the vault, the certificate, and a federated credential as in (a).
5. **The secrets live in one environment, deployed from publishing tags only.** `signing` deploys from `wasiverse-v*` and `sec-runner-*` tags (231 Decision 12). It holds `APPLE_DEVELOPER_ID_P12` (base64), `APPLE_DEVELOPER_ID_P12_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY_P8` (base64), `APPLE_NOTARY_KEY_ID` and `APPLE_NOTARY_ISSUER_ID`, and for Windows, by the choice: (a) `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `TRUSTED_SIGNING_ENDPOINT`, `TRUSTED_SIGNING_ACCOUNT`, `TRUSTED_SIGNING_PROFILE`; (b) `WINDOWS_SIGNING_API_KEY`, `WINDOWS_SIGNING_CREDENTIAL`, `WINDOWS_SIGNING_CERTIFICATE_ID`; (c) `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_KEY_VAULT_URL`, `AZURE_KEY_VAULT_CERTIFICATE` (amended in the build: `AZURE_SUBSCRIPTION_ID` dropped, as nothing reads it). Two public repository variables name the signer: `WASIVERSE_APPLE_TEAM_ID` and `WASIVERSE_WINDOWS_SIGNER`, the certificate's common name. Only the sign jobs name the environment. On such a tag, `release/signing/check_secrets.py` names every empty secret or variable, and a team variable that differs from `APPLE_TEAM_ID`, and fails: the run is red and nothing publishes, never an unsigned release. A dispatch run skips the sign jobs, and its summary says `unsigned: a dispatch run publishes nothing`.
6. **The release checks every signature, and a reader can too.** The tests and, after publishing, the confirmation job read the archives' binaries. macOS: `codesign --verify --strict` and `codesign -dvvv` (Authority `Developer ID Application: …`, the team id equal to `WASIVERSE_APPLE_TEAM_ID`, `flags=0x10000(runtime)`) are judged; notarization is judged by the binary's `CDHash` equalling one in the `ticketContents` of the notary log the sign job kept. `spctl --assess --type execute -vv` is printed, not judged: on a bare binary it may answer that the code "does not seem to be an app" (INFERRED); the first tag's answer goes in the landing notes. Windows: `Get-AuthenticodeSignature` (`Status: Valid`, a timestamp, the signer's simple name equal to `WASIVERSE_WINDOWS_SIGNER`). Any judged answer other than these is red. `install.md` gives the same lines.

## What the owner does before the first tag

The owner runs these in order; no workflow or agent runs one. Each `gh` line takes the `!` prefix. Each step says what it grants; only the npm token (step 7) grants more than the release needs.

0. **The repository's name.** The owner renames this repository to `ClayGendron/wasiverse` (on GitHub: Settings, General, Repository name), by their choice of 2026-12-17 (`../decisions.md`, the section on the README and the repository's new name); every later step names it so. No wasi-python `v*` tag is pushed from `main` between the rename and the merge of `wasiverse-build`, since `main`'s documentation workflow would publish wasi-python's site at the new address. Grants nothing: GitHub redirects the old name's addresses to the new one.
1. **Accounts and keys, off GitHub.** Apple: a Developer ID Application certificate exported as `cert.p12` with a password, and an App Store Connect API key, `AuthKey_<id>.p8`, with its key id and issuer id (https://developer.apple.com/account, https://appstoreconnect.apple.com/access/integrations/api). Windows: the service chosen at Decision 4; for (a) or (c), the federated credential with the subject Decision 4 names; for (c), its Key Vault roles to read the certificate and sign with the key (INFERRED: Key Vault Certificate User and Crypto User). For (b) or (c), a reviewed pull request pins the tool (for (b), writes its command line) before the tag. Grants nothing on GitHub.
2. **Make the environments that have no tag rules yet.** For each of `npm`, `crates` and `signing`: `gh api -X PUT repos/ClayGendron/wasiverse/environments/<env> -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'`. If one exists, read it first and send its reviewers in the same `PUT`, which may clear what it omits (INFERRED). Grants nothing: with custom rules and none listed, no ref deploys (INFERRED). `release` and `pypi` already take custom rules (`v*`, `../decisions.md`).
3. **Tag rules, one per lane and environment it deploys through.** `wasiverse-v*` and `sec-runner-*` on `release`, `pypi`, `npm`, `crates` and `signing`; `sec-guest-*` on `release` only. Each pair: `gh api -X POST repos/ClayGendron/wasiverse/environments/<env>/deployment-branch-policies -f name='<pattern>' -f type=tag` (eleven lines). Grants: a tag of that pattern may deploy through that environment, no other ref.
4. **Signing secrets.** `base64 < cert.p12 | tr -d '\n' | gh secret set APPLE_DEVELOPER_ID_P12 --env signing`; `base64 < AuthKey_<id>.p8 | tr -d '\n' | gh secret set APPLE_NOTARY_KEY_P8 --env signing`; `gh secret set <NAME> --env signing` (it prompts) for `APPLE_DEVELOPER_ID_P12_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER_ID` and the chosen Windows option's names (Decision 5). Then `gh variable set <NAME> --body <value>` for `WASIVERSE_WINDOWS_SIGNING_SERVICE` (`trusted-signing`, `ca-cloud-hsm` or `azure-key-vault`), `WASIVERSE_APPLE_TEAM_ID` and `WASIVERSE_WINDOWS_SIGNER`. Grants: the sign jobs, on those two tag patterns, may read them.
5. **PyPI.** A pending trusted publisher at https://pypi.org/manage/account/publishing/: project `wasiverse`, owner `ClayGendron`, repository `wasiverse`, workflow `wasiverse-release.yml`, environment `pypi`. Grants: uploads to `wasiverse` alone, from that workflow and environment; no stored token.
6. **npm organization.** Create `wasiverse` at https://www.npmjs.com/org/create, which claims the scope `@wasiverse`. Grants nothing to the workflow.
7. **npm token, just before the tag.** A granular access token (https://www.npmjs.com/settings/<user>/tokens), read and write on all packages and the `wasiverse` organization, expiring in 7 days: a granular token can name only packages that exist (INFERRED). Then `gh secret set NPM_TOKEN --env npm`. Grants: publishing any of the owner's packages for 7 days, through `npm` on those tags only; wider than the release needs, so kept short and replaced by trusted publishing (231 Scope). Revoke it once the first publish reads back; tick "bypass 2FA" if npm requires it.
8. **crates.io token.** At https://crates.io/settings/tokens/new: scopes `publish-new` and `publish-update`, crate scope `wasiverse*`, expiring in 30 days; then `gh secret set CARGO_REGISTRY_TOKEN --env crates`. Grants: publishing the crates named `wasiverse*` and no other, until it expires.
9. **The Homebrew tap.** `gh repo create ClayGendron/homebrew-wasiverse --public` (232 Decision 7). Grants nothing to the workflow.
10. **Read back.** For each environment, `gh api repos/ClayGendron/wasiverse/environments/<env>/deployment-branch-policies` and `gh secret list --env <env>`; the ids go in the landing notes.
11. **Run the release workflow once by dispatch**, full lane (231's landing notes). It signs nothing and publishes nothing.
12. **Rehearse with a tag, publishing still off.** Push `wasiverse-v<version>` on a commit of `main` while `ENABLE_WASIVERSE_PUBLISH` is unset. The sign jobs sign and notarize with the real certificates, the signed runs and tests judge them, and the attest steps run, asking only for a tag; `publish-github-release`, every registry job, `post-publish-assets` and `post-publish-confirm` are skipped (READ). Left behind: the tag, and its attestations, which are public. Next: step 13, then re-run that run (that a re-run reads the new value is INFERRED) or delete the tag and push it again.
13. **Turn publishing on, last.** `gh variable set ENABLE_WASIVERSE_PUBLISH --body true`. Grants: a tag's run may publish.
14. **Tag a commit on `main`.** A publishing tag must be an ancestor of `main`, or the plan job refuses it: `git tag wasiverse-v<version> <commit on main>`, then `git push origin wasiverse-v<version>`.

## Intent

The command a browser downloads on macOS or Windows opens without a warning a user must work around, and it is the same bytes every other route installs.

## Design

Build, then the two sign jobs, then the signed macOS runs, then pack (Decision 3).

## Scope

In: Decisions 1 to 6 and the owner's steps. Out: signing the `.node` addons and `_native`; signing on Linux or Android; a third-party signer for macOS.

## Build order

Checked here with no certificate: criteria 1 to 4. Only a tag's run shows the signatures, the notarization and the entitlement; its id goes in the landing notes.

## Acceptance criteria

1. `release/signing/wasiverse.entitlements` parses as a property list holding exactly `com.apple.security.cs.allow-unsigned-executable-memory`, true.
2. `check_secrets.py`, given a tag and one empty secret, names every empty one and exits non-zero; given a dispatch, prints the unsigned line and exits 0. The `CDHash` check passes on a made-up log holding the hash and fails on one that does not. Each seen failing first.
3. `sign_windows.py <service>` calls its service's command with that service's secrets alone, for (a) and (c), against a fake signer; (b) refuses, runs nothing and downloads nothing; an unknown service fails.
4. Parsed as YAML: the sign jobs name `signing`, run no `cargo`, `maturin` or `npm`, check out only `release/signing/`, and hold `contents: read`; the signed runs name no environment, and a dispatch rehearses them on an ad-hoc signature; on a tag, pack needs each sign job's result `success`; the confirmation judges Decision 6's checks and prints `spctl`.
5. `uv run --no-sync pytest tests_wasiverse -q` and the lint tier stay green.

## The owner's choices

1. **The Windows signing service:** (a), (b) or (c) of Decision 4; (a) recommended.

## Landing notes

Built, in review. Open after the build:

- The install page gains the team id and the signer's name with the first tag's record.
- Publishing the notary logs as release assets is a later change.
- The first use of (c) is read for AzureSignTool's token on its command line.
