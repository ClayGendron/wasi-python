# Wasiverse: the plan after the owner's rulings

- **Status:** research, 2026-12-13. A plan proposal at the owner's request ("Revise the plan and write the parity list"). It supersedes the roadmap, the repository transition and the `vfs` tiers of [the 2026-12-11 architecture plan](2026-12-11-wasiverse-architecture-plan.md); that plan's engine design stands where section 2 says so. It commits the project to nothing until the owner adopts it: no specification, no pin, no amendment.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), session https://claude.ai/code/session_01BD1pVG7dKqZCQVBL77StTW.
- **Stands on:** [the check of the plan](2026-12-13-the-wasiverse-plan-checked.md); [what wasiverse must carry](2026-12-13-what-wasiverse-must-carry-from-wasi-python.md); [the scope of 0.2.0](2026-11-17-the-scope-of-0-2-0.md), whose measurements and targets T1 to T15 it reuses; the owner's rulings of 2026-12-13 in [decisions.md](../decisions.md).
- **Research it waits on:** [what counting fuel on every call costs](2026-12-13-what-counting-fuel-on-every-call-costs.md) and [Android in the release](2026-12-13-android-in-the-release.md), both placeholders.

Labels: **EXECUTED**, **READ** and **INFERRED** as in the memos it stands on. A number with no label here is quoted from one of them and carries its label there.

## The short version

1. **Wasiverse is built in this repository, beside wasi-python.** wasi-python keeps releasing. The rename and the freeze happen when the new core does everything the runner does.
2. **The first release is the whole catalog on every platform, compiled by the release.** Ten programs, ten platforms, one compiled module per program per kind of machine, fetched by pinned hash.
3. **The engine is the 2026-12-11 design.** One Rust core, a fiber step machine, its own WASI layer, one wasmtime in an embedder.
4. **The project stays embedder-neutral.** Nothing here names `vfs`. Its integration test lives in `vfs`.
5. **Six milestones, each with a gate that counts.** No dates: the constitution keeps wall-clock out of promises.

## 1. The rulings

Each was asked through the owner's channel on 2026-12-13 and is recorded in `decisions.md`.

| # | Ruling | What it changes in the 2026-12-11 plan |
|---|---|---|
| R1 | Build beside the Python runner; rename at parity | Phase 0 (freeze and rename first) moves to the end |
| R2 | The first release carries the full catalog | unchanged; but it now waits on parity too (R11) |
| R3 | The embedder-neutral rule stands | `examples/vfs_embedder`, the features tuned for one embedder and its story names leave the plan; the file protocol is designed from WASI and POSIX |
| R4 | The release compiles every program for every platform | replaces "compile on the user's machine"; amends constitution §4.6 |
| R5 | Parity is measured on the new API; the judge is ported | the plan had no judge; section 4 says how equal passes are shown |
| R6 | Wasiverse serves all 46 WASI calls itself | unchanged; the budget and the proof are section 3's |
| R7 | The JS guest ships Node and Bun as planned | unchanged |
| R8 | Every call counts fuel; one compiled module per program | unchanged; the cost is measured first (placeholder) |
| R9 | Programs are fetched from the GitHub release by pinned hash | unchanged |
| R10 | Every platform wasmtime-py covers; Android if CI can do it reliably and efficiently | the plan named four runners; Android waits on its placeholder |
| R11 | Parity is everything wasi-python has today | the plan named none of it; the parity list is the bar |
| R12 | The spike folders are gone; re-run what gates a decision | the report's numbers are claims until the specification that needs one re-runs it |
| R13 | A downloaded compiled module is checked once and kept in a guarded cache; a developer's own `.wasm` is unrestricted | the plan's cache rules stand, with the check at download added |

## 2. What stands from the 2026-12-11 plan

