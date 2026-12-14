# Independent re-review of `wasiverse-build`

- **Date:** 2026-12-14
- **Reviewer:** an agent (Claude), session https://claude.ai/code/session_01BD1pVJd5gDi1D1K5mnMpP7; not the author
- **Reviewed:** `origin/wasiverse-build` at `55f28be`: the eight commits `523b004..55f28be` that answer the first independent review (`context/reviews/wasiverse-build-independent-review-2026-12-14.md`, read at `f899ad8`). 114 files, 11,994 added lines. The builder's two new reviews, `wasiverse-0.1.0-security-review-2026-12-14.md` and `wasiverse-0.1.0-structural-review-2026-12-14.md`, were read as claims.
- **Run:** Wasiverse CI `49364937213` on `5092219`, the last code commit: success. The Rust workspace job is green on ubuntu-24.04, macos-15 and windows-2025. The CLI, Python, Node and Bun, and conformance jobs are green on Ubuntu, the only system they run on. The guest job was skipped by the path classifier. Run `49368713120` on `55f28be` is green and ran only lint. In this range, runs on `523b004` and `caee0be` failed and two were cancelled. No release run exists: there is no `wasiverse-v*` tag.
- **Re-ran:** every CI check that can run offline on Linux x86-64 (table under "What holds"), the first review's reproductions for each finding, new probe tests with inline guests, and about 40 mutations in scratch copies. The Python guest was fetched once from this project's own `v0.1.8` release, as CI now does, for the session checks.
- **Asked by:** the owner, as a re-review after the builder's fix commits.

**Verdict:** Does not land yet, but it is close. Most of the code findings are truly fixed, and they held against fresh attempts to get around them. The release is the blocker: its workflow has still never run, and as written it stops at a source pin that cannot verify and then at crate packaging. Parity for 666 checks still rests on a file map.

## How this was done

Nine areas were reviewed: engine core, release, filesystem, system calls, Python binding, parity evidence, Node binding, rules and documents, and a rerun of every check. Eight were read by sub-agents. The guest catalog and conformance were read by the orchestrator, because that reviewer could not be started.

The job was verification, not a hunt for new issues. Each reviewer took the first review's findings in its area and decided, at `55f28be`, whether each is fixed, partly fixed or not fixed, by rerunning the reproduction or an equivalent. Then every point a reviewer flagged went to a second agent whose only job was to refute it with its own probes. Four verifiers checked 53 claims. None was refuted. Thirteen were corrected, and those corrections are listed near the end.

Labels: **RUN** means reproduced by executing something. **READ** means established from the files. **API** means read from GitHub's records. **INFER** means deduced, and from what is said.

Statuses: **Fixed**, **Partly fixed**, **Not fixed**. "Fixed on paper" means the code or workflow now says the right thing and nothing has executed it.

## What holds

The fixes below were rerun, and a way around each was looked for and not found.

- **Windows builds.** The Rust workspace compiles and its tests pass on Windows and macOS in CI. API.
- **Memory limit (C1).** 16 memories of 16 MiB under a 16 MiB limit now end with the limit exceeded, at a peak of 16 MiB. Tables are counted and capped. RUN.
- **Fuel (C8).** A start function, `_initialize`, `host_alloc`, `turn_input` and `prepare_snapshot` all stop on a 1,000 fuel limit, through three load paths. RUN.
- **Checkpoint (C3).** A checkpoint after a stale deadline succeeds and the session lives. RUN.
- **In-memory file cap (C4).** 24 files grown and truncated under a 16 MiB cap hold 1 MiB of live heap. With the old accounting put back the same probe holds 385 MiB. RUN, benchmark facts.
- **Grants (C9, C10).** A read-only grant inside a writable grant is refused. A folder swapped for a link during 20,000 grant preparations was never mounted, where it was mounted 4, 41 and 138 times with the new identity check disabled. The system cache folder is now protected. RUN.
- **Escape matrix.** 298 filesystem cases plus guest cases: no read leaked and nothing outside a grant changed. RUN.
- **Node (C5, C6).** 16 handles on one writable mount stop at 64 MiB, where the first review saw about 1 GiB. Ending a worker mid-run no longer aborts the process: 12 of 12 clean each way, twice over. RUN.
- **Sleep past the deadline (C2).** A 1,000 second guest sleep under a 0.2 second deadline returns `deadline` after 0.21 seconds in both Python drivers. RUN, benchmark fact.
- **Behaviour differences (C13, C14).** Colons in file names work on POSIX hosts. A read-only mount answers `EPERM`. `readdir` sorts the whole listing. `..` cannot climb above a directory descriptor. Times can be set on a directory. `path_link` honours `SYMLINK_FOLLOW`. RUN.
- **Seeded random (C12).** The generator rekeys every 1 GiB, so the counter cannot run out. READ.
- **Rename walk (C12).** Renaming a folder of 20,000 entries makes 82 charged file calls and can be interrupted. RUN.
- **The Node CI repair** between `caee0be` and `5092219` is a real fix, not a loosened test. The test file is unchanged. With the earlier `index.cjs` a deadline was missed in 12 to 22 of 240 runs. At head it was missed in 0 of 480. RUN.

