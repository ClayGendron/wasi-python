# Review of 233 — The wasiverse command is signed for macOS and Windows

- **Date:** 2026-12-17
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `bd363e7..e327f7b` on `spec/233-signing` (five commits, 14 files), with the specification, `AGENTS.md`, the constitution and the decisions of 2026-12-16 and 2026-12-17
- **Run:** none; the branch is not pushed and no run exists. Box: 45 minutes (build-class), overrun by reading the workflow around the sign jobs.
- **Re-ran:** `pytest tests_wasiverse/test_release_workflow.py test_release_publish.py test_release_signing.py test_install_page.py` → 88 passed, exit 0; `pytest tests/lint` → 14 passed; `ruff check` and `ruff format --check` on `release/signing` and the two test files → clean; `mypy --strict release/signing/*.py` → no issues in 3 files; `shellcheck release/signing/*.sh` and `actionlint` on the workflow → clean (all EXECUTED). `run_signed.sh` against a stand-in that replays the real `--json` output, under dash and bash → `FAIL: jq -n 1 did not print 1 when compiled` (EXECUTED). `verify_windows.ps1` under PowerShell 7.5.5 with a stubbed `Get-AuthenticodeSignature` → exit 0 for a stranger's valid signature, exit 1 for no timestamp and for `NotSigned` (EXECUTED). Seven mutations, listed under criterion 2 and 3. `tests_wasiverse` whole was not run (the brief forbids it).

## Acceptance criteria against evidence
1. The entitlements file holds exactly `allow-unsigned-executable-memory`, true — met: `test_the_entitlements_hold_exactly_unsigned_executable_memory` passes (EXECUTED).
2. `check_secrets.py` and the `CDHash` check, each seen failing — met. Mutations (EXECUTED, each restored and its SHA-256 compared): `empty()` returning nothing → 9 failed; a dispatch exiting 1 → 3 failed; the `CDHash` membership test disabled → 3 failed.
3. `sign_windows.py <service>` with its own secrets alone, against a fake signer; an unknown service fails — met for the plumbing: the child given every secret → 3 failed; the unknown-service refusal disabled → 1 failed (EXECUTED). For `ca-cloud-hsm` the test holds only `argv[0] == "sign"`, a command line nobody wrote (finding 4). Two mutations survived: `verify_windows.ps1` accepting any status (53 passed) and a pin's `https` refusal removed (53 passed).
4. The workflow as YAML — met: the five new tests in `test_release_workflow.py` pass (EXECUTED), and READ against the jobs: the sign jobs name `signing`, run no build tool, check out `/release/signing/` alone, hold `contents: read` (Windows also `id-token: write`, a reported departure: a job's permissions cannot follow a variable, and the child's environment drops the token-request variables); the signed runs name no environment; pack needs `success` of `sign-macos`, `run-signed-macos` and `sign-windows` on a tag.
5. `tests_wasiverse` and the lint tier stay green — the lint tier and the four release files are green (EXECUTED); the rest of `tests_wasiverse` was not run here.

## What I read beyond the criteria
Decisions 1, 3 and 5 hold as written (READ). Decision 2's entitlement is right, but its run is broken by finding 1. Decision 4 has (a) and (c) written, and (b) is a placeholder (finding 4). Decision 6 judges form, not identity (finding 3).

Secrets (READ): each macOS secret reaches only the step that needs it. The P12 and the key are written under a `mktemp -d` that an `EXIT` trap removes. The keychain password is masked before first use. The keychain step has `if: always()`. No secret-holding job runs the built command: `run-signed-macos`, `pack` and `test-hosted` run it, and none holds one. The Windows check step and the sign step hold all eleven Windows names; only the chosen service's names reach the child, and the OIDC request variables never do (EXECUTED by the test). The OIDC token and the metadata live in a `TemporaryDirectory` removed on every path.

Fail closed (READ): on either tag pattern, an empty secret, an empty or mistyped service, a missing pin, a refused notarization, a bad signature or a failed signed run turns its job red. A skipped or cancelled sign job or signed run leaves `pack` skipped. `stage2-attest-and-verify` then refuses the lane, and nothing publishes. On a dispatch both sign jobs skip, no step reads `secrets.*`, and the summary carries the unsigned line from `check_secrets.py` and from each signed pack row.

