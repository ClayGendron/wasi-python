# Wasiverse — Hardened Architecture & Implementation Plan (Post-Validation)

- **Status:** agreed architecture & implementation plan (post 10-spike empirical validation), 2026-12-11.
- **Owner:** Clay Gendron
- **Companion evidence:** [2026-12-11-wasiverse-ten-spike-validation.md](2026-12-11-wasiverse-ten-spike-validation.md)
- **Labels:** EXECUTED (measurements reproduced in the 10 validation spikes), READ (facts read from upstream sources and sister repositories), INFERRED (projections and architecture sizing).

**Mission:** Consolidate `wasi-python` and `wasi-perl` into **wasiverse** (renaming `ClayGendron/wasi-python` in place) — one shared Rust/Wasmtime sandbox engine with zero-dependency PyPI and npm packages plus a Rust crate, running lightweight and heavy CLI programs compiled to `wasm32-wasip1` (plus arbitrary untrusted `.wasm` modules) at millisecond latency. Every size, latency, fuel, and compatibility figure in this plan comes from the 10 EXECUTED validation spikes in [2026-12-11-wasiverse-ten-spike-validation.md](2026-12-11-wasiverse-ten-spike-validation.md) unless marked READ or INFERRED.

---

## 1. Locked & Empirically Hardened Architectural Decisions

| Dimension | Hardened Decision | Empirical Backing |
|---|---|---|
| **Repository & Legacy Transition** | Rename `ClayGendron/wasi-python` → `ClayGendron/wasiverse` **in place** after final legacy PRs land; freeze `wasi-python` (≥`0.1.8`) and `wasi-perl` (≥`0.1.0`) on PyPI with README pointers | Preserves stars/history/redirects; avoids maintaining wrapper wheels. |
| **Core Engine** | Shared Rust core (`wasiverse-core`) on pinned `wasmtime 51.x` with trimmed features (`std`, `runtime`, `cranelift`, `pooling-allocator`, `parallel-compilation`, `gc`, `gc-drc` — **121 crates, zero `tokio`** by default; optional `async` feature for Rust/Tokio servers) | Spike 01 & 03: **0.028 ms** CoW instantiate+drop (`pagemap_scan=Auto`), **0.020 MiB/inst** `Private_Dirty`, **12/12** single-slot crash tests passed. Mandatory configs: `total_memories >= 2*N`, `total_gc_heaps >= N`, `wasm_gc(false)` (NEVER `gc_support(false)` — Cranelift panic bug!), `memory_guaranteed_dense_image_size(64..128 MiB)`, `set_epoch_deadline(u64::MAX/2)` default. |
| **Host Packages** | Zero-dep `cp311-abi3` PyPI wheel (**~4.09 MiB**, built on `manylinux_2_28`), zero-dep NAPI-RS npm package (**~4.06 MiB** per platform via `optionalDependencies`, verified on **Node 22 + Bun 1.2**), and `crates.io` crates | Spike 03: `Requires-Dist` empty; `ldd` only `libc` + `libgcc_s`. Node/Bun async runs use a **dedicated bounded Rust worker thread pool + `Deferred`** (never `napi::Task`, which deadlocks at 2 threads on Bun / 4 on Node). |
| **Artifact Delivery & `.cwasm` Cache** | Compiled `.wasm` guests on GitHub Releases, pinned in leaf `crates/wasiverse-manifest` + detached signed `guest-manifest.toml`; explicit `wasiverse download --programs <list> \| --all` (no implicit default, no `postinstall`/`build.rs` network hooks) | Spike 09: **4.11×** `zstd -19` compression (~90 MiB/s unpack+dual SHA-256). Mandatory hardening: default `--cpu-profile portable` (`x86-64-v2` / baseline ARMv8-A) with `[native_key, portable_key]` lookup; per-artifact **BLAKE3** sidecars (Wasmtime does not hash `.text`!); read-only verify fast-path before `DirLock`; immutable artifacts in XDG data dir (not `~/.cache`); Linux sealed `memfd` / macOS verified `openat` / Windows `Vec<u8>` close-handle. |
| **Target ABI & Security Wall** | `wasm32-wasip1` + standard Wasm EH (`try_table`, `-mllvm -wasm-use-legacy-eh=false`) + Wasm SIMD128; guest reaches host **only** via WASI preview1 + one Host Door import (`wasiverse_host::call`, plus `host::call` alias for legacy `python.wasm`) | Spike 01, 05, 06: Pre-instantiation `validate_imports` + eager `instantiate_pre`; 1 MiB pre-copy door cap (0 bytes copied on attacks); re-entrancy guard; `host_alloc` traps propagated. |
| **Licensing** | **`wasiverse` stays Apache-2.0; 100% permissive guest catalog (zero GPL)** | Spikes 04, 06, 07, 08: Every single guest is MIT / Apache-2.0 / BSD / PSF / Public Domain / Artistic-1.0-Perl. |
| **CI/CD & <1 Hr Security SLA** | Monorepo with **independent component tags**, path-filtered PR CI (`ci_classifier.py`, 1–18m), 28-step layered Python build cache, shared `CARGO_TARGET_DIR` per OS, and detached signed guest manifests | Spike 10: Runner CVE **20–30m**, Small-guest CVE **11–18m** (22–30m w/ leaf manifest bump), Python/C-ext CVE **15–37m** (even CPython/wasi-sdk worst case **33–47m** on a single free `ubuntu-24.04-arm` runner). |