- **The step machine** (EXECUTED in the check). A guest runs on a wasmtime fiber. Each step returns "the guest needs the host", "the guest used its slice", or "done". Sync and async hosts are small loops over it.
- **Its own WASI layer** (R6). `wasmtime-wasi` brings tokio and 76 crates (EXECUTED in the check).
- **Determinism at the WASI boundary.** A seeded `random_get`, a virtual clock and sorted directory listings make a replay repeat for every guest. `vfs` replays by re-running, so this serves it; it is also a feature for any embedder (INFERRED).
- **A file-backed cache.** A compiled module is mapped from its file, shared between processes and paged in on demand. The report's benchmark is not re-run; wasmtime's own loader does this on all three systems (READ in the check).
- **One wasmtime in an embedder.** The core is a plain Rust crate with no Python or Node binding inside, and it re-exports its `wasmtime`.
- **The pooling settings** the check re-ran: two fiber stacks a guest, and stacks that keep nothing resident when idle.

Three statements in that plan are corrected, not kept: "89 crates" is wasmtime alone; "zero `unsafe`" is true of the step machine only; and every claim about `vfs` in section 3 of the check.

## 3. What each ruling asks of the design

**R3, neutral.** The core's file protocol is specified from what WASI preview 1 and POSIX require: descriptors, flags at open, reads at an offset, appends, paged listings, errors at close. An embedder whose storage lacks a verb stages it on its side. The test that the core embeds in another Rust crate with one wasmtime and no tokio is generic and lives here.

**R4 and R10, compiled by the release.** Wasmtime accepts a compiled module when its architecture, its operating system and its compiler flags match the host (READ in the check). So ten platforms need at most six compiled sets: Linux, macOS and Windows, each on x86-64 and arm64. Linux covers glibc and musl, and Android if its triple reads as Linux (INFERRED; the Android placeholder tests it). Modules are compiled for a baseline CPU so one file serves every machine of its kind. The Python module is about 135 MB a platform (READ, the 0.2.0 memo, for the unmetered 0.1.6 module; the metered size is not measured). A developer's own `.wasm` still compiles on their machine.

**R13, the trust rule.** A `.wasm` is checked and compiled by wasmtime, so it is always inside the sandbox. A compiled module is native code that wasmtime runs unchecked. So: each downloaded file is hashed against the SHA-256 pinned in the installed package before it enters the cache; the release attests every one; the cache is the guarded one of specification 113; and no writable grant may overlap it.

**R6, the wall.** The host-folder path stops being wasmtime's code and becomes this project's. Its proof is the hostile-guest and escape checks, ported first, plus the WASI test suite and fuzzing. Its size is unknown; `wasmtime-wasi`'s equivalent is about 5,000 lines (READ in the check), and the 2026-12-11 plan's 2,300 is not a budget.

**R8, always metered.** `fuel_used` is always a number, and time slices come from fuel. A module compiled with fuel runs slower than one without; the placeholder measures by how much before the first module is shipped.

**R9, fetched.** The Rust crate and the command need an HTTPS client, about 26 crates with `ureq` (EXECUTED in the check). It sits behind a feature an embedder can turn off. An offline install is a documented copy of the same files.

**R7, Node and Bun.** `node` and `bun` are other projects' names, and their APIs have no natural end. The guest's specification fixes the list it ships and the suite slice that holds it, and says in `--version` what it is (constitution §4.11).

## 4. How parity is shown when the judge is ported (R5, R11)

Porting the judge changes the judge, and the judge may not be weakened to pass. So (INFERRED, a proposal for the first specification):

1. The old judge keeps running on wasi-python until the freeze. Nothing in `tests/` is edited to make room.
2. The new judge is a second tree. Each ported check names the check it came from.
3. A map file lists every accepted pass in `context/progress/accepted.json` beside its counterpart, or beside the reason it has none. A pass with neither is red.
4. Fuel is compared as a count between the two runners on the same binary (target T9 of the 0.2.0 memo), with the metering difference stated once.
5. Parity is declared by a run in which every mapped counterpart passes on every system the old judge runs on.

## 5. The order of work

Sizes are the 0.2.0 memo's: S is one specification, M two or three, L a track of several. Gates count; none times.

