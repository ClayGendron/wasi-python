# wasmtime 51.0.1's advisories, and what they mean for 0.1.7 and 0.1.8

- **Date:** 2026-12-05
- **Author:** an agent (Claude), https://claude.ai/code/session_01BD1pVGUwyKeSNBzjCUMqCy
- **For:** release 0.1.7 (its release pull request is open) and the 0.1.8 that follows it.
- **Owner's decision (2026-12-05, asked with AskUserQuestion):** 0.1.7 ships on wasmtime 51.0.0 as prepared. A 0.1.8 moves the runner's floor and the build's command line to 51.0.1 as soon as wasmtime-py 51.0.1 is on PyPI. This memo is the triage the decision asked for.

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The short version

wasmtime 51.0.1 came out on 2026-12-04 with seventeen security fixes. None of them reaches the runner in a way an attacker can steer, as far as reading the fixes and our code can tell. Two reach it in a weaker form: fuel can under-count a bounded amount of work, and `memory.copy` and `memory.fill` lack a Spectre guard on their length. Neither can be fixed from our side on wasmtime-py 51.0.0. Users get the fixes only when wasmtime-py 51.0.1 reaches PyPI, and that has not happened. So 0.1.7 ships as prepared, and 0.1.8 moves the pin.

## 1. What is out

- wasmtime 51.0.1 was released on 2026-12-04 (READ: `RELEASES.md` at tag `v51.0.1`, raw.githubusercontent.com). Its notes list seventeen advisories, each with a GHSA link.
- The command-line release assets exist, for example `wasmtime-v51.0.1-x86_64-linux.tar.xz` (EXECUTED: HTTP 200 from the releases download URL). The crate exists on crates.io (EXECUTED: HTTP 200).
- **wasmtime-py 51.0.1 does not exist.** PyPI's newest is 51.0.0 (EXECUTED: PyPI's JSON, 2026-12-05). wasmtime-py's `main` still sets `WASMTIME_VERSION = "v51.0.0"` in `ci/download-wasmtime.py`, and it has no `51.0.1` tag (EXECUTED: raw.githubusercontent.com, 404 on the tag).
- The advisory records themselves could not be read from this session. api.github.com and api.osv.dev answered 403 through the session's proxy, and the GitHub advisory database has no reviewed copy yet (EXECUTED). So severities are not given here. The reach below rests on the fixes' source instead: the release's `wasmtime-v51.0.0-src.tar.gz` and `wasmtime-v51.0.1-src.tar.gz`, diffed outside tests, fuzzing and Cargo files (EXECUTED: about 2,500 lines of diff across 47 files).

## 2. What the runner uses (READ)