Bytes (READ): `pack` takes `incoming/signed/` on a tag. Archive, bare asset, npm package and wheel are copied from that one file and held equal by `archives.py same`. Nothing strips or re-signs it. The confirmation judges the bytes of the published archive against the notary log the run kept.

## Findings, most severe first
1. **High: the signed macOS run can never pass** (`release/signing/run_signed.sh:37`, `:43`). The command prints pretty JSON, `"stdout": "1\n"`, with a space (EXECUTED with the main tree's built command). The grep wants `"stdout":"1\\n"`. Kin: `echo "$compiled"` under dash turns the `\n` into a newline, so the grep fails even once the space is allowed (EXECUTED). macOS's `/bin/sh` does the same (INFERRED: bash 3.2 with `xpg_echo` in POSIX mode). The `compiled` greps match. Failure: the first tag, after both commands are signed and notarized, is red at `run-signed-macos`. Close it by reading the JSON with `python3 -I`, as 231's fix round now does for the published `awk` run: `stdout == "1\n"` both times, `stats.compiled` 1 then 0, `stats.loaded` 1. Add a check that runs `run_signed.sh` against a stand-in command printing the real `--json` shape. With a `printf`-and-optional-space copy, both shells print `ok` (EXECUTED).
2. **Medium: no signing step runs before the first tag** (spec lines 27–38; workflow `:1009`, `:1116`, `:1169`). A dispatch skips both sign jobs, so the tag is the first execution of every signing step. Two things need no change of risk. (i) A dispatch leg could ad-hoc sign each macOS command, `codesign --force --options runtime --entitlements … -s -`, and run `run_signed.sh` on both runners. That needs no certificate, so it would have caught finding 1 and tested Decision 2's entitlement (INFERRED: the hardened runtime is enforced under an ad-hoc signature that carries the runtime flag). (ii) Publishing stays off until step 11. So a rehearsal `sec-runner-*` tag pushed after steps 1–4 and 10 runs every sign, notarize, signed-run and packed-judge step with the real certificates and publishes nothing. Only the confirmation job waits for the real tag. Close it with (i) as a dispatch-only job, and a step 10a in the owner's list for (ii), or failing that a plain sentence that the tag is the first execution.
3. **Medium: after the sign job, nothing judges whose signature it is** (`release/signing/check_signature.py:57-61`; workflow `:1596`, `:2513`; `release/signing/verify_windows.ps1:14-28`). `test-hosted` and `post-publish-confirm` call `judge_macos.sh` without `--team-id`, so any team's Developer ID passes. `verify_windows.ps1` passes a `Valid` signature from any signer: stubbed with `CN=Anyone Else, O=Other Corp`, it exits 0 (EXECUTED). Decision 6 names "the team id" and "the signer". The team id and the Windows subject are public, since every signature shows them. Close it with two repository variables, passed as `--team-id` and as a `-Signer` subject. `install.md` would then name both, so a reader compares against them. Otherwise Decision 6 should say plainly that the later judges check form only.
4. **Medium: (b) runs a command line nobody wrote once a file is pinned** (`release/signing/sign_windows.py:261-267`). It runs `<tool> sign <file>`, under the name `ca-signing-tool`, which has no `.exe`. Certificate authorities ship installers, zips or Java tools with their own arguments (INFERRED). Failure: an owner who picks (b) and supplies a pin gets a red run, or a tool run with unknown arguments while holding its secrets. Close it by making (b) fail before any pin lookup or download, in one line saying its command line is not written yet. Test that line.
5. **Low: a refused notarization keeps no log** (`release/signing/sign_macos.sh:94-97`; workflow `:1102-1111`). If `notarytool submit --wait` exits non-zero on `Invalid` (INFERRED), `set -e` stops before `notarytool log`. That contradicts `check_signature.py`'s "so its log can be fetched whatever its status". The log uploads also lack `if: always()`. Close it by recording the exit status, fetching the log, uploading it always, and then failing.
6. **Low: secrets on command lines** (`sign_macos.sh:54-55`, `-P`; `sign_windows.py:273`, `-kva`). Both are masked in the log and visible only to the same short-lived runner. Answer in writing.
7. **Low: the owner's steps miss three things** (spec lines 27–30). For (b) or (c), a pull request must pin the tool, and for (b) also write its command line, before the tag. For (c), the identity needs a role on the vault (INFERRED: Key Vault Certificate User and Crypto User). `AZURE_SUBSCRIPTION_ID` is required (`check_secrets.py:46`) and read by nothing. Either say why or drop it.
8. **Low: two scripts have no executed check.** `verify_windows.ps1` and the `https` refusal at `sign_windows.py:115` survived mutation. A check could run the script under `pwsh` where one is installed, with a stubbed `Get-AuthenticodeSignature`, as this review did, and skip otherwise.
9. **Low: a reader cannot check notarization** (`docs/wasiverse/install.md`, "Signatures"). The notary log is a run artifact, not a release asset, and `spctl` is not judged. Close it by publishing the two logs as assets, or by giving a reader's line that does check, such as `spctl -a -vvv -t install` or `codesign --check-notarization` (both INFERRED, to be read on the first tag).
10. **Low: rebase note.** The hunk at workflow `:2451-2487` edits the step that 231's fix round rewrites (a Python reader and a `chmod`). After the rebase, check that `id: published` and its `command` output survive.

## Not determined
- The rest of `tests_wasiverse`.
- Whether `notarytool submit --wait` exits non-zero on `Invalid`.
- On a `sec-runner-*` tag with no Stage 1, which release `run_signed.sh`'s fallback `download jq` reads. That is the same dependency as 231's `sec-runner` finding.
- Whether the Trusted Signing client honours `AZURE_FEDERATED_TOKEN_FILE`.

## INFERRED facts the first tag tests
- The shapes of `codesign -dvvv` output: `Authority=`, `TeamIdentifier=`, `flags=0x10000(runtime)` alone, `Timestamp=` versus `Signed Time=`, `CDHash=`.
- The notary log's `status` and `ticketContents[].cdhash`, and that it is the same truncated hash `codesign` prints.
- `notarytool log <id> <file>`.
- That `allow-unsigned-executable-memory` admits Wasmtime's `mprotect`.
- Gatekeeper's online check, and an offline refusal.
- `spctl`'s answer on a bare binary.
- The Trusted Signing client's `bin/x64/Azure.CodeSigning.Dlib.dll`, its metadata keys, its .NET runtime on `windows-2025`, and Microsoft's timestamp address.
- `signtool` 10.0.22621 or later on the runner.
- AzureSignTool's `-kvu`, `-kvc`, `-kva`, `-tr`, `-td` and `-fd`.
- The OIDC audience and the federated subject `repo:…:environment:signing`.
- That the `pwsh` step's `exit 1` fails the step.

## Constitution checks
- §4: no upstream patch. The one new pin carries a SHA-256 and an `https` address. Downloads stay under `RUNNER_TEMP`. No code file names a specification, review or `context/` path (EXECUTED grep). No test counts wall-clock. No proof of origin is dropped.
- §7: nothing tripped. `release/signing/__pycache__/` is ignored bytecode from the test runs. No `.venv` appeared.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Fixed in 93ddcd6. `release/signing/judge_run.py`, run with `python3 -I`, reads the run's `--json`: `exit_code == 0`, `stdout == "1\n"`, and `stats.compiled` and `stats.loaded` as asked, 1 and 0 from an empty cache, then 0 and 1. `run_signed.sh` keeps each run's output and calls it; its greps are gone. Two checks: `run_signed.sh` end to end, under `sh` and `bash`, against a stand-in that replays a real run's output byte for byte (only the program's path changed); and the tree's built command and built `jq.wasm` fed to the same judge, skipped where either is missing. Both were seen failing on the old script: the stand-in run printed "FAIL: jq -n 1 did not print 1 when compiled" (EXECUTED). The built-command check skips in the worktree. Run by hand against the main tree's build, it passed, and with `judge_run.py` moved away it failed (EXECUTED).
2. Fixed in 93ddcd6. On a dispatch that built the commands, `run-signed-macos` takes the unsigned build. It checks the build's sums, signs one copy ad hoc with the hardened runtime and the entitlement, and signs a control the same way without the entitlement. Then `rehearse_macos.sh` runs both through `run_signed.sh`, control first. If the entitled command fails, the job is red. If the control fails, the summary says the entitlement is what lets the engine make its code executable. If the control runs clean, the summary says the hardened runtime was not enforced and the rehearsal shows nothing; the job stays green. The tag path keeps `needs.sign-macos.result == 'success'`, and pack's condition is unchanged. The job names no environment and no secret. YAML checks hold this, and three checks run the rehearsal script on stand-ins (each EXECUTED failing first, then passing). The specification marks ad-hoc enforcement INFERRED. The owner's steps gain step 11, one dispatch run, and step 12, a rehearsal tag pushed while `ENABLE_WASIVERSE_PUBLISH` is unset. Step 12 says what such a run does and leaves behind, as read from the workflow: the tag and its public attestations. It also says what the owner does next. That a re-run reads the variable's new value is marked INFERRED.
3. Fixed in 93ddcd6. The repository variables `WASIVERSE_APPLE_TEAM_ID` and `WASIVERSE_WINDOWS_SIGNER` are read through `vars.` and passed by `env:`:
   - `test-hosted` and `post-publish-confirm` pass the team to `judge_macos.sh`, which refuses an empty one and calls `check_signature.py codesign --team-id`.
   - `verify_windows.ps1 -Signer` compares `GetNameInfo('SimpleName', $false)` exactly and prints what it found. `sign-windows` passes the signer too.
   - On a tag, `check_secrets.py` names an empty variable. For macOS it refuses when the variable and `APPLE_TEAM_ID` differ, printing neither.
   - The owner's step 4 sets both variables. `install.md` says the release refuses another team or signer, but names neither value: no certificate exists yet. A landing note says the page gains both values with the first tag's record.
