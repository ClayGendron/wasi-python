# Wasiverse — Hardened Architecture & Implementation Plan (Post-Validation & Co-Design Review)

- **Status:** agreed architecture & implementation plan (updated 2026-12-12 after 10 empirical spikes + 6-agent `vfs`/`wasiverse` co-design review and 3 follow-up probes).
- **Owner:** Clay Gendron
- **Companion evidence:** [2026-12-11-wasiverse-ten-spike-validation.md](2026-12-11-wasiverse-ten-spike-validation.md)
- **Labels:** EXECUTED (measurements reproduced in the 10 validation spikes and 3 follow-up review probes), READ (facts read from `ClayGendron/vfs`, `wasmtime@v51.0.1`, `wasi-python`, `wasi-perl`, and upstream sources), INFERRED (projections and architecture sizing).

**Mission:** Consolidate `wasi-python` and `wasi-perl` into **wasiverse** (renaming `ClayGendron/wasi-python` in place) — one shared Rust/Wasmtime sandbox engine with zero-dependency PyPI and npm packages plus a Rust crate that `ClayGendron/vfs` links directly in Phase 1, running lightweight and heavy CLI programs compiled to `wasm32-wasip1` (plus arbitrary untrusted `.wasm` modules) at millisecond latency. Every size, latency, fuel, and compatibility figure in this plan comes from EXECUTED spikes and review probes in [2026-12-11-wasiverse-ten-spike-validation.md](2026-12-11-wasiverse-ten-spike-validation.md) unless marked READ or INFERRED.

---

## 1. Locked & Empirically Hardened Architectural Decisions

