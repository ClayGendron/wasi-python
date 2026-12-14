# Independent review of `wasiverse-build`

- **Date:** 2026-12-14
- **Reviewer:** an agent (Claude), session https://claude.ai/code/session_01BD1pVJd5gDi1D1K5mnMpP7; not the author
- **Reviewed:** `origin/wasiverse-build` at `f899ad8`, against `origin/dev` at `a85314e`: 268 files, 69,674 added lines, 11 commits (8 implementation commits, all dated 2026-12-14). Specifications 217 to 221.
- **Run:** Wasiverse CI `49267752309` on `f899ad8`, failure (Rust workspace, windows-2025). The three earlier runs, `49239203369`, `49219205067` and `49214349285`, also failed. No release run exists.
- **Re-ran:** every command the branch's pre-release review lists as executed, on Linux x86-64 (results under "What holds" and B3), and probe tests with inline guests, written for this review and removed afterwards.
- **Asked by:** the owner, as a check of the branch's own reviews, which end "Lands" and say 0.1.0 "is ready to commit and tag".

**Verdict:** Does not land yet. The engine design is sound and much of the code does what it says. The release cannot ship as written, four of the plan's gates are declared met and are not, and several limits can be defeated.

## How this was done

Nine reviewers read or ran one area each. Every finding one of them flagged then went to a second agent, on a different model, whose only job was to refute it, with its own probes. Only what survived is listed here. Severities are the ones left after verification.

Labels: **RUN** means reproduced by executing something. **READ** means established from the files. **API** means read from GitHub's records.

Of about 90 reviewer findings, two did not survive and about twenty were corrected. Those are listed near the end.

## What holds

These claims of the branch were tested and are true.

- **No escape from a granted host folder by path tricks on Linux.** Two independent matrices (165 cases, then 24) of planted and guest-made links, `..`, rename and unlink. Every case refused; the outside tree unchanged. Confinement is cap-std's, not string checks. RUN.
- **The dependency claim.** No tokio, wasmtime-wasi, pyo3 or napi under the core; one wasmtime 51.0.1. RUN.
- **`unsafe` is where the review says:** `cache.rs` 1, `platform/posix.rs` 15 + 1, `platform/windows.rs` 7, none elsewhere under `crates/`. RUN.
- **Local gates on Linux:** `cargo fmt`, `clippy -D warnings`, the Rust tests (54 pass, 1 ignored), `cargo package`, Node 9/9, Bun 9/9, conformance 10/10, `mypy --strict`, ruff, `tests/lint` 14. RUN.
- **The import wall** sits on the only instantiation path. **The host door** checks bounds before copying and again after the guest allocator runs. **The step protocol** refuses a wrong sequence number, a wrong reply kind and a step after done. READ and RUN.
- **The grant judge** decides by file identity and lives only in the core. **The POSIX cache guard** refuses a 0755 folder, a 0644 file, a second hard link and a symlink entry. RUN.
- **Workflow hygiene:** 49 of 49 actions pinned by SHA, minimal permissions, no `pull_request_target`, GitHub attestations verified before publish, PyPI read back. READ.
- **Guest sources** are pinned by SHA-256 and verified before unpacking; patch hashes match; the JS guest's `--version` is honest; no third-party code was found copied in. READ and RUN.
- **Nothing is writable by default** in the CLI, Python or Node. RUN.
- `src/`, `tests/`, `scripts/` and `recipes/` are untouched.

## A. The release cannot ship as written

**A1. High. Windows does not compile, and the branch's CI has never been green.** `crates/wasiverse-wasi-p1/src/os_fs.rs:578` calls `symlink_contents`, which cap-std 3.4.6 declares `#[cfg(not(windows))]`. The feature is on in the core's defaults and in the CLI, Python and Node crates. "Wasiverse CI" has four runs, on `9131317`, `6843a33`, `55d0dd0` and `f899ad8`. All four failed; the Windows leg failed in every one. The line dates from the first engine commit. API, READ.

