# 227: Linux host packages run on glibc 2.28

- **Status:** drafted 2026-12-16 on `claude/gracious-thompson-oz1qg2` from the owner's instruction of the same day (`context/decisions.md`, "Linux host packages are built for glibc 2.28"). No pre-build review: it changes no guest, no artifact set and no build recipe (constitution §5.6), only how the release links three host files. Not built.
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

Not landed.
