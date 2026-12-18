# The night of milestones 2 and 3: what was built, how it was checked, and what is open

- **Status:** an account, 2026-12-18, of the work on `wasiverse-build` between 22:05 Eastern on 2026-12-17 and 06:00 on 2026-12-18. It is written for the owner to read first.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), the session that ran the night's work through sub-agents.
- **Stands on:** [the design of wasiverse](2026-12-17-milestone-2-the-design-of-wasiverse.md), [the structural review](2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md), [the same features in every library](2026-12-18-the-same-features-in-every-library.md), and the fresh review in `../reviews/wasiverse-build-fresh-review-of-the-night-2026-12-18.md`.

Labels: **EXECUTED** means a command was run and its output read, by this session or by the sub-agent named. **READ** means code or a log was read. **REPORTED** means a sub-agent said it and this session did not run it again. **INFERRED** means concluded without either.

## The short version

The features the README promises work in every library. Sessions, snapshots, and named tools run for Python, JavaScript, and Perl from Python, Node, Bun, and Rust, on one Rust front door, and two suites compare the four hosts byte for byte. The documentation site has eighteen pages, and every example on a library page or a teaching page is held to source that a test runs.

The owner's ruling that Python and Node are thin layers is met for Node and half met for Python. A structural review at 02:30 found that Python still made most decisions itself. The rest of the night closed a good part of that. What remains is listed in section 5 with sizes.

Two of the night's four pushes went red in CI and mailed the owner. The last push is green on Linux, macOS, and Windows. Section 4 says why the two failed and what changed in how a push is checked.

## 1. What was built

All of it is on `wasiverse-build`. The night made 178 commits, without counting merges (EXECUTED, `git log --since`).

- **One front door.** `crates/wasiverse` holds runs, sessions, snapshots, tools, limits, results, determinism, download, and the error codes. It is 8,952 lines without the command.
- **Python on the front door.** The old Python driver is deleted. Python's tools run on the front door's events; two of Python's three tool files are gone. `python/wasiverse` went from 10,468 lines at the start of the night to 7,509.
- **Node and Bun on the front door.** The Node binding depends on the front door crate alone.
- **The command as a client.** Its download, its default folders, its exit statuses, and its cache warning come from the front door. Its direct uses of lower crates went from 26 to 11.
- **The same features in each library.** Results and figures, `onOutput`, `Errno`, a determinism option with the same fields, `store`, `args`, download from a folder, pooling off unless asked, `--env` and `--entrypoint` in the command. The memo on features lists each one and each gap left.
- **The documentation site.** Learn, Libraries, and Reference groups; pages for Python, Node and Bun, Rust, and the command; four teaching pages (a run or a session, an agent loop, when a run fails, running in production).
- **Checks that hold the pages.** Each library page's code blocks are files that a test compiles and runs. The README's examples run in all four hosts.
- **A guard for the layers.** `tests_wasiverse/test_crate_layers.py` lists every lower crate a binding or the command still names, file by file. The list may only shrink.

## 2. How it was checked

- **Cross-host conformance (EXECUTED by sub-agents, on this Mac).** 33 cases identical across Rust, Python, Node, and Bun. 64 session case runs pass, with 4 skipped where a program is not built.
- **A clean-clone walk of the CI workflow before each push (EXECUTED by a verifier sub-agent).** Its last full report is in section 4.
- **Three reviews by fresh agents that wrote none of the code.** Two rounds on the tool-bounding work, a structural review of the whole tree, and a correctness review of the later commits. The last two are committed word for word.
- **What no Mac run covers.** The Linux and Windows legs, the pinned Bun and TypeScript versions, and every test that needs the Python set built from this tree. CI is the only place those run. Both red pushes came from this gap.

## 3. The reviews and their findings

### The structural review, at commit 417f4882

