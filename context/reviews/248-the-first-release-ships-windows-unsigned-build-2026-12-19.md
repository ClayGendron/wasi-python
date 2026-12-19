# Review of 248 — The first release ships Windows unsigned (as built)

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of the author's session; not the author
- **Reviewed:** the uncommitted change on `wasiverse-build` at `4244d58c`: `.github/workflows/wasiverse-release.yml`, `docs/wasiverse/install.md`, `tests_wasiverse/test_release_workflow.py`, `tests_wasiverse/test_release_signing.py`, specifications 233 and 248, `context/decisions.md`.
- **Run:** none (uncommitted)
- **Box:** 25 minutes.
- **Re-ran:** `uv run --no-sync pytest tests_wasiverse/test_release_workflow.py tests_wasiverse/test_release_signing.py -q` → 82 passed, 2 skipped (`powershell` and `pwsh` absent), exit 0. `ruff check` and `ruff format --check` on both test files → clean. `pytest tests/lint` → 14 passed, exit 1 from the `platformdirs` plugin in `.venv`, known and not from this change.

Labels: EXECUTED, run here; READ, read in the file cited; INFERRED, not checked here. Nothing ran on GitHub or on Windows.

## Can an unsigned command ship?

- **The gate.** `pack`'s real condition, modelled in Python, was put through every mix of tag, `sign_windows` (`true`, `false`, empty) and the three jobs' results. On a tag it packs only with both macOS results `success` and Windows `success`, or Windows `skipped` with `sign_windows` `false` (EXECUTED).
- **macOS.** No path found. A missing signed file exits 1 whatever the setting is (EXECUTED), and the macOS judge steps on the packed and the published command are unchanged (READ).
- **Windows.** Only the exact value `none` gives `sign_windows=false`. The plan step was run as a dispatch and as a `sec-runner-*` tag on `none`, empty, `trusted-signing` and `None` (EXECUTED).
- **After the skip.** Only `pack` needs `sign-windows`, and every job downstream of `pack` has `always()` (EXECUTED, over the parsed file).
- **Tokens.** No job gains a permission or a secret. `plan-lane` reads one more public variable (READ).

## Acceptance criteria against evidence

1. `plan-lane` reads, `none` alone — met (EXECUTED). The check runs the script only as a dispatch (finding 2).
2. The two conditions, compared whole — met (EXECUTED).
3. The pack step's choice — met (EXECUTED). The check stops before the copy (finding 3).
4. The verify steps — met (EXECUTED).
5. `check_secrets.py` — met: empty, `none`, `None` and an unknown name each exit 1 (EXECUTED).
6. The page and the notes — met today by a search of the tracked pages (EXECUTED); the check for other pages is weak (finding 4).
7. The suites — met, but for the known exit status of `tests/lint` (EXECUTED).

## Do the checks fail when the code is wrong?

Seventeen mutations were run on scratch copies of the workflow, with an unmutated control that passed (EXECUTED). Fifteen failed the check meant for them, among them: any skip accepted, a failed sign job accepted, macOS falling back to the built command, the macOS terms dropped, an empty variable read as `none`, each verify step's condition dropped, and the notes' line on a guest tag. Two passed unseen (findings 2 and 3). Against the old workflow five checks fail, and against the old page one, which is the landing notes' six.

## The pre-build review's ten findings

All ten are answered in the specification's text or the build (READ). That review's Disposition still says "Open" (finding 6).

## Findings, most severe first

