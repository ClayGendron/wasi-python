# Wasiverse — Empirical Validation Report (10 Spikes + 6-Agent Co-Design Audit & 3 Follow-Up Probes)

- **Status:** empirical validation research (10 initial spikes on 2026-12-11 + 6-agent `vfs`/`wasiverse` co-design audit and 3 empirical probes on 2026-12-12).
- **Owner:** Clay Gendron
- **Plan validated:** [2026-12-11-wasiverse-architecture-plan.md](2026-12-11-wasiverse-architecture-plan.md)
- **Labels:** EXECUTED (run and observed in this validation campaign), READ (read from upstream crates, `ClayGendron/vfs`, `wasmtime@v51.0.1`, `wasi-python`, `wasi-perl`, or logs), INFERRED (projections from measured runs).

All 10 initial spikes (`scratch/spike-{01..10}-*/`) and 3 follow-up architectural probes (`scratch/review-01-step-machine/`, `scratch/review-05-wasi-p1-audit/`, `scratch/review-06-cache-mmap/`) built and executed real Rust, C, Python, Node, and Bun prototypes against `rustc 1.100.0`, `wasi-sdk 34.0`, `wasmtime 51.0.0/51.0.1`, `Python 3.12.16`, `Node v22.23.5`, and `Bun 1.2.14` (2 vCPU Xeon @ 2.30 GHz with AVX2, 7.8 GiB RAM).

---

## 1. Executive Summary: Initial 10 Spikes (2026-12-11)