---

## 2. System Architecture & Monorepo Layout

```mermaid
flowchart TD
    subgraph Host["Host Applications (vfs, Agents, Web Apps)"]
        R["Rust Caller (crates.io: wasiverse)"]
        P["Python Caller (PyPI: wasiverse, cp311-abi3, 0 deps)"]
        N["Node / Bun / TS Caller (npm: wasiverse, 0 deps)"]
        C["Standalone CLI (wasiverse download / run / compile / verify)"]
    end

    subgraph Core["Shared Rust Core (crates/wasiverse-core + wasiverse-manifest)"]
        ENG["Wasmtime 51 Engine + Pooling Allocator (2N mem, N gc) + CoW"]
        VFS["VirtualFs Trait (32 shadowed WASI p1 syscalls, allow_blocking=true)"]
        DOOR["Universal Host Door (wasiverse_host::call + host::call alias, 1 MiB pre-copy cap)"]
        LIM["Limits, Custom ResourceLimiter, Cancel Select & Crash Containment"]
        ART["Artifact Downloader (zstd-19, dual SHA-256) + BLAKE3 Sealed-memfd .cwasm Cache"]
    end

    subgraph Guests["WASI preview1 Guests (GitHub Releases, SHA-256 Pinned + Signed Manifest)"]
        PY["python.wasm + stdlib.zip (CPython 3.15 + SciPy stack)"]
        JS["js.wasm: bun / node / js / qjs (QuickJS-ng + OXC TS + Node & Bun APIs)"]
        PL["perl.wasm + lib (Perl 5.42 + XS)"]
        JQ["jq.wasm (jaq 3.2 — JSON/YAML/TOML/XML/CSV/CBOR)"]
        AWK["awk.wasm (onetrueawk — 74 KiB zstd, UTF-8 + --csv)"]
        UT["utils.wasm (pure custom Rust multicall — 92 KiB zstd, 16 cmds)"]
        EX["Bonus CLIs (sqlite3 509 KiB, rg 640 KiB, FreeBSD sed 44 KiB)"]
        ARB["Arbitrary untrusted .wasm (vfs Story T6)"]
    end

    R --> Core
    P -->|"PyO3 + worker pool + async Mount bridge"| Core
    N -->|"NAPI-RS + worker pool + Deferred"| Core
    C --> Core

    Core -->|"WASI p1 + Host Door"| PY
    Core -->|"WASI p1 + Host Door"| JS
    Core -->|"WASI p1 + Host Door"| PL
    Core -->|"WASI p1"| JQ
    Core -->|"WASI p1"| AWK
    Core -->|"WASI p1"| UT
    Core -->|"WASI p1"| EX
    Core -->|"WASI p1"| ARB
```

### Repository Structure (Post-Rename)