| Dimension | Hardened Decision | Empirical Backing |
|---|---|---|
| **Repository & Legacy Transition** | Rename `ClayGendron/wasi-python` → `ClayGendron/wasiverse` **in place** (all legacy `wasi-python` PRs `#122`/`#123`/`#124`/`#126`/`#127`/`#149` are already merged into `dev`); freeze `wasi-python` (≥`0.1.8`/`0.1.9`) and `wasi-perl` (≥`0.1.0`) on PyPI with README pointers | Preserves stars/history/redirects; avoids maintaining wrapper wheels (READ). |
| **Core Execution Model** | **One single zero-Tokio, zero-`unsafe`, fiber-backed `StepMachine` core** (`wasiverse-core`) on trimmed `wasmtime 51.x` (`std`, `runtime`, `cranelift`, `pooling-allocator`, `parallel-compilation`, `gc`, `gc-drc`, `async` — **89 unique crates, zero `tokio`, zero `wasmtime-wasi`**); sync CLI/Rust/Python, async Python/Node/Bun, and `vfs` supervised workers are all thin (~10–35 LOC) drivers over `StepMachine::step(reply) -> Step` | EXECUTED (Review Probe #1 & Spike 01): `wasmtime/async` adds **+1 crate** (`wasmtime-internal-fiber`) and **0 Tokio**; **0.35–0.36 µs/step**, **11.8 KiB/guest** active fiber RAM, **64 KiB** idle across 16×4 MiB stacks (`async_stack_keep_resident(0)`), **0.028 ms** CoW instantiate+drop, **12/12** single-slot crash tests, **9/9** fiber/EH/41-thread-hop/500×-drop tests passed. |
| **WASI Preview1 & `HandleFs`** | **Own 46-function `crates/wasiverse-wasi-p1`** directly on `wasmtime::Linker` (zero `wasmtime-wasi`, zero WAT trampoline, **one** unified FD table) over an **18-op handle-based `HandleFs` / `FsRequest` protocol** (open flags, range reads, tail-only append, paged `fd_readdir`, close-time errors); simple standalone users use `PathFsAdapter` (3 RO / 8 RW methods); OS host dirs use synchronous **`cap-std`** behind optional `#[cfg(feature = "os-fs")]` (OFF in `vfs`) | EXECUTED (Review Probe #5) & READ (`vfs` Python-guest Spec Decision 6): `wasmtime-wasi` `p1` pulls `p2`, `component-model`, `tokio` (7 features incl. `net`), and 10 `icu4x` crates (**164 crates, +1.96 MiB raw / +625 KiB gz**); own 46-fn p1 = **+0 crates, +186 KiB raw / +56.5 KiB gz**, deleting ~500 LOC of trampoline glue and solving `vfs`'s `O_EXCL`/`O_TRUNC`/`O_APPEND`/range/page gaps. |
| **Resume & Determinism** | Drop the live-RAM "thousands of paused sandboxes" Tokio pitch (`vfs` H5 resumes by fresh CoW re-instantiation + fingerprint replay; standalone live pause is already free by holding an idle `StepMachine`); ship **`DeterminismConfig`** at the WASI p1 boundary (`RandomMode::Seeded([u8; 32])`, `ClockMode::Virtual \| YieldToHost`, sorted `fd_readdir`, normalized `filestat`, `BTreeMap` flush order, `module_fingerprint()`) | READ (`vfs` `roadmap.md` H5/D42, `reactor_main.c:599,722`, `wasi-reactor.c:228-278`, `_snapshot.py:58-60`): a step machine alone does **not** make Python/JS/Perl/arbitrary `.wasm` replay-deterministic, and env vars break Perl's preload snapshot; WASI-boundary determinism solves all guests universally with 40 B of state in `vfs` 0.1.0 and zero snapshot breakage. |
| **Single Wasmtime in `vfs` (Phase 1)** | `vfs-core` links `wasiverse-core` (`default-features = false`, `os-fs` OFF) + `wasiverse-manifest` directly as Cargo crates in **Phase 1**, drops its direct `wasmtime` dep (using `wasiverse_core::wasmtime`), and adds a thin ~250–350 LOC `wasiverse_binding.rs` beside `shell_binding.rs`; `wasiverse-core` defaults `macos_use_mach_ports(false)` and shares one fork-safe `EpochTicker` | READ (`wasmtime@v51.0.0` `signals.rs` & `machports.rs`, `vfs-core/Cargo.toml`): two linked `.so`s race crate-local `sigaction` `TRAP_HANDLER` (host `SIGSEGV`), clash on macOS Mach ports, and double ~12 MiB binaries, Rayon pools, and epoch threads; zero `pyo3` in `wasiverse-core` prevents `pyo3` minor-version lockstep. |
| **Standalone Host Packages** | Zero-dep `cp311-abi3` PyPI wheel (**~4.15 MiB**, built on `manylinux_2_28`), zero-dep NAPI-RS npm package (**~4.12 MiB** per platform via `optionalDependencies`, verified on **Node 22 + Bun 1.2**), and `crates.io` crates | EXECUTED (Spike 03 + Review Probe #5): `Requires-Dist` empty; `ldd` only `libc` + `libgcc_s`. Node/Bun async runs step `StepMachine` on a **dedicated bounded Rust worker thread pool + `Deferred`** (never `napi::Task`, which deadlocks at 2 threads on Bun / 4 on Node). |
| **Artifact Delivery & `.cwasm` Cache** | Compiled `.wasm` guests on GitHub Releases, pinned in leaf `crates/wasiverse-manifest` + detached signed `guest-manifest.toml`; explicit `wasiverse download --programs <list> \| --all`; **uniform verified file-backed `Module::deserialize_open_file`** across Linux, macOS, and Windows (no `memfd`, no Windows `Vec<u8>`, no hot-path BLAKE3 hashing); arbitrary untrusted `.wasm` (Story T6) compiles into process-private byte-bounded in-memory LRU only | EXECUTED (Review Probe #6 & Spike 09) & READ (`wasi-python` Spec 113 Decision 3, `wasmtime` Windows `mmap.rs`): on 299 MiB across 4 procs, file-backed `MAP_PRIVATE` uses **31.0 MiB PSS / 0.0 MiB `Shmem` / 0.8 ms** vs **1,195.8 MiB `Shmem` / 1,387 ms** for per-proc `memfd` (**38.6× less RAM, 1,700× faster**), preserving lazy demand paging (40 MiB vs 299 MiB) and CoW. Security rests on grant-overlap refusal + OS ownership/mode/ACL/`nlink==1` + `openat` + atomic rename; `.blake3` sidecars are opt-in corruption checks (`wasiverse verify`). |
| **Target ABI & Security Wall** | `wasm32-wasip1` + standard Wasm EH (`try_table`, `-mllvm -wasm-use-legacy-eh=false`) + Wasm SIMD128; guest reaches host **only** via `wasi_snapshot_preview1` + one Host Door import (`wasiverse_host::call`, plus `host::call` alias for legacy `python.wasm`) | EXECUTED (Spikes 01, 05, 06): Pre-instantiation `validate_imports` + eager `instantiate_pre`; 1 MiB pre-copy door cap (0 bytes copied on attacks); re-entrancy guard; `host_alloc.call_async` traps propagated. |
| **Licensing** | **`wasiverse` stays Apache-2.0; 100% permissive guest catalog (zero GPL)** | READ / EXECUTED (Spikes 04, 06, 07, 08): Every guest is MIT / Apache-2.0 / BSD / PSF / Public Domain / Artistic-1.0-Perl. |
| **CI/CD & <1 Hr Security SLA** | Monorepo with **independent component tags**, path-filtered PR CI (`ci_classifier.py`, 1–18m), 28-step layered Python build cache, shared `CARGO_TARGET_DIR` per OS, and detached signed guest manifests | EXECUTED / INFERRED (Spike 10): Runner CVE **20–30m** (`vfs` can bump `wasmtime` patch in parallel via SemVer caret), Small-guest CVE **11–18m** (22–30m w/ leaf manifest bump), Python/C-ext CVE **15–37m** (worst-case CPython/wasi-sdk **33–47m** on one free `ubuntu-24.04-arm` runner). |

---

## 2. System Architecture & Monorepo Layout

```mermaid
flowchart TD
    subgraph Host["Host Applications (Work Great Together AND Apart)"]
        VFS["ClayGendron/vfs (Phase 1 Rust crate link; thin ~300 LOC wasiverse_binding.rs; os-fs OFF)"]
        R["Rust Caller (crates.io: wasiverse-core)"]
        P["Python Caller (PyPI: wasiverse, cp311-abi3, 0 deps, ~4.15 MiB)"]
        N["Node / Bun / TS Caller (npm: wasiverse, 0 deps, ~4.12 MiB)"]
        C["Standalone CLI (wasiverse download / run / compile / verify)"]
    end

    subgraph Core["Shared Rust Core (crates/wasiverse-core + wasiverse-wasi-p1 + wasiverse-manifest)"]
        ENG["Wasmtime 51 Engine (89 crates, 0 Tokio, CoW, 2N mem, 2N stacks, macos_use_mach_ports=false)"]
        STEP["StepMachine (wasmtime/async fiber + Waker::noop(), Send, 0.36 us/step, fuel_slice)"]
        P1["Own 46-fn WASI p1 (1 FD table, 0 trampoline) + 18-op HandleFs / PathFsAdapter"]
        DET["DeterminismConfig (Seeded ChaCha20 RNG, Virtual/Yield clock, sorted readdir, BTreeMap flush)"]
        DOOR["Universal Host Door (wasiverse_host::call + host::call alias, 1 MiB pre-copy cap)"]
        ART["ArtifactStore (zstd-19, dual SHA-256) + Uniform deserialize_open_file Cache + Story T6 Mem LRU"]
    end

    subgraph Guests["WASI preview1 Guests (GitHub Releases, SHA-256 Pinned + Signed Manifest)"]
        PY["python.wasm + stdlib.zip (CPython 3.15 + SciPy stack)"]
        JS["js.wasm: bun / node / js / qjs (QuickJS-ng + OXC TS + Node & Bun APIs)"]
        PL["perl.wasm + lib (Perl 5.42 + XS)"]
        JQ["jq.wasm (jaq 3.2 — JSON/YAML/TOML/XML/CSV/CBOR)"]
        AWK["awk.wasm (onetrueawk — 74 KiB zstd, UTF-8 + --csv)"]
        UT["utils.wasm (pure custom Rust multicall — 92 KiB zstd, 16 cmds)"]
        EX["Bonus CLIs (sqlite3 509 KiB, rg 640 KiB, FreeBSD sed 44 KiB)"]
        ARB["Arbitrary untrusted .wasm (vfs Story T6 — mem LRU only)"]
    end

    VFS -->|"StepMachine on shell_pool() + 1 wasmtime"| Core
    R --> Core
    P -->|"PyO3 + ~30-LOC asyncio step loop"| Core
    N -->|"NAPI-RS + bounded Rust pool + Deferred"| Core
    C -->|"8-LOC sync step loop"| Core

    Core -->|"WASI p1 + Host Door"| PY
    Core -->|"WASI p1 + Host Door"| JS
    Core -->|"WASI p1 + Host Door"| PL
    Core -->|"WASI p1"| JQ
    Core -->|"WASI p1"| AWK
    Core -->|"WASI p1"| UT
    Core -->|"WASI p1"| EX
    Core -->|"WASI p1"| ARB
```

### Repository & Cargo Feature Layout (Aligned with `vfs`: `edition = "2024"`, `Apache-2.0`, `lto = "thin"`)

```text
wasiverse/
├── crates/
│   ├── wasiverse-manifest/    # Leaf crate (~100 LOC): baked artifacts.toml + SHA256SUMS
│   │                          #   (updating guest hashes NEVER recompiles wasiverse-core/wasmtime!)
│   ├── wasiverse-wasi-p1/     # Pure-Rust 46-fn WASI preview1 table (~2,300 LOC, 0 Tokio, 0 wasmtime-wasi)
│   │                          #   1 FD table, 18-op HandleFs / FsRequest, PathFsAdapter, ZipFs, MemFs,
│   │                          #   DeterminismConfig, optional #[cfg(feature = "os-fs")] HostDirFs (cap-std)
│   ├── wasiverse-core/        # Pure Rust engine (0 pyo3, 0 napi, 0 Tokio; `pub use wasmtime;`):
│   │                          #   StepMachine (wasmtime/async fiber), SandboxEngine (CoW, 2N mem/stacks),
│   │                          #   fork-safe EpochTicker, Host Door, crash containment, ArtifactStore &
│   │                          #   uniform deserialize_open_file .cwasm cache + Story T6 in-memory LRU.
│   │                          #   Features: default = ["cranelift", "pooling", "cache", "download", "os-fs"]
│   │                          #   (vfs links with default-features = false, features = ["cranelift",
│   │                          #    "pooling", "cache", "download"] -> 0 cap-std, 0 Tokio, 1 wasmtime!)
│   ├── wasiverse-cli/         # Standalone CLI (optional wasmtime/all-arch for cross-arch --compile)
│   ├── wasiverse-py/          # Standalone PyO3 abi3-py311 wheel (0 Python deps, ~4.15 MiB)
│   └── wasiverse-node/        # Standalone NAPI-RS addon (0 npm deps, ~4.12 MiB, Node 22 + Bun 1.2)
├── examples/
│   └── vfs_embedder/          # Phase 1 CI gate proving 1 wasmtime, 0 Tokio, 0 os-fs, shell+guest CoW
├── guests/
│   ├── python/                # Migrated from wasi-python (28-step layered cache for <55m CVE SLA)
│   ├── js/                    # QuickJS-ng (pinned C) + OXC full TS + Node/Bun APIs + Wizer snapshot
│   ├── perl/                  # Migrated from wasi-perl + static XS Host::Door
│   ├── jq/                    # jaq 3.2+ (opt-level=3+LTO, 25-line WASI patch for -i & repl)
│   ├── awk/                   # onetrueawk (0 upstream patches, standard Wasm EH, 1 MiB stack)
│   ├── utils/                 # Pure custom Rust 16-cmd multicall (imara-diff, md-5, sha2, rustix)
│   └── extra/                 # sqlite3 (unix-none), upstream ripgrep 16+, FreeBSD sed
├── conformance/               # Cross-language parity suite (Rust, Python, Node, Bun) + wasi-testsuite
├── manifests/                 # artifacts.toml + detached signed guest-manifest.toml schemas
├── context/
│   ├── archive/wasi-python/   # Archived pre-rename wasi-python history
│   ├── constitution.md        # Wasiverse constitution
│   ├── roadmap.md             # Living roadmap
│   ├── specifications/        # Wasiverse specs (001+)
│   ├── reviews/               # Independent reviews
│   └── research/              # Benchmarks & spike records
└── .github/workflows/         # ci_classifier.py PR tracks, independent releases, <1h security lane
```

---

## 3. Hardened Guest Program Catalog & Verified Sizes

All shipped artifacts are **100% permissive (zero GPL)** and import **exclusively `wasi_snapshot_preview1`** (union across all 9 canonical guests = **43/46** WASI p1 functions, EXECUTED in Review Probe #5) plus `wasiverse_host::call` for `python`, `js`, and `perl`. The entire non-Python suite downloads in **~2.56 MiB (`zstd -19`)** (EXECUTED).

### Tier 1 — Mandatory for `vfs` 0.1.0 Core (Stories T5a, T5b, H5)

| Command(s) | Implementation & Hardened Build Recipe | Licence | Measured Size (Raw / `zstd -19`) | Target Warm Latency | Verification Suite |
|---|---|---|---|---|---|
| `python`, `python3` | CPython 3.15 + SciPy/office stack (`wasi-python`, split into **28 cached build steps**; decouple `qhull` from `libjpeg`/`FreeType`; 42/46 WASI p1 imports) | PSF + recorded permissive notices | ~110 MiB / ~16 MiB (+ 42 MiB stdlib) (READ) | ≤3 ms empty; ≤10 ms pandas groupby (CoW) (INFERRED) | CPython `Lib/test`, per-package suites, native oracle, escape suite, deterministic replay suite |
| `bun`, `node`, `js`, `qjs` | **QuickJS-ng** (pinned C / `RQUICKJS_SYS_NO_WASI_SDK=1`) + **full OXC** (`oxc_parser + semantic + transformer + codegen`) + pinned **SQLite 3.54.1 (`unix-none`)** + **Wizer CoW snapshot** + lazy precompiled QuickJS bytecode + `JS_SetMaxStackSize ≤ max_wasm_stack / 4` + **reseed `Math.random()` from WASI `random_get` at `run()` entry** | MIT + Apache-2.0 + Public Domain | **2.09 MiB / 670 KiB** (EXECUTED) *(~3.4 MiB / ~1.1 MiB w/ `bun:sqlite` + `zlib`, INFERRED)* | ≤2–3 ms (after Wizer snapshot, INFERRED) | TC39 **Test262**, filtered pinned Node (`test/parallel/`) & **Bun** (`test/js/bun/`) slices, native `node` & `bun` oracle, recursion-catch, deterministic replay & refusal tests |

#### Curated `bun` / `node` / `js` Sandbox API & CLI Matrix
- **CLI dispatch (`argv[0]`):** Node-style (`node <file>`, `-e`, `-p`) and **Bun-style** (`bun <file.ts>`, `bun run <file>`, `bun -e`, `bun -p`, `bun test <file>`).
- **Web / WinterTC core:** `console`, `URL`, `URLSearchParams`, `TextEncoder`/`TextDecoder`, `atob`/`btoa`, `structuredClone`, `Blob`, `crypto.getRandomValues`, `performance.now`, `queueMicrotask`, `setTimeout`/`clearTimeout` (preemptible `poll_oneoff` yielding `HostRequest::Sleep`).
- **Node subset:** `node:fs` (sync + `fs/promises`), `node:path` (POSIX), `node:process`, `node:buffer`, `node:url`, `node:util` (subset), `node:crypto`, `node:zlib`, `node:assert`, `node:events`, `node:querystring`, `node:os` (safe constants), ESM + CJS `require()` interop (including `require(esm)` for sync modules).
- **Bun subset:** Full `.ts`/`.tsx` transpilation (including `enum`, `namespace`, inline `type` imports), `Bun.file()`, `Bun.write()`, `Bun.Glob`, `Bun.hash()`, `Bun.CryptoHasher`, `Bun.gzipSync`/`gunzipSync`, `Bun.deepEquals`, `Bun.inspect`, `Bun.TOML.parse`, `Bun.YAML.parse`, `Bun.semver`, `Bun.argv`, `Bun.env`, `Bun.version`/`Bun.revision` (`-wasiverse`), `bun:sqlite` (direct `extern "C"` FFI over shared pinned `libsqlite3.a` with `unix-none`), and `bun:test`.
- **Host Door:** `import { tools } from "wasiverse:host"` (both sync & async-returning ergonomic wrappers; zero Asyncify).
- **Explicit Refusals (`"not available in the wasiverse sandbox"`, zero traps):** `node:child_process`, `node:net`, `node:http`/`https`/`http2`, `node:tls`, `node:dgram`, `node:dns`, `node:worker_threads`, `node:cluster`, `node:vm`, `.node` native addons, `Bun.serve`, `Bun.spawn`, `Bun.$`, `Bun.connect`/`listen`, `Bun.build`, `Bun.ffi`, `bun install`.

### Tier 2 — `vfs` 0.1.0 Full & Shell Offload (Ruling 73 / Story T6)

| Command(s) | Implementation & Hardened Build Recipe | Licence | Measured Size (Raw / `zstd -19`, EXECUTED) | Warm Latency / Fuel | Verification & Caveats |
|---|---|---|---|---|---|
| `perl` | Perl 5.42 + core XS + `Cpanel::JSON::XS` + `MIME::Base64` + optional static XS `Host::Door` (from `wasi-perl`; 33/46 WASI p1 imports; deterministic via WASI `random_get` without touching `FROZEN_ENV`) | Artistic-1.0-Perl | **8.27 MiB / 2.01 MiB** | ≤2–4 ms (INFERRED) | Perl `t/` suite + native 5.42 oracle; lazy `op: "list"` for preload images |
| `jq` *(+ YAML/TOML via `--from`/`--to`)* | **`jaq 3.2+`** (`--no-default-features`, **`opt-level=3 + lto=true`**, NOT `opt-level=z`, + 25-line `jaq_wasi.patch` fixing `-i` `ENOSYS` & `repl` panic; 21/46 WASI p1 imports) | MIT | **~1.9–2.5 MiB / ~536–650 KiB** | ~2–4 ms (4.53M fuel, EXECUTED; Wizer snapshot optional) | Supports **9 formats** (`json`/`yaml`/`toml`/`xml`/`csv`/`tsv`/`cbor`/`raw`/`raw0`). Document `jaq` vs `jq` diffs (multi-file `-s`, `1/0`, `--unbuffered`, `-a`, and non-`mikefarah/yq` CLI flags). |
| `awk` | **`onetrueawk`** (**0 upstream patches**: stand-in `sys/wait.h` + 25-line `wasi_stubs.c` calling `FATAL` on `system()`/`popen()`, **`-fwasm-exceptions -mllvm -wasm-enable-sjlj -mllvm -wasm-use-legacy-eh=false`**, **`-Wl,-z,stack-size=1048576`**, pinned host `bison`; 17/46 WASI p1 imports incl. `fd_renumber`) | MIT (Lucent permissive) | **222 KiB / 74 KiB** | **≤1 ms** (83K fuel, EXECUTED) | **589/589 (100%)** non-pipe/non-PRNG upstream `testdir/` tests passed (incl. UTF-8 & RFC-4180 `--csv`). Document POSIX vs `gawk` diffs (`gensub`, `IGNORECASE`, `strftime`). |
| Arbitrary `.wasm` | Built into `wasiverse-core` (`run_wasm()` / `StepMachine`) — Story T6 (**process-private byte-bounded in-memory LRU only; never disk `.cwasm` by default**) | Apache-2.0 | 0 B | **≤0.1 ms** (CoW pool, EXECUTED) | 12-case crash containment suite + strict import validation |

### Tier 3 — Post-0.1.0 `vfs` Utilities (Single Pure-Rust Multicall: `wasiverse-utils.wasm`)

**Validated revision from Spike 07 (EXECUTED):** We **dropped `uutils/coreutils` and `uutils/diffutils`** after empirical testing showed 6/13 failed compile or broke on WASI non-root preopens/`EIO` pipe close, weighed 4.64 MiB incomplete, and burned 25.96M fuel on a 4-line `diff -u` (`jiff-tzdb`).

One **pure custom Rust multicall binary (`wasiverse-utils.wasm`)** using only 5 tiny permissive crates (`imara-diff` for $O((N+M)D)$ Myers/Histogram diff, `md-5`, `sha2`, `unicode-width`, `rustix`; 21/46 WASI p1 imports):
- **All 16 commands:** `comm`, `paste`, `readlink`, `realpath`, `ln`, `du`, `df`, `yes`, `md5sum`, `sha256sum`, `base64`, `diff`, `cmp`, `rev`, `column`, `less`.
- **Measured footprint & speed (EXECUTED):** **280 KiB raw / 91.8 KiB `zstd -19`** (expected ~80–85 KiB after `wasm-opt -Oz`, INFERRED), **841 ms** cold compile, **8.7k–85k fuel**, **≤1 ms** in-process warm latency, **90/90** differential tests passing against native Linux tools.
- **Hardened WASI primitives (`wasi_fs.rs`):** Preopen-aware `canonicalize` (`fd_prestat_get` for non-root `--dir=HOST::/w`), `EPIPE` (64) + Wasmtime `EIO` (29) clean broken-pipe handling across all streaming applets, `rustix::fs::lstat` for `(dev, ino)` hardlink dedup in `du`, `WASIVERSE_FS_QUOTA_BYTES` (+ optional `WASIVERSE_FS_USED_BYTES`) for `df`, exit code clamping to `<= 125`, and non-interactive pass-through `less`.

### Tier 4 — Bonus High-Value Agent CLIs

| Command | Implementation & Hardened Build Recipe | Licence | Measured Size (Raw / `zstd -19`, EXECUTED) | Hardened WASI Fixes |
|---|---|---|---|---|
| `sqlite3` | Official SQLite 3.54.1 amalgamation (`-Oz`, **`-DSQLITE_DEFAULT_UNIX_VFS='"unix-none"'`**, `-DSQLITE_OMIT_POPEN=1 -DSQLITE_NOHAVE_SYSTEM=1 -DSQLITE_OMIT_LOAD_EXTENSION=1`, FTS5/JSON1/RTree/Math + ~15-line `shell.c` patch silencing missing-`HOME` warning & standardizing refusal text; 27/46 WASI p1 imports) | Public Domain | **1.34 MiB / 509 KiB** | `unix-none` fixes RO-mount `SELECT` failures and stale `.lock/` wedges after fuel kills. |
| `rg` | **Upstream `BurntSushi/ripgrep 16+`** (`opt-level=z`, `lto=fat`, `panic=abort`, `strip=true` + ~20-line patch clamping `threads=1` on WASI, refusing `--pre`/`-z`, and refining WASI piped stdin detection; 22/46 WASI p1 imports) | MIT / Unlicense | **2.22 MiB / 640 KiB** | Compiles cleanly out of the box; byte-for-byte match vs native `rg` on `.gitignore`, `-n`, `-l`, `-c`, `--json`. |
| `sed` | **FreeBSD `sed`** (`-O2`, zero upstream patches via `wasi_sed_compat.h` + `wasi_err.c`, + optional ~10-line patch for GNU optional-arg `-i`; 20/46 WASI p1 imports) | BSD-3-Clause | **129.9 KiB / 44.2 KiB** | 16× smaller & 3× lower fuel than `uutils/sed`, working `-i`, trap-free `e` refusal (whereas `uutils/sed` breaks `-i` and traps on `e`). |

---

## 4. Hardened Core Engine, StepMachine, HandleFs, Determinism & Delivery Design

### 4.1 Zero-Tokio Fiber-Backed `StepMachine` Core (Unifying Sync, Async & `vfs`)
- **Zero-`unsafe` owned `StepMachine` (EXECUTED in Review Probe #1):** `wasiverse-core` enables `wasmtime/async` (`wasmtime-internal-fiber` only: +1 crate, **89 total, 0 Tokio**), moves `Store<State>` into `Box::pin(async move { ... })`, and advances execution synchronously via `Future::poll` with `std::task::Waker::noop()`. The machine is statically `Send` (verified across 41 OS-thread hops), executes at **0.35–0.36 µs/step**, preserves deep C/Wasm call stacks and Wasm EH (`try_table`/`throw`) across suspension points, and cancels instantaneously on `Drop` (500× mid-suspend drops on a 1-slot pool with **0 KiB RSS growth**).
- **Exact `Step` contract:**
  - `Step::NeedsHost { seq: u64, request: HostRequest, stdout: Vec<u8>, stderr: Vec<u8>, fuel_used: u64 }` — guest suspended awaiting one host reply (`Fs(FsRequest)`, `ToolCall { frame }`, `OutputFlush { stream, bytes }` for streaming `EPIPE` backpressure, `Sleep { duration }` from `poll_oneoff`, or optional `ClockTimeGet` / `RandomGet` when configured `YieldToHost`).
  - `Step::Yielded { stdout, stderr, fuel_used }` — guest hit `fuel_async_yield_interval(Some(fuel_slice))` (~1–5 ms CPU slice), allowing async pools to yield between slices and guaranteeing Cranelift flushes exact fuel registers even on epoch interrupts.
  - `Step::Done(RunOutput)` — guest exited or terminated (normal exit flushes dirty FDs in ascending `fd` order via `Step::NeedsHost`; terminal stops/drops emit `close(commit=false)` and **zero** host writes).
- **One core, thin host drivers (zero `AsyncBridge`, zero Rust→Python callbacks):**
  - **Sync Rust / CLI / sync Python `run()`:** 8-line `loop { match m.step(reply) { ... } }` on the caller's thread (**0 worker threads**, 0.36 µs/step).
  - **Async Python (`wasiverse-py` & `vfs`):** ~30-line `asyncio` loop (mirroring `vfs/src/vfs/shell/host.py`) offloading each ~1 ms `machine.step(reply)` CPU slice onto a bounded thread pool (`shell_pool()` in `vfs`) with GIL released, then `await`ing `HostRequest` natively on the `asyncio` event loop (**0 worker threads held** during DB queries, `Sleep`, or human approvals). On `CancelledError` or deadline expiry, call `cancel_handle.cancel()` and drop `StepMachine`.
  - **Async Node / Bun (`wasiverse-node`):** Identical JS `async` loop stepping `machine.step(reply)` on our dedicated bounded Rust worker pool (`Deferred`, never `napi::Task`), then `await`ing JS providers/tools natively on the JS event loop.
  - **`vfs` supervised worker process (`spec.md` Decision 6):** Worker runs `machine.step(reply)` and exchanges typed `HostRequest`/`HostReply` frames over IPC — zero DB credentials or event loop inside the worker.

### 4.2 Own 46-Function WASI Preview1 & 18-Op Handle-Based `HandleFs`
- **Drop `wasmtime-wasi` completely (EXECUTED in Review Probe #5):** `crates/wasiverse-wasi-p1` (~2,300 LOC — less code than Spike 02's 2,120-LOC shadowing trampoline) registers all **46** `wasi_snapshot_preview1` functions directly on `wasmtime::Linker` with **one** FD table (`BTreeMap<u32, FdEntry>`), eliminating `wasmtime-wasi`, `tokio`, `component-model`, `wiggle`, 10 `icu4x` crates, the WAT trampoline, and dual FD maps. Validated against `WebAssembly/wasi-testsuite` on Linux, macOS, and Windows.
- **1-to-1 isomorphic `HandleFs` trait & `FsRequest` enum (18 ops):**
  - **9 Handle ops:** `open(mount_id, path, folder_only, follow_symlinks, open_flags, access, fd_flags) -> OpenedHandle`, `read_at(handle, offset, max_bytes)`, `write(handle, WriteTarget::At(off) | Append, data)`, `set_size(handle, size)`, `set_flags(handle, fd_flags)`, `stat_handle(handle)`, `sync(handle, data_only)`, `close(handle, commit: bool)` (propagating close-time `FsError`!), `readdir_page(handle, cursor, max_entries)`.
  - **5 Path ops:** `stat_path`, `mkdir`, `unlink`, `rmdir`, `rename`.
  - **4 Optional capability ops** (default `ENOTSUP`): `set_times`, `readlink`, `symlink`, `link`.
- **Exact POSIX & `vfs` semantics preserved:**
  - Atomic `O_CREAT | O_EXCL` (`write(if_absent=True)` at `open`, zero TOCTOU), `O_TRUNC` at `open` with `if_vid`, tail-only `O_APPEND` (`write(append=True)` on sync/close — 10× smaller version rows & works at `add` rung), `O_RDONLY` `read_at` → `ByteRange(offset, len)` (4 KiB read on a 500 MiB file transfers 4 KiB), and `O_RDWR` random `seek`/`pread`/`pwrite` for SQLite `unix-none` / CPython `BufferedRandom`.
  - **O(1 page) `fd_readdir`:** Per-dir `DirStreamState` maps WASI `u64` cookies to opaque string cursors (`vfs` `next_after`) while strictly preserving `wasi-libc`'s `used == buf_len` truncation-means-more-entries invariant.
  - **Security bounds enforced once in core:** UTF-8 (`EILSEQ`), component ≤ 255 B, resolved path & pre-rename descendant ≤ 4,096 B (`wasi-python` PR #124), no `..` climb or nested-mount crossing, open-FD/staging/transfer caps, and missing-directory ancestor protection (`wasi-python` PR #127).
- **Zero-yield inline Rust mounts + simple standalone adapter:**
  - Rust-native mounts (`ZipFs` for stdlib/perl-lib, `MemFs`, and `#[cfg(feature = "os-fs")] HostDirFs` backed by Bytecode Alliance's synchronous **`cap-std`** — zero Tokio, Linux `openat2`, macOS `O_NOFOLLOW`, Windows `NtCreateFile`, FIFO → `ENXIO`) execute inline in Rust with **zero fiber yield**.
  - Host-managed mounts (`vfs` async router, Python/JS `HandleMount` / `Mount`) yield `Step::NeedsHost(HostRequest::Fs(...))`.
  - Simple standalone users keep effortless 3-method RO / 8-method RW ergonomics via `PathFsAdapter<P> -> HandleFs`.

### 4.3 Replay-by-Fingerprint & Universal `DeterminismConfig`
- **Built for `vfs` H5 (fresh CoW re-instantiation + fingerprint replay) AND standalone reproducible runs:**
  - `DeterminismConfig` controls `random: Host | Seeded([u8; 32]) (ChaCha20) | YieldToHost`, `clocks: Host | Virtual { realtime_start_ns, monotonic_start_ns, tick_per_call_ns, advance_on_poll_sleep } | YieldToHost`, `sort_readdir: bool`, `normalize_filestat: bool`, and optional `canonicalize_nans: bool` (hashed into `.cwasm` config key).
  - **Always-on invariants:** unified monotonic `seq: u64` across file + tool requests; sorted `environ` (`BTreeMap`) + deterministic virtual `HOME`; `BTreeMap<u32, OpenFd>` ascending-fd normal-exit flushes; **zero flushes on `Drop`/trap/cancel**; deterministic `module_fingerprint()` (guest `.wasm` SHA-256 + snapshot digest + Wasmtime version + engine config).
  - Controlling WASI `random_get` + `clock_time_get` + `fd_readdir` makes CPython (despite `PyConfig_InitIsolatedConfig`), Perl (without setting `FROZEN_ENV` variables that disable preload snapshots!), QuickJS-ng (with `run()`-entry `Math.random()` reseed), `jaq`, `awk`, `utils`, bonus CLIs, and arbitrary `.wasm` universally deterministic with just 40 bytes of state in `vfs` 0.1.0, while `YieldToHost` unlocks `vfs` 0.2 full WASI recording (D42).

### 4.4 Universal Host Door (`tools=`), Pooling Engine & Single-Wasmtime `vfs` Embedding
- **Host Door ABI:** `("wasiverse_host", "call")(req_ptr, req_len, out_ptr_ptr, out_len_ptr) -> i32` + `("host", "call")` alias + guest `host_alloc(i32) -> i32` export. Validate `out_*` slots → check `req_len <= 1 MiB` pre-copy → check `u64` `req_ptr + req_len <= mem_len` → reject re-entrancy via `in_door: bool` → yield `Step::NeedsHost(HostRequest::ToolCall { frame })` → allocate reply via `host_alloc.call_async` (propagating traps).
- **Pooling Engine & Crash Containment Defaults (all empirically verified in Spike 01 & Review Probe #1):**
  - `wasm_exceptions(true)`, `wasm_simd(true)`, `wasm_gc(false)` (keeping `gc` + `gc-drc` features enabled — never `gc_support(false)`), **`macos_use_mach_ports(false)`** (mandatory fork safety & single-process macOS compatibility with `vfs-core`), `consume_fuel(true)`, `epoch_interruption(true)`, `memory_init_cow(true)`, `memory_guaranteed_dense_image_size(64..128 MiB)`.
  - `PoolingAllocationConfig`: `total_core_instances(N)`, **`total_memories(2 * N)`** (Wasm EH GC heap), `total_tables(N)`, **`total_gc_heaps(N)`**, **`total_stacks(2 * N)`** (nested `host_alloc.call_async`), **`async_stack_zeroing(true)`**, **`async_stack_keep_resident(0)`** (17× lower idle dirty RAM), `pagemap_scan(Enabled::Auto)`, `linear_memory_keep_resident(4 MiB)` (Linux), `decommit_batch_size(1)`.
  - Default `store.set_epoch_deadline(u64::MAX / 2)` for untimed calls; custom `WasiverseLimiter` (`ResourceLimiter`) tracking `peak_memory_bytes` + `memory_limit_hit` for exact `Termination::MemoryLimitExceeded`; clamp/classify WASI p1 invalid exit codes `>= 126`.
- **Single-Wasmtime `vfs` Embedding (Phase 1):**
  - `wasiverse-core` re-exports `pub use wasmtime;` and provides a fork-safe shared `EpochTicker`.
  - `vfs-core` removes its direct `wasmtime` dep, imports `wasiverse_core::wasmtime`, keeps `shell.wasm` on its lightweight non-pooling `Engine` (registered on the same `EpochTicker`, preventing shell↔guest pooling-slot deadlock while sharing ONE trap handler and ONE Rayon pool), and binds `StepMachine` + `ArtifactStore` via ~250–350 LOC `crates/vfs-core/src/wasiverse_binding.rs`.

### 4.5 Explicit CLI Download & Uniform Verified File-Backed `.cwasm` Cache
- **CLI contract:** `wasiverse download --programs <list> | --all [--dir <path>] [--variant <v>] [--compile] [--cpu-profile portable|native] [--system-cache] [--base-url <url>] [--manifest <url>]`. Bare `wasiverse download` prints the tier-sorted catalog with download/unpacked sizes and exits `2`.
- **Storage layout & read-only fast-path:** Immutable downloaded `.wasm`/stdlibs live in persistent data directories (`$XDG_DATA_HOME/wasiverse/artifacts`, `~/Library/Application Support/wasiverse/artifacts`, `%LOCALAPPDATA%\wasiverse\artifacts`, or explicit `--dir` / `WASIVERSE_ARTIFACTS`), scoped by `<release_tag>/<local_path>`. `download` verifies selected assets read-only *before* acquiring `DirLock` (supports `readOnlyRootFilesystem: true`).
- **CPU-portable `.cwasm` keying:** Default `--compile` targets `--cpu-profile portable` (`x86-64-v2` / baseline ARMv8-A). Cache keys use `<guest_sha256[..32]>-wt<ver>-<triple>-<profile>-<engine_compat_hash[..16]>.cwasm`, probing `[native_key, portable_key]` at runtime.
- **Uniform zero-copy `Module::deserialize_open_file(&engine, verified_file)` across ALL platforms (Review Probe #6):**
  - **Linux & macOS:** Walk resolved ancestors (`check_ancestor_way`: `uid == euid || uid == 0 || root_dev_owner`, no `0o022` unless sticky; macOS ancestor allow-ACL check) → `open(O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)` + `fstat` (`0700` user-private or root `0755` `--system-cache`, no POSIX/extended ACL) → `openat(dir_fd, name, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC)` + `fstat` (`S_ISREG`, `nlink == 1`, `0600`/`0644`, no ACL) → pass that exact `File` directly to `Module::deserialize_open_file`. Guarantees **1× shared page cache across all processes**, **lazy demand paging** (~2 ms warm, ~19 ms cold, ~31–40 MiB for light Python calls vs 1,196 MiB `Shmem`), **Wasmtime CoW**, and **zero check-to-open TOCTOU**. Writes always use atomic temp (`0600`/`0644`) + `sync_all` + `rename` (proven zero `SIGBUS` on active `MAP_PRIVATE` mappings).
  - **Windows:** Open via `CreateFileW(FILE_GENERIC_READ | FILE_GENERIC_EXECUTE, FILE_SHARE_READ, FILE_FLAG_OPEN_REPARSE_POINT)` → verify `GetFileInformationByHandle` (`!REPARSE_POINT`, regular file, `nNumberOfLinks == 1`) → pass that exact `File` directly to `Module::deserialize_open_file` (Wasmtime maps `PAGE_EXECUTE_WRITECOPY` + `FILE_MAP_COPY`, giving shared physical pages + demand paging + write/delete blocking with zero 598 MiB `Vec<u8>` spike!). Concurrent immutable publish hitting `ERROR_SHARING_VIOLATION` / `ERROR_ALREADY_EXISTS` deletes its temp file cleanly.
  - **Full grant-overlap refusal (`wasi-python` Spec 113):** Refuse any writable guest grant or `root` at, inside, or above every cache directory computable by this user's processes (even when the current call passes `cache_dir = None`).
  - **Honest role of BLAKE3 sidecars:** Hot-path load does **not** hash `.cwasm` (`CacheVerify::OwnershipOnly`, default). Security rests on grant-overlap refusal + OS ownership/mode/ACL/`nlink==1` + `openat` + immutable atomic rename. Optional `<key>.cwasm.blake3` sidecars written at compile time serve **on-demand corruption detection** (`wasiverse verify --cache` / opt-in `verify_cwasm_integrity: true`), never claimed as same-UID tamper defense.
  - **Arbitrary untrusted `.wasm` (`run_wasm()` / `vfs` Story T6):** Never written to the persistent `.cwasm` disk cache by default; compiled via `Module::new` into a process/worker-private, byte-bounded in-memory LRU cache (`vfs` Spec 169-4 Decision 5).

---

## 5. Hardened CI/CD & Verified <1 Hour Security Patch SLA

### 4 Structural Enablers (Validated by Spike 10)
1. **Leaf `crates/wasiverse-manifest` + Detached Signed `guest-manifest.toml`:** Guest CVEs publish a Sigstore/GitHub-attested `guest-manifest.toml` immediately (`11–37 min`) so urgent users (both standalone `wasiverse` and `vfs` via `wasiverse-core::ArtifactStore`) can pull patched `.wasm` immediately; the follow-up default runner release only recompiles the 100-LoC leaf manifest crate (~8–12 min, zero `wasmtime` recompile).
2. **One Shared `CARGO_TARGET_DIR` per OS Job:** Each OS runner (`ubuntu-24.04` in `manylinux_2_28`, `ubuntu-24.04-arm`, `macos-15`, `windows-2025` w/ Defender exclusion) builds `cli` + `py` + `node` sequentially in ONE shared `target/` directory (`lto = "thin"`, `Swatinem/rust-cache` + `sccache`), compiling `wasmtime` **1× instead of 3×**.
3. **Decoupled Emergency Same-Bytes Check:** Security fast-lane runs pre-publish same-bytes on `ubuntu-24.04-arm` + `ubuntu-24.04` (0s queue); `macos-15` same-bytes (p90 queue 22m) runs asynchronously post-publish (regular releases keep 3-OS pre-publish).
4. **28-Step Split Python Build Cache (`guests/python/`):** Splits `37_plot_libs` (`qhull` vs `libjpeg` vs `FreeType`/`HarfBuzz`), `55_matplotlib`, and `35_stdlib_libs`; caches `PKG-INFO` + `scipy-cimport` `.pxd` files per step; keys cache by canonical build root.

### Verified Security Fast-Lane Budgets (EXECUTED / INFERRED from Spike 10)

| Vulnerability Class | Trigger Tag | Pre-Publish Pipeline | Measured / Simulated Wall Time | Post-Publish Async Gate |
|---|---|---|---|---|
| **Class A: Runner / `wasmtime` CVE** | `sec-runner-*` | Shared-`target/` 4-OS build (`cli`+`py`+`node`) → unit + escape + crash + 4-host conformance → attest → ordered publish (`crates.io` / `PyPI` / `npm`); `vfs` picks up `wasmtime` patch CVEs in parallel via SemVer caret `51.0` | **20–30 min** *(~45–55 min end-to-end if `vfs` also bumps `wasiverse-core`)* | Full cross-OS matrix |
| **Class B: Small Guest CVE (`js`, `perl`, `jaq`, `awk`, `utils`, `sqlite3`, `rg`, `sed`)** | `sec-guest-<name>-*` | Single-guest Linux x64+arm64 same-bytes build → guest suite + oracle + escape → attest + signed `guest-manifest.toml` (+ optional leaf runner bump) | **11–18 min** *(22–30 min w/ default runner bump)* | `macos-15` same-bytes + nightly full matrix |
| **Class C: Python / C-Ext CVE** | `sec-guest-python-*` | Single `ubuntu-24.04-arm` 28-step cached rebuild (151s `libjpeg`, 162s `libxml2`, 787s worst-case CPython headers, 972s nuclear `wasi-sdk`) → targeted pkg shard + smoke/escape → attest + signed manifest | **15–37 min** *(25–47 min w/ default runner bump)* | 3-OS same-bytes + all 229 upstream shards |

PR CI uses stdlib-only `ci_classifier.py` (fail-closed on unknown files/workflows, verified 17/17 scenarios, EXECUTED) keeping PR feedback to **1–18 min**.

---

## 6. Phased Implementation Roadmap (Co-Designed with `vfs` 0.1.0)

### Phase 0 — Legacy Freeze & In-Place Repo Transition
1. Decide whether to cut a final `wasi-python 0.1.9` patch carrying merged PRs `#124`/`#126`/`#127` + README migration pointer (0 open PRs remain in `wasi-python` and `wasi-perl`), then freeze legacy `wasi-python` and `wasi-perl` PyPI packages.
2. Tag final legacy commit, rename `ClayGendron/wasi-python` → `ClayGendron/wasiverse` in place, configure GitHub/PyPI/npm/crates.io OIDC/credentials, archive legacy `context/` under `context/archive/wasi-python/`, write the `wasiverse` constitution and roadmap, and scaffold the monorepo layout + `ci_classifier.py`.

### Phase 1 — `StepMachine` Core, Own WASI p1, `vfs` Single-Wasmtime Link & Zero-Dep Bindings (1.5–2 weeks)
*Unlocks `vfs` Story T6, establishes the single-`wasmtime` `vfs-core` boundary immediately, and ships standalone Rust / Python / Node / Bun / CLI.*
1. **`crates/wasiverse-manifest` + `crates/wasiverse-wasi-p1` + `crates/wasiverse-core`:**
   - Trimmed `wasmtime 51` engine (**89 crates, 0 Tokio, 0 `wasmtime-wasi`, 0 `pyo3`, 0 `napi`**, `pub use wasmtime;`), pooling (`total_memories(2*N)`, `total_gc_heaps(N)`, `total_stacks(2*N)`, `wasm_gc(false)`, `async_stack_zeroing(true)`, `async_stack_keep_resident(0)`, `macos_use_mach_ports(false)`, `pagemap_scan`, `dense_image_size`, custom `ResourceLimiter`, fork-safe shared `EpochTicker`).
   - Fiber-backed zero-`unsafe` `StepMachine` (`Waker::noop()`, `Send`, `fuel_async_yield_interval`), own **46-function WASI p1** (1 FD table, 0 WAT trampoline), **18-op `HandleFs` / `FsRequest`** + `PathFsAdapter` + inline `ZipFs`/`MemFs` + feature-gated `#[cfg(feature = "os-fs")] HostDirFs` (`cap-std`), `DeterminismConfig` (`Seeded` ChaCha20 RNG, `Virtual`/`YieldToHost` clock, sorted `readdir`, `BTreeMap` flush, `module_fingerprint()`), Universal Host Door (`wasiverse_host::call` + `host::call` alias, 1 MiB pre-copy cap, `host_alloc.call_async`), and `run_wasm()` (process-private in-memory LRU + 12-case crash containment).
2. **`crates/wasiverse-cli` + Uniform Verified `.cwasm` Cache:**
   - Explicit `--programs`/`--all` downloader (`zstd -19`, dual SHA-256, read-only verify fast-path, `DirLock`, `--base-url`), `--compile` (`--cpu-profile portable`, `[native_key, portable_key]` lookup), uniform `Module::deserialize_open_file` across Linux/macOS/Windows (OS ownership/mode/ACL/`nlink==1`/`openat`/`FILE_SHARE_READ`, atomic temp+rename, full Spec 113 grant-overlap refusal, multi-process `smaps_rollup` RSS/PSS regression check, opt-in `wasiverse verify --cache` BLAKE3 corruption check).
3. **Phase 1 `vfs` Co-Design Gate (`examples/vfs_embedder`):**
   - Integration crate proving single-`wasmtime` embedding (`wasiverse-core` with `default-features = false, features = ["cranelift", "pooling", "cache", "download"]`): asserts `cargo tree` has **1** `wasmtime`, **0** `tokio`, **0** `os-fs`; single `EpochTicker` & signal handler; macOS fork safety (`macos_use_mach_ports(false)`); concurrent `shell.wasm` + guest execution without pooling deadlock; instant drop-on-cancel and deterministic replay verification. Unblocks `vfs-core/src/wasiverse_binding.rs` (~250–350 LOC) immediately after Phase 1.
4. **Standalone `crates/wasiverse-py` & `crates/wasiverse-node` + Conformance Suite:**
   - `cp311-abi3` wheel (`manylinux_2_28`, 0 deps, ~4.15 MiB, ~30-LOC `asyncio` step loop + `HandleMount`/`PathMount`), NAPI-RS addon (0 deps, ~4.12 MiB, bounded Rust worker pool + `Deferred`, verified on **Node 22 + Bun 1.2**), `WebAssembly/wasi-testsuite` on both virtual & `os-fs` backends, 4-host conformance suite, and timed <30m Class A security fast-lane drill.

### Phase 2 — Mandatory `vfs` 0.1.0 Core Guests: `python` & `js` (`bun` / `node` / `qjs`) (2–3 weeks)
*Unlocks `vfs` Spec 6 Core (Stories T5a, T5b, H5).*
1. **`guests/python/`:** Migrate `wasi-python` into the 28-step layered build cache, wire CoW snapshots (`plain`/`interpreter`/`packages`), Host Door, and deterministic replay tests (verifying `random_get` seeding under `PyConfig_InitIsolatedConfig`).
2. **`guests/js/` (`bun` / `node` / `js` / `qjs`):**
   - Pinned QuickJS-ng (`RQUICKJS_SYS_NO_WASI_SDK=1` or owned `quickjs-sys`) + full OXC TS/TSX + pinned `libsqlite3.a` (`unix-none`) + lazy precompiled JS bytecode + Wizer CoW snapshot + `JS_SetMaxStackSize ≤ max_wasm_stack / 4` + `run()`-entry `Math.random()` reseed from `random_get`.
   - Implement `argv[0]` CLI dispatch (`bun`, `bun run`, `bun -e`/`-p`, `bun test`, `node`, `js`, `qjs`), curated Web/Node/Bun APIs, `"wasiverse:host"` Host Door, and explicit trap-free sandbox refusals.
   - Verify with TC39 Test262, pinned Node (`test/parallel/`) & Bun (`test/js/bun/`) slices, native `node` & `bun` oracle, deterministic replay, and escape/recursion suites.

### Phase 3 — `vfs` 0.1.0 Full & Post-0.1.0 CLI Suite (1–1.5 weeks)
*Unlocks `vfs` Ruling 73 (`jq`, `awk`, `perl`) and all 16 post-0.1.0 utilities.*
1. **`guests/jq/` (`jaq 3.2+`):** Build with `opt-level=3 + lto` + 25-line `jaq_wasi.patch` (`-i` & `repl`); test against `jq.test`, native `jq` oracle, and 9-format round-trips.
2. **`guests/awk/` (`onetrueawk`):** Zero-patch build (standard Wasm EH + 1 MiB stack + `wasi_stubs.c` + pinned `bison`); run upstream `testdir/` (589+ cases) + `system()`/`|` refusal suite.
3. **`guests/utils/` (`wasiverse-utils.wasm`):** Productionize the pure custom Rust 16-command multicall binary (upgrading `diff` to `imara-diff`, expanding differential tests beyond 90 cases, running `wasm-opt -Oz`).
4. **`guests/perl/`:** Migrate `wasi-perl` recipes + `t/` suite + wire static XS `Host::Door` (`Host::Tools` over existing `Cpanel::JSON::XS` + `MIME::Base64`) + verify deterministic replay via `random_get` with preload snapshots active.

### Phase 4 — Bonus CLIs, End-to-End `vfs` Verification, Security Drills & `wasiverse 0.1.0` Release (1 week)
1. **`guests/extra/`:** Package `sqlite3` (`unix-none`), upstream `ripgrep 16+` (~20-line WASI patch), and FreeBSD `sed` (~10-line GNU `-i` patch) — **~1.19 MiB total `zstd -19`** (EXECUTED).
2. **End-to-End `vfs` Full-Catalog Verification:** Exercise `vfs-core`'s single-`wasmtime` `wasiverse_binding.rs` across `python`, `bun`, `node`, `perl`, `jq`, `awk`, `utils`, `sqlite3`, `rg`, `sed`, and arbitrary `.wasm` (Story T6) with handle-based `O_EXCL`/`O_TRUNC`/`O_APPEND`/range/paged-list storage verbs, zero host disk I/O, and Story H5 replay-by-fingerprint approvals.
3. **Timed Security Patch Drills:** Verify measured wall times across all 3 fast-lane tracks (<30m / <25m / <55m).
4. **Publish `wasiverse 0.1.0`** across crates.io, PyPI, npm (verified on Node & Bun), and GitHub Releases with full attestations and provenance read-back.