Checks rerun on Linux x86-64, all passing: `cargo fmt` on five manifests, `clippy --workspace --all-targets -D warnings`, `clippy -p wasiverse-core --no-default-features` (it failed at the first review), 73 Rust tests with 1 ignored, the `fuzz` crate's 3 tests, `cargo package` for the manifest crate, `examples/embedder_check` (now 1 real test), Node 11 of 11 and Bun 11 of 11, conformance 19 of 19 across four hosts, `mypy --strict` on 17 files, ruff, `tests/lint` 14, the classifier's 25 tests, the licence check and the patch drafts check. All 66 `uses:` lines in the two workflows are pinned to a commit. The core still depends on no tokio, wasmtime-wasi, pyo3 or napi, and on one wasmtime. Nearly every number in the builder's two reviews matches what was measured.

## A. The release

**A1. Fixed.** Windows compiles and CI is green. One limit on that evidence: only the Rust workspace job runs on three systems. The wheel and the Node addon are first built for macOS and Windows by the release workflow. READ.

**A2. Partly fixed.** The Python package has a downloader and the manifest's asset names now match what the release will stage. Nothing exists to download until a release runs. READ, API.

**A3. Fixed on paper.** The release is now two stages: it builds guests and compiled modules, generates the manifest from them, and builds the packages after. A dry run of the generator on a made-up asset set wrote the rows. Both committed manifests still hold zero compiled-module rows. READ, RUN.

**A4. Partly fixed.** The release pins its Rust toolchain and builds with `--locked`. Built guests are still compared only between x86-64 and arm64 inside one run, never with a committed value, so the hashes in the committed manifest remain one machine's. READ.

**A5. Not fixed. The release workflow has never run, and as written it cannot pass.** Two steps stop it. Both are new in this range.

- **N1. High. A source pin that cannot verify.** `guests/SHA256SUMS` line 44 pins `freebsd-sed-14.2.0-test-regress.s5.out` with a 66-character string. It is the SHA-256 of `"foo\n"` with two digits inserted. The other 22 new sed fixtures match their pins when fetched. `guests/download.sh` exits on a mismatch, and the release calls it with no filter on both architectures, after the full Python build. No CI job runs that script. RUN, found twice independently and confirmed a third time.
- **N2. High. The first release cannot package its own crates.** The workflow packages each crate in its own `cargo package -p` call before anything is on crates.io. With the workflow's exact flags, `wasiverse-core` fails with "no matching package named `wasiverse-manifest` found" and `wasiverse-cli` fails the same way on the core. One call naming all four crates succeeds. CI packages only the leaf crate, so it cannot see this. RUN on cargo 1.97; the workflow pins 1.100, which was not available to run.

The builder's security review ends "Lands ... subject to executing a green `workflow_dispatch` dry run". That dry run would stop at N1.

The gate the plan calls W3 (a published package fetches and loads a compiled module) is partly there: before publishing, on linux-x86_64 only, from a local server; after publishing, the released CLI on four systems for the `awk` guest only. No job installs the wheel from PyPI or the package from npm, and no job fetches the Python guest from the live release. READ.

**A6. Mostly fixed.** The registries now wait on the GitHub release, the release is created with `--verify-tag`, no publish step ends in `|| true`, and the `.crate` files are attested. Three points remain.