```text
wasiverse/
├── crates/
│   ├── wasiverse-manifest/    # Leaf crate (~100 LOC): baked artifacts.toml + SHA256SUMS
│   │                          #   (updating guest hashes NEVER recompiles wasiverse-core/wasmtime!)
│   ├── wasiverse-core/        # Shared Rust engine: wasmtime 51, CoW pooling, VirtualFs (32 p1 calls),
│   │                          #   Host Door, crash containment, BLAKE3 .cwasm cache, downloader
│   ├── wasiverse-cli/         # Standalone CLI (optional wasmtime/all-arch for cross-arch --compile)
│   ├── wasiverse-py/          # PyO3 abi3-py311 wheel (0 Python deps, async Mount bridge)
│   └── wasiverse-node/        # NAPI-RS addon (0 npm deps, Node 22 + Bun 1.2, dedicated worker pool)
├── guests/
│   ├── python/                # Migrated from wasi-python (28-step layered cache for <55m CVE SLA)
│   ├── js/                    # QuickJS-ng (pinned C) + OXC full TS + Node/Bun APIs + Wizer snapshot
│   ├── perl/                  # Migrated from wasi-perl + static XS Host::Door
│   ├── jq/                    # jaq 3.2+ (opt-level=3+LTO, 25-line WASI patch for -i & repl)
│   ├── awk/                   # onetrueawk (0 upstream patches, standard Wasm EH, 1 MiB stack)
│   ├── utils/                 # Pure custom Rust 16-cmd multicall (imara-diff, md-5, sha2, rustix)
│   └── extra/                 # sqlite3 (unix-none), upstream ripgrep 16+, FreeBSD sed
├── conformance/               # Cross-language parity suite (Rust, Python, Node, Bun)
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

All shipped artifacts are **100% permissive (zero GPL)** and import **exclusively `wasi_snapshot_preview1`** (+ `wasiverse_host::call` for `python`, `js`, `perl`). The entire non-Python suite downloads in **~2.56 MiB (`zstd -19`)**.

### Tier 1 — Mandatory for `vfs` 0.1.0 Core (Stories T5a, T5b, H5)

| Command(s) | Implementation & Hardened Build Recipe | Licence | Measured Size (Raw / `zstd -19`) | Target Warm Latency | Verification Suite |
|---|---|---|---|---|---|
| `python`, `python3` | CPython 3.15 + SciPy/office stack (`wasi-python`, split into **28 cached build steps**; decouple `qhull` from `libjpeg`/`FreeType`) | PSF + recorded permissive notices | ~110 MiB / ~16 MiB (+ 42 MiB stdlib) | ≤3 ms empty; ≤10 ms pandas groupby (CoW) | CPython `Lib/test`, per-package suites, native oracle, escape suite |
| `bun`, `node`, `js`, `qjs` | **QuickJS-ng** (pinned C / `RQUICKJS_SYS_NO_WASI_SDK=1`) + **full OXC** (`oxc_parser + semantic + transformer + codegen`) + pinned **SQLite 3.54.1 (`unix-none`)** + **Wizer CoW snapshot** + lazy precompiled QuickJS bytecode + `JS_SetMaxStackSize ≤ max_wasm_stack / 4` | MIT + Apache-2.0 + Public Domain | **2.09 MiB / 670 KiB** *(~3.4 MiB / ~1.1 MiB w/ `bun:sqlite` + `zlib`)* | ≤2–3 ms (after Wizer snapshot) | TC39 **Test262**, filtered pinned Node (`test/parallel/`) & **Bun** (`test/js/bun/`) slices, native `node` & `bun` oracle, recursion-catch & refusal tests |

#### Curated `bun` / `node` / `js` Sandbox API & CLI Matrix
- **CLI dispatch (`argv[0]`):** Node-style (`node <file>`, `-e`, `-p`) and **Bun-style** (`bun <file.ts>`, `bun run <file>`, `bun -e`, `bun -p`, `bun test <file>`).
- **Web / WinterTC core:** `console`, `URL`, `URLSearchParams`, `TextEncoder`/`TextDecoder`, `atob`/`btoa`, `structuredClone`, `Blob`, `crypto.getRandomValues`, `performance.now`, `queueMicrotask`, `setTimeout`/`clearTimeout` (deadline-preemptible `poll_oneoff`).
- **Node subset:** `node:fs` (sync + `fs/promises`), `node:path` (POSIX), `node:process`, `node:buffer`, `node:url`, `node:util` (subset), `node:crypto`, `node:zlib`, `node:assert`, `node:events`, `node:querystring`, `node:os` (safe constants), ESM + CJS `require()` interop (including `require(esm)` for sync modules).
- **Bun subset:** Full `.ts`/`.tsx` transpilation (including `enum`, `namespace`, inline `type` imports), `Bun.file()`, `Bun.write()`, `Bun.Glob`, `Bun.hash()`, `Bun.CryptoHasher`, `Bun.gzipSync`/`gunzipSync`, `Bun.deepEquals`, `Bun.inspect`, `Bun.TOML.parse`, `Bun.YAML.parse`, `Bun.semver`, `Bun.argv`, `Bun.env`, `Bun.version`/`Bun.revision` (`-wasiverse`), `bun:sqlite` (direct `extern "C"` FFI over shared pinned `libsqlite3.a` with `unix-none`), and `bun:test`.
- **Host Door:** `import { tools } from "wasiverse:host"` (both sync & async-returning ergonomic wrappers; zero Asyncify).
- **Explicit Refusals (`"not available in the wasiverse sandbox"`, zero traps):** `node:child_process`, `node:net`, `node:http`/`https`/`http2`, `node:tls`, `node:dgram`, `node:dns`, `node:worker_threads`, `node:cluster`, `node:vm`, `.node` native addons, `Bun.serve`, `Bun.spawn`, `Bun.$`, `Bun.connect`/`listen`, `Bun.build`, `Bun.ffi`, `bun install`.

### Tier 2 — `vfs` 0.1.0 Full & Shell Offload (Ruling 73 / Story T6)

| Command(s) | Implementation & Hardened Build Recipe | Licence | Measured Size (Raw / `zstd -19`) | Warm Latency / Fuel | Verification & Caveats |
|---|---|---|---|---|---|
| `perl` | Perl 5.42 + core XS + `Cpanel::JSON::XS` + `MIME::Base64` + optional static XS `Host::Door` (from `wasi-perl`) | Artistic-1.0-Perl | **8.27 MiB / 2.01 MiB** | ≤2–4 ms | Perl `t/` suite + native 5.42 oracle; lazy `op: "list"` for preload images |
| `jq` *(+ YAML/TOML via `--from`/`--to`)* | **`jaq 3.2+`** (`--no-default-features`, **`opt-level=3 + lto=true`**, NOT `opt-level=z`, + 25-line `jaq_wasi.patch` fixing `-i` `ENOSYS` & `repl` panic) | MIT | **~1.9–2.5 MiB / ~536–650 KiB** | ~2–4 ms (4.53M fuel; Wizer snapshot optional) | Supports **9 formats** (`json`/`yaml`/`toml`/`xml`/`csv`/`tsv`/`cbor`/`raw`/`raw0`). Document `jaq` vs `jq` diffs (multi-file `-s`, `1/0`, `--unbuffered`, `-a`, and non-`mikefarah/yq` CLI flags). |
| `awk` | **`onetrueawk`** (**0 upstream patches**: stand-in `sys/wait.h` + 25-line `wasi_stubs.c` calling `FATAL` on `system()`/`popen()`, **`-fwasm-exceptions -mllvm -wasm-enable-sjlj -mllvm -wasm-use-legacy-eh=false`**, **`-Wl,-z,stack-size=1048576`**, pinned host `bison`) | MIT (Lucent permissive) | **222 KiB / 74 KiB** | **≤1 ms** (83K fuel) | **589/589 (100%)** non-pipe/non-PRNG upstream `testdir/` tests passed (incl. UTF-8 & RFC-4180 `--csv`). Document POSIX vs `gawk` diffs (`gensub`, `IGNORECASE`, `strftime`). |
| Arbitrary `.wasm` | Built into `wasiverse-core` (`run_wasm()`) — Story T6 | Apache-2.0 | 0 B | **≤0.1 ms** (CoW pool) | 12-case crash containment suite + strict import validation |

### Tier 3 — Post-0.1.0 `vfs` Utilities (Single Pure-Rust Multicall: `wasiverse-utils.wasm`)

**Validated revision from Spike 07 (EXECUTED):** We **dropped `uutils/coreutils` and `uutils/diffutils`** after empirical testing showed 6/13 failed compile or broke on WASI non-root preopens/`EIO` pipe close, weighed 4.64 MiB incomplete, and burned 25.96M fuel on a 4-line `diff -u` (`jiff-tzdb`).

One **pure custom Rust multicall binary (`wasiverse-utils.wasm`)** using only 5 tiny permissive crates (`imara-diff` for $O((N+M)D)$ Myers/Histogram diff, `md-5`, `sha2`, `unicode-width`, `rustix`):
- **All 16 commands:** `comm`, `paste`, `readlink`, `realpath`, `ln`, `du`, `df`, `yes`, `md5sum`, `sha256sum`, `base64`, `diff`, `cmp`, `rev`, `column`, `less`.
- **Measured footprint & speed:** **280 KiB raw / 91.8 KiB `zstd -19`** (expected ~80–85 KiB after `wasm-opt -Oz`), **841 ms** cold compile, **8.7k–85k fuel**, **≤1 ms** in-process warm latency, **90/90** differential tests passing against native Linux tools.
- **Hardened WASI primitives (`wasi_fs.rs`):** Preopen-aware `canonicalize` (`fd_prestat_get` for non-root `--dir=HOST::/w`), `EPIPE` (64) + Wasmtime `EIO` (29) clean broken-pipe handling across all streaming applets, `rustix::fs::lstat` for `(dev, ino)` hardlink dedup in `du`, `WASIVERSE_FS_QUOTA_BYTES` (+ optional `WASIVERSE_FS_USED_BYTES`) for `df`, exit code clamping to `<= 125`, and non-interactive pass-through `less`.

### Tier 4 — Bonus High-Value Agent CLIs

| Command | Implementation & Hardened Build Recipe | Licence | Measured Size (Raw / `zstd -19`) | Hardened WASI Fixes |
|---|---|---|---|---|
| `sqlite3` | Official SQLite 3.54.1 amalgamation (`-Oz`, **`-DSQLITE_DEFAULT_UNIX_VFS='"unix-none"'`**, `-DSQLITE_OMIT_POPEN=1 -DSQLITE_NOHAVE_SYSTEM=1 -DSQLITE_OMIT_LOAD_EXTENSION=1`, FTS5/JSON1/RTree/Math + ~15-line `shell.c` patch silencing missing-`HOME` warning & standardizing refusal text) | Public Domain | **1.34 MiB / 509 KiB** | `unix-none` fixes RO-mount `SELECT` failures and stale `.lock/` wedges after fuel kills! |
| `rg` | **Upstream `BurntSushi/ripgrep 16+`** (`opt-level=z`, `lto=fat`, `panic=abort`, `strip=true` + ~20-line patch clamping `threads=1` on WASI, refusing `--pre`/`-z`, and refining WASI piped stdin detection) | MIT / Unlicense | **2.22 MiB / 640 KiB** | Compiles cleanly out of the box; byte-for-byte match vs native `rg` on `.gitignore`, `-n`, `-l`, `-c`, `--json`. |
| `sed` | **FreeBSD `sed`** (`-O2`, zero upstream patches via `wasi_sed_compat.h` + `wasi_err.c`, + optional ~10-line patch for GNU optional-arg `-i`) | BSD-3-Clause | **129.9 KiB / 44.2 KiB** | 16× smaller & 3× lower fuel than `uutils/sed`, working `-i`, trap-free `e` refusal (whereas `uutils/sed` breaks `-i` and traps on `e`). |

---

## 4. Hardened Core Engine, VirtualFs, Host Door & Delivery Design

### 4.1 Explicit CLI Download & Hardened `.cwasm` Cache
- **CLI contract:** `wasiverse download --programs <list> | --all [--dir <path>] [--variant <v>] [--compile] [--cpu-profile portable|native] [--system-cache] [--base-url <url>] [--manifest <url>]`. Bare `wasiverse download` prints the tier-sorted catalog with download/unpacked sizes and exits `2`.
- **Storage layout:** Immutable downloaded `.wasm`/stdlibs live in persistent data directories (`$XDG_DATA_HOME/wasiverse/artifacts`, `~/Library/Application Support/wasiverse/artifacts`, `%LOCALAPPDATA%\wasiverse\artifacts`, or explicit `--dir` / `WASIVERSE_ARTIFACTS`), scoped by `<release_tag>/<local_path>` (prevents Windows overwrite collisions). Regenerable `.cwasm` files live in a separate cache dir (or `<dir>/.cwasm` when pre-baked in Docker).
- **Read-only container fast-path:** `download` verifies selected assets read-only *before* acquiring `DirLock`, so startup verification inside `readOnlyRootFilesystem: true` containers succeeds with zero writes.
- **CPU-portable `.cwasm` keying:** Default `--compile` targets `--cpu-profile portable` (`x86-64-v2` / baseline ARMv8-A). Cache keys use `<guest_sha256[..32]>-wt<ver>-<triple>-<profile>-<canonical_cfg_hash[..16]>.cwasm`, and runtime probes `[native_key, portable_key]` so native hosts hit pre-baked Docker portable `.cwasm` files cleanly!
- **Per-artifact BLAKE3 integrity & OS-safe loading:**
  - Per-file atomic `<cwasm>.blake3` sidecars (eliminating `CWASM_SHA256SUMS` races and closing Wasmtime's unhashed-`.text` RCE vector at multi-GiB/s speed).
  - **Linux:** Stream into sealed `memfd` + BLAKE3 → `Module::deserialize_open_file` (tamper-proof + full CoW + `pagemap_scan`).
  - **macOS:** Verified `openat(O_NOFOLLOW)` + owner/mode (`UserPrivate` or root `0644` `--system-cache`) + BLAKE3 → `Module::deserialize_open_file` (preserves macOS CoW).
  - **Windows:** Read into `Vec<u8>` + BLAKE3 + close file handle immediately → `Module::deserialize` (eliminates `MapViewOfFile` overwrite locks).
  - Strict **grant-overlap refusal**: refuse any `.cwasm` cache at, inside, or above a directory granted writable to a guest.

### 4.2 `VirtualFs` Trait & Deadlock-Free Async Python (`vfs`) Bridge
- **WASI preview1 interception:** `Linker::allow_shadowing(true)` + per-`Engine` WAT trampoline + collision-free OS-grant FD map (`grant_fd_to_host`) + **all 32 shadowed WASI p1 syscalls (including `poll_oneoff`!)** + **`WasiCtxBuilder::allow_blocking_current_thread(true)`** (8.1× faster OS grants: 439 µs → 54 µs).
- **Trait contract (`VirtualFs: Send + Sync`):** 8 stateless normalized-path methods (`stat`, `list`, `read`, defaulted `write`/`mkdir`/`remove`/`rmdir`/`rename`) returning `Result<T, VirtualFsError>` (`Errno` | `Fault` | `Cancelled` | `Fatal`), enforcing 4,096-byte UTF-8 resolved-path/rename bounds and 64 MiB staging limit inside `wasiverse-core` for all host languages. `flush_dirty()` returns `Vec<FileFault>` on exit.
- **Python `async` Mount bridge (for `vfs`'s `aiosqlite`/`asyncpg` router):**
  - **Sync providers:** Called directly on the worker thread via GIL (`0.21 µs` — 450× faster than event-loop hop).
  - **Async providers (`run_async`):** Uses a dedicated `worker_done` `asyncio.Future` (never bare `run_in_executor`, which detaches on cancel!). On `CancelledError`, signals cancel token + traps Wasm immediately (`Err(CancelledTrap)`) + increments epoch + awaits `worker_done` + awaits `bridge.drain_inflight()` so DB cleanup completes before `run_async` returns.
  - **Sync `run()` guard:** Fails fast (31 µs) if given an async provider (or runtime `inspect.isawaitable` result, cleanly closing the coroutine with 0 `RuntimeWarning`s) — never spawns a hidden `L2` event loop (proven broken for `asyncpg` and contended `asyncio.Lock`).

### 4.3 Universal Host Door (`tools=`) & `vfs` Story H5 Cancellation
- **ABI:** `("wasiverse_host", "call")(req_ptr, req_len, out_ptr_ptr, out_len_ptr) -> i32` + `("host", "call")` alias + guest `host_alloc(i32) -> i32` export. Cache `memory` + `TypedFunc<i32, i32>` once post-instantiation (**2.37 µs** sync / **2.72 µs** async full JSON round trips).
- **Safety:** Validate `out_*` slots → check `req_len <= 1 MiB` pre-copy → check `u64` `req_ptr + req_len <= mem_len` → reject re-entrant calls via `in_door: bool` → propagate any `host_alloc` Wasm trap.
- **Story H5 mid-run approval cancellation:** Because `engine.increment_epoch()` cannot wake a parked hostcall, every blocking/async hostcall MUST cooperatively `select` on `(cancel_token, run_deadline, per_tool_timeout)`:
  - `per_tool_timeout` → returns recoverable `{"kind":"timeout"}` JSON frame (door stays usable).
  - `cancel_token` / `run_deadline` → returns uncatchable `Err(RunStopped)` unwinding the guest immediately.

### 4.4 Pooling Engine & Crash Containment Defaults
- `wasm_exceptions(true)`, `wasm_simd(true)`, `wasm_gc(false)` (keeping `gc` + `gc-drc` features enabled), `consume_fuel(true)`, `epoch_interruption(true)`, `memory_init_cow(true)`, `memory_guaranteed_dense_image_size(64..128 MiB)`.
- `PoolingAllocationConfig`: `total_core_instances(N)`, **`total_memories(2 * N)`**, `total_tables(N)`, **`total_gc_heaps(N)`**, `total_stacks(0)` (sync), `pagemap_scan(Enabled::Auto)`, `linear_memory_keep_resident(4 MiB)` (Linux), `decommit_batch_size(1)`.
- Always set `store.set_epoch_deadline(u64::MAX / 2)` for untimed calls; attach custom `WasiverseLimiter` (`ResourceLimiter`) tracking `peak_memory_bytes` + `memory_limit_hit` for exact `Termination::MemoryLimitExceeded` classification; classify WASI p1 invalid exit codes `>= 126` cleanly.

---

## 5. Hardened CI/CD & Verified <1 Hour Security Patch SLA

### 4 Structural Enablers (Validated by Spike 10)
1. **Leaf `crates/wasiverse-manifest` + Detached Signed `guest-manifest.toml`:** Guest CVEs publish a Sigstore/GitHub-attested `guest-manifest.toml` immediately (`11–37 min`) so urgent users can pull patched `.wasm` via `--manifest <url> --verify-attestation` immediately; the follow-up default runner release only recompiles the 100-LoC leaf manifest crate (~8–12 min, zero `wasmtime` recompile).
2. **One Shared `CARGO_TARGET_DIR` per OS Job:** Each OS runner (`ubuntu-24.04` in `manylinux_2_28`, `ubuntu-24.04-arm`, `macos-15`, `windows-2025` w/ Defender exclusion) builds `cli` + `py` + `node` sequentially in ONE shared `target/` directory (`lto = "thin"`, `Swatinem/rust-cache` + `sccache`), compiling `wasmtime` **1× instead of 3×**.
3. **Decoupled Emergency Same-Bytes Check:** Security fast-lane runs pre-publish same-bytes on `ubuntu-24.04-arm` + `ubuntu-24.04` (0s queue); `macos-15` same-bytes (p90 queue 22m) runs asynchronously post-publish (regular releases keep 3-OS pre-publish).
4. **28-Step Split Python Build Cache (`guests/python/`):** Splits `37_plot_libs` (`qhull` vs `libjpeg` vs `FreeType`/`HarfBuzz`), `55_matplotlib`, and `35_stdlib_libs`; caches `PKG-INFO` + `scipy-cimport` `.pxd` files per step; keys cache by canonical build root.

### Verified Security Fast-Lane Budgets

| Vulnerability Class | Trigger Tag | Pre-Publish Pipeline | Measured / Simulated Wall Time | Post-Publish Async Gate |
|---|---|---|---|---|
| **Class A: Runner / `wasmtime` CVE** | `sec-runner-*` | Shared-`target/` 4-OS build (`cli`+`py`+`node`) → unit + escape + crash + 4-host conformance → attest → ordered publish (`crates.io` / `PyPI` / `npm`) | **20–30 min** | Full cross-OS matrix |
| **Class B: Small Guest CVE (`js`, `perl`, `jaq`, `awk`, `utils`, `sqlite3`, `rg`, `sed`)** | `sec-guest-<name>-*` | Single-guest Linux x64+arm64 same-bytes build → guest suite + oracle + escape → attest + signed `guest-manifest.toml` (+ optional leaf runner bump) | **11–18 min** *(22–30 min w/ default runner bump)* | `macos-15` same-bytes + nightly full matrix |
| **Class C: Python / C-Ext CVE** | `sec-guest-python-*` | Single `ubuntu-24.04-arm` 28-step cached rebuild (151s `libjpeg`, 162s `libxml2`, 787s worst-case CPython headers, 972s nuclear `wasi-sdk`) → targeted pkg shard + smoke/escape → attest + signed manifest | **15–37 min** *(25–47 min w/ default runner bump)* | 3-OS same-bytes + all 229 upstream shards |

PR CI uses stdlib-only `ci_classifier.py` (fail-closed on unknown files/workflows, verified 17/17 scenarios) keeping PR feedback to **1–18 min**.

---

## 6. Phased Implementation Roadmap (Aligned to `vfs` 0.1.0)

### Phase 0 — Legacy Completion & In-Place Repo Transition
1. Let `wasi-python 0.1.8` (`#149`) finish and land any remaining legacy PRs on `wasi-python` (`#123`, `#124`, `#126`, `#127`) and `wasi-perl`; publish final frozen legacy releases with README migration pointers.
2. Tag final legacy commit, rename `ClayGendron/wasi-python` → `ClayGendron/wasiverse` in place, update GitHub/PyPI/npm/crates.io OIDC/credentials, archive legacy `context/` under `context/archive/wasi-python/`, and scaffold the monorepo layout + `ci_classifier.py`.