**A2. High. The Python guest has no delivery path.**
- The manifest points at `v0.1.8/python-snapshot.wasm`, `python.wasm` and `python-stdlib.zip`. Release `v0.1.8` holds `SHA256SUMS`, a `.tar.xz` and a wheel. All three URLs return 404. API.
- `wasiverse download --programs python` therefore fails at the first fetch. READ.
- The Python package has no downloader. It needs a folder with `MANIFEST` and `SHA256SUMS`, which the CLI's store never writes. After `pip install wasiverse`, a first call raises `ArtifactsMissing`. RUN.
- The release workflow does not build the Python guest. It writes `--list-steps` and `--dry-run` text, and attests those two text files as release assets. Its Python-only lane exits 1 every time. READ.
- A manual route exists: unpack the `.tar.xz`, or point `WASI_PYTHON_ARTIFACTS` at an installed `wasi_python` set. Nothing automates or documents it.

**A3. High. No compiled-module hash is pinned, so the release never delivers a compiled module.** Both manifest copies have zero `cwasm` rows. Packages are built in parallel with the job that compiles the modules, so they could not carry its hashes. Every user compiles locally. Rulings R4 and R13 are not delivered, and the W3 gate ("first call with `compiled` 0 and `loaded` 1") cannot pass. The six platforms' `.cwasm` files are built and attested, and nothing reads them. RUN, READ.

**A4. High. The pinned guest hashes came from one devbox, and nothing checks that the release reproduces them.** The release compares x86-64 with arm64 inside one run and never with `manifests/artifacts.toml`. The Rust that builds four guests (utils, rg, jq, js) is whatever the runner carries; `downloads/SHA256SUMS` pins Rust for wasi-python and nothing pins it here. Release builds omit `--locked`. If one byte differs, the run stays green and the published packages refuse the published assets. READ.

**A5. High. The release workflow has never run, and the W3 gate is in no workflow.** No `wasiverse-v*` tag exists. No job installs a published package or reads release assets back. `post-publish-confirm` is skipped on a full release. Host packages cover four platforms where the ruling says ten. API, READ.

**A6. Medium to High. Publishing order and credentials are weaker than `release.yml`.** The three registry jobs wait only on attestation, not on the GitHub release. `gh release create ... || true` is followed by `upload --clobber`, with no `--verify-tag`. npm and crates.io use long-lived tokens. `.crate` files are outside `SHA256SUMS` and unattested. Nothing checks that the tag is on `main`. In its favour: every publish job is behind `vars.ENABLE_WASIVERSE_PUBLISH` and an environment. READ.

## B. Gates declared met that are not

**B1. High. Parity (W2).** The ruling is "everything wasi-python has today": 2,484 accepted checks.

| Category in `parity_map.toml` | Rules | Checks |
|---|---|---|
| ported | 11 | 617 |
| upstream_release_tier | 7 | 1,399 |
| build_recipe_only | 3 | 285 |
| legacy_runner_internal | 2 | 183 |

- The 617 "ported" checks (370 old test functions) map onto 7 files holding 46 tests. No new test names the check it came from.
- `test_parity_map.py` checks only that each target file exists. An empty file would pass.
- Two independent seeded samples of old functions under "ported" prefixes found: 1 real, 1 real in an unlisted file, 3 weaker, 16 none (of 21); then 1 real, 1 narrower, 2 weaker, 10 none (of 14). RUN.
- Two "ported" behaviours are contradicted outright (C13).

**B2. High. 1,399 checks are excused as "run in the release workflow". No wasiverse workflow runs them.** Only wasi-python's `release.yml` does, on the old runner. 441 of them are normal-tier, not release-tier. The same guest binary is tested there, so the guest side is covered. Wasiverse's own WASI layer under those workloads is not. READ.

**B3. High. A green CI says nothing about Python or any guest.**
- 26 of 42 test functions in `tests_wasiverse/` skip without `build/artifacts`, and no CI step provides it. The claimed "63 pass" reran as 35 passed, 28 skipped. RUN.
- `python_snapshot_e2e.rs:72-75` returns early and reports a pass.
- CI runs `cargo test` on `examples/embedder_check`, which has only `fn main`. Zero tests run; acceptance criterion 5 of spec 217 never executes.
- The `guests` job builds and runs no guest.

**B4. High or Medium. "Each program's own suite" (W5).** Spec 221 says sed is verified against FreeBSD's regress tests, jq against upstream filter suites, js against Test262 slices, perl with its escape and mount corpora. What exists: 20 hand-written sed cases, 25 hand-written jq filters, no Test262, perl's `t/base` only (8 pass). awk does run upstream cases; perl runs 226 one-liners. The comparisons skip when a native tool is absent, and the release installs neither `rg` nor `bun`. READ.

