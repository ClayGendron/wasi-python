# Review of 231 — The wasiverse release publishes every world with its proofs

- **Date:** 2026-12-17
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `353453a..bd363e7` on `spec/231-release` (six commits), against specification 231 whole, `AGENTS.md`, the constitution, and the owner's rulings of 2026-12-17 (Android, signing, the rename). Every line of `wasiverse-release.yml` was read against the old file at `353453a`, and every new or changed script and check.
- **Run:** none read: this workflow has never run, and the branch's CI had not run for these commits.
- **Re-ran:** in the worktree, `UV_PROJECT_ENVIRONMENT=build/venv231`, `--no-sync`, `build/venv231/bin` first on `PATH`, `WASIVERSE_BASE_URL=http://127.0.0.1:9`, a private `--basetemp` (EXECUTED): the brief's eight check files → collection error on `test_download_and_manifest.py` (`import wasiverse`: no binding in this venv, as the brief says), so the other seven → 75 passed, 19 skipped (16 `test_install_ps1.py` "powershell/pwsh is absent", 3 `test_wheel.py` "no wasiverse wheel"), exit 0; `actionlint` on both workflows → exit 0; `ruff check` and `ruff format --check` on `release tests_wasiverse conformance` → clean; `tests/lint` → 14 passed ("judge changed: pyproject.toml, tests/checks/test_v1_4_embedding.py, uv.lock"); `npm_release.py rehearse` → 7 cases as they should be, exit 0; `crates_release.py rehearse` → 5, exit 0; `pypi_readback.py wasiverse rehearse` → 6, exit 0. The older `pypi_readback.py rehearse` was not run.
- **Probes:** nine mutations, each file saved, mutated, restored by copy and checked by SHA-256, `git status --porcelain` empty after (EXECUTED; results under criterion 3 to 7 and finding 5); two malformed device records (EXECUTED, finding 7). No registry, no `gh`, no network.
- **Box:** 45 minutes for the release recipe; exceeded to read the whole workflow and every script.