4. Fixed in 93ddcd6. `ca-cloud-hsm` fails in one line, before any secret, pin or download: in `check_secrets.py` on a tag, and in `sign_windows.py`. The line says the authority is not chosen, so its tool, pin and command line are not written, and a reviewed change adds them. Its secret names stay. `SHA256SUMS` no longer lists a pin for it. The (b) check now asserts that it refuses, runs nothing and downloads nothing (EXECUTED failing first).
5. Fixed in 93ddcd6. `sign_macos.sh notarize` records `notarytool submit`'s exit status. It fetches the log whenever an id came back, then fails, naming the log. The two uploads run `if: always()` with `if-no-files-found: ${{ job.status == 'success' && 'error' || 'warn' }}`, so a missing log is an error only when nothing earlier failed. Checks: a stand-in `xcrun` that refuses the submission still leaves the log, and the YAML holds the uploads (both EXECUTED failing first).
6. Answered, not changed. A hosted runner serves one tenant and is destroyed after the job. Both values are registered secrets, so the log masks them. `security import` takes the P12 password only from `-P`. AzureSignTool's other sign-in paths are not verified here. Moving the token off the command line would be a guess, not a fix. The landing notes add the token's case to what the first use of (c) is read for.
7. Fixed in 93ddcd6. Owner's step 1 adds two things for (b) or (c): a reviewed pull request that pins the tool before the tag, and for (b), that pull request writes the command line. For (c) it also names the vault roles, marked INFERRED. `AZURE_SUBSCRIPTION_ID` is dropped from the code and the workflow. Decision 5 says so in one clause, "amended in the build". A check holds that the workflow no longer names it (EXECUTED failing first). The specification stays at 1,995 words. To make room, I cut:
   - Decision 2's line-by-line Wasmtime references, folded into two ranges;
   - Decision 1's Smart App Control sentence and the arm64 linker-signature clause;
   - wording in Decision 3, Decision 4's intro, and Decision 5's last sentence;
   - the Design diagram, now one sentence;
   - the owner's-steps preamble, the npm token's explanation, and step 2's read-back command;
   - the "With 231" clause of the build order;
   - the owner's-choices restatement, now a pointer to Decision 4.