| # | Spike | Initial Verdict | Headline Executed Result | Superseding Update from 2026-12-12 Co-Design Audit |
|---|---|---|---|---|
| **01** | Core Engine, CoW Pooling & Crash Containment | **GO (with 4 fixes)** | **0.023–0.028 ms** warm CoW instantiate+drop; **0.020 MiB/inst** `Private_Dirty` (5,100× faster / 1,400× less RAM than non-CoW); **12/12** single-slot crash tests passed | **Kept + extended:** Probe #1 added `total_stacks(2*N)`, `async_stack_zeroing(true)`, `async_stack_keep_resident(0)`, and `macos_use_mach_ports(false)`. |
| **02** | `VirtualFs` Trait & Async `vfs` Bridge | **GO (with 4 fixes)** | **1.03 µs** `stat`, **4.01 µs** `read` (Rust→Rust); **14/14** escape & >4,096 B resolved-path tests passed; **2,400** concurrent `aiosqlite` ops with 0 deadlocks | **Superseded by Probes #1, #3 & #5:** Spike 02 required `wasmtime-wasi` (+76 crates, `tokio`, `component-model`), shadowed 31/46 funcs via WAT trampoline, and used an 8-method path-only trait (missing `O_EXCL`, `O_TRUNC`, tail `O_APPEND`, range reads, paged `readdir`). Replaced by own 46-fn `wasiverse-wasi-p1` + 18-op `HandleFs` + fiber `StepMachine` (deleting `AsyncBridge`). |
| **03** | Zero-Dep PyO3 & NAPI-RS (Node + Bun) | **GO (with 3 fixes)** | **4.09 MiB `cp311-abi3` wheel** (`Requires-Dist`: empty); **4.06 MiB `.node` addon** passing **100%** on **Node 22 AND Bun 1.2.14**; trimmed `wasmtime` = **88 core / 94 py / 110 node** unique crates (0 `tokio`) | **Reconciled by Probe #5:** Audit confirmed Spike 03 omitted `wasmtime-wasi` (using a 14-fn stub). Adding our own 46-fn `wasiverse-wasi-p1` + `wasmtime/async` keeps **0 `tokio`** and **89 core crates** (~4.15 MiB wheel / ~4.12 MiB addon). |
| **04** | QuickJS-ng + OXC TS + Node/Bun Guest | **GO (with 3 fixes)** | **2.09 MiB raw / 670 KiB zstd-19** (`oxc-full` + QuickJS-ng 0.18, 19 pure WASI imports); byte-for-byte parity vs native `node` & `bun`; **8/8** trap-free refusals | **Kept + 1 determinism rule:** Reseed QuickJS `Math.random()` from WASI `random_get` at `run()` entry (Audit #2). |
| **05** | Universal Host Door & `vfs` Story H5 | **GO (with 3 fixes)** | **2.37 µs** sync / **2.72 µs** async framed JSON round trip (**0.20 µs** raw ABI); **7/7** pre-copy cap/OOB/re-entrancy attacks blocked with **0 bytes copied** | **Simplified by Probe #1 & Audit #2:** Door call yields `Step::NeedsHost(HostRequest::ToolCall)` and allocates reply via `host_alloc.call_async` (`total_stacks >= 2*N`). `vfs` H5 drops paused `StepMachine` on approval and replays via `DeterminismConfig`. |
| **06** | `jaq` (`jq`/`yq`) & `onetrueawk` (`awk`) | **GO (with 5 fixes)** | `onetrueawk`: **222 KiB raw / 74 KiB zstd**, 0 patches, **83K fuel**, **589/589** upstream `testdir/` passed; `jaq 3.2`: **1.86–3.04 MiB / 536–690 KiB zstd**, 9 formats (`json`/`yaml`/`toml`/`xml`/`csv`/`cbor`) | **Unchanged.** Census confirmed `awk` is the sole guest importing `fd_renumber` (via `freopen`). |
| **07** | Multicall Rust `wasiverse-utils.wasm` | **MAJOR REVISION (Custom Rust replaces `uutils`)** | Pure custom Rust **16-cmd multicall**: **280 KiB raw / 91.8 KiB zstd-19**, **841 ms** cold compile, **90/90** native diff tests passed (**16.6× smaller** & **10–687× less fuel** than incomplete `uutils`) | **Unchanged.** Drop `uutils/coreutils` & `uutils/diffutils`; keep pure custom Rust multicall with `imara-diff`. |
| **08** | Bonus CLIs (`sqlite3`, `rg`, `sed`) | **GO (1.19 MiB total zstd-19)** | `sqlite3` (**509 KiB**), upstream `ripgrep 16.0` (**640 KiB**, 0 compile errors!), FreeBSD `sed` (**44 KiB**, 1s AOT) — all pure WASI p1 | **Unchanged.** Mandatory `unix-none` for `sqlite3`; FreeBSD `sed` over `uutils/sed`. |
| **09** | Artifact Delivery & `.cwasm` AOT Cache | **GO (with 5 fixes)** | **10/10** integration tests passed; `perl.wasm` zstd-19 = **4.11×** (`94.6 ms` unpack + dual SHA-256); `[native_key, portable_key]` lookup verified | **Superseded on `.cwasm` load by Probe #6:** Spike 09 only tested single-process 8.27 MiB `perl.wasm`. Probe #6 proved per-proc `memfd`, Windows `Vec<u8>`, and hot-path BLAKE3 blow up 299 MiB Python RAM (38.6×) and defeat demand paging. Replaced with uniform verified `Module::deserialize_open_file`. |
| **10** | Monorepo CI/CD & <1 Hr Security SLA | **GO (with 4 fixes)** | `ubuntu-24.04-arm` full Python build = **16.2m** (`48862570621`); split 28-step cache cuts `libjpeg` CVE by **72%**; worst-case CPython/wasi-sdk CVE = **33–47m**; `ci_classifier.py` **17/17** pass | **Unchanged + extended by Audit #4:** SemVer caret `wasmtime = "51.0"` lets `vfs` bump `wasmtime` patch CVEs in parallel (~15–25m) without waiting for `wasiverse-core`. |

---

## 2. Six-Agent `vfs` / `wasiverse` Co-Design Audit & 3 Follow-Up Empirical Probes (2026-12-12)

Six independent subagents interrogated every architectural tension between `ClayGendron/vfs` and standalone `wasiverse`, reading primary sources (`vfs` specs, `crates/vfs-core`, `src/vfs/storage/protocol.py`, `wasmtime@v51.0.1`, `wasi-python`, `wasi-perl`) and executing three new probes.

### 2.1 Probe #1 — Zero-Tokio Fiber-Backed `StepMachine` (`scratch/review-01-step-machine/`, EXECUTED)
- **Zero-Tokio crate count (`cargo tree --edges no-dev`):** Trimmed `wasmtime 51.0.1` without `async` = **88** unique crates; with `async` = **89** unique crates (**diff = `['wasmtime-internal-fiber v51.0.1']` ONLY**; `tokio`/`mio`/`futures`/`async-std`/`smol` = **0 matches**).
- **Functional & stress tests (`CARGO_BUILD_JOBS=2 cargo run --release`, 9/9 PASS):**
  1. 100 sequential host calls polled manually via `std::task::Waker::noop()`: PASS (`result=5050`, `fuel_used=1506`).
  2. 60-frame recursive Wasm call stack suspending at depth 60: PASS (`result=1930`).
  3. Standard Wasm EH (`try_table` + `throw`) across a host-call suspension point, catching and continuing: PASS (`result=10700`).
  4. CPU spin with `fuel_async_yield_interval(Some(10_000))`, `fuel_cap=50_000`: PASS (`4` yields, exact `Trap::OutOfFuel` at `50,000`).
  5. Epoch cancellation on infinite CPU spin: PASS (`23.68 ms`, `Trap::Interrupt`). **Discovery:** bare epoch interrupts in tight register loops may not flush Cranelift fuel registers without `fuel_async_yield_interval`; enabling `fuel_slice` fixes both event-loop starvation and fuel accounting accuracy.
  6. Mid-run trap (`unreachable` after 3 host calls): PASS.
  7. **Cancel-by-drop leak test:** 500× start → 50 host calls → drop `StepMachine` mid-suspend on a **1-slot pool (`total_stacks=1`)**: PASS (`20.48 ms`, RSS `11,484 → 11,484 KiB`, `Private_Dirty` `10,740 → 10,740 KiB`, **0 KiB growth**).
  8. **`Send` cross-thread migration:** Same `StepMachine` stepped across **41 distinct OS threads**: PASS.
  9. **Nested `host_alloc.call_async` (Host Door ABI):** Fails with `total_stacks=1` (`maximum concurrent limit of 1 for fibers reached`); **PASSES** with **`total_stacks=2`** → mandatory pooling invariant **`total_stacks >= 2 * N`**.
- **Per-step latency & fiber RAM (`/proc/self/smaps_rollup`, 16 concurrent suspended 60-frame guests):**
  - 10,000 suspend/resume steps in `3.50–3.63 ms` = **0.350–0.363 µs/step** (~270× faster than Spike 02's 98 µs cross-thread Python hop).
  - `4 MiB` stacks with `async_stack_zeroing(true)` + `async_stack_keep_resident(0)`: **188 KiB** active across 16 live guests (**11.8 KiB/guest**), **64 KiB** after drop vs **1,084 KiB** after drop with `keep_resident=64 KiB` (**17× lower** idle dirty RAM).

### 2.2 Audit #2 — Replay-by-Fingerprint & WASI-Boundary Determinism (READ)
- **`vfs` primary sources (`roadmap.md:375,1253`, `stories.md:136,178`, `an-interrupted-line-replays-its-replies/spec.md`):** `vfs` never keeps paused guests in RAM; H5 resumes by fresh CoW re-instantiation + serving earlier door calls by fingerprint, and `D42` defers full WASI recording / memory snapshots to 0.2.
- **Pushback on "step machine gives replay order for free":** `vfs-shell` achieved determinism only because it has zero `HashMap`/`Instant`/`random_get`. By contrast, our own recipes show `wasi-python/recipes/reactor_main.c:599,722` (`PyConfig_InitIsolatedConfig` ignores `PYTHONHASHSEED` and reseeds `random` + `numpy.random` from `random_get` on every `run()`) and `wasi-perl/recipes/wasi-reactor.c:228,275-278` + `_snapshot.py:58-60` (`PERL_HASH_SEED`/`PERL_PERTURB_KEYS` are in `FROZEN_ENV` — setting them disables Perl's preload snapshot!).
- **Resolution:** Controlling `random_get` (`Seeded([u8; 32])` ChaCha20), `clock_time_get` (`Virtual` or `YieldToHost`), sorted `fd_readdir`, normalized `filestat`, `BTreeMap` FD flushing, `module_fingerprint()`, and reseeding QuickJS `Math.random()` from `random_get` at `run()` entry solves determinism across **all** guests (including arbitrary `.wasm`) with 40 bytes of state and zero snapshot breakage.

### 2.3 Audit #3 — Handle-Based `HandleFs` / `FsRequest` Protocol (READ)
- **`vfs` primary sources (`2026-11-25-the-python-guest-.../spec.md` Decision 6, `2026-11-25-a-generic-wasm-host-.../spec.md` Decision 9, `src/vfs/storage/protocol.py`, `slicing.py`):** Path-only `write(path, data)` creates provably ambiguous `if_vid` traces, forces denying valid writes (`ENOTSUP`), breaks `O_CREAT|O_EXCL`, prevents tail-only `append=True` (10× version-row savings and `add`-rung support), and forces whole-file / whole-directory materialization even though `vfs` already implements `ByteRange(offset, len)` reads and keyset `next_after` paged listings.
- **Resolution:** 18-op 1-to-1 isomorphic `HandleFs` trait / `FsRequest` enum (9 handle ops, 5 path ops, 4 optional capability ops) with O(1 page) `DirStreamState` preserving `wasi-libc`'s `used == buf_len` `fd_readdir` EOF invariant, `close(commit=false)` on terminal stops, and a `PathFsAdapter` keeping 3-method RO / 8-method RW simplicity for standalone callers.

### 2.4 Audit #4 — Single Wasmtime in `vfs` & Phase 1 Boundary (READ)
- **`wasmtime@v51.0.0` source audit (`traphandlers/signals.rs:20-39`, `sys/unix/signals.rs:16-62`, `machports.rs:86,484-502`, `traphandlers.rs:41-46`):** Two separately linked Wasmtime `.so`s have crate-local `TRAP_HANDLER` / `PREV_SIGSEGV` statics with no shared lock around `sigaction` (concurrent init races → host `SIGSEGV`), double ~12 MiB `.text`, double Rayon pools & epoch threads, and clash on macOS Mach ports (even inside a single linked Wasmtime, mismatched `macos_use_mach_ports` across two `Engine`s **panics on macOS**).
- **`vfs-core` audit (`Cargo.toml`, `Cargo.lock`, `shell_binding.rs:409`, `python.rs:3-6`):** Already links `wasmtime 51.0.0` (0 `tokio`, 0 `wasmtime-wasi`, `macos_use_mach_ports(false)`, `pyo3 0.29`, 50 MiB wheel cap).
- **Resolution:** Link `wasiverse-core` (`pub use wasmtime;`, 0 `pyo3`, 0 `napi`, `macos_use_mach_ports(false)`, `os-fs` OFF) directly into `vfs-core` in Phase 1 with a thin ~250–350 LOC `wasiverse_binding.rs` beside `shell_binding.rs`.

### 2.5 Probe #5 — Honest Size Audit, `wasmtime-wasi` vs Own 46-Fn WASI p1 & Guest Import Census (`scratch/review-05-wasi-p1-audit/`, EXECUTED)

Apples-to-apples stripped release `cdylib` (`opt-level=3`, `lto="thin"`, `strip=true`, trimmed `wasmtime 51.0.1`):

| Variant | Unique Crates (`no-dev`) | `tokio`? | `component-model` + `icu4x`? | Stripped `.so` (Raw) | Δ Raw | `gzip -9` | Δ Compressed |
|---|---:|:---:|:---:|---:|---:|---:|---:|
| **`mode-baseline`** (trimmed `wasmtime 51`, 1 stub) | **88** | NO | NO | 11.57 MiB | +0.00 MiB | 3.84 MiB | +0.00 MiB |
| **`mode-own-p1`** (all **46** `wasi_snapshot_preview1` funcs directly on `Linker`) | **88 (+0)** *(89 w/ `async`)* | **NO** | **NO** | 11.75 MiB | **+186 KiB** | 3.89 MiB | **+56.5 KiB** |
| **`mode-wasmtime-wasi`** (`wasmtime-wasi 51`, `default-features = false`, `features = ["p1"]`) | **164 (+76 / +86%)** | **YES (`1.54.2`, 7 feats incl. `net`)** | **YES (`p2`, `wiggle`, 10 `icu_*`)** | 13.53 MiB | **+1.96 MiB** | 4.45 MiB | **+625 KiB** |

- **Guest WASI p1 import census (all 9 canonical guests, EXECUTED):** `python.wasm` (42/46 incl. `sock_accept`), `perl.wasm` (33/46), `sqlite3` (27/46), `rg` (22/46), `jaq` (21/46), `wasiverse-utils` (21/46), FreeBSD `sed` (20/46), `js` (19/46), `onetrueawk` (17/46 — uniquely imports `fd_renumber`). Union = **43/46**; total WASI p1 surface = **46** functions (~2,300 LOC owned directly, deleting ~500 LOC of trampoline/dual-FD glue). Host OS dir grants use synchronous **`cap-std`** (zero Tokio) behind optional `#[cfg(feature = "os-fs")]`.

### 2.6 Probe #6 — 299 MiB `.cwasm` Multi-Process Linux `smaps` & Demand-Paging Benchmark (`scratch/review-06-cache-mmap/bench_cache.c`, EXECUTED)

Compiled with `gcc -O3` against real AVX2 `blake3-1.8.9/c/` on non-zero 299 MiB (`313,524,224 B`) and 8 MiB files across 4 concurrent child processes (`/proc/<pid>/smaps_rollup` + `/proc/meminfo` `Shmem:` delta):

| Strategy (4 concurrent procs, 299 MiB) | Sum RSS | **Sum PSS** | Shared_Clean | **`dShmem`** | Total Avg / Max |
|---|---:|---:|---:|---:|---:|
| **A2:** per-proc sealed `memfd` + BLAKE3, touch 100% | 1,201.0 MiB | **1,197.9 MiB** | 0.3 MiB | **1,195.7 MiB** | 1,945.8 / 2,171.1 ms |
| **A3:** per-proc sealed `memfd` + BLAKE3, touch 10% | 124.7 MiB | **121.6 MiB** | 0.3 MiB | **1,195.8 MiB** | 1,387.2 / 1,467.5 ms |
| **B1:** file `MAP_PRIVATE` (no hot hash), touch 10% | 124.5 MiB | **31.0 MiB** | **119.8 MiB** | **0.0 MiB** | **0.8 / 0.9 ms** |
| **B2:** file `MAP_PRIVATE` (no hot hash), touch 100% | 1,200.9 MiB | **300.0 MiB** | **1,196.2 MiB** | **0.0 MiB** | **30.5 / 35.9 ms** |
| **B3:** file `MAP_PRIVATE` + BLAKE3, touch 10% | 124.6 MiB | **31.8 MiB** | 119.9 MiB | **0.0 MiB** | 595.9 / 666.2 ms |

- **Even on 8 MiB (4 procs):** `memfd` + BLAKE3 used **33.9 MiB PSS / 31.9 MiB `dShmem` / 41.3 ms** vs **9.0 MiB PSS / 0.0 MiB `dShmem` / 0.3 ms** for file `MAP_PRIVATE` (3.8× more RAM, 137× slower — ruling out a size-tiered hybrid).
- **Demand paging & hashing (`mincore`, 299 MiB single process):**
  - File `MAP_PRIVATE` + touch 10% (cold `FADV_DONTNEED`, no hash): **19.32 ms**, only **40.0 MiB** paged off disk (**2.08 ms** warm).
  - Single-thread AVX2 BLAKE3 on 299 MiB: **307.96 ms** warm (`970.9 MiB/s`) / **1,530.31 ms** cold (`195.4 MiB/s`), forcing **299.0 MiB (100%)** into RAM.
- **Additional checks (EXECUTED + READ):** Atomic `rename()` over an active `MAP_PRIVATE` file mapping read cleanly with **zero `SIGBUS`**; `FS_IOC_ENABLE_VERITY` returned `ENOTTY` on Ubuntu 24.04 overlayfs; `wasmtime-51.0.1` `sys/windows/mmap.rs:19-149` already uses `FILE_SHARE_READ` + `PAGE_EXECUTE_WRITECOPY` + `FILE_MAP_COPY` inside `Module::deserialize_open_file` (making Windows `Vec<u8>` unnecessary and eliminating its 598 MiB peak spike); `wasi-python` Spec 113 Decision 3 already rejected same-dir sidecar digests as non-tamper-proof.

---

## 3. Measured Artifact Footprint & Performance Summary (All EXECUTED)

| Guest / Package | Raw Size | Compressed (`zstd -19` / wheel / gzip) | Cold AOT Compile | Startup / Op Fuel | Key Measured Latency |
|---|---:|---:|---:|---:|---|
| `wasiverse` PyPI wheel (`cp311-abi3`, 0 deps, own p1 + `async`) | ~12.0 MiB `.so` | **~4.15 MiB** `.whl` *(INFERRED from 4.09 + 0.06)* | — | — | 4 ms offline `uv` resolve |
| `wasiverse` npm addon (Node 22 + Bun 1.2, 0 deps, own p1 + `async`) | ~12.3 MiB `.node` | **~4.12 MiB** `.gz` *(INFERRED from 4.06 + 0.06)* | — | — | Same `.node` runs on Node & Bun |
| `wasiverse-core` CoW pooling (`big_data` 32 MiB) | — | — | 0.99 s | — | **0.028 ms** instantiate+drop (`pagemap_scan`) |
| `StepMachine` fiber suspend/resume (`Waker::noop()`) | — | — | — | — | **0.35–0.36 µs/step**, **11.8 KiB/guest** RAM |
| `wasiverse-core` file-backed 299 MiB `.cwasm` load (10% touch) | — | — | — | — | **0.8–2.1 ms** warm / **19.3 ms** cold; **31.0 MiB** PSS (4 procs) |
| Host Door (`wasiverse_host::call`, framed JSON) | — | — | — | — | **2.37 µs** sync / **2.72 µs** async (**0.20 µs** raw) |
| `js.wasm` (QuickJS-ng 0.18 + full OXC TS) | **2.09 MiB** | **670 KiB** | 12.1 s | 9.77M cold (needs Wizer) | 1.69 ms internal guest time |
| `jaq.wasm` (`jaq 3.2`, 9 formats) | **1.86–3.04 MiB** | **536–690 KiB** | 17.7–30.3 s* | 4.53M (`opt=3`) | ~2–4 ms est. warm in-process |
| `awk.wasm` (`onetrueawk`, UTF-8 + `--csv`) | **222 KiB** | **74 KiB** | 1.82 s* | **83,216** | <1 ms in-process |
| `wasiverse-utils.wasm` (all 16 custom Rust cmds) | **280 KiB** | **91.8 KiB** | **0.84 s** | **8.7k–85k** | <1 ms in-process |
| `sqlite3.wasm` (SQLite 3.54.1, `unix-none`) | **1.34 MiB** | **509 KiB** | 11.0 s | 536k (`:memory:`) | ~12 ms CLI Δ (`<2 ms` in-process) |
| `rg.wasm` (upstream `ripgrep 16.0.0`, `opt-z`) | **2.22 MiB** | **640 KiB** | 10.4 s | 3.95M (`-n /repo`) | ~16–23 ms CLI Δ |
| `sed.wasm` (FreeBSD `sed`, `-O2`) | **129.9 KiB** | **44.2 KiB** | **1.04 s** | 1.27M (100L) | ~12 ms CLI Δ (`<1 ms` in-process) |

*\*Compile times marked with `*` ran under heavy VM contention (load avg ~18–20 during concurrent spikes).*

**Total wire download for the ENTIRE non-Python lightweight suite (`js` + `jaq` + `awk` + 16 `utils` + `sqlite3` + `rg` + `sed`):** **~2.56 MiB (`zstd -19`)** (EXECUTED) — smaller than a single Python wheel.

---

## 4. Final Reconciled Architectural Invariants (Locked Into Plan)

1. **One Zero-Tokio Core (`StepMachine` + Own 46-Fn WASI p1 + 18-Op `HandleFs`):** Trimmed `wasmtime 51` + `wasmtime/async` (`wasmtime-internal-fiber` only) + `wasiverse-wasi-p1` = **89 crates, 0 `tokio`, 0 `wasmtime-wasi`, 0 WAT trampoline, 1 FD table**. Mandatory engine invariants: `total_memories(2*N)`, `total_gc_heaps(N)`, `total_stacks(2*N)`, `wasm_gc(false)`, `async_stack_zeroing(true)`, `async_stack_keep_resident(0)`, `macos_use_mach_ports(false)`, `fuel_async_yield_interval(Some(FUEL_SLICE))`, `pagemap_scan(Auto)`, `memory_guaranteed_dense_image_size(64..128 MiB)`, `set_epoch_deadline(u64::MAX/2)`.
2. **Single Wasmtime Across `vfs` & `wasiverse` in Phase 1:** `wasiverse-core` carries zero `pyo3`/`napi`, re-exports `pub use wasmtime;`, shares one fork-safe `EpochTicker`, and gates `cap-std` host directory grants behind `#[cfg(feature = "os-fs")]` (OFF in `vfs-core`). `vfs-core` links `wasiverse-core` + `wasiverse-manifest` directly and writes a thin ~250–350 LOC `wasiverse_binding.rs`.
3. **WASI-Boundary Determinism (`DeterminismConfig`):** `RandomMode::Seeded([u8; 32])`, `ClockMode::Virtual | YieldToHost`, sorted `fd_readdir`, normalized `filestat`, `BTreeMap` ascending-fd normal-exit flushes, zero flushes on `Drop`/trap/cancel (`close(commit=false)`), `module_fingerprint()`, and `run()`-entry QuickJS `Math.random()` reseed.
4. **Uniform Verified File-Backed `.cwasm` Cache + Story T6 In-Memory LRU:** `Module::deserialize_open_file(&engine, verified_file)` across Linux, macOS, and Windows (preserving shared page cache, demand paging, and CoW; protected by full Spec 113 grant-overlap refusal + OS ownership/mode/ACL/`nlink==1` + `openat`/`FILE_SHARE_READ` + atomic temp-rename). BLAKE3 sidecars are opt-in corruption checks (`wasiverse verify --cache`), never hot-path load. Arbitrary untrusted `.wasm` (Story T6) uses process-private byte-bounded in-memory LRU only.
5. **Every Guest & Boundary Security Invariant Verified End-to-End:** Pre-instantiation `validate_imports` + eager `instantiate_pre()`, `RQUICKJS_SYS_NO_WASI_SDK=1`, `JS_SetMaxStackSize ≤ max_wasm_stack / 4`, 1 MiB C stack for `onetrueawk`, `wasiverse_host::call` + `host::call` alias with 1 MiB pre-copy cap + re-entrancy guard + `host_alloc.call_async` trap propagation, PR #124 4,096 B resolved-path/rename bounds, and PR #127 missing-directory ancestor protection.