## The lanes, as the file reads (READ)
- `wasiverse-v*` tag: stage 1, `test-built-guests`, `build-runners`, both sign jobs. The sign jobs are placeholders that exit 1, so `pack` is skipped, every test job is skipped, `stage2-attest-and-verify` runs and its first step fails on `pack=skipped`; nothing is attested or published. Once 233 is built: pack, tests, sums, attest, verify, the draft release, then PyPI, npm and crates.io in parallel, read-backs, `post-publish-*`.
- `sec-runner-*` tag: `plan-lane` refuses a version PyPI, npm or crates.io already answer for; stage 1 and `test-built-guests` skipped; build, sign, pack, `test-hosted`, `test-containers`, the emulator and `verify-w3` (its no-stage-1 branch) run; stage 2 requires those six; the lane's own GitHub release, then all three registries (with `e85cfe5`'s `always()`). Its "Verify embedded artifacts.toml" step refuses today's committed manifest, which pins no `.cwasm`, so this lane cannot publish until a manifest with all eight platforms is committed (unchanged from the old file).
- `sec-guest-*` and `sec-guest-python-*` tags: stage 1 alone; stage 2 requires `stage1-manifest-and-attest` only, sums and attests stage 1's files, and `publish-github-release` publishes them; every registry job is skipped (`build_runners` false); the confirmation prints "this lane published no command".
- Dispatch, any lane: no sign job (`is_tag` false), `pack` packs the unsigned commands and says so, the tests run, stage 2 writes the sums, every attest, verify, device-record and publish step or job is tag-only. Nothing is published.
- No path reaches a registry before `stage2-attest-and-verify` has attested and verified every file (each publish job needs `publish-github-release`, which needs stage 2 `success`); no tag packs an unsigned macOS or Windows command (`pack`'s `if:` and its `incoming/signed` branch); a skipped test job cannot pass, since stage 2's first step names each needed result and requires `success`. A re-run of failed jobs re-runs only the failed jobs and those after them, so the packed artifacts and their bytes are kept (INFERRED from GitHub's re-run and artifact rules; not determinable here).
- Decision 12 says a runner lane "rebuilds and publishes the host packages" and "runs every stage-2 job a `wasiverse-v*` tag runs", so `e85cfe5`'s publishing to PyPI and npm on that lane is what the text says; the old file skipped them only because its jobs lacked `always()`. What the lane's packages point at is finding 4.

## Acceptance criteria against evidence
1. One name per row, four members, workflow and binstall match — met (EXECUTED, `test_release_archives.py`; READ, the workflow reads `archives.py names`).
2. `pack_wheel.py` and the wheel — not determinable here: the three checks that need a built wheel skipped; `archives.py same` and its record check pass (EXECUTED).
3. Rehearsals pass and each failing case names the package — met for the cases written (EXECUTED: reversing npm's order turns 6 checks red). Not evidenced: a provenance naming another repository, ref or workflow (finding 5).
4. Exact crate names — met (EXECUTED: making `wasiverse`'s name `wasiverse-core-…` turns 6 red).
5. Ten platform packages and the root; an extra package stops the set — met (EXECUTED).
6. actionlint, shellcheck, YAML order and flags — met (EXECUTED; dropping the emulator from stage 2's `needs` turns 2 red; dropping `always()` from `publish-npm` turns 1 red).
7. Page-size check fails 4 KB and passes 16 KB — met (EXECUTED; a mutated threshold turns both cases red).
8. Device record prints equal, different, and the no-record line, exit 0 — met for a well-formed record; a malformed one exits 1 (finding 7, EXECUTED).
9. `tests_wasiverse` whole — not run, per the brief (disk); the lint tier passes (EXECUTED).

## Findings, most severe first
1. **High: every runner-lane test job runs a bare binary that lost its executable bit** (`.github/workflows/wasiverse-release.yml:1321`, `:1581` with `:1598`; `release/container_check.sh:39`) — the bare command reaches `test-hosted`, `verify-w3-live-download-and-upstream` and the four containers through `upload-artifact`/`download-artifact`, which keep no file modes, and each runs it directly. Failure: on Linux and macOS rows, `"$binary" --version` and `"$cmd" download` end with "Permission denied" (126), and `container_check.sh` fails "the bare binary did not run" on its read-only mount; stage 2 refuses, so no tag or dispatch run can ever pass. The old file had `chmod +x incoming/runners/wasiverse-linux-x86_64` in this very job; the new one dropped it. Evidence: READ for the code and the old file; INFERRED for the artifact actions' documented loss of modes. Fix: `chmod +x` the bare binary after each download in `test-hosted` and `verify-w3`; in the container, copy the bare binary into `$work` and `chmod 755` it before running (or `chmod` on the host before `docker run`).
2. **High: `bunx` is not in Bun's release zip** (`.github/workflows/wasiverse-release.yml:1349`) — the step puts the pinned zip's folder on `PATH` and runs `bunx --bun wasiverse --version`; the zip holds `bun` alone (the installer makes `bunx` as a link), and the repository's own `tests_wasiverse/test_npm.py:199` runs `bun x --bun` for that reason. Failure: "bunx: command not found" on the five rows with Bun, or, where an image happens to carry its own `bunx`, a run under an unpinned Bun. Evidence: READ; INFERRED for the zip's contents. Fix: `bun x --bun wasiverse --version` (`test_release_workflow.py:353` asserts the literal and moves with it).
3. **Medium: nothing checks that each npm package's `repository.url` names the repository that publishes it** (`crates/wasiverse-node/package.json` and `npm/*/package.json`, all `https://github.com/ClayGendron/wasi-python.git`; `release/npm_release.py:153`) — npm's registry refuses a `--provenance` publish whose package's `repository.url` differs from the provenance's repository (INFERRED from npm's documented behaviour; not contacted). After the owner's rename the run is `ClayGendron/wasiverse`; specification 234 moves these fields but is not built, and nothing in 231 ties the two. Failure: the GitHub release and PyPI publish, then the first platform package is refused (E422), and the attested `.tgz` files can never be published under that version. Fix: in stage 2, before the attestations, read `package/package.json` from every `.tgz` of the set and refuse one whose `repository.url` is not `https://github.com/${GITHUB_REPOSITORY}` (with or without `.git`/`git+`).
4. **Medium: a `sec-runner-*` tag publishes version X whose addresses name a release it never makes** (`.github/workflows/wasiverse-release.yml:1841-1844`; `crates/wasiverse/Cargo.toml:49`; `release/package_manifests.py:84`) — the lane's files go to the `sec-runner-…` release, while binstall's `pkg-url`, the rendered `install.sh`/`install.ps1` and the Homebrew, Scoop and winget manifests all address `wasiverse-vX`, and `plan-lane` insists X is unpublished, so `wasiverse-vX` cannot exist. Failure: the install scripts attached to that release download a 404; `cargo binstall wasiverse` for X finds no archive and falls back; the next `wasiverse-v*` tag must bump the version. The specification is silent on this (Decision 12 says only "its own release"). Fix: decide it in 231's text; the smallest safe change is to render no install scripts or package manifests on a runner lane and say so in the summary, or to name the runner lane's release `wasiverse-vX` too.
5. **Medium: the provenance identity checks are not evidenced** (`release/npm_release.py:225-230`; `release/pypi_readback.py:395`) — replacing npm's `wf.get("ref") == ref`, or its repository comparison, or PyPI's publisher-repository comparison with `True` leaves all 33 checks of `test_release_publish.py` green (EXECUTED, three mutations). The stand-ins always answer with the right workflow, so a provenance from another repository, ref or workflow file is never tried. Fix: a stand-in fault that serves the provenance with another repository and another ref (and, for PyPI, another workflow and environment), each a failing rehearsal case naming the package.
6. **Medium: the Windows leg of `rust-core` may now outrun its 25 minutes** (`.github/workflows/wasiverse-ci.yml:186`, steps at `:252-277`) — the leg took 6.5 minutes warm; it now adds a debug `cargo build -p wasiverse` and a debug `maturin build`, each selecting a different feature set from `cargo test --workspace` and so likely rebuilding Wasmtime and Cranelift in debug, plus `uv sync --group dev` and sixteen PowerShell checks. Estimate: 13 to 20 minutes with the cache restored, past 25 on the first run after a `Cargo.lock` change that misses the cache (INFERRED; not runnable here). Failure: a timeout at the next push, which mails the owner. Fix: raise the limit to 45, or move the two Windows checks to a job of their own with its own limit.
7. **Medium: a mistyped device record makes the tag red** (`release/device_record.py:54`) — the script and Decision 7 say it exits 0 in every case, but `[file]` written as a single table, or `file = "x"`, raises `AttributeError` and exits 1 (EXECUTED). Failure: stage 2's step fails before the attestations, and the record is read from the tag's commit, so a re-run cannot fix it. Fix: refuse any `file` that is not a list of tables, and any entry that is not a table, with the "could not be read" line; add the two cases to the checks.
8. **Low: `unzip` on the Windows rows of `post-publish-confirm`** (`.github/workflows/wasiverse-release.yml:2227`) — Git Bash on `windows-2025` and `windows-11-arm` may not carry `unzip` (INFERRED); the job has no `uv`. Fix: `powershell -NoProfile -Command "Expand-Archive -LiteralPath … -DestinationPath …"` or `7z x`.
9. **Low: `install.ps1`'s checks match long error messages that Windows PowerShell 5.1 may wrap** (`tests_wasiverse/test_install_ps1.py:182`, `:192`, `:198`, `:213`) — 5.1 formats a thrown error through the host's width, and these messages run past 120 columns (INFERRED; the 5.1 host was not run). Fix: join the output's whitespace (`" ".join(out.split())`) before each substring check. The rest of `install.ps1` reads as 5.1 accepts it (READ: `StartsWith` with `Ordinal`, `TrimEnd` of a one-character string, `RuntimeInformation` caught with an environment fallback, `-in` case-insensitive for `ARM64`, `Tls12` added, `Expand-Archive` on a `.zip`, `GetValue` with `DoNotExpandEnvironmentNames`, an ASCII-only script).
10. **Low: the musl addon is linked by the host's glibc `cc`** (`.github/workflows/wasiverse-release.yml:884-885`) — with `-crt-static` off, rustc links `-lc` through Ubuntu's `cc`, which may yield a `.node` that needs glibc (INFERRED; no musl target here). The Alpine container would catch it before publishing. Fix if it does: `CARGO_TARGET_<T>_LINKER=musl-gcc` for that build, or `cargo zigbuild`.
11. **Low: Python's processor on `windows-11-arm` with `UV_PYTHON_DOWNLOADS: never`** (`.github/workflows/wasiverse-release.yml:707`, `:1045`, `:1244`) — new in this file; if the image's Python is x64, the `win_arm64` wheel will not install in `pack` or `test-hosted`, and `test_install_ps1.py`'s `windows_target()` names the x64 zip while the script asks for Arm64 (INFERRED).
12. **Low: the npm token outlives its need** (`.github/workflows/wasiverse-release.yml:2085-2091`) — `~/.npmrc` holds the literal token (mode 600, on an ephemeral runner, uploaded nowhere: READ), and the read-back runs in the same step with `NODE_AUTH_TOKEN` set. Fix: write `//registry.npmjs.org/:_authToken=${NODE_AUTH_TOKEN}` literally and move `readback` to a step without the secret.
13. **Low: an expression reaches a shell outside `env:`** (`.github/workflows/wasiverse-release.yml:1541`) — the emulator action's `script:` interpolates `steps.stage.outputs.binary` and `from`; the values come from `Cargo.toml`, so it is not exploitable, but it is the one place the rule is not kept. Fix: pass them through the step's `env:` and use `$BINARY`.
14. **Low: two downloads are not pinned by digest** (`.github/workflows/wasiverse-release.yml:1472`, `:1532`) — Alpine's `apk add libstdc++ libgcc` (signed by Alpine, version floating) and the emulator action's own SDK, emulator and platform tools (the system image is then replaced by the pinned one). Say so in the step comments, or pin the `.apk` files in `guests/SHA256SUMS`.
15. **Low: the publish scripts' HTTP reads follow any redirect and read any size** (`release/publish_common.py:65-74`) — `urlopen` follows a redirect to another host or to `http://`, and `read()` has no cap; a malformed npm bundle (`npm_release.py:219-222`) raises a traceback rather than `Wrong`. Each fails closed or reads only what the registry chose to serve, so none can publish a wrong file (READ). Fix: a redirect handler that refuses off-host or non-HTTPS targets, a size cap, and `ValueError`/`AttributeError` mapped to `Wrong`.
16. **Low: the confirmation checks less than the old one** (`.github/workflows/wasiverse-release.yml:2237-2238`) — it greps for `"compiled": 0` and `42`, and no longer requires `loaded == 1`. Fix: parse the JSON as `verify-w3` does.
17. **Low: the release's `install.ps1` check installs a debug build of the tree, not the packed archive** (`tests_wasiverse/_install.py:111`, called from `.github/workflows/wasiverse-release.yml:1374-1385`) — Decision 5 asks for each row's packed files; the script is what is checked, so this is a write-in.
18. **Low: the tag is pasted into a `jq` filter** (`release/github_release.py:98-100`) — a `sec-runner-*` tag's suffix is not validated, and a `"` in it would change the query. Fix: `--arg`-style filtering in Python on the listed JSON.

## Proofs of origin against the old file (READ)
- GitHub attestation of every asset, `.crate` files among them: made by `actions/attest` on `release-assets/*` in stage 2 (stage 1's files also in stage 1); each file and `SHA256SUMS` verified with `gh attestation verify` before upload; a missing one fails the step. Same as before.
- PyPI: `astral-sh/attest-action` makes each `.publish.attestation`, `publish` refuses a wheel without one, `uv publish` sends both; `verify-pypi` reads each wheel's digest, address and provenance (retried on absence, failed on difference) and verifies each bundle with `pypi_attestations`. Same as before, with the digest read per wheel now.
- npm: eleven packages, each the attested `.tgz` itself (`npm publish <file> --provenance`), stronger than the old file's re-pack of a folder; `readback` requires `dist.integrity` to be the attested file's SHA-512 and an SLSA statement naming it, this repository, the tag's ref and the workflow path (finding 5: the last three are unchecked by any test).
- crates.io: the four `.crate` files by exact name, repacked and compared byte for byte before `cargo publish`; each checksum read back. Same as before.
- `SHA256SUMS`: listed, attested, uploaded, and after publishing every asset is downloaded and compared both ways. Nothing is weaker than before, except the confirmation's run check (finding 16).

## Registry fields written from memory (INFERRED; the first release tests them)
npm: the full packument at `/<name>` with `versions.<v>.dist.integrity` and `dist.attestations.url` under `https://registry.npmjs.org/`; the bundle's `attestations[].predicateType`, `bundle.dsseEnvelope.payload` (base64 in-toto statement), `subject[].digest.sha512` (hex), `predicate.buildDefinition.externalParameters.workflow.{repository,ref,path}`; a 404 for an unknown package; the `repository.url` rule of finding 3. crates.io: `/api/v1/crates/<c>/<v>` answering `version.checksum`, and 404 for an unknown version. PyPI: `/pypi/<p>/<v>/json` with `urls[].{filename,digests.sha256,url}`; `/integrity/<p>/<v>/<file>/provenance` with `attestation_bundles[].publisher.{kind,repository,workflow,environment}`; `uv publish` taking the attestation file as a positional argument (the old file passed `dist-wheels/*`, so the same assumption). GitHub: release assets' `digest` as `sha256:<hex>`; `gh release upload/edit/download` finding a draft by its tag.

## Runners this machine is not (READ; each doubt INFERRED)
`unzip` on Windows Git Bash (finding 8); `bunx` (finding 2); Python's processor on `windows-11-arm` (finding 11); BusyBox `tar --strip-components` in Alpine and `tar` in the AlmaLinux 8 image (`container_check.sh:43`, `:59`); Docker on `ubuntu-24.04-arm`; `pwsh` on `windows-11-arm`; Node and npm on `windows-11-arm`; npm tolerating 404s for the root's nine other optional packages online (offline it does, per `test_npm.py`). The `sha256sum` fallback, BSD `find -maxdepth/-mindepth`, `awk -F '\t'`, `tr -d '\r'` on Python's output, arrays that are never empty under `set -u`, process substitution and `shasum -c -` hold on bash 3.2 and BSD tools. `touch -d "@…"` is a silent no-op on macOS and Windows, as before.

## Constitution checks
- §4: pins by URL and SHA-256 in `guests/SHA256SUMS` (where each digest was read from is not recorded and could not be checked here); downloads verified before use except finding 14; no artifact in git; no code file names a specification, review or `context/` path (READ, a scan of the added lines); no text calls Android experimental or untested (READ). Every `uses:` is pinned by commit; all 21 checkouts carry `persist-credentials: false`; no `${{ }}` inside a `run:` (EXECUTED, a scan). `id-token: write` only in the two attest jobs, `publish-pypi` and `publish-npm`; each environment is on exactly the job that holds its secret (READ). Structure: no change to `src/` or `crates/`; not structural.
- §7: nothing tripped. No news file or CHANGELOG edit, per the owner's ruling of 2026-12-16.

## Disposition (filled in by the author, then confirmed by the reviewer)

The author's answers, in fix commit `856a0c2` unless a finding says "answered". Each new check was seen failing first. Each was run against `8478a7c`'s file, or the file was mutated, saved, restored by copy and compared.

1. **H1, fixed.**
   - A `chmod 755` now comes before each run of a downloaded command:
     - `test-hosted`'s bare binary, and its Windows closed-pipe step;
     - `verify-w3`'s `$cmd`;
     - `container_check.sh`, which copies the bare binary into `$work` and makes the copy runnable, since the mount is read-only;
     - `post-publish-confirm`'s unpacked command.
   - `pack` already set the mode on its copies. The emulator script already runs `chmod 755` on the device.
   - New check: `test_every_downloaded_command_is_made_executable_before_it_runs`, with its self-test `test_the_chmod_check_sees_a_run_with_no_chmod`.
     - It follows each command downloaded from `packed-*`, `built-*` or `signed-*` through assignments, `for` loops and `cp`, and into the `release/*.sh` scripts a step runs with their arguments.
     - It failed on `8478a7c`'s workflow ("test-hosted runs ['$binary', '$binary'] with no chmod").
     - Dropping the container's `chmod` fails it ("test-containers runs ['$work/wasiverse']"); so does dropping `verify-w3`'s.
2. **H2, fixed.** `bun x --bun wasiverse --version`. The check asserts that literal and that `bunx` appears nowhere in `test-hosted`. The old literal fails it.
3. **M3, fixed.**
   - New `release/npm_release.py repository --dir --root --repository [--strict] [--summary]`. It reads `package/package.json` in every file of the set and compares `repository.url` with `https://github.com/<repository>`, with `git+`, `.git` and a trailing slash stripped and case folded.
   - Stage 2 runs it after the sums and before the attestations. It is `--strict` (an error naming the package and both addresses) only when `PUBLISHING` is true, meaning a tag with `ENABLE_WASIVERSE_PUBLISH`. On a dispatch each difference goes to the summary page and the step passes.
   - Checks: `test_every_npm_package_names_the_repository_that_publishes_it` (failed first: no such function) and `test_the_npm_set_names_this_repository_before_the_attestations` (failed on `8478a7c`).
   - Today all eleven packages (the main one and ten platform packages) name `ClayGendron/wasi-python` (READ). A dispatch from the renamed repository will show eleven summary lines until 234 moves the fields. A tag would be refused before anything is attested.
4. **M4, fixed by the code owner's ruling.**
   - On `class_a_runner`, stage 2 still writes `ARCHIVE_SHA256SUMS` but renders no install script and no package manifest. It writes three summary lines instead:
     - no `install.sh`/`install.ps1`;
     - no Homebrew, Scoop or winget manifest (each route stays on the last `wasiverse-v*` release until the next one);
     - `cargo binstall` builds this version from source.
   - Decision 12 has the amending sentence. "The owner's choices" holds the open item: whether a runner lane should release under `wasiverse-v<version>`, which needs the workflow to create that tag.
   - Check: `test_a_runner_lane_renders_no_install_script_or_package_manifest`, which failed on `8478a7c`.
5. **M5, fixed.**
   - The loopback registry gains the faults `repository`, `ref` and `workflow` for npm's SLSA statement, and `repository`, `workflow` and `environment` for PyPI's publisher.
   - New rehearsal cases: npm has 10 in all, PyPI 9. New parametrized cases sit in `test_npm_read_back_fails_naming_the_package` and `test_pypi_read_back_fails_naming_the_wheel`.
   - The reviewer's three mutations, each restored by copy (`cmp` equal after):

| Mutation | Result | Cases that went red |
|---|---|---|
| npm `and wf.get("ref") == ref` → `and True` | 2 failed, 37 passed | `test_npm_read_back_fails_naming_the_package[ref-…]` and `test_npm_rehearsal_passes` |
| npm's repository comparison → `and True` | 2 failed, 37 passed | `…[repository-…]` and `test_npm_rehearsal_passes` |
| PyPI `and _same(publisher.get("repository"), repository)` → `and True` | 2 failed, 37 passed | `test_pypi_read_back_fails_naming_the_wheel[repository-…]` and `test_pypi_wasiverse_rehearsal_passes_and_each_case_names_the_wheel` |

6. **M6, fixed.**
   - `rust-core`'s `timeout-minutes` is now 45.
   - The Windows leg no longer runs the notices script, the maturin venv, `maturin build` or the wheel install. It keeps `uv sync --group dev` and pytest.
   - `test_install_ps1.py` and `test_broken_pipe.py` import no binding. Their imports from `_fixtures` and `_install` bring no autouse fixture, and `_install`'s one `import wasiverse` is inside `stale_install_reason`, which neither calls.
   - Shown here with `build/venv231`, where `import wasiverse` fails with `ModuleNotFoundError`: both files collect and run (2 passed, 16 skipped for the absent PowerShell).
   - The CI check now also asserts no `maturin` or `third_party_notices` on the leg and a limit of at least 45. It failed before the edit.
7. **M7, fixed.**
   - `read_record` refuses a `file` that is not a list and an entry that is not a table.
   - The line is `the device record for <tag> could not be read: <path>: <fault>`, and the exit is 0.
   - Check: `test_a_record_in_another_shape_is_named_and_exits_0` with one table, a string and a list of strings. All three failed first (exit 1, traceback).
8. **L8, fixed.**
   - `post-publish-confirm` now has setup-uv, each row's checksum copied from `test-hosted`, `UV_PYTHON_DOWNLOADS: never`, and `py -m zipfile -e`.
   - Check: `test_the_confirmation_reads_the_json_and_unpacks_with_python` (no `unzip`), which failed on `8478a7c`.
9. **L9, fixed.**
   - `said(text, output)` compares with all whitespace removed. Every error-text check in `test_install_ps1.py` uses it.
   - `test_a_message_the_host_wraps_still_matches` runs on any host and failed first (`said` undefined).
   - No `exit` was added to the script.
10. **L10, answered.**
    - The musl addon is linked at `build-runners` lines 884–885.
    - The Alpine legs of `test-containers` load that `.node` before anything is attested or published. The step is "Run the packed files in the container, its image pinned by digest" (`wasiverse-release.yml:1464`). Inside it, `container_check.sh` requires the addon to load under Node (`:71`, "the addon did not load under Node") and under Bun (`:77`).
    - A `.node` that needs glibc fails there and holds stage 2. The fix the review names (`musl-gcc` as the linker, or zigbuild) is taken then.
11. **L11, answered.** Not knowable here. It is the first item after the dispatch run in the specification's landing notes.
12. **L12, fixed.**
    - The publish step sets a trap that removes `~/.npmrc` on every exit. It writes `//registry.npmjs.org/:_authToken=${NODE_AUTH_TOKEN}` literally, so the file holds no token, then publishes.
    - The read-back is its own step. It has no token in its environment and fails if `~/.npmrc` is still there.
    - Check: `test_the_npm_token_lives_in_the_publish_step_alone`, which failed on `8478a7c`.
13. **L13, fixed.**
    - The emulator step passes `BINARY` and `FROM` through `env:`, and its `script:` reads `"$BINARY" "$FROM"`.
    - Check: `test_no_expression_reaches_a_shell_but_through_env` covers every `run:`, `script:` and `pre-emulator-launch-script:`. It failed on `8478a7c`.
14. **L14, answered.**
    - Alpine's `apk add libstdc++ libgcc` and the emulator action's SDK, emulator and platform tools are test tools inside a throwaway container and emulator. They are not inputs of any released file.
    - The images and the system image are pinned by digest and hash.
15. **L15, fixed.**
    - `publish_common.fetch_url` follows a redirect only to the same scheme, host and port. It reads at most `MAX_BODY` (32 MiB) and raises `Wrong` past it.
    - `publish_each` and `read_back` turn `ValueError`, `TypeError`, `AttributeError`, `KeyError` and `IndexError` from an answer into "the registry's answer is not in the shape it documents (…)", never a traceback.
    - Checks:
      - `test_a_read_follows_a_redirect_only_on_its_host_and_caps_the_body`, against a loopback server for same host, other host, other scheme, and over the cap;
      - `test_npm_read_back_fails_naming_the_package[shape-…]`, using the loopback registry's new `shape` fault.
    - Both failed with `8478a7c`'s `publish_common.py` swapped in.
16. **L16, fixed.** The confirmation parses the JSON and requires `exit_code == 0`, `stdout == "42\n"`, `compiled == 0` and `loaded == 1`. Same check as item 8.
17. **L17, answered.**
    - The release's `install.ps1` check (`wasiverse-release.yml:1389`) is a check of the script.
    - The packed archive is checked by these lines:
      - `pack`'s `release/archives.py same` (`:1182`): the command inside the archive, the npm package and the wheel is the bare binary byte for byte, plus the wheel's mode and RECORD.
      - `test-hosted` runs that bare binary.
      - `container_check.sh:46–47` unpacks the `.tar.gz` and runs its command on the Linux rows.
      - `post-publish-confirm` (`:2261`, unpacking at `:2286–2287`, running at `:2292`) downloads the published archive on all six hosted systems, checks it against `SHA256SUMS` and runs it.
18. **L18, fixed.**
    - `github_release.find` lists every release with `gh api --paginate` and no `--jq`. It parses each page's JSON array and compares `tag_name` in Python.
    - Check: `test_the_tag_is_matched_in_python_never_inside_a_filter` uses a tag holding `"`. The stand-in `gh` refuses a `--jq` and returns two pages. That test and three others failed first (4 failed).

**Where the pins in `guests/SHA256SUMS` came from.** All were READ on 2026-12-17 between 15:32 and 15:57 UTC, once each, with a plain client and no account. None is from memory. Each pinned line was compared with the saved answer when it was written.
- `alpine-3.24.4` `f59abe65…` and `almalinux-8.10-20261114` `768bedc3…`: the `Docker-Content-Digest` header of `registry-1.docker.io/v2/library/alpine/manifests/3.24.4` and `…/almalinux/manifests/8.10-20261114`, with an anonymous pull token (the digests read from the response headers in the build session; the tag lists saved).
- Node v22.24.0 glibc x64 and arm64: `https://nodejs.org/dist/v22.24.0/SHASUMS256.txt`. Musl x64 and arm64: `https://unofficial-builds.nodejs.org/download/release/v22.24.0/SHASUMS256.txt`. Both saved; all four lines match.
- Bun 1.2.14, seven files: `https://github.com/oven-sh/bun/releases/download/bun-v1.2.14/SHASUMS256.txt`, saved; all seven match. Bun publishes no Windows arm64 build.
- CPython 3.13.14+20260718, four Linux triples: `https://github.com/astral-sh/python-build-standalone/releases/download/20260718/SHA256SUMS`, saved; all four match.
- `android-sysimg-x86_64-34_r04.zip` `b57f6386…`: the SHA-1 `5f6a249f…` was read from `https://dl.google.com/android/repository/sys-img/android/sys-img2-3.xml` (saved; the SHA-1 appears in it). The zip was downloaded once and hashed as a stream to SHA-1 (matching) and SHA-256, and not kept.
- NDK r27c: unchanged from before 231.
- The emulator action's commit `a421e438…` came from `git ls-remote` of its repository (saved).
- uv 0.13.5's two macOS checksums came from the release's `.sha256` files (saved).

**Counts at `856a0c2`** (EXECUTED; `build/venv231`, `--no-sync`, `WASIVERSE_REQUIRE_RELEASE_LINT=1`, private basetemp):
- The lint job's five check files plus `test_install_ps1.py`, `test_broken_pipe.py` and `test_conformance_programs.py`: 145 passed, 16 skipped (PowerShell absent).
- `tests/lint`: 14 passed.
- actionlint on both workflows: clean. shellcheck on `release/*.sh` and `guests/download.sh`: clean.
- ruff check and format: clean.
- `mypy --strict` on the six release modules touched, other than `pypi_readback.py`: clean. `pypi_readback.py` keeps its three errors from before 231.
- Rehearsals: npm 10 cases, crates 5, PyPI (wasiverse) 9, each exit 0.

### After the second round: findings 19 and 20, and the rebase onto 234 (2026-12-17)

**The rebase** (EXECUTED). `git rebase 9cd1b82` replayed the branch's ten commits onto 234's tip with one conflict, in `.github/workflows/wasiverse-ci.yml`'s `lint` job:
- 234 had added `uv run pytest tests_wasiverse/test_front_pages.py -q` as the last line of "Python lint and format checks".
- 231 had added the step "The release workflow's order and flags, actionlint and shellcheck, and the publish rehearsals" right after that step.
- Both are kept: 234's line ends the first step, and 231's step follows it unchanged.

Every other file merged without a conflict. That includes `pyproject.toml`, which keeps `readme = "wasi-python/README.md"` and 231's `release-lint` group. The files the brief expected to conflict were either not touched by 231 or touched in places 234 did not change. The fix commit `856a0c2` is now `811d373`, and the Disposition commit `9bbf7ac` is now `2a5239f`.

**The address move** (in `9a0063c`). After the rebase, 231's own files already named the new repository nearly everywhere:
- The workflow takes the repository from `${GITHUB_REPOSITORY}`.
- The npm and wasiverse-PyPI rehearsals were already written with `ClayGendron/wasiverse`.
- The npm manifests, the binstall metadata and the docs are 234's files, not 231's.

`tests_wasiverse/test_front_pages.py` failed on one line, the fixture in `test_every_npm_package_names_the_repository_that_publishes_it` that named `https://github.com/ClayGendron/wasi-python.git` as the wrong repository (1 failed, 20 passed). That fixture now names `https://github.com/someone-else/wasiverse.git`, and the file passes whole (21 passed) with no file added to its exclusion lists.

New check: `test_the_tree_s_npm_packages_name_the_repository_that_releases_them`. It packs each of the tree's own eleven `package.json` files and runs stage 2's repository check against `ClayGendron/wasiverse`.
- It passes on 234's manifests.
- It reports eleven problems on `353453a`'s manifests, which named `ClayGendron/wasi-python` (EXECUTED, the same functions run on those files extracted with `git archive`).

231's specification gives the owner no address to type: its environments, publishers and `gh` lines name no repository. So no text there moved.

What still names the old address in the files 231 touches (`git diff --name-only 9cd1b82..HEAD`), and why each is right:
- `pyproject.toml`: wasi-python's own project URLs.
- `release/pypi_readback.py`: `REHEARSAL_REPOSITORY`, the wasi-python wheel's own read-back.
- `context/specifications/229-…`: history.
- This review: quotations.

**19, fixed** (in `9a0063c`).
- `wasiverse_publish` catches `common.SHAPE_ERRORS` beside `Wrong` around its listing. The line is `FAIL: PyPI's list of <version>: the registry's answer is not in the shape it documents (<Type>); nothing was published`, with exit 1.
- `wasiverse_readback` reads the confirmed wheels' addresses inside a `try`. A `Wrong` or a shape fault ends as `FAIL: the confirmed wheels' addresses could not be read: …`, with exit 1.
- The PyPI stand-in gains `listing = (kind, n)`, which makes the version's listing wrong from its n-th request on. `shape` lists strings, `redirect` sends a 302 to `localhost`, and `big` sends a 64 KiB body against a cap lowered to 1024.

Two parametrized checks cover the three kinds each:
- `test_pypi_publish_names_a_listing_it_cannot_read` uses the first listing.
- `test_pypi_read_back_names_a_last_listing_it_cannot_read` uses the fourth listing, after both wheels are confirmed.

Seen failing first (EXECUTED): with the old `pypi_readback.py`, `publish[shape]` and all three `readback` cases failed with an `AttributeError` or an uncaught `Wrong`. `publish[big]` and `publish[redirect]` already passed, since the existing `except Wrong` covered them. After the fix, all six pass.

**20, fixed.** The landing notes' list gains the five items, and the `windows-11-arm` Python line now names `post-publish-confirm`.

**Counts after the rebase** (EXECUTED; `build/venv231`, `--no-sync`, a private basetemp):
- `test_front_pages.py`: 21 passed.
- The lint job's three files with `WASIVERSE_REQUIRE_RELEASE_LINT=1`: 89 passed.
- `test_ci_python_set`, `test_ci_classifier`, `test_install_ps1`, `test_install_page`, `test_package_manifests`, `test_broken_pipe` and `test_conformance_programs`: 81 passed, 16 skipped (PowerShell absent).
- `tests/lint`: 14 passed.
- ruff check and format on `release` and `tests_wasiverse`: clean. actionlint on both workflows and shellcheck on `release/*.sh`: clean.
- Rehearsals: npm 10 cases, crates 5, PyPI (wasiverse) 9, each exit 0.
- `mypy --strict` on the two changed modules: only `pypi_readback.py`'s three errors from before 231.

## Verdict
Lands, as signed after the rebase onto 234 (the last section): findings 1 to 20 are closed.

The first round's verdict, kept for the record: does not land yet: findings 1 and 2 make every run that builds the host files red before it can publish, and findings 3 to 7 each need a fix or a ruling in 231's text before the first tag.

## Second round, 2026-12-17

- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** fix commit `856a0c2` and the Disposition in `9bbf7ac`, read whole as new code (`git diff 8478a7c..856a0c2`, 13 files), against the code owner's rulings on findings 3, 4 and 6 as the coordinator relayed them.
- **Re-ran** (EXECUTED; `build/venv231`, `--no-sync`, its `bin` first on `PATH`, `WASIVERSE_BASE_URL=http://127.0.0.1:9`, a private `--basetemp`): `test_release_publish.py`, `test_release_workflow.py`, `test_release_archives.py`, `test_install_ps1.py`, `test_install_sh.py`, `test_broken_pipe.py`, `test_wheel.py` → 170 passed, 19 skipped (16 PowerShell absent, 3 no wheel), and `test_install_ps1.py` collected with no binding in the venv; `tests/lint` → 14 passed; actionlint on both workflows, shellcheck on `release/*.sh` and `guests/download.sh`, ruff check and format → clean; rehearsals → npm 10 cases, crates 5, PyPI (wasiverse) 9, each exit 0. Each matrix row's `uv_checksum` in `post-publish-confirm` equals `test-hosted`'s for the same platform (EXECUTED, a YAML read).
- **Mutations** (EXECUTED; each file copied aside, mutated, copied back, SHA-256 equal after; `git status --porcelain` empty after all):

| Mutation | Result |
|---|---|
| npm `and wf.get("ref") == ref` → `and True` | 2 failed: `…[ref-…]`, `test_npm_rehearsal_passes` |
| npm repository comparison → `and True` | 2 failed: `…[repository-…]`, `test_npm_rehearsal_passes` |
| PyPI `and _same(publisher.get("repository"), repository)` → `and True` (2 places) | 2 failed: `…[repository-…]`, the wasiverse rehearsal check |
| npm `and wf.get("path") == WORKFLOW_PATH` → `and True` | 2 failed: `…[workflow-…]`, `test_npm_rehearsal_passes` |
| PyPI environment comparison → `and True` (2 places) | 2 failed: `…[environment-…]`, the wasiverse rehearsal check |
| emulator `script:` given `${{ steps.stage.outputs.binary }}` again | 1 failed: `test_no_expression_reaches_a_shell_but_through_env` |
| `pre-emulator-launch-script:` given `${{ github.ref }}` | 1 failed: the same check |
| `container_check.sh`'s `chmod 755 "$work/wasiverse"` → `true` | 1 failed: `test_every_downloaded_command_is_made_executable_before_it_runs` |
| `post-publish-confirm`'s `chmod 755 "$cmd"` removed | stays green (2 passed); see finding 1 |

- **Probes** (EXECUTED): four malformed device records (one `[file]` table, `file = "x"`, `file = [1, 2]`, `file = [[1]]`) each print "could not be read: <path>: <fault>" and exit 0; a loopback server answering 301 on its own host and 302 to another host, read through `read_back` with the real `fetch_url`: the first is followed (exit 0), the second ends "FAIL: pkg: … redirected to http://localhost:9/x, off its scheme or host", exit 1, with no retry and no sleep; two stand-in fetches against `pypi_readback.py`'s wasiverse mode (finding 19).

### Each finding
1. **Closed.** Every place a command that came through an artifact runs was read (READ, a grep of every `incoming/` path and every `"$…" --version|download|run` in the workflow, and the scripts the steps call): `pack` copies and `chmod 755`s before packing and runs nothing; `test-hosted`'s bare binary and its Windows closed-pipe step now `chmod 755`; `verify-w3`'s `$cmd` now does; `container_check.sh` copies into `$work` and `chmod 755`s the copy; the emulator script `chmod 755`s on the device after `adb push`; the wheels and `.tgz` files carry their modes inside the archive; `post-publish-confirm` gets its file from `gh release download`, not an artifact, and `tar` keeps the mode, so its new `chmod` is belt and braces (on Windows the mode is not read) and the check does not cover it, rightly, since it follows artifact downloads only (EXECUTED: removing it stays green). The `py -m zipfile -e` unpack is `python -I -m zipfile -e <zip> <dir>` through `uv run --no-project`, the CLI's documented form (READ). The check fails for the right reason (EXECUTED, the container mutation above).
2. **Closed.** `bun x --bun wasiverse --version` (READ); whether it runs from the pinned zip is in the landing notes.
3. **Closed per the code owner's ruling.** `npm_release.py repository` compares each `.tgz`'s `package/package.json` `repository.url` with `https://github.com/${GITHUB_REPOSITORY}`, stripped of `git+`, `.git` and a trailing slash and case folded; it runs in stage 2 before `actions/attest`, `--strict` only when the ref is a tag and `ENABLE_WASIVERSE_PUBLISH` is `'true'`, otherwise a summary line (READ; the step-order check passes, EXECUTED). `"${strict[@]}"` with an empty array is safe under `set -u` on the stage-2 runner's bash 5 (READ). The address itself is not raised, as the ruling says.
4. **Closed per the code owner's ruling.** On `class_a_runner` the sums step writes `ARCHIVE_SHA256SUMS` and three summary lines and stages no install script or manifest (READ). Nothing later expects them: the final `SHA256SUMS` is made from whatever is staged; the release notes name no install script; `github_release.py`'s `wanted`, `check` and `post-publish-*` read `SHA256SUMS` alone; no other step names `install.sh`, `install.ps1`, a manifest or `package-manifests` (READ, a grep). `plan-lane` emits `lane=class_a_runner` for `sec-runner` tags and dispatches (READ). Decision 12's amendment and the open owner's choice say what the code does (READ).
5. **Closed.** The three mutations that stayed green in round 1 now each turn 2 checks red, and so do the path and environment comparisons (EXECUTED, table above).
6. **Closed.** `timeout-minutes: 45`; the leg no longer builds the binding (READ). `test_install_ps1.py` imports `_fixtures`, `_install` and `test_install_sh` (which imports `test_release_archives`); none imports `wasiverse` at module level, and there is no `conftest.py` in `tests_wasiverse` or at the root; `_install`'s `import wasiverse` sits in a function this file does not call, and `import wasmtime` in `DemoCatalogue` is a main dependency `uv sync` installs (READ; collection without the binding EXECUTED). Its `built_command()` runs `cargo build -q -p wasiverse`, which the closed-pipe step has just built (READ). The leg's time is in the landing notes.
7. **Closed.** EXECUTED, the four probes above.
8. **Closed.** `setup-uv` with each row's checksum, `UV_PYTHON_DOWNLOADS: never`, and `py -m zipfile -e` (READ). Whether the Windows images' own Python serves `uv run --no-project` is a run's to show (INFERRED; see finding 20).
9. **Closed.** `said()` compares with all whitespace removed, at every message check (READ); its own check runs here (EXECUTED). Windows PowerShell 5.1 has still run nothing.
10. **Closed by the answer.** The Alpine legs load the musl `.node` under Node and Bun before anything is attested (READ, `container_check.sh`).
11. **Closed by the answer.** In the landing notes.
12. **Closed.** The token reaches only the publish step; `~/.npmrc` holds the literal `${NODE_AUTH_TOKEN}` (a single-quoted `printf` format with no `%`), written under `umask 077` after an `EXIT` trap that removes it; the read-back step has no secret and refuses if the file is still there (READ). No `setup-node` step writes a `NPM_CONFIG_USERCONFIG` that would hide `~/.npmrc` (READ). That npm expands the variable from its environment is npm's documented behaviour (INFERRED).
13. **Closed.** No `${{ }}` reaches `run:`, `script:` or `pre-emulator-launch-script:` in the release workflow (EXECUTED, a YAML scan of every `with:` too: the only other expressions feed cache keys, artifact names and paths, and `setup-uv`'s checksum, none of which a shell reads). The check iterates every step of every job and fails on each key (EXECUTED, two mutations). That the action passes the step's `env:` to its `script:` is in the landing notes.
14. **Closed by the answer.** Test tools in a throwaway container and emulator, not inputs of a released file.
15. **Closed, with finding 19.** `_SameHost` refuses a redirect off the scheme, host or port by raising `Wrong`, which urllib does not catch and which is not an `OSError`, so it leaves `fetch_url` as `Wrong` (READ; EXECUTED end to end through `read_back`: a named failure, no retry). The body is read with `read(MAX_BODY + 1)` and refused past 32 MiB (READ). `publish_each` and `read_back` name a shape fault (READ; the `shape` case EXECUTED). A shape fault in an upload callback would be named as the registry's too; it still stops the run (INFERRED; harmless).
16. **Closed.** The heredoc's lines sit at the block's own indentation, so YAML leaves them at column 0 and the `PY` terminator alone on its line (EXECUTED: the step's `run` read back through `yaml.safe_load` and shellcheck clean). `stats.loaded` counts each module deserialized from the on-disk cache (`crates/wasiverse-core/src/cache.rs:359`), and `emit_run_output` reports it (`crates/wasiverse/src/run.rs:561-573`), so a precompiled first run is `compiled 0, loaded 1`, the same assertion `verify-w3` makes (READ). `emit_run_output` prints the JSON with `to_string_pretty`, so the old grep for `"stdout":"42\n"` with no space could never have matched: the fix also repairs a confirmation that would have failed every time (READ).
17. **Closed by the answer.** The packed archive is run by `test-hosted`, the containers and the confirmation.
18. **Closed.** `find` lists without `--jq` and compares `tag_name` in Python; `_listed` reads one array per page with `raw_decode`, so it reads both concatenated pages and a single merged array; a decode error becomes `ReleaseError` (READ; its check EXECUTED). What `gh api --paginate` prints for an array is a run's to show (INFERRED; see finding 20).

### New findings
19. **Low: `pypi_readback.py`'s wasiverse mode reads PyPI twice outside the handlers** (`release/pypi_readback.py:340`, `:431`) — `wasiverse_publish` calls `_listed` inside a `try` that catches `Wrong` alone, and `wasiverse_readback` calls `_listed` again after `read_back` succeeds, with no `try`. Failure: a `urls` entry that is not an object ends `publish` with an `AttributeError` traceback before any upload (EXECUTED); a refused redirect, an over-cap body or a shape fault on the second listing ends `readback` with a traceback after every wheel was confirmed (EXECUTED: "ok: … provenance", then `Wrong` uncaught). Both fail closed and publish nothing wrong; neither retries. Fix: catch `common.SHAPE_ERRORS` with `Wrong` around the first, and wrap the second the same way, printing a `FAIL:` line.
20. **Low: the landing notes' list of what only a run can show misses five things this review INFERRED** (`context/specifications/231-…md`, Landing notes) — npm's rule that `repository.url` match the provenance's repository, and whether npm compares it case-folded as the new check does; npm reading `${NODE_AUTH_TOKEN}` in `~/.npmrc` from its environment; `gh api --paginate`'s output for a list of releases; that PyPI, npm and crates.io answer the read-backs without a redirect off their host; and that a re-run of failed jobs keeps the packed artifacts and their bytes. Also, the `windows-11-arm` Python item names `pack` and `test-hosted` but not `post-publish-confirm`, which now runs Python there too. Fix: add the lines; it touches only `context/`.

### Verdict
Lands: findings 1 to 18 are closed, by a fix read and in most cases executed or by an answer that holds, and the two new findings are Low, fail closed, and need no second signing to land.

## After the rebase onto 234, 2026-12-17

- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `9a0063c` as new code, `05e9f0c`, and the rebase of the series from `353453a` onto `9cd1b82` (234 built).
- **The rebase lost no line** (EXECUTED): `git range-diff 353453a..df5f3fb 9cd1b82..faa0197` shows nine of ten commits identical, and the tenth (`27bbc46`) differs only in context, where 234's `test_front_pages.py` line now sits beside 231's new step in the `lint` job. The `-U0` line changes of `git diff 353453a df5f3fb` and `git diff 9cd1b82 faa0197` are identical over the whole tree, so 231's side is whole and no line of 234's is removed. `wasiverse-ci.yml`'s `lint` job keeps `tests/lint`, the two CI checks and 234's `test_front_pages.py` line, then 231's release-lint step (READ). `release/install/install.ps1`, `pyproject.toml` and `wasiverse-release.yml` carry the same 231 lines as before; `release/package_manifests.py` and `docs/wasiverse/install.md` have no 231 lines (EXECUTED, the same comparison).
- **Addresses** (READ): all eleven npm manifests name `https://github.com/ClayGendron/wasiverse.git`, its `/issues` and `https://claygendron.github.io/wasiverse/`, and `test_the_tree_s_npm_packages_name_the_repository_that_releases_them` passes on them (EXECUTED). In the files 231 touches, the old address remains only in lines older than 231: `pyproject.toml`'s wasi-python URLs and `pypi_readback.py`'s `REHEARSAL_REPOSITORY` (both from `d4761c4`, by `git blame`), and refusal patterns in `test_ci_python_set.py`. `pypi_readback.py`'s wasiverse mode names no address; it takes the repository as an argument. The workflow takes it from `${GITHUB_REPOSITORY}`.
- **What the address check does not read** (READ, `tests_wasiverse/test_front_pages.py`): it matches only `ClayGendron/wasi-python` and `claygendron.github.io/wasi-python` in tracked files, and skips whole files that stay wasi-python's, among them `release/pypi_readback.py`, which now also holds 231's wasiverse mode, and `pyproject.toml`. It does not see an address built at run time (`${GITHUB_REPOSITORY}`, the rendered install scripts and package manifests, the `.tgz` files' `package.json`), nor a stale release name in another form. Stage 2's own repository check covers the `.tgz` files at run time.
- **Ran** (EXECUTED; `build/venv231`, `--no-sync`, a private basetemp): `test_release_publish.py`, `test_release_workflow.py` and `test_front_pages.py` → 100 passed; ruff check and format on `release` and `tests_wasiverse` → clean. Kept light, as asked; the owner's runs are not repeated.
- **Mutations** (EXECUTED; each restored by copy, SHA-256 equal, `git status --porcelain` empty after), on `-k listing` (six cases):

| Mutation in `release/pypi_readback.py` | Result |
|---|---|
| `wasiverse_publish`'s new `except common.SHAPE_ERRORS` → `except ZeroDivisionError` | 1 failed: `publish…[shape]` |
| `wasiverse_readback`'s `except common.Wrong` → `except ZeroDivisionError` | 2 failed: `read_back…[big]`, `…[redirect]` |
| `wasiverse_readback`'s `except common.SHAPE_ERRORS` → `except ZeroDivisionError` | 1 failed: `read_back…[shape]` |
| that handler's `return 1` → `return 0` | 1 failed: `read_back…[shape]` |

- `publish[big]` and `publish[redirect]` stay with the older `except common.Wrong`, which was already there and catches them (READ).

### Findings 19 and 20
19. **Closed.** `wasiverse_publish` now names a shape fault in its listing, and `Wrong` (a refused redirect, an over-cap body) was already named there; both return 1 before `publish_each`, so nothing is uploaded (READ; the checks assert `uploads == []`, EXECUTED). `wasiverse_readback` returns `read_back`'s code at once when it is not 0, and reads the addresses inside a `try` that names `Wrong` and a shape fault and returns 1; a second listing that answers 404 gives `{}`, and the `KeyError` that follows is a shape fault, so it is named too (READ). `keep` runs only after the listing is read whole, so no address line is written from a failed read and no path returns 0 after one (READ). The stand-in's `MAX_BODY` patch reaches the module `pypi_readback` uses, since the `big` cases name "more than 1024 bytes" (EXECUTED).
20. **Closed.** The landing notes now hold the five items, and the `windows-11-arm` Python line names `post-publish-confirm` (READ, `git show 05e9f0c`).

### Changes to this file
- The first `## Verdict` line, which `release/ci_plan.py`'s `_verdict` reads for the `review` check, now begins "Lands" and keeps the first round's words after it. The second round's `### Verdict` was not read by that check (READ, `release/ci_plan.py:730-740`).

No new findings. The verdict stands: Lands.

## After the joined run, 2026-12-17

- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `2a2a94e` on `claude/gracious-thompson-oz1qg2` (234, then 231, then 233, then this fix), in the main tree, which I changed in nothing but this file and where I mutated nothing.

**The parse is unchanged** (READ): `from email.parser import BytesParser` and `from email.policy import HTTP as HTTP_POLICY` bind the same class and the same policy object that `email.parser.BytesParser` and `email.policy.HTTP` named, and the one use, `BytesParser(policy=HTTP_POLICY).parsebytes(raw)`, is the same call. `test_release_publish.py`, which drives the loopback registries' PyPI upload through that parse, passes (EXECUTED, 53 passed).

**The curl line is stricter, nothing else** (READ): the plan step's registry probe gains `--proto-redir '=https'` beside `--proto '=https' --tlsv1.2`; a redirect to `http://` now fails the request, and the step already refuses any answer but 404.

**What the two rules scan** (READ, `tests/checks/test_rules.py:25-30` and `:2102-2110`): the duplicate-name rule reads `.py` files under `tests/`, `src/`, `scripts/` and `release/`; the curl rule reads `scripts/` and `.github/workflows/*.y*ml`. Both pass on the joined tree (EXECUTED: `tests/checks/test_rules.py`, 152 passed, 4 skipped).

**Outside their reach, nothing they would refuse**: `duplicate_name_hits` run on the 72 `.py` files under `tests_wasiverse/`, `guests/`, `conformance/` and `python/` finds none (EXECUTED, from a script in the scratchpad); every other `curl` in 231's or 233's files (`release/install/install.sh:406`, `:409`, and `guests/download.sh:62`) already carries `--proto-redir '=https'` and `--tlsv1.2` (READ).

**Ran** (EXECUTED): the two files above with `WASI_PYTHON_ARTIFACTS=/home/user/wasi-python/build/artifacts`, `--no-sync`, `-p no:cacheprovider` and a private basetemp, deleted after; `tests/lint` after this edit. `2a2a94e`'s trailer names the coordinating session's model, which is the coordinator's to judge (READ).

No new findings. The verdict stands: Lands.