**B5. Medium. Conformance (W4).** Ten cases, all hand-written WAT of at most 71 lines, on Ubuntu only, not in the release. No case covers sessions, snapshots, any limit but fuel, writable mounts, grants, sleep or a real guest. No case runs the same embedder mount adapter on two hosts. READ.

**B6. Medium. The wall's proof (W1).** The plan names "the WASI test suite and fuzzing". Neither exists. The specification asked for less, so the gap is between the specification and the plan. A mutation run that deleted the read-only checks, the absolute-link refusal and the nested-mount check left the crate's tests green (2 + 23). Six WASI functions are called by tests with nothing asserted. RUN.

**B7. Medium. Every executed claim is one Linux x86-64 machine.** Two review files claim CI health for commits whose runs were red: `221-...-pr` ("all pass locally and in `wasiverse-ci.yml`") and the pre-release review ("clean CI | Fixed"; "R5 Portability | Strong"). No review cites a run id. READ, API.

**B8. Medium.** Both `legacy_runner_internal` reasons misdescribe their 183 checks; both are guest behaviour that could run on wasiverse. **Low:** fuel is compared once, at 2%, in a test that skips in CI; `public_api.txt` records names only (94 lines against 406).

## C. Limits and host safety

**C1. High. On the on-demand engine the memory limit is per memory, and tables are not counted.** 16 memories of 16 MiB under a 16 MiB limit exited normally with about 257 MiB resident. 300 filled tables under a 64 KiB limit cost about 245 MiB. The CLI always uses this engine; Python does for limits above 1 GiB. The pooling engine refuses multi-memory modules. RUN (twice).

**C2. High. Under the Python sync driver a sleeping guest outlives its deadline.** `_runner.py:750-755` loops on the cancel flag only. A guest suspended on the host cannot be reached by the epoch deadline, so only the driver can enforce it. `run(["-c", "import time; time.sleep(10**6)"], deadline_s=0.2)` holds the caller's thread for the whole sleep. The async driver caps it. The existing docs promise "the deadline holds while the guest sleeps". RUN at the core level, READ in the driver.

**C3. High. `Session.checkpoint()` ends the session when more than the deadline has passed since the last turn started.** `checkpoint` never re-arms the deadline. With defaults that is 60 seconds. A missing `checkpoint` export ends the session too. The RAII guard that decision 10 describes is not in the file. RUN (twice).

**C4. High where a writable memory mount is enabled. Grow-then-truncate bypasses the in-memory file cap.** The budget counts length; the buffer keeps its capacity until unlink. 24 files under a 16 MiB cap held 384 MiB of live heap. At defaults the ceiling is about 156 GiB. Reach: Python `root="<path>"`, Node `writable: true`. Not the Python default, not the CLI. RUN (twice).

**C5. High given a writable JS `Mount`. Node's staging cap is per handle, not per run.** 16 handles reached about 1 GiB. The core's own `max_staged_bytes` is stored and never read, so nothing bounds it below: about 64 GiB at defaults. Python caps the run's total. RUN.

**C6. High. Ending a Node worker thread mid-run aborts the whole process** when another thread holds an Engine: 3 of 4 with `terminate()`, 4 of 4 with the worker's `process.exit(0)`. Spec 220 says worker threads "exit cleanly". No test covers workers. RUN (twice).

**C7. High on Windows, once it builds. The Windows cache guard checks no owner and no ACL**, only reparse points and link count. The comments claim more. The exposure is the CLI's `--system-cache` (`%ProgramData%`) or any shared `WASIVERSE_CACHE`. The branch's own review asked for owner checks and closed the item without them. READ.

**C8. Medium. Fuel can be bypassed in three places, because guest code runs on the setup budget.**
- A module's start function: 20 million iterations under `fuel_limit` 1,000 exit 0 with `fuel_used` 1. It also never yields.
- A session's `host_alloc` and `turn_input` exports: same result.
- `prepare_snapshot`: same pattern.

The deadline still bounds all three, and the default is 60 s on every surface. Spec 217's "guest constructors cannot bypass `fuel_limit`" is false. RUN (three times independently).