- One engine per metering choice: `consume_fuel` set when metered, `epoch_interruption` on, `wasm_gc` off, an 8 MiB async stack and `max_wasm_stack`. Cranelift runs at its default optimisation level, which is `speed`. (`src/wasi_python/_engines.py`, the `wt.Config()` block.)
- The guest is one core module, our own CPython build. It imports `wasi_snapshot_preview1` and the one door `host::call`. No component, no `wasi-http`, no call hook, no resource limiter.
- Host functions are the preview1 shadows and the door (`src/wasi_python/_call.py`, the linker). A shadowed call is forwarded to wasmtime's own WASI through a small trampoline, by `wasmtime_func_call` on the caller's context (`src/wasi_python/_fs_table.py`, `forward`). That is a nested wasm entry from inside a host function, on the same thread.
- Work handed to the call's home thread (`_Home.call`) is embedder code: a mount provider's method, or the door's answer. It never touches the guest's store (READ: the one caller, `_Files._home`, and `_call.py`'s door). So no host function re-enters wasm on another thread or stack.

## 3. The advisories, and which reach the runner

The fix named in the last column is what the diff shows changed. Reach is INFERRED from §2 unless it says otherwise.

| Advisory | What it is | Reaches the runner? |
|---|---|---|
| GHSA-pv4f-cfmc-gph7 | Cranelift's loop-invariant code motion (LICM) can hoist work out of a branch that never runs, so execution can grow faster than fuel. The fix adds a Cranelift `enable_licm` setting and turns it off whenever `consume_fuel` is set (`crates/cranelift/src/builder.rs`). | **Yes, bounded.** Our metered engine sets `consume_fuel` and compiles at `speed`, so LICM runs on 51.0.0. But the code is our fixed CPython build, not a module the attacker writes. Python code chooses only the interpreter's inputs, so the unmetered work per loop entry is a fixed amount set by CPython's own loops. Fuel under-counts by a bounded factor. The advisory's superlinear case needs a crafted module. The deadline (`deadline_s`) is an epoch check and is not affected. |
| GHSA-2w65-gj86-pqc2 | `memory.copy` and `memory.fill` had no Spectre guard on their length. A mispredicted bounds check could run the operation speculatively over an arbitrary range. The fix forces the length to zero under the same out-of-bounds condition (`crates/cranelift/src/func_environ.rs`, `spectre_guard_len`). | **Yes, in principle.** wasi-sdk 34's clang enables bulk memory by default, so CPython's `memcpy` and `memset` very likely lower to these instructions. Not checked against `python.wasm` in this session: the artifact set is not on this machine. A Spectre read needs a gadget the attacker can steer and a timing channel. Steering one through the interpreter is far harder than through a hand-written module. No known exploit. |
| GHSA-wpp4-fx5c-2pjv | Cranelift jump offsets could overflow at the extreme ends of their ranges (`machinst/buffer.rs` and each ISA's `inst/mod.rs`). | **Not by an attacker.** It needs a function large enough to reach those ranges. Our module is fixed at build time, the guest cannot add code, and the judge's suites run green on it, so no such miscompile shows. |
| GHSA-grwg-pjfq-cww7 | Cranelift spill-slot offsets wrap for very large function frames (`machinst/abi.rs`). | **Not by an attacker**, for the same reason. A frame large enough would be in our own build, and fixed. |
| GHSA-6f38-8qp3-g7gf | A stale stack limit when a host function re-enters wasm on another thread or stack. The fix keeps the previous limit only when the new one is not above it (`runtime/func.rs`). | **No.** Our nested entry, the trampoline, runs on the guest's own thread and stack. The home thread never enters wasm (§2). A session's store is entered from pool threads one top-level call at a time, and the limit is reset between top-level calls. |
| GHSA-3w86-2w25-m799 | A call hook's error during `table.grow` leaves a null in a non-nullable table. | No. The runner installs no call hook, and our module declares no non-nullable table. |
| GHSA-5465-gf7f-ghgp | Invalid roots from struct and array downcasts on `OwnedRooted` and `ManuallyRooted`. | No. The GC proposal is off (`wasm_gc = False`), and host functions take and return numbers only. |
| GHSA-6gh3-x826-qmwh, GHSA-ww46-ggg6-p7m4, GHSA-m52w-cccm-qw7c, GHSA-52vg-7v39-w5jm, GHSA-68w3-gjjh-vrrc, GHSA-fc7q-w4mv-833p | Component-model faults: resources in self-instantiation, `resource.drop`, internal core modules, async import stubs, host destructors, and hostcall fuel for zero-sized lists. | No. The runner runs a core module and no component. |
| GHSA-w2v8-7333-jx5p, GHSA-gwgc-gc57-mv5f, GHSA-jhrw-5vg6-wjrr, GHSA-hp5q-cm98-8mcj | `wasi-http` faults, in preview 2 and preview 3. | No. The runner links no `wasi-http`. |

## 4. What can be done before wasmtime-py 51.0.1

- **Nothing in the runner fixes either partial reach on 51.0.0.** The `enable_licm` setting does not exist in 51.0.0's Cranelift, so the runner cannot turn LICM off by name (READ: the setting is added by the diff). Setting Cranelift's optimisation level to `none` on the metered engine would avoid LICM. It would also slow every metered call and change every cached module's key. That is not worth it for a bounded under-count (INFERRED). The Spectre guard is code generation only, so no setting adds it.
- **Building our own wasmtime-py is still wrong**, for the reason the wasmtime 49 memo gives (`2026-10-18-wasmtime-49-advisories.md`): the wheel would depend on a wasmtime that is not on PyPI, and `pip install wasi-python` would break. The owner declined it on 2026-12-05.
- **Moving only the build's command line to 51.0.1 changes nothing for users.** It makes the snapshot from a read-only folder and runs no guest (`SECURITY.md`). The owner chose to move it with the runner in 0.1.8.

## 5. What 0.1.8 does

INFERRED, for the specification that carries it, once wasmtime-py 51.0.1 is on PyPI:

1. Confirm the wheel's bundled library says `51.0.1`, as spec 202 did for 51.0.0.
2. Raise the floor in `pyproject.toml` and `_wasmtime_pin.PIN` to 51.0.1, so the warning names a 51.0.0 install too. This is a change inside one major version, so the private-API check in `_wasmtime_ffi.py` should need no new names; the builder runs its import check to see.
3. Move the build's command line to 51.0.1: `downloads/SHA256SUMS`, `scripts/00_download.sh` and `scripts/line.conf`, three tarballs. Each hash is taken from the downloaded file, never from a page.
4. Expect fuel counts to move. With LICM off under fuel, the metered engine's code changes, so `fuel_used` changes and the cache key changes. The news file claims the growth.
5. Add the two partial-reach advisories to `SECURITY.md`'s list, and one line naming the rest as not reaching the runner, as the 0.1.6 entry did.

Until then, the deadline is the bound to rely on. Fuel still bounds work, only less exactly than it says.

One line: seventeen wasmtime fixes, none reachable by an attacker through our fixed interpreter, two weakly reachable; 0.1.7 ships, and 0.1.8 moves the pin when wasmtime-py 51.0.1 is published.
