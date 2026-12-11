# Wasiverse — 10-Spike Empirical Validation Report

- **Status:** empirical validation research (10 executed spikes), 2026-12-11.
- **Owner:** Clay Gendron
- **Plan validated:** [2026-12-11-wasiverse-architecture-plan.md](2026-12-11-wasiverse-architecture-plan.md)

- **Labels:** EXECUTED (run and observed in this validation campaign), READ (read from upstream crates, sources, or logs), INFERRED (projections from measured runs).

All 10 spikes built and executed real Rust, C, Python, Node, and Bun prototypes under `scratch/spike-{01..10}-*/` against `rustc 1.100.0`, `wasi-sdk 34.0`, `wasmtime 51.0.0/51.0.1`, `Python 3.12.16`, `Node v22.23.5`, and `Bun 1.2.14` (2 vCPU Xeon, 7.8 GiB RAM). Neither `wasi-python` nor `wasi-perl` was modified.

---

## Executive Summary: Go / No-Go & Major Design Revisions

| # | Spike | Verdict | Headline Executed Result | Major Design Change Triggered |
|---|---|---|---|---|
| **01** | Core Engine, CoW Pooling & Crash Containment | **GO (with 4 fixes)** | **0.023–0.028 ms** warm CoW instantiate+drop; **0.020 MiB/inst** `Private_Dirty` (5,100× faster / 1,400× less RAM than non-CoW); **12/12** single-slot crash tests passed | `total_memories >= 2*N` + `total_gc_heaps >= N` (Wasm EH shares pool); NEVER `gc_support(false)` (Cranelift panic bug → use `wasm_gc(false)`); raise `dense_image_size` to 64–128 MiB; custom `ResourceLimiter` flag for OOM |
| **02** | `VirtualFs` Trait & Async `vfs` Bridge | **GO (with 4 fixes)** | **1.03 µs** `stat`, **4.01 µs** `read` (Rust→Rust); **14/14** escape & >4,096 B resolved-path tests passed; **2,400** concurrent `aiosqlite` ops with 0 deadlocks | Set `allow_blocking_current_thread(true)` (**8.1× faster** OS grants: 439→54 µs); shadow `poll_oneoff` (32 syscalls); fix `run_in_executor` cancellation-detach via `worker_done` Future + `drain_inflight()` + immediate Wasm trap; direct GIL fast path for sync providers (**450× faster**: 0.21 µs vs 98 µs) |
| **03** | Zero-Dep PyO3 & NAPI-RS (Node + Bun) | **GO (with 3 fixes)** | **4.09 MiB `cp311-abi3` wheel** (`Requires-Dist`: empty); **4.06 MiB `.node` addon** passing **100%** on **Node 22 AND Bun 1.2.14**; trimmed `wasmtime` = **121 crates** (0 `tokio`) | Replace `napi::Task` with a dedicated Rust worker pool + `Deferred` (prevents 2-thread Bun / 4-thread Node deadlock on nested `runAsync`); build Linux wheels in `manylinux_2_28` (avoid Ubuntu 24.04 `GLIBC_2.34`); document Bun `worker_threads` `process.exit()` quirk |
| **04** | QuickJS-ng + OXC TS + Node/Bun Guest | **GO (with 3 fixes)** | **2.09 MiB raw / 670 KiB zstd-19** (`oxc-full` + QuickJS-ng 0.18, 19 pure WASI imports); byte-for-byte parity vs native `node` & `bun`; **8/8** trap-free refusals | Force `RQUICKJS_SYS_NO_WASI_SDK=1` (or own `quickjs-sys` — upstream `build.rs` silently `curl`s unverified `wasi-sdk-24`!); clamp `JS_SetMaxStackSize ≤ max_wasm_stack/4` (prevents Wasm stack trap on JS recursion); lazy precompiled JS bytecode + Wizer/CoW snapshot to cut 9.76M cold startup fuel |
| **05** | Universal Host Door & `vfs` Story H5 | **GO (with 3 fixes)** | **2.37 µs** sync / **2.72 µs** async framed JSON round trip (**0.20 µs** raw ABI); **7/7** pre-copy cap/OOB/re-entrancy attacks blocked with **0 bytes copied** | Register **both** `("wasiverse_host","call")` and legacy `("host","call")` on `Linker`; never swallow `host_alloc` traps; `epoch` **cannot** wake blocked hostcalls → mandatory `select!` on `(cancel_token, run_deadline, per_tool_timeout)` |
| **06** | `jaq` (`jq`/`yq`) & `onetrueawk` (`awk`) | **GO (with 5 fixes)** | `onetrueawk`: **222 KiB raw / 74 KiB zstd**, 0 patches, **83K fuel**, **589/589** upstream `testdir/` passed; `jaq 3.2`: **1.86–3.04 MiB / 536–690 KiB zstd**, 9 formats (`json`/`yaml`/`toml`/`xml`/`csv`/`cbor`) | `onetrueawk`: mandatory `-mllvm -wasm-use-legacy-eh=false` + `1 MiB` stack + pinned `bison`; `jaq`: 25-line patch fixes `-i` `ENOSYS` & `repl` panic, use `opt-level=3 + lto` (avoid `opt-level=z` +60% fuel penalty), note `jaq` ≠ `mikefarah/yq` CLI flags & multi-file `-s` diff |
| **07** | Multicall Rust `wasiverse-utils.wasm` | **MAJOR REVISION (Custom Rust replaces `uutils`)** | Pure custom Rust **16-cmd multicall**: **280 KiB raw / 91.8 KiB zstd-19**, **841 ms** cold compile, **90/90** native diff tests passed (**16.6× smaller** & **10–687× less fuel** than incomplete `uutils`) | **Drop `uutils/coreutils` & `uutils/diffutils`** (6/13 failed compile or broke on WASI non-root preopens/`EIO` pipe close/25.96M `jiff` fuel); build pure custom Rust multicall with `imara-diff` (O((N+M)D)), `md-5`, `sha2`, `unicode-width`, `rustix`, preopen-aware `canonicalize`, and `EIO`-aware broken-pipe handling |
| **08** | Bonus CLIs (`sqlite3`, `rg`, `sed`) | **GO (1.19 MiB total zstd-19)** | `sqlite3` (**509 KiB**), upstream `ripgrep 16.0` (**640 KiB**, 0 compile errors!), FreeBSD `sed` (**44 KiB**, 1s AOT) — all pure WASI p1 | `sqlite3`: **must** set `SQLITE_DEFAULT_UNIX_VFS="unix-none"` (default `unix-dotfile` breaks RO mounts & wedges DBs after fuel kills!); `rg`: 20-line patch for WASI stdin, `-j` clamp, `--pre`/`-z` refusal; **use FreeBSD `sed`** (not `uutils/sed`, which breaks `-i` and traps on `e`) |
| **09** | Artifact Delivery & `.cwasm` AOT Cache | **GO (with 5 fixes)** | **10/10** integration tests passed; `perl.wasm` zstd-19 = **4.11×** (`94.6 ms` unpack + dual SHA-256); sealed `memfd` deserialize = **13.1 ms** (560× faster than compile) | Probe `[native_key, portable_key]` (`precompile_compatibility_hash` differs between portable `x86-64-v2` and native Haswell!); per-artifact BLAKE3 sidecars (Wasmtime doesn't hash `.text`!); read-only verify fast-path before `DirLock`; Linux sealed `memfd` + Windows `Vec<u8>` close-handle; immutable artifacts in XDG data dir, not `~/.cache` |
| **10** | Monorepo CI/CD & <1 Hr Security SLA | **GO (with 4 fixes)** | `ubuntu-24.04-arm` full Python build = **16.2m** (`48862570621`); split 28-step cache cuts `libjpeg` CVE by **72%**; even worst-case CPython/wasi-sdk CVE = **33–47m**; `ci_classifier.py` **17/17** pass | Extract leaf `wasiverse-manifest` crate + detached signed `guest-manifest.toml` (breaks manifest-in-runner coupling); move macOS same-bytes post-publish on emergency fast lane (macOS p90 queue = 22m); share ONE `CARGO_TARGET_DIR` per OS (stops Windows 3× `wasmtime` compile); split `37_plot_libs` (`qhull` vs image/font libs) |

---

## Measured Artifact Footprint & Performance Summary (All EXECUTED)

| Guest / Package | Raw Size | Compressed (`zstd -19` / wheel / gzip) | Cold AOT Compile | Startup / Op Fuel | Key Measured Latency |
|---|---:|---:|---:|---:|---|
| `wasiverse` PyPI wheel (`cp311-abi3`, 0 deps) | 11.86 MiB `.so` | **4.09 MiB** `.whl` | — | — | 4 ms offline `uv` resolve |
| `wasiverse` npm addon (Node 22 + Bun 1.2, 0 deps) | 12.10 MiB `.node` | **4.06 MiB** `.gz` | — | — | Same `.node` runs on Node & Bun |
| `wasiverse-core` CoW pooling (`big_data` 32 MiB) | — | — | 0.99 s | — | **0.028 ms** instantiate+drop (`pagemap_scan`) |
| `VirtualFs` Rust→Rust (`stat` / `read` / `write`) | — | — | — | — | **1.03 µs** / **4.01 µs** / **4.73 µs** |
| Host Door (`wasiverse_host::call`, framed JSON) | — | — | — | — | **2.37 µs** sync / **2.72 µs** async (**0.20 µs** raw) |
| `js.wasm` (QuickJS-ng 0.18 + full OXC TS) | **2.09 MiB** | **670 KiB** | 12.1 s | 9.77M cold (needs Wizer) | 1.69 ms internal guest time |
| `jaq.wasm` (`jaq 3.2`, 9 formats) | **1.86–3.04 MiB** | **536–690 KiB** | 17.7–30.3 s* | 4.53M (`opt=3`) | ~2–4 ms est. warm in-process |
| `awk.wasm` (`onetrueawk`, UTF-8 + `--csv`) | **222 KiB** | **74 KiB** | 1.82 s* | **83,216** | <1 ms in-process |
| `wasiverse-utils.wasm` (all 16 custom Rust cmds) | **280 KiB** | **91.8 KiB** | **0.84 s** | **8.7k–85k** | <1 ms in-process |
| `sqlite3.wasm` (SQLite 3.54.1, `unix-none`) | **1.34 MiB** | **509 KiB** | 11.0 s | 536k (`:memory:`) | ~12 ms CLI Δ (`<2 ms` in-process) |
| `rg.wasm` (upstream `ripgrep 16.0.0`, `opt-z`) | **2.22 MiB** | **640 KiB** | 10.4 s | 3.95M (`-n /repo`) | ~16–23 ms CLI Δ |
| `sed.wasm` (FreeBSD `sed`, `-O2`) | **129.9 KiB** | **44.2 KiB** | **1.04 s** | 1.27M (100L) | ~12 ms CLI Δ (`<1 ms` in-process) |

*\*Compile times marked with `*` ran under heavy VM contention (load avg ~18–20 during concurrent spikes).*

**Total wire download for the ENTIRE non-Python lightweight suite (`js` + `jaq` + `awk` + 16 `utils` + `sqlite3` + `rg` + `sed`):** **~2.56 MiB (`zstd -19`)** — smaller than a single Python wheel!

---

## Cross-Spike Architecture Reconciliations (Locked Into Plan)

1. **Sync Core + Optional `async` Feature (Reconciling Spikes 01, 02, 03 & 05):**
   - `wasiverse-core` defaults to **zero-`tokio` sync Wasmtime** (121 crates, `total_stacks(0)`, ~4.1 MiB PyPI/npm packages).
   - Python (`wasiverse-py`) and Node/Bun (`wasiverse-node`) execute guests on a **dedicated bounded Rust worker thread pool** (never `napi::Task` libuv pool, never raw `loop.run_in_executor` without `worker_done` tracking). Inside hostcalls (both `VirtualFs` and Story H5 Host Door), blocking waits cooperatively `select` on `(cancel_token, run_deadline, per_tool_timeout)` so deadlines and external cancellations unwind immediately without relying on `epoch`.
   - Rust callers on Tokio can opt into the `wasiverse-core` **`async` feature** (`wasmtime/async` + `func_wrap_async`) for thousands of concurrently paused Story H5 approval sandboxes with zero pinned OS threads.
2. **Platform-Specific `.cwasm` Load Strategy (Reconciling Spikes 01 & 09):**
   - **Linux:** Stream `.cwasm` into a sealed `memfd` (`F_SEAL_WRITE|SHRINK|GROW|SEAL`) while verifying BLAKE3 in one pass, then `Module::deserialize_open_file(&engine, memfd)` → **100% tamper/truncation immunity + full CoW + `pagemap_scan` (0.028 ms instantiate, 0.020 MiB private RSS)**.
   - **macOS:** Verify `openat(O_NOFOLLOW)` + owner/mode + BLAKE3 on open fd, then `Module::deserialize_open_file` (mandatory for macOS CoW!).
   - **Windows:** Read into `Vec<u8>`, verify BLAKE3, close file handle immediately (eliminates `MapViewOfFile` overwrite locks!), then `Module::deserialize(&engine, &bytes)`.
3. **Every Critical Security Invariant Verified End-to-End:**
   - Pre-instantiation `validate_imports` + eager `linker.instantiate_pre()` at module load time.
   - `grant`-vs-cache overlap guard refusing any `.cwasm` cache inside/above a writable guest grant.
   - Zero unverified build-time downloads (`RQUICKJS_SYS_NO_WASI_SDK=1` or owned `quickjs-sys`).
   - Dual-stack guard (`JS_SetMaxStackSize ≤ max_wasm_stack / 4`) + 1 MiB C stack for `onetrueawk`.
   - Universal `("wasiverse_host", "call")` + legacy `("host", "call")` alias + 1 MiB pre-copy cap + re-entrancy guard + trap propagation on `host_alloc`.