1. **Medium. The page says every route installs the same bytes, and `cargo install` does not** (`docs/wasiverse/install.md:138`) — the same page says at line 52 that `cargo install wasiverse` builds the command from source. Failure: a macOS reader who used that route is told the command is signed and notarized, and the page's checks then show no Developer ID. The old sentence had the fault too, but this change rewrote it. Fix, the whole paragraph: "The macOS command is signed. The Windows, Linux, and Android commands are not. Every route that downloads the command installs the same bytes for your platform. `cargo install wasiverse` builds the command on your machine, and that copy does not carry the project's signature."
2. **Low. The plan's check never runs the script as a tag** (`tests_wasiverse/test_release_workflow.py:216-219`) — a tag is the only run that ships. Failure: a plan that answers `false` for an empty variable on a tag alone passes all 37 checks (EXECUTED, mutation 16). The code is right today. Fix: loop over `for ref in ("refs/heads/dev", "refs/tags/sec-runner-probe")` around the values, set `"EVENT_REF": ref`, and name each output file for both. With `PUBLISH_ENABLED` empty, the tag run asks no registry (EXECUTED).
3. **Low. Nothing holds that the chosen command is the one packed** (`tests_wasiverse/test_release_workflow.py:248`) — failure: `cp "incoming/built/wasiverse${exe}"` in place of `cp "$command"` passes all 37 checks (EXECUTED, mutation 15). On a tag the macOS judge step would then stop the release (READ), so nothing ships. Fix, after line 248: `assert 'cp "$command" "${out}/${binary_name}"' in rest` and `assert "incoming/built/wasiverse${exe}" not in rest`.
4. **Low. The check for other pages looks for two old phrases** (`tests_wasiverse/test_release_signing.py:825-829`) — failure: a page that says "The Windows command is signed." passes (EXECUTED). It also reads only the root README, not `crates/*/README.md`, which ship. Fix: add `*sorted((REPO_ROOT / "crates").glob("*/README.md"))` to `pages`, and `"Windows command is signed"` and "`wasiverse.exe` is signed" to the claims.
5. **Low. A workflow comment is no longer true** (`.github/workflows/wasiverse-release.yml:1050-1054`) — it says every copy a user installs is the signed one. Fix: "The macOS and Windows commands are signed between the build and the pack, so every packed copy of a signed command is the signed one. On a tag both sign jobs, and the signed macOS commands' runs, must succeed or nothing is packed. The one exception is the Windows job, skipped when the owner has set Windows to ship unsigned. A dispatch run skips them, packs the unsigned commands, and publishes nothing."
6. **Low. Three records are behind the build.** (a) `context/specifications/248-the-first-release-ships-windows-unsigned.md:57` says the signature "passed the release's own judge". The release's judge, `judge_macos.sh`, also needs Apple's notary log, and nothing was notarized, so only the signature half can have passed (READ). Fix: "passed the signature half of the release's judge (`check_signature.py codesign`, team `W7D32F6GGX`)". (b) The Status line (`:3`) does not say the change is built. Fix, at its end: "Built the same day (landing notes below)." (c) The pre-build review's Disposition (`248-the-first-release-ships-windows-unsigned-spec-2026-12-19.md`) says "Open." Fix: one line per finding, as listed above.

Not checked: the landing notes' account of the owner's machine (the signing, the notary key's read), since the keys' folder was out of bounds. Microsoft's two pages were not read again here; the page's sentences agree with what they were reported to say on 2026-12-19.

## Constitution checks

- §4 constraints: none loosened. The artifact set, `SHA256SUMS`, the attestations and the registries' provenance steps are untouched.
- §5.6: the pre-build review a release recipe needs exists. Not structural: no `src/` or `crates/` change.
- §7 never-do list: nothing tripped. The three checks that changed are named in the specification with the ruling as their reason.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Fixed as written: the page names `cargo install wasiverse` as the route that is not signed.
2. Fixed as written: the plan's script runs as a branch and as a tag, and `is_tag` is checked too.
3. Fixed as written.
4. Fixed as written.
5. Fixed as written.
6. Fixed as written, all three.

Confirmed by the reviewer, 2026-12-19, on a second reading: all six stand fixed. The sections above describe the first reading.

- In the workflow only the comment above `sign-macos` changed since then (EXECUTED, a diff).
- Re-ran: 82 passed, 2 skipped; `ruff` clean; `tests/lint` 14 passed, with the same plugin line.
- All seventeen mutations now fail the check meant for them, and so does a page that says "The Windows command is signed." (EXECUTED).

## Verdict

Lands: the six findings are fixed, nothing stands, and no path was found that ships an unsigned macOS command, or an unsigned Windows one without the exact value `none`.
