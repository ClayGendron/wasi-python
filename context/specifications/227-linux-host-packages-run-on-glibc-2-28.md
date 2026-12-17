# 227: Linux host packages run on glibc 2.28

- **Status:** drafted 2026-12-16 on `claude/gracious-thompson-oz1qg2` from the owner's instruction of the same day (`context/decisions.md`, "Linux host packages are built for glibc 2.28"). No pre-build review: it changes no guest, no artifact set and no build recipe (constitution §5.6), only how the release links three host files. Built and reviewed 2026-12-17 on `claude/gracious-thompson-oz1qg2` (see Landing notes); not yet merged into `wasiverse-build`.
- **Owner:** Clay Gendron
- **Kind:** the release pipeline (`.github/workflows/wasiverse-release.yml`, the wheel build in `.github/workflows/wasiverse-ci.yml`, `release/`). No change to the public API, to any guest, or to `crates/` source. Not build-class. Not structural.
- **Depends on:** Specification 219 (the release workflow) and 218 (the Python host's wheel). Nothing in flight.
- **Research it stands on:** the owner's instruction; the release workflow as it stands (READ): the two Linux glibc rows of `build-runners` build on `ubuntu-24.04` (glibc 2.39) and pass no compatibility level, so the wheel takes the tag of the newest glibc symbol it links, and the command line binary and the Node addon carry the same floor without a tag to show it.

## Terms

glibc is the C library of most Linux systems. A program linked against one version of it runs on that version and later ones, never on earlier ones. The **floor** of a file is the oldest glibc it runs on. A wheel states its floor in its file name: `manylinux_2_28_x86_64` says glibc 2.28 or later.

## Decisions

1. **The floor is glibc 2.28, for every Linux glibc file the release builds.** That is three files on each of two architectures (x86-64 and arm64): the Python wheel, the Node addon (`wasiverse-linux-<arch>.node`) and the command line binary (`wasiverse-linux-<arch>`). The wheel's tag is `manylinux_2_28_<arch>`. Why 2.28: it is the floor of the systems still in wide use (the RHEL 8 family, Debian 10 and later, Ubuntu 20.04 and later), and it is the level the Python packaging project's own build images target. Why all three: one floor is one sentence in the documentation; three floors are a table nobody reads.
2. **The musl, macOS and Windows files do not change.** Their rows of the build are untouched.
3. **The files are linked against glibc 2.28; the runners stay as they are.** The build passes the floor to the linker (maturin's `--compatibility manylinux_2_28` with its zig linker support for the wheel, and the same linker for the binary and the addon). Why not build inside an old system's image: the same job runs the workspace's tests, the Node tests and the wheel's smoke test, and it must do so alike on both architectures; an old image would need each of those tools installed in it and pinned. If the linker route cannot link the runtime after two honest attempts, the builder stops and reports, and the image route is taken up by a revision of this specification, not by improvisation.
4. **The linker tools are pinned like every other input.** They are installed from a requirements file under `release/` that names each by version and SHA-256, compiled the way `release/maturin.txt` is, and installed with `--require-hashes`.
5. **The floor is checked on the built file, not assumed from a flag.** One script under `release/` reads a file's own list of required glibc symbol versions and fails, naming the symbol version, when any is newer than the floor; for a wheel it also checks the tag in the file name and checks the library inside. The release runs it on all three files of both glibc rows before anything is uploaded. The pull request's wheel build is linked the same way and checked the same way, so a new dependency that raises the floor is seen at the pull request and not at the release. Why a check of our own: a flag says what was asked for; the file says what was built, and two of the three files have no tag to carry the claim.
6. **The proofs of origin are unchanged.** The same jobs build, attest and publish the same set of files; the binary and the addon keep their names, and the wheel's name changes only in its tag. Nothing a reader compares between releases is dropped.
7. **The documentation states the floor once per host**, in `docs/wasiverse/python.md`, `node.md` and `cli.md`.

## Intent

A user on any Linux system with glibc 2.28 or later installs the wheel, the addon or the binary and it loads.

## Design

```
release/linker.txt                       the linker tools, by version and hash
release/check_glibc_floor.py FILE...     reads each file's required GLIBC_x.y versions; exits 1 above 2.28
wasiverse-release.yml  build-runners (the two glibc rows):
    build the binary, the wheel and the addon against glibc 2.28  ->  check all three  ->  tests  ->  upload
wasiverse-ci.yml       the wheel build of the Python job:
    build against glibc 2.28  ->  check  ->  the existing tests
```

The file names above are suggestions; the builder may choose others that read better beside their neighbours.

## Scope

In scope: `.github/workflows/wasiverse-release.yml` (the two glibc rows of `build-runners`), `.github/workflows/wasiverse-ci.yml` (where it builds the wheel it tests), the new requirements file and the check script under `release/`, the script's tests in `tests_wasiverse/`, the three documentation pages, `release/ci_classifier.py` if a new path needs a rule.

Out of scope: the musl, macOS and Windows builds; the `wasi_python` wheel, which holds no compiled code; the guests; running the files on a real glibc 2.28 system in the release (a later specification may add that as a smoke test in a pinned image); lowering the floor below 2.28.

## Acceptance criteria

1. On this machine (glibc 2.39), the wheel built with the pinned tools is named `…-manylinux_2_28_x86_64.whl`, and the check passes on it. The command line binary and the Node addon built the same way pass the check. The landing notes record each file's newest required glibc version.
2. The check fails on a file linked against the machine's own glibc, and its one line names the file and the symbol version above the floor. A test holds this with a file it builds or carries as a few bytes; no built artifact is committed.
3. The check's tests cover: a file at the floor, a file above it, a file that needs no glibc at all (a static file passes), a wheel whose tag disagrees with its library, and a file that is not an ELF file (refused, not passed).
4. `tests_wasiverse` passes against the wheel built for the floor.
5. The linker tools install with `--require-hashes` from the new requirements file, and the file's header shows the command that compiled it.
6. The release workflow builds and checks all three files on both glibc rows before the upload step, and no other row's commands change (READ in the diff). The pull request workflow builds its tested wheel the same way and runs the check. No action is added without a full commit pin.
7. The three documentation pages state the floor, and `uv run pytest tests/lint` passes.

## Landing notes

Built on 2026-12-17 in a worktree on the branch `spec/227-glibc-floor` and brought onto `claude/gracious-thompson-oz1qg2` by cherry-pick. Not yet merged into `wasiverse-build`.

- **Commits:** `2af4da5` (the build; `5b2a302` on the worktree's branch, which is the name the review uses) and `923cf2d` (the review's fix round; `53f38cd` there).
- **Review:** `context/reviews/227-linux-host-packages-run-on-glibc-2-28-pr-2026-12-17.md`, by an agent that did not write the change. Round 1 said "Does not land yet" on one Medium: the check dropped glibc version names that are not numbers, so a file that needs `GLIBC_ABI_DT_RELR` (glibc 2.36) or `GLIBC_PRIVATE` could pass. It also had three Lows. Round 2 says "Lands", with no new finding.
- **Run:** none. No workflow runs on this branch, and neither workflow was run on GitHub. Each changed `run:` block was run here by hand. Run here (EXECUTED by the builder, the reviewer and the orchestrator): `pytest tests_wasiverse` 176 passed and 1 skipped against the wheel built for the floor, the check's own 45 tests, `ruff`, `mypy --strict`, `pytest tests/lint` 14 passed, the repository hygiene test.
- **The floor, read from the files built here** (x86-64, Rust 1.100.0, the pinned tools):

  | File | Newest glibc before | After | Bytes before | After |
  |---|---|---|---|---|
  | the wheel | tag `manylinux_2_38`, `GLIBC_2.38` | tag `manylinux_2_28`, `GLIBC_2.28` | 7,335,435 | 7,321,734 |
  | `wasiverse-linux-x86_64` | `GLIBC_2.38` | `GLIBC_2.28` | 19,059,800 | 19,058,520 |
  | `wasiverse-linux-x86_64.node` | `GLIBC_2.34` | `GLIBC_2.28` | 13,938,360 | 13,963,160 |

  After the change each file links only `libpthread.so.0`, `libc.so.6`, `libdl.so.2` and the loader. The ordinary build also linked `libgcc_s.so.1`.
- **The files work:** the suite passed against the wheel built for the floor, the Node test passed with the addon built for the floor, and the binary built for the floor ran a guest.
- **The tools:** `release/linker.txt` pins `cargo-zigbuild` 0.24.1 and `ziglang` 0.15.2 by hash, with Linux x86-64 and arm64 wheels of both. The reviewer checked all 20 hashes against PyPI.
- **What the fix round made of the check:** it reads glibc's numbered versions, counts `GLIBC_ABI_DT_RELR` as 2.36, and refuses any other glibc name that is not a number. It also reads the libraries a file links and refuses any outside glibc's own, so glibc alone sets the floor of a file that passes. That is stricter than the specification's decision 5 asks. The reviewer ran it against `readelf` on 3,499 system files: no wrong pass and no wrong refusal.
- **arm64 is not proven by a run.** No arm64 machine was at hand. The command line binary was cross-built here for arm64 at glibc 2.28 with the pinned tools: it links only glibc's own libraries, needs nothing newer than `GLIBC_2.28`, and passes the check. It was not run. The release's arm64 row is the first real proof.
- **Not done, by scope:** nothing was run on a real glibc 2.28 system. In the pull request workflow only the Python job's wheel is built for the floor; the conformance and guest jobs build ordinary wheels for their own tests.
- **What a reader of the release sees:** the two Linux glibc wheels are named `…-manylinux_2_28_<arch>.whl`. The binary and the addon keep their names. The attestations, the provenance and `SHA256SUMS` are made by the same jobs as before.