### Phase 1 — Shared Rust Core, Zero-Dep Bindings, CLI & Arbitrary `.wasm` (1.5–2 weeks)
*Unlocks `vfs` Story T6 and establishes the Rust / Python / Node / Bun foundation.*
1. **`crates/wasiverse-manifest` + `crates/wasiverse-core`:** Trimmed `wasmtime 51` engine (pooling `2*N` mem / `N` gc, `wasm_gc(false)`, `pagemap_scan`, `dense_image_size`, custom `ResourceLimiter`), 32-syscall `VirtualFs` (`allow_blocking_current_thread(true)`), Universal Host Door (`wasiverse_host::call` + `host::call` alias, 1 MiB pre-copy cap, cooperative cancel `select!`), `run_wasm()` with strict import validation + 12-case crash containment suite.
2. **`crates/wasiverse-cli` + Artifact/Cache Manager:** Explicit `--programs`/`--all` downloader (zstd-19, dual SHA-256, read-only verify fast-path, `DirLock`, `--base-url`), `--compile` (`--cpu-profile portable`, `[native_key, portable_key]` lookup, per-artifact BLAKE3 sidecars, Linux sealed `memfd` / macOS `openat` / Windows `Vec<u8>`, grant-overlap refusal).
3. **`crates/wasiverse-py` & `crates/wasiverse-node`:** `cp311-abi3` wheel (`manylinux_2_28`, 0 deps, deadlock-free async `Mount` bridge with `worker_done` + `drain_inflight`) and NAPI-RS addon (0 deps, dedicated Rust worker pool + `Deferred`, verified on **Node 22 + Bun 1.2**).
4. **Conformance Suite & Runner CI:** Cross-host parity (`stdout`, traps, `fuel_used`) across Rust, Python, Node, and Bun + timed <30m Class A security fast-lane drill.