- **Medium.** npm and crates.io still publish with long-lived tokens. PyPI uses trusted publishing, and npm provenance is still produced. READ.
- **N3. Medium.** A rerun after a partial publish cannot finish. The release is created and then about 90 files are uploaded one call at a time, and `npm publish` and `cargo publish` loop with no already-published skip. A failure midway leaves a public partial release and a rerun fails at the first item that exists. READ, INFER on the registries' answers.
- **N4. Medium, found during verification and not second-checked.** `publish-crates` runs `cargo publish` without `--no-verify` while the crates.io token is in the step's environment, so dependency build scripts run with the token in reach. READ.

**N5. Low.** The manifest generator writes 12 extra rows with platforms such as `snapshot-linux-x86_64`, because the pattern for `python` also matches `python-snapshot-*`. No lookup picks them; the catalog's download total is inflated. RUN.

## B. The gates

**B1. Not fixed in substance.** The map now counts 800 "ported", 1,399 "upstream" and 285 "build recipe only". Of the 800, 134 are run unmodified against wasiverse somewhere. The other 666 rest on a file-prefix map whose test only asks that the target file hold one test function. Two random samples were drawn: of 25 mapped-only checks, none had a real counterpart; of 16 in a second sample, none. A few have weaker ones. RUN, READ.

**B2. Partly fixed.** The release now runs the upstream suites against the new runner in 95 shards, and refuses skips, zero passes and a missing report. Run without a guest, a shard fails rather than passing. 1,397 of the 1,399 checks fall in a selected shard. It runs only in the full lane of a workflow that has never run. The shim drives the runner's private functions with its own limits, so a pass is not a pass of the public `run` path. RUN, READ.

**B3. Mostly fixed.** CI now fetches the pinned Python guest and stages it, `embedder_check` has a real test, and the end-to-end test runs in release mode. Without a guest that test still returns early and reports a pass, which is what happens on a developer's machine. RUN.

**B4. Partly fixed.** Real upstream suites now exist as code: 26 FreeBSD sed cases against pinned golden files, 23 jaq tests, QuickJS-ng's own tests, and Perl's. With `--require-upstream` a missing source is an error. Only the release runs them, the release has never run, and N1 stops it before they start. CI's guest job still builds one guest and runs static checks. The specification's jq line was changed from upstream jq's suites to jaq's own. READ.

**B5. Partly fixed.** Conformance has 19 cases, up from 10, and now covers output caps, the memory limit, the file-call limit, writable mounts, grants and sleep. It runs on Ubuntu only, is in no release job, and has no case for sessions or snapshots. RUN, READ.

**B6. Partly fixed.** `wasi_testsuite.rs` is three hand-written tests that call all 46 functions, many checked by return code only. It is not the upstream WASI test suite. `fuzz/` is a crate of seeded property tests with fixed inputs, not a fuzzer; CI runs it. Of 13 mutations in the system-call layer, 7 were caught. The six that survived include the removal of the `FD_READ` and `FD_READDIR` rights checks. For `FD_READ`, a host folder still refuses the read and an in-memory mount does not. RUN.

**B7. Partly fixed.** CI evidence now covers three systems for the Rust workspace. The two older review files that claim CI health for red commits were not corrected, and the security review marks the finding "Resolved". READ.

**B8. Partly fixed.** The 183 checks were relabelled "ported". The row says 144 of them "execute directly on wasiverse"; one does. The file is missing from the list the shard runner collects, so 143 run nowhere. RUN.

## C. Limits and host safety

Fixed, with the evidence under "What holds": C1, C3, C4, C9, C10, and most of C8, C11, C12, C13 and C14. What remains:

**C2. Fixed for one-shot runs; one path is open (N6, Medium).** A session turn called with an explicit `deadline_s=None` is not capped. The Python driver gets no deadline, while the core falls back to the session's default. With a 0.3 second default, a turn that sleeps 3 seconds returned `deadline` after 3.0 seconds, and the session was then ended. The same turn with the argument left out returned after 0.3 seconds. RUN, benchmark facts.

**C7. Fixed by reading, untested.** The Windows cache guard now checks the owner and the access list on the opened handle, and the write mask is right. It inspects only plain allow entries. No test exercises a refusal. By reading, a default `%ProgramData%` subfolder would be refused, because ordinary users may create files there, so `--system-cache` may refuse a default install. That fails closed. READ, INFER; nothing here ran on Windows.

**C8. Fixed for the three named paths; two remain.**

