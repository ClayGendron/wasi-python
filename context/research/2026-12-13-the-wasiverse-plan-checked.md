# The wasiverse plan, checked

- **Status:** research, 2026-12-13. An independent check of two memos at the owner's request ("Can you validate the design of wasiverse?"). It commits the project to nothing. The plan that follows from it and from the owner's rulings is [2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md](2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md).
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), session https://claude.ai/code/session_01BD1pVG7dKqZCQVBL77StTW, with one sub-agent that read the `vfs` and `wasi-perl` citations. It wrote neither memo it checks.
- **The question:** do the claims of [the architecture plan](2026-12-11-wasiverse-architecture-plan.md) and [its validation report](2026-12-11-wasiverse-ten-spike-validation.md) hold against the sources they cite, and do their cheapest load-bearing experiments reproduce?
- **Evidence:** the folder of the same name beside this memo. `step-machine/` is a prototype with its `Cargo.lock` and output. `crate-counts.txt` holds the dependency counts and their command.
- **Sources read:** this repository at `dev` `a85314e`; `ClayGendron/vfs` at `dev` `63e83d8` (2026-12-12); `ClayGendron/wasi-perl` at `main` `c6bece2` (tag `v0.1.0`); the `wasmtime` and `wasmtime-wasi` 51.0.1 crates as crates.io serves them.
- **Machine:** Linux x86_64, 4 vCPU, 15 GiB, one cloud container, rustc 1.97.0. Compare its timings with nothing outside this memo.

Labels: **EXECUTED** is run here, with its file in the evidence folder. **READ** is taken from a named file. **INFERRED** is the researcher's reasoning.

## The short version

1. **The engine design holds.** The fiber step machine, the choice to own the WASI layer, and the single wasmtime in an embedder all reproduce or read true (sections 1 and 2).
2. **The evidence behind the report is not in the repository.** It cites `scratch/spike-01` to `-10` and three `scratch/review-*` folders. The branch adds only the two memos, and the owner confirmed on 2026-12-13 that the folders are gone. Every number this memo did not re-run is a claim of the report, not a finding (section 4).
3. **Several claims about `vfs` are wrong in ways that change scope** (section 3).
4. **The plan leaves out what today's runner and judge do,** and the cost of the first compile (section 5).

## 1. What was re-run

| The report's claim | Here | Label |
|---|---|---|
| Trimmed `wasmtime` 51 is 88 crates, 89 with `async`; the one addition is `wasmtime-internal-fiber`; no tokio | 87 and 88, the same single addition, no tokio, mio or futures. The report likely counts its own root crate. | EXECUTED, `crate-counts.txt` |
| `wasmtime-wasi` with only `p1` is 164 crates and brings tokio, the component model and 10 `icu` crates | 163 crates, tokio 1.54.2, `wiggle`, `wit-component`, 7 `icu_*` crates. Its `p1` feature turns on `p2`, which turns on `wasmtime/component-model`. | EXECUTED, `crate-counts.txt` |
| A step machine with no `unsafe`: a `Store` moved into a boxed future, polled with `Waker::noop()` | Compiles under `#![forbid(unsafe_code)]`. 100 host calls, each through 60 wasm frames, give 5050. | EXECUTED, `step-machine/output.txt` case 1 |
| A nested `host_alloc.call_async` needs two fiber stacks per guest | With `total_stacks(1)` it fails with "maximum concurrent limit of 1 for fibers reached"; with 2 it passes. | EXECUTED, cases 2, 3, 3b |
| Fuel slices yield, and fuel runs out exactly | Fuel 50,000 with a 10,000 slice: 4 yields, then "all fuel consumed". | EXECUTED, case 4 |
| A trap after host calls, and an epoch interrupt, end the machine cleanly | Both do. | EXECUTED, cases 5, 6 |
| Dropping a suspended machine frees its pool slot | 500 drops on a one-slot pool, then a run; resident memory 13,132 KiB before and after. | EXECUTED, case 7 |
| The machine is `Send` and steps on 41 threads | 41 threads, the right sum. | EXECUTED, case 8 |
| 0.35 to 0.36 µs a step | 1.11 µs a step here, through 60 frames each way. Another machine; the same order. | EXECUTED, case 9 |

## 2. What was read