**C9. Medium. Two grant checks the old runner has and this one lacks.**
- A read-only grant inside a writable grant is accepted, and the guest overwrites the "read-only" file through the parent. The old runner refuses the pair (`_places.py:376-383`). RUN.
- A grant is judged, then reopened by name. Swapping a folder for a link between the two steps mounts a folder the judge refuses. The old runner compares identities before the guest runs. RUN.

**C10. Medium. The system cache folder is outside the judge's protected set.** When the host runs as root, files a guest writes pass the ownership test, so a guest granted write access above that folder in one run can plant native code for a later run that uses `--system-cache`. The preconditions are heavy. RUN in a temp tree.

**C11. Medium. Session robustness.**
- A cancel that arrives between turns is sticky: it kills the next turn and the session. The old runner left the session untouched.
- A live run loses its deadline when its engine is dropped (reachable from Node's `Engine.close()`) or after a fork.
- A trap inside `turn_input` is discarded and the turn reports exit 0.

**C12. Medium. Other host-side defects.**
- Seeded `random_get` panics after 256 GiB from one state, and every call after that. On Windows this is also the default mode. Python surfaces it as a `BaseException`.
- A zip mount buffers a whole entry per open handle, uncounted.
- One `path_rename` of a large folder does uncharged quadratic work (20,000 entries: 4.9 s, one file call).
- Node: a BigInt in most options aborts the process; any limit of 2^32 or more is rejected, so a 5-billion fuel budget cannot be set; `O_CREAT` with a failing `stat` overwrites an existing host file; a writable grant on the artifact store or the addon's folder is accepted; an abort cannot end a run whose host callback never settles.

**C13. Medium. Behaviour that differs from wasi-python without a decision.**
- A colon in a file name is refused everywhere (`2026-12-14T10:00.log` fails). The old check says a colon is a plain character on Linux and macOS.
- A read-only refusal answers `EROFS` (69) where the docs and old checks say `EPERM` (63), so `except PermissionError` stops matching.
- A guest sleep is a real sleep under Python and returns at once under the CLI and Node. The core's default reply is the no-op. No specification says what a host must do.
- `max_file_calls` now counts built-in file systems too. Defaults cap a run's file reads at about 625 MiB, and imports spend the same budget. Not measured against real imports.
- A session dropped without `close()` leaks its private root and skips guest shutdown.
- `sort_readdir` sorts each 256-entry page, not the listing.
- On non-unix hosts every host file reports inode 1, so `os.path.samefile` is always true.

**C14. Low.** `..` may climb above a directory descriptor (inside the grant); times cannot be set on a directory; `path_link` ignores `SYMLINK_FOLLOW`; `Snapshot::load` inflates up to the header's declared size before the memory limit applies; a cache hit checks no content hash and `from_pinned_download` is public; `wasiverse run` reads stdin to end-of-file unbounded; `clippy --no-default-features` fails at head (`examples/guest_tool.rs`); an idle session keeps one fiber stack, not zero.

## D. The project's own rules

- **D1. Medium. The branch cannot merge as it is.** Five specifications (the rule allows one to three), no news file, no release-claims file, no CHANGELOG lines for three carried guest patches. The adoption entry says work "stays off `dev` and `main`", so no merge is claimed; a tag from this branch would bypass the release pull request.
- **D2. Medium. The reviews cannot be told apart from the build.** Each milestone is one commit holding its code, its post-build review and every fix round. Specifications 218 to 221 and their pre-build reviews first appear in the commit that builds them. Reviewer lines name no session. The pre-release review is one file where the rule asks for two. One commit follows the last by 36 minutes and holds a specification, two pre-build rounds, 4,849 lines and three review rounds.
- **D3. Medium. Two amended sentences go past the recorded rulings.** `AGENTS.md` gained "crates.io and npm publishing provenance *where supported*", and the read-back sentence was not extended. Constitution §4.3 had "guest" inserted twice, which narrows it. The licence amendment matches the recorded answer. Whether the owner said what `decisions.md` records cannot be checked from the files; the entry and the amendments are in the builder's own commit.
- **D4. Medium. Guest rules.** One specification for eight programs where the plan says one each; the licence checker allows "Apache-2.0 WITH LLVM-exception", which no ruling lists; the JS guest's API list is not fixed in its specification (ruling R7); the sed patch is "carried locally", not drafted for upstream; `verify_patches.py` does not compare a tarball with the built tree.
- **D5. Low.** Wasiverse CI now runs on every existing pull request; the Android memo is partly unexecuted and recommends "out" with no ruling; ten commits carry a product name, not a model, in their trailer; no user documentation; notices are hand-entered; perl's source commit in wasi-perl is unrecorded; spec 221 names three stale versions.

## Architecture

**What is right.** The layering is clean: manifest, then the WASI layer, then the core, then bindings, with the WASI layer reaching the core through a trait. The step machine is an explicit state machine with typed protocol errors, and sync and async hosts are small loops over it. Grant judging is in one place. Host folders rest on cap-std. All `unsafe` sits behind one seam. These choices are worth keeping.

**Where the design, not a line, is the problem.**

1. **"Setup" runs guest code.** The fuel bypasses in C8 are one design fault seen three times. The setup budget assumes host work, but a start function, `host_alloc` and `turn_input` are the guest's.
2. **The step protocol hands policy to each driver with no contract.** What a sleep means, who enforces the deadline while a guest is suspended, what cancel covers. Three drivers give three answers (C2, C11, C13).
3. **Shared behaviour is written three times.** The core's `PathFsAdapter` is used by no binding. Python and Node each carry their own mount adapter, with nine guest-visible differences found (create and truncate timing, sync, listing order, inode numbers, staging caps, error mapping). The staging cap exists in three scopes while the core's own is dead. Protected folders are the caller's to pass, and Node passes none.
4. **Limits are per allocator and per object, not per run.** Memory per memory, tables uncounted, in-memory files and zip buffers outside any budget (C1, C4, C5, C12).
5. **The release cannot pin what it builds.** The manifest is compiled into packages at the tag, and the compiled modules' hashes exist only after the tag's build. This needs two phases or a second pinned manifest. The same shape lets guest hashes drift (A3, A4).
6. **Two stores that do not meet.** The CLI's store layout and the Python package's discovery are different formats (A2).
7. **The Windows half was written and never compiled** (A1, C7, and the inode and random fallbacks).
8. **Parity is measured by file names.** A prefix map onto whole files cannot show what the ruling asks, and the new layer was specified to differ where the old checks are explicit (colons, errno).

## What did not survive verification

- **Refuted:** "Ctrl-C cannot interrupt a blocked host callback" as a regression; wasi-python behaves the same. "The licence amendment exceeds the ruling"; it matches the recorded answer word for word.
- **Lowered:** the start-function bypass to Medium (the deadline covers it); the Node BigInt abort to Medium (caller-triggered, never guest-triggered); the idle fiber stack to Low; the notice-file defects to Low (two "defective" files are faithful copies of upstream text).
- **Narrowed:** the Windows cache exposure is the CLI's `--system-cache`, not the Python default; the nested read-only grant is a missing refusal the old runner has, not an escape; the publish job does meet the letter of the proof-of-origin sentence.
- **Raised:** the checkpoint failure to High; the colon refusal was argued up to High by its verifier.

## What was not checked

- **Anything that needs a guest binary.** The Python guest's URLs are 404 and the other guests would need third-party sources. So: the live CLI probes, `verify_all.py`, guest build reproducibility, fuel parity, and how the file-call budget treats real imports.
- **Windows and macOS at run time.** Windows facts are from the CI log and from source.
- **Whether CI would rebuild the pinned guest bytes.**
- **Whether the owner's rulings are as `decisions.md` records them.**
- **One caveat on our own evidence.** A mutation test shared the checkout's build cache for a time and may have left a mutated WASI crate in it. Tracked source was never changed. The cache was cleaned; the confinement, syscall and trust results were taken or retaken on a clean build. The engine, Python and Node probes ran before the clean; none touches the mutated files (read-only and path checks in three files), but they were not rerun.

## Verdict

Does not land yet: Windows does not build, the Python guest cannot be fetched, no compiled module is pinned, parity is shown by a file map, and CI was red at the commit that records "Lands".

## One line

A well-shaped engine with a release that cannot ship: Windows does not build, the Python guest cannot be fetched, no compiled module is pinned, parity is a file map, and CI was red at the commit that says "Lands".