| Finding | State at the end of the night |
|---|---|
| H1 the snapshot deadline decided in two places | Closed. The front door decides 600 seconds. One new fault came with it: an explicit 60 is read as unset (section 5). |
| H2 determinism written five times | Closed. One default and one preset in the front door; Python, Node, and the command take them. A conformance case compares the presets. |
| H3 the Rust surface hands out lower crates' types | Partly closed. `Catalogue` is the crate's own type, the listing module is private, the store error is opaque, and re-exported types are non-exhaustive. `Snapshot`, `SnapshotOrigin`, `VerifiedFile`, and the file request types are still the lower crates' own. |
| H4 the snapshot file carries wasi-python's name | Closed for the first line and the version field. `image_bytes`, `image_sha256`, and `guest_paths` wait for the owner's names. |
| H5 Python makes its own decisions | Partly closed. Done: tools, determinism, errors by code, download, `args`, pooling. Not done: Python still fills in every default itself, merges turn limits, reads the catalogue to refuse an unknown program first, keeps its own session phases and idle timer, copies some validation, and vets tool schemas before the front door. |
| H6 bindings and the command reach past the front door | Closed for Node. The command went from 26 direct uses to 11. The Python binding still names the engine, the manifest, and the system-call crate; its report lists each use and what the front door would need to offer. |
| M1 errors turned into codes in each binding | Closed. `Error::code()`; both bindings map on it. Node still carries a failed snapshot's details through its message as base64. |
| M2 the tool plan | Mostly closed. Python keeps its schema check and its rule that a timeout is finite and above zero. |
| M3 smear inside the front door | Partly closed. Lowering is in one module and the copy-cap rule is one function. The two stepping loops remain. |
| M4 Node's close during an async run | Closed, with a test that is exact except for the reason, which a race decides. |
| M5 mount source names differ | Open, for the owner. |
| M6 retired words | Closed in Rust messages and the command's prose. Open in Python docstrings, the Python binding's class names, and three public names (section 5). |
| M7 no size rule for Rust or JavaScript | Open. |
| M8 test seams in the product | Partly closed. Node's variable that loaded native code from any path is removed. The test-catalogue key in Node and one statistics reset in the Python binding remain. |
| M9 dead code | Partly closed. Stale stub classes and uncalled helpers are gone. `python/wasiverse/cli.py` stays because the legacy checks reach it. |
| M10 smaller gaps | Closed, apart from Node's clamp of fuel at 2^53 - 1. |

### The fresh review of the later commits

One High and four Mediums, all answered the same hour (REPORTED by the authors, with a failing-first test for each fix).

- **High, fixed.** A quick synchronous Python tool in an async run was sometimes answered as timed out though it finished. The reviewer showed it 15 times in 3,000 with a probe. The new test makes the race happen every time.
- **Medium, fixed.** With tools and results both on, a display too large to copy was dropped silently. It is now told its room and sent again cut to fit.
- **Medium, not reachable as written.** A very wide integer argument cannot reach Python, because the front door refuses an integer past 64 characters. A guard and a test were added anyway.
- **Medium, fixed.** Node's `download`, its constructor, and its determinism option now refuse an unknown key.
- **Low, fixed.** A panic on a huge timeout, a session's copy cap carried from one turn to the next, an answer accepted before its tool event was handed out, two errno names Node had dropped, and four tests that did not test their claim.
- **Low, open.** Listed in section 5.

## 4. The pushes, and why two went red

| Push (Eastern) | Commit | CI |
|---|---|---|
| 23:06 | `e012dc53` | green (READ, `gh run list`) |
| 02:27 | `543f814b` | red in six jobs |
| 03:34 | `05cf2e1b` | red in two jobs |
| 04:26 | `d9764b64` | green, all thirteen jobs, run 50266235640 (READ, `gh run view`) |

- **02:27, one clippy lint.** CI's runners use Rust 1.100.0. This Mac's default was 1.97.1, which does not raise the lint. The library failed the lint, so no job above it reached its tests. Every agent and the verifier have used `cargo +1.100.0` since.
- **03:34, four failures in places a Mac run skips.** Fourteen tests that need the tree-built Python set passed a `snapshot=True` or `False` that left the interface when Python moved onto the front door. One docs block printed this Mac's first package where the tree-built set's differs. A test shim failed on Python 3.12, which CI runs; this Mac runs 3.15. One command test compared a path that Windows shows with a different separator.
- **What changed.** The verifier now runs the Python suite under 3.12, lists every test it skips and reads each against the present interface, and reads every changed Rust and Node test for Windows assumptions.

