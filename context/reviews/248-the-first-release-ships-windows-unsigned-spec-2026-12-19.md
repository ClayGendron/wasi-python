# Review of 248 — The first release ships Windows unsigned (before it is built)

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of the author's session; not the author
- **Reviewed:** specification 248 as drafted, uncommitted, on `wasiverse-build` at `4244d58c`; the last section of `context/decisions.md`, uncommitted; 233; `.github/workflows/wasiverse-release.yml` (the plan, sign, pack, test, attest, publish and confirm jobs); `release/signing/` (the secrets check, the Windows signer and its judge); `docs/wasiverse/install.md`; the two test files.
- **Run:** none (a review before build; no run dispatched, no `gh`, no outside service asked).
- **Box:** 25 minutes.
- **Re-ran:** `uv run --no-sync pytest tests_wasiverse/test_release_workflow.py tests_wasiverse/test_release_signing.py -q` → 78 passed, 2 skipped (no PowerShell here). Four scratch probes, below.

Labels: EXECUTED, run here; READ, read in the file cited; INFERRED, from knowledge of GitHub or Windows, not checked here.

## The gate, traced

- **Only `none` opens it.** Decision 3's `pack` condition was put through every mix of tag, `sign_windows` (`true`, `false`, empty) and the three jobs' results. On a tag it packs only with both macOS results `success` and Windows `success`, or Windows `skipped` with `sign_windows` `false` (EXECUTED, on a model of the condition in Python, not on GitHub). A lost output, which reads as empty, packs nothing unsigned.
- **A failed or cancelled sign job** packs nothing. `pack` is then skipped, and the attest job's first step refuses the lane because it needs `pack=success` (`wasiverse-release.yml:2080-2107`, READ).
- **No later job is skipped by the skip.** Only `pack` names `sign-windows` in its `needs`. All 13 jobs downstream of `pack` carry `always()` (EXECUTED, over the parsed workflow), and each `contains(needs.*.result, …)` reads direct needs only (INFERRED). None looks for `skipped`.
- **A re-run of failed jobs** keeps `plan-lane`'s output (INFERRED), so it cannot turn a signed plan into an unsigned one. See finding 3.
- **macOS.** Decision 3 leaves `pack`'s macOS terms alone. The pack step is the one place where a careless edit could loosen them. See finding 1.

## Acceptance criteria against evidence

1. `plan-lane` reads, `none` alone — testable: the step's script can run on the four values. Its wording is right where Decision 2's is not (finding 4).
2. The two conditions — testable, but not sufficient (findings 1 and 2).
3. The verify steps' conditions — testable, but Decision 5's condition is incomplete as written (finding 2).
4. `check_secrets.py` on an empty and an unknown service — holds today, for `none`, `None` and ` none` too (EXECUTED). It cannot be seen failing first, since nothing there changes.
5. The install page — testable. A search of the tracked pages, READMEs, package manifests and install scripts finds the Windows claim in `install.md` alone (EXECUTED).
6. The suite, `actionlint` and lint — testable here; `actionlint` ran in the 78.

Claims checked: an empty or unknown value fails the tag (EXECUTED); the digest check against the build row stands, as `pack` runs `sha256sum -c BUILD_SHA256SUMS` before it chooses (READ, `:1441`); the sums and attestations do not depend on signing (READ).

## Findings, most severe first