- **Medium.** A session's `shutdown` export still runs on the setup budget with no yield. A 20-million-iteration loop under a 1,000 fuel limit ends "clean". Only the 5 second shutdown timeout bounds it. RUN.
- **Low, found during verification.** `load_or_compile_wasm_file` returns the cached module for a given hash without reading the file, and then decides "has no start function" from whatever file is at the path. A host that passes a path and a hash that disagree can run a start function on the setup budget. READ by the orchestrator, RUN by the verifier.

**C11. Mostly fixed; fork is not.** A step machine started in the parent and stepped in the child ran 3 seconds past a 300 ms deadline. Specification 217 promises a refusal after fork, and wasi-python refuses. Only the engine's methods check; `step()` and a session turn do not. RUN.

**C12. Mostly fixed; three parts remain.**

- **Medium.** A BigInt still aborts the Node process (exit 134) for nine options, among them `deadlineMs`, `args`, `env` and a grant's `hostPath`. The seven u64 options now accept one. A string or object raises a catchable error. RUN.
- **Low.** An abort signal cannot end a run whose async `onStdout` never settles: the promise was still pending after 8 seconds with a 2 second deadline. Hung mount and host-door callbacks are handled. RUN.
- **Low.** `ZipFs` still inflates a whole member per open handle, now charged to a budget. Under the CLI that budget is 1 GiB and separate from other staging. READ.

**C13. Mostly fixed; three parts remain.**

- **N7. Medium, new.** With `deadlineMs` omitted, Node cuts a guest sleep at 30 seconds while the run's deadline is 60. A guest that sleeps 35 seconds returned exit 0 after 30.0 seconds. Python and the CLI sleep the full 35 (READ). The fix for one driver difference brought in another. RUN for Node, benchmark fact.
- **Low.** A dropped session still skips guest shutdown: an `atexit` handler ran after `close()` and did not run after the session was garbage-collected. RUN.
- **Low.** On Windows, `stat` reports the real file index and `readdir` reports a hash of the name. READ.

**C14. Mostly fixed.** Python's `Snapshot.load` never passes a size cap, so the 4 GiB ceiling applies. READ.

## Fixes that no test guards

This pattern is new in this range. For each fix below the fix is real, and the test added for it passes with the fix removed. Each was shown by mutation in a scratch copy. RUN.

1. The sleep-past-deadline test asserts only the result `deadline`. Without the cap it still passes, after 10 seconds instead of 0.5.
2. The grow-then-truncate test grows each file to an exact fit, so the old accounting gives the same number.
3. The sticky-cancel test never lets an epoch tick arrive after the cancel, so the flag is never read.
4. The built-in-mounts test for the file-call budget passes when built-in mounts are charged again.
5. The start-function fuel test, with the fix removed, hangs instead of failing.
6. The Node worker test never holds a run on the main thread while the worker ends, which was the case that aborted. Under Bun it returns at once and is counted as passed.
7. No test covers Node's run-wide staging cap, the grant identity check, or a Windows cache refusal.

Tests in this project may not assert on wall-clock time, so items 1 and 5 need a counted signal, such as the number of sleep polls.

## D. The project's rules

**D1. Not fixed.** `release/precheck.py --plan-only` still refuses the branch as a pull request into `dev`: no news file, no release-claims file, no CHANGELOG line, five specifications on one branch. RUN.

**D2. Partly fixed.** The two pre-release reviews are now separate files committed after the last code commit. Their reviewer line names a conversation id, not a session link, and every commit, the review included, has the same author and trailer, so the repository cannot show that the reviewer is distinct. The older milestone reviews are unchanged. READ.

**D3. Cannot be settled from the repository.** The rule amendments now cite a decisions entry, "Answered 2026-12-14: approved every recommended resolution in full". That entry, the amendments and 7,445 lines of code are in one commit. Nothing records the owner's words. Only the owner knows whether they gave that answer.

**N8. Medium.** One amendment removes a clause. `AGENTS.md` said the release "reads PyPI's digest and provenance back". It now lists PEP 740 provenance, npm provenance and crates.io's checksum; "PyPI's digest" is gone, and the decisions entry does not mention removing it. Both workflows still read the digest back, so only the rule's text is weaker. The rule governs wasi-python's releases too. READ.

**D5. Mostly fixed.** The docs pages are written and name no specification or review. The specification's versions match the manifest. Two Lows are new: the guests page lists LGPL-3.0, MPL and BSD-4-Clause for Python while the manifest says `PSF-2.0 AND permissive-notices`, and it says every program ships a compiled module for six platforms while the manifest has none. A third Low: `clippy -p wasiverse-wasi-p1` with default features fails on an unused import added in this range; CI never lints that crate alone. RUN.