The verifier's report on the final head, `d9764b64` (EXECUTED by the verifier, in a clean clone):

- It predicted green for all thirteen jobs.
- The Python suite gave the same result under Python 3.12 and 3.15: 745 passed, 5 failed, 347 skipped. The five are two installer checks that fail on this Mac, one legacy check that failed before the night, and two docs blocks that need the Python set built from this tree.
- It opened the gate on the 48 tests that wait for the tree-built set and ran them against the older local set. None failed on a name or keyword that left the interface; each failure was behaviour the older set lacks.
- It read about 13,000 added lines of Rust for Windows assumptions and found none left.
- Every clippy and format step passed under Rust 1.100.0, and the five published crates build under 1.97.1.
- Not run: the Linux and Windows legs themselves, and the pinned Bun and TypeScript versions.

## 5. Open, for the owner

Every default taken overnight is in `context/decisions.md` under "Defaults the agent took overnight", in three batches. These are the items that most want a decision.

**Known faults left in the code**

- `make_snapshot` with an explicit 60-second deadline runs for up to 600. The front door cannot tell 60 from unset; the fix is a change to its options.
- `Session.close()` from another thread waits on an async turn's tool when neither the turn nor the tool has a limit.
- A network failure in Python's `download` raises `NotInstalled`. It may want its own class.
- One Python test, `test_session_multi_turn_async_quit_checkpoint_and_reaper`, was seen to fail once under eight workers and passes alone.
- No test raises `PoolExhausted`.
- An idle Rust or Node session keeps its memory until it is touched. Python frees it on a timer.
- Each run or session may leave four tool calls running, and nothing bounds the sum across a process.

**Names to choose**

- The command's JSON keys `has_host_door` (proposed `tools`) and `guest_sha256` (proposed `module_sha256`), and the option `allow_host_door` (proposed `allow_host_import`).
- The snapshot origin's `image_bytes`, `image_sha256`, and `guest_paths`.
- The mount source types, which have different names in each library.
- `SnapshotFrom`, and whether `Completed` gains `success()`.

**Work not started, with its size**

- Python sends only what the caller set, and the front door fills in the rest: not sized; it touches `_types.py`, `_validate.py`, `_session.py`, and the binding's option conversion.
- The cut of Node's JavaScript: about 200 to 250 of 1,775 lines, two to three hours.
- The mount adapter written once in Rust: about 500 lines, three to four hours.
- An idle timer in the front door: 250 to 350 lines, and structural.
- wasi-python in its own folder, released on its own. The structural review lists seven couplings that need design first: the Python program's build, shared formats and variables, the legacy checks, one uv project, the `release/` folder, the workflows, and shared `build/` and `downloads/`.
- A `rust-toolchain.toml` that pins what CI uses.

**The README, which no agent edited**

- The limits table names Rust's folder type `HostGrant`; the public type is `Grant`.
- The Install block says `cargo install wasiverse` where a library is added with `cargo add wasiverse`.
- The Sessions example prints a trailing space; `print(used, *done.stdout.decode().split())` would not.

**Before a release**

- A Linux build of the JavaScript, Perl, and `rg` programs and regenerated pins. The committed pins for those are stale.
- The security review and the structural review on the commit before the version bump.
- The two side worktrees (`../wasi_python-wt/mac-builds` on `rust-page-gaps`, `../wasi_python-wt/run-program-first` on `parity`) are merged and clean. Removing a worktree is the owner's to ask for.

## 6. In one line

The product does what the README says in all four hosts and the site teaches it; the layers are thinner than they were at midnight and not yet as thin as the ruling asks, and this page says exactly where.