1. **Medium. No criterion holds the pack step's choice of command, where the macOS gate could be loosened** (`248:36`; `wasiverse-release.yml:1419-1425`, `:1446-1452`). The download step and the script treat macOS and Windows alike, by `matrix.signed`. Today a macOS row with no signed file exits 1 (EXECUTED). Failure: a build that falls back to `incoming/built/` when the signed file is absent, or that drops `signed` for both systems when `sign_windows` is `false`, meets every criterion and packs an unsigned macOS command if its artifact is missing. Fix, a new criterion after 2: "The pack step's own choice of command, run as a script on a tag with no signed file: both macOS rows exit 1 whatever `sign_windows` is; a Windows row exits 1 when it is `true` or empty, and takes `incoming/built/wasiverse.exe` when it is `false`, writing its summary line. The signed download's condition skips a Windows row only when `sign_windows` is `false`, and never a macOS row."
2. **Medium. Decisions 3 and 5 give conditions that, read as written, drop the terms already there** (`248:17`, `248:19`, `248:37`; `wasiverse-release.yml:1255`, `:1688`, `:2672`). Failure: with the variable unset, `sign_windows` is `true` on a dispatch too, so `verify_windows.ps1` would judge an unsigned command and every dispatch, 233's step 11 among them, would be red. The present tests hold `is_tag` and `build_runners`, so this would be caught, but criteria 2 and 3 would then state the wrong condition. Fix: in Decision 3, "`sign-windows` keeps its present condition and also needs `sign_windows` to be `true`"; in Decision 5, "keep their present conditions and also need `sign_windows` to be `true`"; in criterion 2, "compared whole, not by a part of the text", since today's check of `needs.sign-windows.result == 'success'` would still pass beside a bare `|| … == 'skipped'`.
3. **Low. The owner's step does not say when, where, or what to do after a red tag** (`248:46`). If a tag went red on an empty variable, setting `none` and re-running the failed jobs fails again: the plan still says `true` (INFERRED) and the secrets check refuses `none` (EXECUTED). A value set on the environment `signing` is not seen by `plan-lane`, which names no environment (INFERRED). Fix: "Set it on the repository, not with `--env`, before the tag is pushed. After a tag that failed without it, re-run all jobs, or delete the tag and push it again; re-running the failed jobs keeps the old answer."
4. **Low. Decision 2 says every later job reads the output and not the variable, which is not so** (`248:16`; `wasiverse-release.yml:1273`, `:1310`). `sign-windows` must still read the variable to know its service, and a test requires it. Fix: "Every later job decides by that output; `sign-windows` alone still reads the variable, for the service's name."
5. **Low. The setting outlives the first release, and nothing ties it to the page** (`248:29`). `none` applies to every later `wasiverse-v*` and `sec-runner-*` tag until it is changed. Once the page says Windows is signed, setting `none` again would ship unsigned under that page. Fix, in Scope: "The setting holds for every tag until it is changed. The change that puts the page's lines back also makes a tag refuse `none`."
6. **Low. The release page is not mentioned** (`248:11`; `wasiverse-release.yml:2314-2320`). Intent says every page a Windows user reads says the same. The release page, where a browser downloads the `.exe`, says nothing about signing. Nothing false is published. Fix: either add to Decision 7 "when `sign_windows` is `false`, the release notes say the Windows command is not signed", with `publish-github-release` reading the output, or narrow Intent to "the install page says so".
7. **Low. The checks that must change are not named** (`248:5`). Changing the judge needs its reason written. Fix, under Acceptance criteria: "Three checks change because the ruling did: `test_build_then_sign_then_pack`, `test_the_packed_and_the_published_commands_signatures_are_judged`, and `test_the_install_page_gives_a_reader_the_same_checks`, which loses its Windows line and keeps its macOS ones."
8. **Low. "Only a tag's run shows a skipped sign job followed by a pack" is not true** (`248:42`). A dispatch skips both sign jobs and packs (READ, `:1255`, `:1347`). Fix: "Only a tag's run shows a pack after a signed macOS job and a skipped Windows one."
9. **Low. The page's warning may be too mild** (`248:21`). Windows 11's Smart App Control, where it is on, can block an unsigned program it does not know, with no way to allow that one program (INFERRED). Fix, after reading Microsoft's page: "Where Smart App Control is on, Windows may block it."
10. **Low. Text left saying both are signed.** The workflow's header says "sign (macOS and Windows)" (`wasiverse-release.yml:4`), and 233's step 4 lists three values for the variable. Fix: add "Windows only when a service is named" to the header, and to 233's step 4 "or `none`, which ships Windows unsigned (248)".

## Constitution checks

- §4 constraints: none loosened. The artifact set keeps its files; the sums and attestations stand.
- §5.6: this is the pre-build review a change to the release recipe needs. The specification is not structural.
- §7 never-do list: nothing tripped. The checks that change do so by the owner's ruling (finding 7).
- Proofs of origin (AGENTS.md): no wasiverse release has shipped, so no reader loses a proof, and the owner was asked.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Fixed: criterion 3, and the check that runs the pack step's choice.
2. Fixed: Decisions 3 and 5 keep the present conditions; criterion 2 compares them whole.
3. Fixed: the owner's step says where, when, and what to do after a red tag.
4. Fixed: Decision 2 names `sign-windows` as the one other reader.
5. Fixed: Scope.
6. Fixed: Decision 8; the release notes say it.
7. Fixed: the three checks are named under Acceptance criteria.
8. Fixed: the sentence now names a signed macOS job and a skipped Windows one.
9. Fixed: Decision 7 and the page, after Microsoft's pages were read.
10. Fixed: the workflow's header and 233's step 4.

## Verdict

Build it, once the fix texts of findings 1 and 2 are in the specification: the design opens the gate for `none` alone and leaves macOS as it was, but the criteria do not yet hold the pack step to that.