8. Fixed in 93ddcd6. A pin whose address is not https is refused, and a check now holds it. `verify_windows.ps1` runs under each PowerShell present: `Get-AuthenticodeSignature` is replaced by a function of that name defined in the same session. Valid with the expected signer exits 0. Valid with another signer, no timestamp, and not signed each exit 1. A missing PowerShell skips, unless `WASIVERSE_REQUIRE_POWERSHELL=1`, where it fails. The script and its stub use nothing newer than 5.1's language. `wasiverse-ci.yml`'s `rust-core` Windows leg runs the check by node id beside `test_install_ps1.py`, and `test_the_ci_windows_leg_runs_install_ps1_where_a_skip_fails` holds it. The `pwsh` case failed first on the old script and passes under PowerShell 7.5.5 for Linux (EXECUTED). Windows PowerShell 5.1 was not run here.
9. Answered. The log stays a run artifact, as Decision 3 says. The page promises only what a reader can run: `codesign --verify`, `codesign -dvvv` and `spctl`, with `spctl`'s possible "not an app" answer stated. It claims no reader-side notarization check. A landing note says publishing the logs as release assets is a later change.
10. Done in the rebase onto 9bbf7ac. The one conflict was in `post-publish-confirm`'s "Run the command from the published archive" step. I kept both sides: 231's `chmod 755` first, then this change's `command=` output. `id: published` and its `command` output survive. `test_release_workflow.py` merged without a conflict.
11. Fixed in 79004f8.
   - `run_signed.sh` now exits with two statuses of its own: 3 when a run of jq failed or was judged wrong, and 2 when anything before that failed (the command did not start, or jq's files could not be had).
   - It takes `--keep <folder>` to leave its downloaded store and cache behind, and `--ready <folder>` to run from copies of them, downloading nothing.
   - The rehearsal now runs the entitled command first, with `--keep`, so jq's files are fetched once. It then runs the control with `--ready` on the same files. So one outage cannot fail the control alone, and on a dispatch only the entitled command downloads from the live release.
   - The summary claims the entitlement only when the control exited 3. A control that ran clean says the rehearsal shows nothing. A control that failed any other way says "the control failed before it ran jq; this rehearsal shows nothing about the entitlement". Neither is red. An entitled command that fails is red, as before.
   - The tag path is unchanged: download, compile, load.
   - New checks on stand-ins, which now count downloads and refuse a run from an empty store:
     - the four `run_signed.sh` exit statuses;
     - the entitlement claim, with exactly one download, by the entitled command;
     - a control that never starts;
     - your case, a control whose own download would fail beside a passing entitled command. It no longer claims the entitlement, and the control downloads nothing.
     - the entitled command broken or offline, which is red.
   - Five checks failed first on the old scripts (EXECUTED), among them the claim check, which printed the old "entitlement is what lets" line for a control that never started.
12. Fixed in 79004f8. The id is tested before the exit status. With no id, the error says the submission came back without one, "so no log could be fetched", and names no path. A fake `xcrun` whose submit returns nothing drives the check. It failed first: the old message named the log's path (EXECUTED).
13. Fixed in 79004f8. The stub gains a `tampered` case: status `HashMismatch`, with the expected signer and a timestamp, expected to exit 1. I mutated `verify_windows.ps1` with the `Valid` test disabled, then copied it back and confirmed its SHA-256 was unchanged (EXECUTED). Against that mutation:
   - the old test file still passed (1 passed, the `pwsh` case);
   - the new one failed (1 failed);
   - restored, the new one passes.
   - It ran under PowerShell 7.5.5 for Linux; Windows PowerShell 5.1 was not run.

Rebase onto 231's new tip, 05e9f0c, which carries 234 (`git rebase --onto 05e9f0c 9bbf7ac`, EXECUTED):
- It conflicted only in this specification, twice:
  - at the docs commit, in owner's steps 2 to 5;
  - at the fix commit, in Decisions 1 to 4, owner's steps 0 to 5, and steps 10 to 14.
- Each time I kept this branch's text and put 234's rename into it: the `wasiverse` repository in every `gh` line, in PyPI's publisher and in the federated credential's subject, plus 234's step 0.
- The code merged with no conflict. Every file 233 adds or changes already names no old address, and `test_front_pages.py` passes whole (21 passed, EXECUTED). The install page's signature section has no links.
- In the context commit, the owner's steps gain two things from 234's review, both INFERRED: `wasiverse-v*` on `github-pages`, whose rule was made for `v*`; and one hand run of the `docs` workflow after the rename.
- Decision 2 now says the order: the entitled command, then the control. The specification is at 1,997 words. To make room I cut:
  - step 0's wording and the Status line's decision title;
  - the routes list in Decision 1, now "every route";
  - the clause on what the signed run needs, in Decision 2;
  - wording in Decisions 3 to 6;
  - Scope's restatement of Decision 1;
  - wording in steps 2, 4, 7, 8, 11 and 12, and the landing notes' first words.

The third read's two Lows, answered by the coordinating session, which owns this code for the owner:

14. Fixed in c565c61. Both runs of jq read `/dev/null`. The check's stand-in refuses a run whose standard input is a pipe, and a new check runs the script with an open pipe there; it failed first, with the stand-in's refusal.
15. Fixed in the specification, in the commit after it. Step 2 says to read an existing environment first and gives the `gh api` line. Step 12 says to delete the tag, here and on GitHub, before pushing it again. Decision 4 (a) says again that Microsoft's identity validation is open to some countries only (INFERRED). The specification passes 2,000 words by these; the length rule names it and does not fail.

## Verdict
Lands, as signed after the fourth read (the last section), at c565c61 and af31d8a.

Round one, at e327f7b: Does not land yet: finding 1 (High) and findings 2 to 4 (Medium) stand.

## Second round, 2026-12-17

- **Reviewed:** `00f42f7..93ddcd6` (the fix commit, 15 files, after the rebase onto 231's fix round at 9bbf7ac) and the Disposition at 0848548.
- **Re-ran (EXECUTED):**
  - The eight check files (`test_release_workflow`, `test_release_publish`, `test_release_signing`, `test_install_page`, `test_install_ps1`, `test_ci_classifier`, `test_check_glibc_floor`, `test_packaging`), with the scratch `pwsh` on PATH: 212 passed, 22 skipped, 1 error. The error is `test_packaging.py::test_the_python_readmes_first_example_prints_what_it_says` at setup, `No module named 'wasiverse'`: the borrowed venv has no Python binding, and 233 touches no Python package.
  - `tests/lint`: 14 passed.
  - `ruff check`, `ruff format --check`, and `mypy --strict release/signing/*.py` (4 files): clean.
  - `shellcheck release/signing/*.sh release/*.sh`: clean.
  - `actionlint` on both workflows: clean.
- **Not run:** the whole of `tests_wasiverse`. Windows PowerShell 5.1.

### Each finding
1. **Closed.**
   - `run_signed.sh` against my own stand-in, which replays the main tree command's real `--json` with its counters set per cache, prints `ok` under dash and under bash (EXECUTED).
   - The real command's own output passes `judge_run.py --compiled 1 --loaded 0` and is refused for `--compiled 0 --loaded 1` (EXECUTED).
   - A real precompiled load passes `--compiled 0 --loaded 1` (EXECUTED): `download jq --from <folder> --compile`, then `run --no-download --json jq -n 1`.
   - `run_signed.sh` driving the real command passes its compile half. Its load half fails here only because no Linux `.cwasm` is at hand (EXECUTED).
2. **Closed.**
   - A tag reaches `run-signed-macos` only when `sign-macos` succeeded, so it can only take the signed path. `pack`'s condition is unchanged (line 1307). The dispatch path names no environment and reads no secret (READ).
   - Owner's steps 11 and 12 match the workflow job by job (READ):
     - With publishing off, the plan skips the ancestry check.
     - The attest steps ask only for a tag.
     - `publish-github-release`, every registry job, `post-publish-assets` and `post-publish-confirm` are skipped.
     - The device-record step never fails.
   - New Low 11 is about the rehearsal's summary line.
3. **Closed.**
   - My "CN=Anyone Else" probe now exits 1 (EXECUTED). So does a signer that differs only in case.
   - An empty `-Signer` is refused at binding under an emulation of the runner's `pwsh` wrapper (EXECUTED); that the runner wraps steps this way is INFERRED. Run bare under `-Command`, the same binding error exits 0, but no step runs it that way.
   - Each of these mutations fails a check (EXECUTED): the signer comparison removed (2 failed), the team-versus-secret comparison removed (1 failed), `--team-id` dropped from `judge_macos.sh` (1 failed).
   - `check_secrets.py` prints neither the variable nor the secret (READ, and its test).
4. **Closed.** `ca-cloud-hsm` refuses in `check_secrets.py` and again in `sign_windows.py`, before any pin is read or anything is downloaded (READ). With the `sign_windows.py` refusal removed, 1 check fails (EXECUTED).
5. **Closed.** With `|| submitted=$?` removed, so a failed submit ends the script at once, 1 check fails (EXECUTED). The `job.status` expression gives `error` on success and `warn` after a failure (READ; actionlint accepts it). New Low 12 is a message.
6. **Answered in writing, accepted.** The landing notes carry the (c) token case.
7. **Closed.** Decision 5 is amended, owner's step 1 is extended, and `AZURE_SUBSCRIPTION_ID` no longer appears in the workflow (READ).
8. **Partly closed.** With the https refusal removed, 1 check now fails (EXECUTED). With the `Valid` status test disabled, 72 still pass (EXECUTED), because the stub's only non-`Valid` case has no signer and is caught by the next branch. The rest is new Low 13.
9. **Answered in writing, accepted.** The page promises only what a reader can run.
10. **Done.** `id: published`, 231's `chmod 755 "$cmd"` and the `command=` output all stand, at lines 2560, 2590 and 2593 (READ).

Specification (READ):
- Decision 5's amendment and the INFERRED mark on ad-hoc enforcement are right.
- At 1,995 words, the cut I would keep is Decision 1's Smart App Control sentence, the trigger for signing the DLLs later. It is not load-bearing for this build.
- The Disposition's claims about what step 12 does are borne out by the workflow (READ).
- Step 11's "It signs nothing" now meets an ad-hoc signature. That is harmless, since nothing ad-hoc signed is packed (READ).
- Every other fact the steps state is marked INFERRED or read from the workflow.

Writing rule: code files say "a reviewed change". That names no review, specification or `context/` path (EXECUTED grep).

### New findings
11. **Low: the rehearsal can say more than it showed** (`release/signing/rehearse_macos.sh:27-29`, `:35-39`). Any failure of the control counts as the entitlement's proof. In my test, a control whose `download` fails beside an entitled command that passes writes "the entitlement is what lets the engine make its code executable", exit 0 (EXECUTED). Kin: on a `sec-runner` dispatch with no Stage 1, both commands download jq from the live release. Before the first release that fails, and the summary blames "compile or load". The lane's other live-download job already depends on that release (READ). Fix: download jq once into a shared store before either run. Then have `run_signed.sh` exit with its own code when a `run` fails, and let the rehearsal claim the entitlement only on that code.
12. **Low: a misleading failure message** (`release/signing/sign_macos.sh:107`). When submit fails and no id came back, the failure says "Apple's log is <path>", but no log was fetched (READ). Fix: test the id first, or name the log only when it exists.
13. **Low: the Windows status test is unproven** (`tests_wasiverse/test_release_signing.py`, the stub of `test_verify_windows_judges_status_signer_and_timestamp`). No case has a non-`Valid` status with a signer and a timestamp present, which is what a file changed after signing gives (INFERRED). So disabling the `Valid` test survives. Fed such a case (`HashMismatch` with the expected signer), my probe exits 1 on the script and 0 on the mutated script (EXECUTED). Fix: add a `HashMismatch` case.

### Mutations (copied first, restored, SHA-256 compared equal; EXECUTED)
| Mutation | Result |
|---|---|
| `Valid` test disabled | survived (72 passed) |
| https pin refusal removed | 1 failed |
| signer comparison removed | 2 failed |
| team-versus-secret comparison removed | 1 failed |
| `--team-id` dropped from `judge_macos.sh` | 1 failed |
| rehearsal always claims the entitlement | 2 failed |
| submit under `set -e` | 1 failed |
| `sign_windows.py`'s `ca-cloud-hsm` refusal removed | 1 failed |

### Verdict
Lands: findings 1 to 10 are closed or answered, and 11 to 13 are Lows with their fix text.

## Third read, 2026-12-17

- **Read:** `bc5b0b3` (code) and `5a4851d` (context), on base `77715f0`. Against `93ddcd6`, `a833503` changes nothing under `release/signing/`, in `test_release_signing.py`, or in the release workflow, so the rebase carried 233's code unchanged (EXECUTED `git diff --stat`).
- **Re-ran (EXECUTED):** `test_release_signing.py`, `test_release_workflow.py`, `test_front_pages.py` and `test_install_page.py`, with the scratch `pwsh` on PATH: 99 passed, 2 skipped (the built-jq check, and the `powershell` case). `tests/lint`: 14 passed, before and after this edit.

### Findings 11 to 13
11. **Fixed.**
    - Rehearsal with the real command (EXECUTED). Both the control and the entitled copy were the main tree's built command on Linux, wrapped so its `download` also compiles jq into the cache, standing in for the release's precompiled file. Under umask 022 and 077, both commands printed `ok`, the summary said the control "ran clean … shows nothing", and the exit was 0.
    - So the store and cache copied by `--ready`, with the mode `cp -R` gives them, load precompiled exactly as the kept originals do. A copy cannot by itself make the control exit 3.
    - In the control, exit 3 comes only from a jq run that fails or is judged wrong. Those runs use the same files and the same `judge_run.py` that the entitled command has just passed (READ). The one cause left is the command itself, which is what the rehearsal means to show.
    - A control refused at `--version` exits 2, and the summary says it "failed before it ran jq … shows nothing" (READ).
    - A control whose `sh` is killed by a signal gives 128+n. That falls in the same arm, which claims nothing, though its words "before it ran jq" may then be wrong (READ).
12. **Fixed.** The submission id is tested before the exit status, and the message without an id names no log (READ). Putting the status test first fails a check (EXECUTED).
13. **Fixed.** The stub's `tampered` case is `HashMismatch` with the expected signer and a timestamp. Disabling the `Valid` test now fails 1 check, under `pwsh` (EXECUTED). Windows PowerShell 5.1 was not run here.

### Mutations (copied first, restored, SHA-256 compared equal; EXECUTED)
| Mutation | Result |
|---|---|
| `ran` exits 2 | 3 failed |
| `before` exits 3 | 3 failed |
| the entitlement claimed for any failure | 2 failed |
| the entitlement claimed on exit 2 | 2 failed |
| status tested before id | 1 failed |
| `Valid` test disabled | 1 failed |

### New findings
14. **Low: the jq runs read whatever standard input the step gives them** (`release/signing/run_signed.sh:64`, `:70`). The command reads standard input whole when it is a pipe or a file. My first rehearsal ran with an open pipe as stdin and waited until I stopped it; the same run with `</dev/null` finished (EXECUTED). That a runner step's standard input is never an open pipe is INFERRED, so on a runner this is likely harmless. Fix: add `</dev/null` to both `run` lines, so a held-open input cannot hold the job until its 30-minute timeout.
15. **Low: three cuts made to stay within the word limit lose something the owner needs** (the specification, `context/` only).
    - Step 2 drops "read it first". The owner then sends reviewers they have not read, into a `PUT` that may clear them. Fix text: "If one exists, read it first (`gh api repos/ClayGendron/wasiverse/environments/<env>`) and send its reviewers in the same `PUT`".
    - Step 12's "push the tag again" lost "delete the tag and". Git refuses to push a tag that already exists. Re-pushing the same tag at the same commit starts no run, which is INFERRED. Fix text: "or delete the tag, here and on GitHub, and push it again".
    - Decision 4 (a) lost "open to some countries only (INFERRED)". That fact bears on the owner's choice of service. Restore it, or accept the loss in writing.

### Verdict
Lands: findings 11 to 13 are fixed, and 14 and 15 are Lows with their fix text.

## Fourth read, 2026-12-17

- **Read:** `c565c61` (code) and `af31d8a` (context).
- **Re-ran (EXECUTED):** `test_release_signing.py` with the scratch `pwsh` on PATH: 43 passed, 2 skipped. `tests/lint`: 14 passed, after this edit.

14. **Fixed.**
    - Both jq runs in `run_signed.sh` take `< /dev/null` (READ).
    - Removing either redirect turns `test_the_signed_run_gives_jq_no_open_pipe_to_wait_on` red: 1 failed each time (EXECUTED; copied first, restored, SHA-256 equal). Unmutated, the check passes.
    - My rehearsal with the real command, with an open pipe as standard input, now finishes: both runs print `ok` and the exit is 0 (EXECUTED).
15. **Fixed.** Step 2 reads the environment before the `PUT`. Step 12 says "delete the tag, here and on GitHub, and push it again". Decision 4 (a) again says "open to some countries only, INFERRED" (READ).

### Verdict
Lands: findings 1 to 15 are closed or answered.
