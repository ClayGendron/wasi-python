# 248: The first release ships Windows unsigned

- **Status:** drafted 2026-12-19 from the owner's choice of that day; reviewed before the build the same day, "Build it" once two Mediums were settled (`../reviews/248-the-first-release-ships-windows-unsigned-spec-2026-12-19.md`), and its ten findings are in the text below. Built the same day (landing notes below).
- **Owner:** Clay Gendron
- **Kind:** the release recipe (constitution §5.6): `.github/workflows/wasiverse-release.yml`, its checks under `tests_wasiverse/`, and `docs/wasiverse/install.md`. No change to `crates/`, `python/` or any guest. Not structural.
- **Depends on:** 233 (the sign jobs), whose Decisions 1, 3, 5 and 6 it amends for Windows alone.
- **Research it stands on:** `../decisions.md`, "The first release signs for macOS and ships Windows unsigned (2026-12-19)"; the workflow as it stands at `4244d58c` (READ).

## Intent

The owner is not signing for Windows yet. Today a tag without Windows signing publishes nothing. After this change the owner can say, in one named setting, that Windows ships unsigned; the install page and the release notes say the same; and nothing about macOS is loosened.

## Decisions

1. **Unsigned is said, never assumed.** The repository variable `WASIVERSE_WINDOWS_SIGNING_SERVICE` takes one new value, `none`. An empty or unknown value still fails the tag, as 233 built it. No signing service is removed.
2. **The choice is read once.** The job `plan-lane` reads the variable and gives the output `sign_windows`: `false` when the value is exactly `none`, `true` for anything else, the empty value included. Every later job decides by that output, so one run cannot hold two answers; `sign-windows` alone still reads the variable, for the service's name.
3. **The sign job is skipped, and pack accepts only that skip.** `sign-windows` keeps its present condition and also needs `sign_windows` to be `true`. On a tag, `pack` needs `sign-windows` to be `success`, or to be `skipped` with `sign_windows` `false`. A failed or cancelled sign job packs nothing in either case. `sign-macos` and `run-signed-macos` must be `success`, as now.
4. **An unsigned Windows row packs the built command.** Its digest is checked against its build row's sums, as now, and the run's summary page names the platform and says it ships unsigned. A macOS row never falls back to the built command on a tag.
5. **No signature is judged where none was made.** The two steps that run `verify_windows.ps1` on the packed and the published command keep their present conditions and also need `sign_windows` to be `true`. The macOS steps do not change.
6. **The other proofs do not change.** The Windows files stay in `SHA256SUMS`, and each keeps its GitHub attestation; the npm package and the wheel keep their provenance.
7. **The install page says what is true.** "Signatures" says the macOS command is signed and the Windows command is not, that SmartScreen may warn when a browser downloaded it, that Windows 11 may block it where Smart App Control is on, and that `SHA256SUMS` and the attestation check it. The `Get-AuthenticodeSignature` lines go. Microsoft's support page says one program cannot be allowed past Smart App Control (READ 2026-12-19, https://support.microsoft.com/en-us/windows/smart-app-control-frequently-asked-questions-285ea03d-fa88-4d56-882e-6698afdb7003).
8. **The release notes say it too.** When a tag built the commands and `sign_windows` is `false`, the GitHub release's notes say the Windows command is not signed.

## Design

One answer, read once in `plan-lane`, and three places that read it: the sign job's condition, `pack`'s condition and its choice of command, and the two verify steps' conditions (Decisions 2 to 5). `release/signing/` does not change.

## Scope

In: Decisions 1 to 8. Out: choosing a Windows signing service; signing a release already published. Signing for Windows later is the variable set to a service, that service's secrets, and a reviewed change that puts the page's lines back. The setting holds for every tag until it is changed, `sec-runner-*` tags among them. The change that puts the page's lines back also makes a tag refuse `none`.

## Acceptance criteria

Each check is seen failing first.

1. Parsed as YAML: only `plan-lane` and `sign-windows` read the variable; `sign_windows` is `false` for `none` alone, shown by running the step's own script on `none`, an empty value, `trusted-signing` and `None`.
2. Parsed as YAML: the conditions of `sign-windows` and `pack` are Decision 3's, compared whole and not by a part of the text.
3. The pack step's own choice of command, run as a script on a tag with no signed file: both macOS rows exit 1 whatever `sign_windows` is; a Windows row exits 1 when it is `true` or empty, and takes `incoming/built/wasiverse.exe` when it is `false`, writing its summary line. The signed download's condition skips a Windows row only when `sign_windows` is `false`, and never a macOS row.
4. Parsed as YAML: the two Windows verify steps carry Decision 5's condition, and the two macOS judge steps carry the condition they had.
5. `check_secrets.py --platform windows` still fails on an empty and on an unknown service, `none` among them. It holds before the build, as nothing there changes.
6. The install page says the Windows command is not signed, and no page under `docs/wasiverse/` or README says it is. The release notes' script writes its line for `false` alone.
7. `uv run --no-sync pytest tests_wasiverse/test_release_workflow.py tests_wasiverse/test_release_signing.py -q`, `actionlint` on the workflow and the lint tier are green.

Three checks change because the ruling did: `test_build_then_sign_then_pack`, `test_the_packed_and_the_published_commands_signatures_are_judged`, and `test_the_install_page_gives_a_reader_the_same_checks`, which loses its Windows line and keeps its macOS ones.

Only a tag's run shows a pack after a signed macOS job and a skipped Windows one; its id goes in the landing notes.

## What the owner does

`gh variable set WASIVERSE_WINDOWS_SIGNING_SERVICE --body none`. It grants nothing. Set it on the repository, not with `--env`, before the tag is pushed. After a tag that failed without it, re-run all jobs, or delete the tag and push it again; re-running the failed jobs keeps the old answer. `WASIVERSE_WINDOWS_SIGNER` and the Azure secrets of 233's step 4 are not needed until Windows is signed.

## Landing notes

Built 2026-12-19 by an agent (Claude Opus 5.5), the author's session; reviewed as built the same day (`../reviews/248-the-first-release-ships-windows-unsigned-build-2026-12-19.md`).

- **The number:** written and reviewed as 246; made 248 before it was pushed, because another session's specification reached the branch as 246 first.
- **Seen failing first:** six checks, the two changed workflow checks and four new ones; then `test_release_workflow.py` and `test_release_signing.py` give 82 passed, 2 skipped (no PowerShell here), `actionlint` and `shellcheck` among them (EXECUTED).
- **The Apple side, on the owner's machine:** `sign_macos.sh` signed a copy of the debug command with the owner's Developer ID certificate in a temporary keychain, and the signature passed the signature half of the release's judge (`check_signature.py codesign`, team `W7D32F6GGX`); Apple accepted the notary key for a read. Nothing has been notarized (EXECUTED).