| Milestone | What lands | Gate | Size |
|---|---|---|---|
| **W0, adoption** | this plan adopted; the amendments of section 6; the `wasiverse` name held on PyPI, npm and crates.io (free on all three on 2026-12-13, READ from each registry's API); Rust's rules beside uv's | the owner's | S |
| **W1, the core** | the step machine, the pool, limits, the door, fuel on every call; then the WASI layer, virtual mounts before host folders; sessions and images designed in from the start | the ported hostile-guest and escape checks; the WASI test suite; the crash checks (T13); the embed-in-a-crate test. Reviewed as structural before it is built | L |
| **W2, Python at parity** | the new Python API on the core, in the parity list's order: one call, limits, files, tools, output, sessions, images | section 4's run, on today's four systems | L |
| **W3, delivery** | the release compiles each program for each kind of machine; download by pinned hash; the guarded cache; the platform matrix | on a machine that has never run it: install, download, first call with `compiled` 0 and `loaded` 1, on every platform; every asset's attestation verified and its hash read back | M |
| **W4, Node** | the Node binding and the cross-host conformance suite | the same results and the same fuel from Rust, Python and Node (T9) | L |
| **W5, the catalog** | one specification a program, smallest first: `awk`, `sed`, the utilities, `sqlite3`, `rg`, `jq`, then `perl` with its judge from wasi-perl, then the JS guest | each program's own suite in the release shards, its pins, its licence approved, its notice shipped | L |
| **W6, the release** | parity declared; wasiverse 0.1.0; the rename; wasi-python and wasi-perl frozen with a pointer; the security and structural reviews | every gate above re-run on the release's wasmtime | M |

W3 can run beside W2, and W5's small programs can start once W1's gate is green. W2 does not wait on W5. The first release waits on all of them, which is what R2 and R11 together mean: wasi-python is maintained, and its users lose nothing, for as long as that takes.

## 6. What the rulings change in the constitution and the rules

The rulings imply these; none is made by this memo. The owner amends, as every amendment so far.

- **§3**, "builds one artifact well" and "ships no shell": the project builds several programs. It still ships no agent, no server and no file system of its own.
- **§4.3**, "No JavaScript": it meant no JavaScript host path. A JS interpreter compiled to `wasm32-wasip1` is a guest; the wording should say so.
- **§4.6**, "nothing compiled per host is ever published": replaced by R4 and R13.
- **§4.12**, licences: each new program's licence is approved in its specification before it is linked or shipped. The catalog brings MIT, BSD, the Unlicense, onetrueawk's licence and Artistic-1.0-Perl; any not yet approved is asked of the owner first.
- **§4.13**, tooling: `cargo`, `rustfmt` and `clippy` beside `uv` and `ruff`.
- **§1 and §2** change at W6, with the rename, not before. **§4.5** stands as it is (R3).
- **`AGENTS.md`**: the structural rules name Python modules; Rust needs its own. The proof-of-origin rule extends to crates.io and npm, whose publishing grants are the owner's to make.

## 7. Risks

| Risk | Evidence | What the plan does |
|---|---|---|
| The first release is far away | R2 with R11: ten programs and full parity | wasi-python keeps releasing; each milestone is useful alone |
| The owned WASI layer has a hole | it is new security code | W1's gate is the escape checks, before any feature |
| Every wasmtime major rebuilds every module | a module is refused across versions (EXECUTED, the 0.2.0 memo) | one workflow compiles all six sets; target T15 |
| A user's image starts slowly | a copy-on-write start needs a compile per image (EXECUTED, the 0.2.0 memo) | the shipped image starts copy-on-write; a user's is copied in, as today |
| The numbers behind the catalog are unverified | the spike folders are gone (R12) | each program's specification rebuilds it and records its own |
| Another project ships first | Eryx has a crate, a wheel and an npm package (READ, the 0.2.0 memo) | the data stack is the difference; wasi-python keeps shipping it meanwhile |

## Where it stopped

This is a plan from rulings and from one check. It specifies nothing. The core's first specification is the next document, and it decides the things section 3 and the parity list leave to it.

## One line

Build the 2026-12-11 engine here, beside wasi-python, prove it with a ported judge, ship ten programs compiled for every platform, and rename only when nothing is lost.