### Phase 2 — Mandatory `vfs` 0.1.0 Core Guests: `python` & `js` (`bun` / `node` / `qjs`) (2–3 weeks)
*Unlocks `vfs` Spec 6 Core (Stories T5a, T5b, H5).*
1. **`guests/python/`:** Migrate `wasi-python` into the 28-step layered build cache, wire CoW snapshots (`plain`/`interpreter`/`packages`) and Host Door.
2. **`guests/js/` (`bun` / `node` / `js` / `qjs`):**
   - Pinned QuickJS-ng (`RQUICKJS_SYS_NO_WASI_SDK=1` or owned `quickjs-sys`) + full OXC TS/TSX + pinned `libsqlite3.a` (`unix-none`) + lazy precompiled JS bytecode + Wizer CoW snapshot + `JS_SetMaxStackSize ≤ max_wasm_stack / 4`.
   - Implement `argv[0]` CLI dispatch (`bun`, `bun run`, `bun -e`/`-p`, `bun test`, `node`, `js`, `qjs`), curated Web/Node/Bun APIs, `"wasiverse:host"` Host Door, and explicit trap-free sandbox refusals.
   - Verify with TC39 Test262, pinned Node (`test/parallel/`) & Bun (`test/js/bun/`) slices, native `node` & `bun` oracle, and escape/recursion suites.