- **The wasmtime API the plan names exists in 51.0.1** (READ, `wasmtime-51.0.1/src/config.rs`, `runtime/store.rs`, `runtime/module.rs`): `macos_use_mach_ports`, `async_stack_zeroing`, `async_stack_keep_resident`, `total_stacks`, `total_gc_heaps`, `pagemap_scan`, `memory_guaranteed_dense_image_size`, `fuel_async_yield_interval`, `Module::deserialize_open_file`.
- **`Module::deserialize_open_file` is an `unsafe fn`** (READ, `runtime/module.rs:503`). The step machine can be free of `unsafe`. A core that loads compiled modules cannot.
- **Two engines that disagree on Mach ports assert** (READ, `runtime/vm/sys/unix/traphandlers.rs:38-41`).
- **Two copies of wasmtime in one process is a narrower hazard than the report says** (READ, `runtime/vm/sys/unix/signals.rs`). Each copy saves the handler it replaces and forwards faults that are not its own, so the copies chain. The risks are a first initialisation on two threads at once, and unloading out of order, which aborts the process (`signals.rs:95-125`). Linking the core into an embedder removes the second copy there. It does not remove it from a process that loads two separate packages that each carry the engine.
- **On Windows wasmtime maps a module file copy-on-write** (READ, `runtime/vm/sys/windows/mmap.rs:23,91-114`).
- **A compiled module is matched to a host by architecture and operating system only** (READ, `engine/serialization.rs:213-233`), then by compiler flags.
- **This repository** (READ): the door is `host::call(ptr, len, out_ptr_ptr, out_len_ptr)` (`src/wasi_python/_call.py:1011,1298`), a raw request is capped at 1 MiB (`_call.py:61`), the snapshot fixes the hash seed and each run reseeds (`recipes/reactor_main.c:596-605,722`), and specification 113 declines a digest record beside the cache (its line 106). All match the plan.
- **The cited CI run exists** (READ, GitHub's API): 48862570621, `set-cache` on `dev`, green, 2026-12-11 19:51 to 20:09 UTC.

## 3. The claims about `vfs` and `wasi-perl`

READ by the sub-agent, with file and line; the researcher did not re-open each file.

| The plan says | The files say |
|---|---|
| Story T6 (arbitrary `.wasm`) is in `vfs` 0.1.0 | Its gate is 0.2 (`context/standards/roadmap.md:846`). Moving it is an open owner choice there. |
| "Ruling 73 (`jq`, `awk`, `perl`)" | Ruling 73 makes wasiverse a core dependency in place of wasi-python and wasi-perl. It names no program; which come from wasiverse is "not ruled". |
| Python and JS are mandatory guests | Each sits behind its own optional extra (`roadmap.md:772,843`). |
| `bun` is a guest name | The JS guest is QuickJS-NG as `qjs` and `node` (`roadmap.md:839`). `bun` is not in the guest plans. |
| `vfs-core` drops its own wasmtime dependency | An open choice in `vfs` (`data/inventory.json:1815`). |
| A path-only write "breaks `O_CREAT\|O_EXCL`" | The cited decision keeps exclusive create through `if_absent=True`. What it gives up is tail append and writes through two descriptors. "10×" is in neither cited specification. |
| The step loop "mirrors" `vfs`'s shell host | `vfs`'s shell returns a batch of requests from an export call, with no fiber, no pooling and no `async` feature (`crates/vfs-core/src/shell_binding.rs`). The fiber machine is a different mechanism. |
| The 18-operation file trait maps one to one onto `vfs` | `vfs` has no positional write, no truncate, and no symlink, link or set-times verb (`src/vfs/storage/protocol.py`). |
| Three `vfs` specifications decide these things | All three say of themselves that they are drafts, not reviewed and not built. |
| `vfs` links wasmtime 51.0.0; `shell_binding.rs:409` | 51.0.1; line 435. |
| wasi-perl is Artistic-1.0-Perl | `Apache-2.0 AND (Artistic-1.0-Perl OR GPL-1.0-or-later)` (`pyproject.toml:8`). "Zero GPL" rests on choosing the Artistic side. |

One slip is in this repository: pull request #149 is the 0.1.8 release merged into `main`, not a change merged into `dev` (READ, GitHub's API).

## 4. What could not be checked

No artifact and no spike code was at hand, so these stay claims of the report: every guest's size and fuel, the count of WASI imports per guest, the 299 MiB cache benchmark, the wheel and addon sizes, the door's timings, and the CI budgets. The plan's 2,300 lines for its own WASI layer is INFERRED there. For scale (READ, `wc -l`): `wasmtime-wasi`'s `p1.rs` is 2,718 lines above 2,451 lines of file-system code, and this repository's mount layer is 2,506 lines of Python for 29 of the 46 calls.

## 5. What the plan leaves out

- **Today's runner.** The plan does not mention sessions, prepared and checkpointed images, the tool protocol, output streaming or the judge (READ, a search of the plan for each word). [What wasiverse must carry](2026-12-13-what-wasiverse-must-carry-from-wasi-python.md) lists them.
- **The first compile.** [The 0.2.0 scope memo](2026-11-17-the-scope-of-0-2-0.md) measured 31 to 52 s and 2.3 to 2.9 GB to compile the Python module (EXECUTED there). The report lists 17 to 30 s for `jaq` and 10 to 12 s for three more. The plan's latency figures are for a module already compiled.
- **An HTTPS client.** A core with a `download` feature needs one. `ureq` with rustls adds 26 crates to the wasmtime list (EXECUTED, `crate-counts.txt`). The plan's "89 crates" counts wasmtime alone.
- **The constitution.** An example named for one embedder and features tuned for it conflict with §4.5. Nine more programs conflict with §3. Publishing nothing compiled per host is §4.6.

## Where it stopped

The check re-ran two of thirteen experiments and read the rest against their sources. It built no guest, measured no size and ran nothing on macOS or Windows.

## One line

The engine design reproduces; the plan's claims about `vfs`, its missing evidence and its silence on today's runner and the first compile are what had to change before work could start.