Six Medium structural findings, among them `fd.rs` at 1,659 lines against a 1,500 ceiling, are deferred to after 0.1.0 by the builder's own structural review. The rule lets a release wait only on High findings, so this is allowed. READ.

## The builder's two reviews

They are more careful than the first set. The numbers in them match what was measured, with one line count off by one. The security review keeps several findings open and names its own Lows.

"Resolved" is overstated in eight rows: A4 (hashes still one machine's), B4 (suites exist, never run), B6 (not the upstream suite, not fuzzing), B7 (old claims uncorrected), B8 (143 checks run nowhere), C11 (fork), C12 (BigInt, `onStdout`) and C13 (dropped session). The structural review's "parity measured by file names: substantially closed" is not borne out by either sample. Its header reads as if every CI job ran on three systems; one does.

## Architecture

The eight design points of the first review, at head:

1. **"Setup" runs guest code.** Mostly closed. A module is now proven free of a start function before it may use the setup budget, and it fails closed when that is unknown. `shutdown` is the one export left on it.
2. **The step protocol hands policy to each driver.** Still open, and still producing defects. Each driver now bounds a sleep itself, in its own language, with its own default: 60 seconds in Python and the CLI, 30 in Node, none for a session turn given `None`. N6 and N7 are this point seen twice more. A sleep bound belongs in one place.
3. **Shared behaviour written three times.** Unchanged. The shared path adapter is used by no binding, and Python and Node keep their own. The staging budget is built separately by each host, and the core's accessor has no caller.
4. **Limits per object, not per run.** Largely closed: memory, tables, in-memory files and Node staging are now run-wide. Zip buffers under the CLI are the exception.
5. **The release cannot pin what it builds.** Closed in design by the two-stage release. Unproven until it runs.
6. **Two stores that do not meet.** Closed by reading: one store discovery serves the CLI and Python.
7. **The Windows half was never compiled.** It now compiles and its tests pass. The cache guard's refusal paths have no test.
8. **Parity measured by file names.** Half closed. The upstream suites would run for real. The hand-ported 800 are still a file map.

## What verification changed

No claim was refuted. These were corrected:

- The security lanes of the release were not introduced in this range; they exist at `f899ad8`. The `sec-runner` lane also refuses today at an earlier step, because the committed manifest has no compiled-module rows.
- The core's default sleep reply is a no-op only where no handler runs. Python and Node sleep in their own layers.
- Node has no standard-library mount and no `ZipFs`, so two claims about Node did not apply.
- The Windows guard's write mask is adequate; the gap is narrower than first stated.
- The workflow "contract" test does more than match strings: it also scans for `|| true`, checks pins and checks npm names. It does not parse the workflow.
- The 104 shard-run checks sit in normal-tier shards. The path adapter lives in the WASI crate, not the core. The Node option is `seedHex`. The roadmap cites a file that arrives three commits later, not two. The core has no staging setting of its own.
- The orchestrator's brief said the binding jobs ran on three systems. They run on Ubuntu.

## What was not checked

- Nothing ran on Windows or macOS. C7 and the Windows filesystem branch are by reading.
- The release workflow, the guest builds, the upstream suites and the 95 shards were not executed. They need the workflow to run.
- Bun 1.4.4 was used; the workflow pins 1.2.14.
- GitHub's environment and publishing settings could not be read.
- Whether the owner gave the 2026-12-14 answer the decisions file records.
- N4 and the cache-path fuel bypass were found by verifiers and were not themselves sent to a second verifier.

## Verdict

Does not land yet: the release workflow has never run and stops at a malformed source pin and then at crate packaging, parity for 666 checks is a file map, and the branch still has no news file.

To land, in order of weight: correct the pin (N1) and the packaging step (N2), then run the release workflow's dry run green, which is the builder's own condition. Give the 666 mapped checks real counterparts or the owner's ruling that the map is enough. Add the news file. Restore or ask about the rule text (N8). Close the Mediums that are one line each: the session `None` deadline (N6), Node's 30 second fallback (N7), `shutdown` on guest fuel, and the nine BigInt paths.

## One line

The code is now largely right and the fixes held under attack; the release has still never run and cannot pass as written, and parity is still half asserted.