### Phase 3 — `vfs` 0.1.0 Full & Post-0.1.0 CLI Suite (1–1.5 weeks)
*Unlocks `vfs` Ruling 73 (`jq`, `awk`, `perl`) and all 16 post-0.1.0 utilities.*
1. **`guests/jq/` (`jaq 3.2+`):** Build with `opt-level=3 + lto` + 25-line `jaq_wasi.patch` (`-i` & `repl`); test against `jq.test`, native `jq` oracle, and 9-format round-trips.
2. **`guests/awk/` (`onetrueawk`):** Zero-patch build (standard Wasm EH + 1 MiB stack + `wasi_stubs.c` + pinned `bison`); run upstream `testdir/` (589+ cases) + `system()`/`|` refusal suite.
3. **`guests/utils/` (`wasiverse-utils.wasm`):** Productionize the pure custom Rust 16-command multicall binary (upgrading `diff` to `imara-diff`, expanding differential tests beyond 90 cases, running `wasm-opt -Oz`).
4. **`guests/perl/`:** Migrate `wasi-perl` recipes + `t/` suite + wire static XS `Host::Door` (`Host::Tools` over existing `Cpanel::JSON::XS` + `MIME::Base64`).

### Phase 4 — Bonus CLIs, Security Drills & `wasiverse 0.1.0` Release (1 week)
1. **`guests/extra/`:** Package `sqlite3` (`unix-none`), upstream `ripgrep 16+` (~20-line WASI patch), and FreeBSD `sed` (~10-line GNU `-i` patch) — **~1.19 MiB total `zstd -19`**.
2. **End-to-End `vfs` Integration:** Mount `vfs` via async `Mount` bridge (and optional direct Rust `VirtualFs` trait) exercising `python`, `bun`, `node`, `perl`, `jq`, `awk`, `utils`, `sqlite3`, `rg`, `sed`, and arbitrary `.wasm` with zero host disk I/O and Story H5 mid-run approvals.
3. **Timed Security Patch Drills:** Verify measured wall times across all 3 fast-lane tracks (<30m / <25m / <55m).
4. **Publish `wasiverse 0.1.0`** across crates.io, PyPI, npm (verified on Node & Bun), and GitHub Releases with full attestations and provenance read-back.
