# 207: A cached module is named for its engine

- **Status:** built 2026-12-04, its pull request's run green (run 47372798934) and its review signed "Lands" (`../reviews/207-a-cached-module-is-named-for-its-engine-pr-2026-12-04.md`). Drafted 2026-12-04; asked for by the owner on 2026-12-04, as one of 0.1.7's four runtime items ("the module cache's file name carries the engine's features"; `../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages"), reserved from 202's GC probe (`../roadmap.md`, "Moved to 0.1.7"). **No pre-build review is required** (constitution §5.6): it changes no import or export of the guest, nothing in the artifact set (a `.cwasm` is never published, §4.6) and nothing in the build recipe, and it is not structural (Decision 7). The pull request's reviewer reads `_engines.py` with this specification.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **parallel-safe**, **not structural** (Decision 7), runner code. The files are in Design. No verdict-bearing judge file changes. An embedder sees two changes, both outside the public promise, which leaves the `.cwasm` cache's location and format out (READ, `docs/reference/support-and-versioning.md`, "What is not promised"): the first call of each binary after upgrading compiles once more, and the files 0.1.6 wrote stay unread in the cache folder.
- **Depends on:** landed and unchanged: 113 (every module cache is guarded: the folder and file rules, and the name), 135 (the `.cwasm` is read through the descriptor it was checked by), 202 (the GC proposal off, whose probe found this). On nothing in flight. It shares `_engines.py` with the 0.1.7 item that refuses a wasmtime-py outside the pin, which changes `_wasmtime` and not `_module_miss` (INFERRED from its roadmap line): whichever lands second rebases.
- **Research it stands on:** `../research/2026-11-22-the-gc-proposal-off-under-wasmtime-51.md` (the finding: a GC-off engine refuses a GC-on `.cwasm` and recompiles silently, about 26 s per binary, and the reverse loads) and 202's Decision 6; `126-native-unwind-information-is-left-out.md` (retired, not for build), whose Decision 2 met the same catch for one setting; and the drafting session's own probes, in a scratch folder on `764186d`, whose `src/` is `dev`'s at `f9bf678` (EXECUTED, `git diff --stat dev..HEAD -- src/` empty), on x86_64 Linux with wasmtime-py 51.0.0.

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

The runner keeps each compiled module in a file named `{digest[:32]}-wasmtime{version}-{flavor}.cwasm`, where `flavor` is `fuel` or `plain` (READ, `_engines.py:218`). The name says which binary, which wasmtime and whether fuel is metered. It does not say how the engine was configured.

When a cached file does not match the engine, the runner relies on wasmtime to refuse it. `_load` treats a refused file as stale: it compiles again and replaces the file, with no warning (READ, `_engines.py:286-289`). Two things go wrong with that.

**First, two engines that refuse each other's files take turns replacing them.** Two runners whose engines differ in a setting wasmtime checks, such as two releases with different settings sharing one cache, each recompile on their first call in every process, about 26 s per binary (READ, the GC probe's memo). EXECUTED on `dev`'s code with a tiny module through `_module_miss`, a runner engine and one with `epoch_interruption` off taking four turns on one cache: compiled 4, loaded 0, written 4, one file, no warning.

**Second, wasmtime does not check every setting.** A file compiled under a setting wasmtime leaves out of its check loads silently, and the runner then runs code compiled the other way. EXECUTED the same way: a module cached by an engine with `cranelift_opt_level="none"`, or with `native_unwind_info` off, is loaded by the runner's engine (loaded 1, compiled 0 for the runner's turn). 126 met this for the unwind setting: the old file loads and keeps its cost. So a future change to the runner's engine of that kind would not reach any user with a warm cache until the wasmtime version moved.

A change of settings must compile once whatever the name: the code differs. What this specification fixes is that the name, not wasmtime's partial check, decides which file is whose.

## Decisions

### 1. The name carries a tag of the engine

The file name becomes `{digest[:32]}-wasmtime{version}-{flavor}-{tag}.cwasm`. `tag` is the first 16 hexadecimal digits of the SHA-256 of an empty module's serialization, compiled by the engine the module is for: the eight bytes `\0asm\x01\0\0\0`, through `wt.Module(engine, …).serialize()`.

- **Why it works.** wasmtime writes the engine's target, compiler flags, tunables and WebAssembly features into every module it serializes. An empty module carries no code, so its bytes are a fingerprint of the engine. EXECUTED: on the runner's own engines the tag is `94b662033b068584` (plain) and `83232ee9b1063733` (fuel), the same in two processes. Each of these changes it: fuel, GC on, epoch interruption off, `native_unwind_info` off, `cranelift_opt_level="none"`, SIMD off, NaN canonicalization, `debug_info`, `wasm_threads`, `wasm_tail_call` or `wasm_exceptions` off, `memory_may_move`, `memory_guard_size`, `memory_reservation`. These leave it as it is: `parallel_compilation` off, and half the runner's wasm stack (both runtime settings, which no compiled code depends on).
- **Why it is derived from the engine, not written down.** The tag cannot be forgotten when a setting changes, as a hand-kept token can. It names the engine `_module_miss` is given, so a name and its engine never disagree. It also differs where the host's CPU features differ, which wasmtime also records (INFERRED: the engine's ISA flags are among what it serializes; not measured on a second CPU).
- **It costs about a millisecond, once per miss.** EXECUTED: 0.78 ms the first time in a process, 0.045 ms after. A miss happens once per binary and engine kind in a process, so the tag is computed there and not kept. Nothing is added to the process object.
- **The readable parts stay.** `version` and `flavor` tell a reader which files an old wasmtime or the metered engine wrote. The tag adds nothing a reader can read, and needs to add nothing.

### 2. Rejected

- **A token per setting** (`-no-unwind`, 126's Decision 2). It reads well, but a builder who changes a setting must remember to change the token, which is today's gap in another form. It also says nothing of the CPU.
- **The runner's settings as one record, hashed.** wasmtime-py's `Config` cannot be read back (READ: each property is a setter only, `wasmtime/_config.py`), so the record would be a second copy beside the engine. It misses the CPU and wasmtime's own defaults.
- **wasmtime's own compatibility hash.** wasmtime-py 51's library exports no such function (EXECUTED: `nm -D` on `_libwasmtime.so` lists one symbol with "compat" in its name, `wasmtime_config_asan_compatible_code_set`). Reaching one would be private API, and the seam has none.

### 3. Old files stay

Nothing in the runner removes a `.cwasm` under another name, and a wasmtime version move already leaves its old files behind. This specification adds no sweep, as 126's Decision 2 reasoned: a sweep is its own change, in a folder the runner may share with other releases of itself, which a sweep would make recompile. The cost is the files 0.1.6 wrote, about 99 to 143 MB each (READ, `../research/2026-10-18-a-rust-runner-spike-against-the-judge.md`; up to four per wasmtime version). The documents say they may be deleted.

### 4. What stays as it is

The folder and file rules of 113, 135 and 141, the warning when a cache cannot be used, and `_load`'s silent replacement of a file wasmtime refuses. With the tag, a refused file at the runner's own name means a damaged or foreign file, which the runner already replaces. The tag is not a secret and not a guard: anyone with the same wasmtime-py on the host can compute the name, as anyone can compute it today. That a guest never reaches any cache folder stays the guard (113).

### 5. The checks first

Each is written before the code. None measures time.

- **5a. Two engines keep their own file.** `tests/unit/test_runner_module_caches.py::test_two_engines_keep_their_own_cached_module`. A tiny module, `held=None` and a fresh cache, as the file's existing rows do. The runner's unmetered engine and a second engine, the runner's settings with `epoch_interruption` off, take four misses in turn: other, runner, other, runner. Expected: compiled 2, written 2, loaded 2, two files, both named `{digest[:32]}-wasmtime{version}-plain-` and a tag. **Seen failing first** on `dev`'s code: compiled 4, loaded 0, one file (EXECUTED by the drafting probe on the same sequence).
- **5b. A file from other settings is not loaded.** `tests/unit/test_runner_module_caches.py::test_a_module_cached_under_other_settings_is_not_loaded`, two rows: the second engine sets `cranelift_opt_level="none"`, or `native_unwind_info` off. It caches first; then the runner's engine misses. Expected: the runner's turn compiles 1, loads 0, writes 1, and the other file's bytes are unchanged. **Seen failing first** on `dev`'s code: loaded 1, compiled 0 (EXECUTED by the drafting probe).
- **5c. A runtime setting keeps the name.** In the same file: an engine like the runner's with half its wasm stack gets the runner's name. Not expected to fail first. It holds that the tag follows compiled code and nothing else.
- **5d. Stable across processes, on three systems.** `tests/checks/test_v1_4_embedding.py::test_runner_caches_the_compiled_module` already asserts that a second process loads what the first wrote, with one file in the cache. If the tag differed between processes on a system, it goes red there. Unchanged.
- **5e. The helpers that spell the name.** `tests/unit/test_runner_module_caches.py` (`_snapshot_name`, `_name`) and `tests/unit/test_runner_module_cache_read.py` (`_name`) build the old name by hand. Each calls the runner's own name function instead, with the runner's engine. This changes no verdict: each row plants or finds a file at the name the runner uses, as before.

The second engine in 5a to 5c is built in the test file from the runner's settings, written once in a helper there. It is the judge's fourth copy of the runner's configuration. The 0.1.7 item for L15 (one harness helper that builds the `Config` as the runner does) replaces it if it lands first (INFERRED from the roadmap line).

### 6. What the documents say

- `docs/explanation/how-it-works.md:82`: a `.cwasm` is tied to one wasmtime version, the runner's engine settings and one CPU.
- `docs/get-started/install.md:56`: after an upgrade the first call of each binary may compile again; `.cwasm` files under names the runner no longer uses are never read again and may be deleted.
- `docs/reference/artifacts.md:68`: the same sentence as `install.md`.
- The new function's docstring gives the reason in words: wasmtime checks only some of what it records, and a name that carries the engine lets two engines share a folder.

### 7. Not structural

One function of about 12 lines and one changed line in `_engines.py` (388 lines, EXECUTED `wc -l`; `_module_miss` 40 lines, EXECUTED by an `ast` walk). It adds no module-level mutable or lock, no process field, no private API (`Module` and `serialize` are public), no platform branch and no test seam: the rows pass their engine through `_module_miss`'s existing parameter and patch nothing. No module or function nears a ceiling.

## Design

- `src/wasi_python/_engines.py`: a function that names a `.cwasm` for a binary's digest, an engine and its flavor (Decision 1), with its reason in its docstring; `_module_miss` calls it in place of the f-string at `:218`, only when a cache folder is in use.
- `tests/unit/test_runner_module_caches.py`: 5a, 5b, 5c and the helpers of 5e. `tests/unit/test_runner_module_cache_read.py`: its `_name`.
- `docs/`: Decision 6.
- `context/changes/207-a-cached-module-is-named-for-its-engine.md`: the news file, with the lines below and a claim block of `units` alone. No release-tier row moves, so no release-claims file.

### The CHANGELOG lines

Under **Fixed**:

- **A compiled module is never loaded under other engine settings.** The module cache's file names now carry a tag of the engine that compiled them. Two runners with different settings sharing a cache keep a file each, instead of replacing each other's, and a setting wasmtime does not check can no longer load code compiled the other way. [How it works](https://claygendron.github.io/wasi-python/explanation/how-it-works/)

Under **Upgrading**:

- **The first call after upgrading compiles again.** The cache's new names do not match the files 0.1.6 wrote, so each binary compiles once more, and later calls load it. The old `.cwasm` files are not read again; you may delete them. [Install](https://claygendron.github.io/wasi-python/get-started/install/)

## Intent

Whatever changes in the runner's engine, a cached module is loaded only by an engine that would have compiled it the same way. Two engines that share a cache keep a file each. A change of settings costs one compile, as now, and never a silent reuse.

## Scope

In: the name and its tag; the checks of Decision 5; the documents of Decision 6; the news file. Out: a sweep of old files (Decision 3); a warning when wasmtime refuses a file (Decision 4); the cache's folder rules; L15's harness helper; any change to the engine's settings.

## Acceptance criteria

1. A `.cwasm` the runner writes is named `{digest[:32]}-wasmtime{version}-{flavor}-{tag}.cwasm`, with `tag` from the engine as Decision 1 says.
2. 5a and 5b fail on `dev`'s code as stated and pass on the branch; 5c passes on both. The landing notes name the failing output.
3. 5d passes on three systems in the branch's run.
4. The helpers of 5e use the runner's name function, and every other row of the two cache files passes unchanged.
5. The three pages of Decision 6 say what it says; the news file carries the lines above.
6. `ruff check`, `ruff format --check`, `mypy --strict`, the rules checks and `uv run pytest tests/lint` are green.

## Landing notes

- **Built** on `spec/207-a-cached-module-is-named-for-its-engine` by a builder sub-agent of session_01ThzDESWo7u8nC7qrVzAFZb (Claude Opus 5.5). `_engines._cwasm_name(wt, engine, metered, digest)` spells the name with the tag of Decision 1 (`_EMPTY_MODULE`, an immutable bytes constant); `_module_miss` calls it only when a cache folder is in use. EXECUTED: tags `94b662033b068584` (plain) and `83232ee9b1063733` (fuel) in two processes, as Decision 1 measured.
- **Seen failing first** (EXECUTED, `build/207-seen-failing.txt` in the worktree, on `src/` as at `f9bf678`, before `_engines.py` changed): 5a, every one of the four turns compiled 1, loaded 0, written 1 (compiled 4, loaded 0); 5b, both rows `{'compiled': 0, 'loaded': 1, 'written': 0}` on the runner's turn; 5c passed. All four pass on the branch.
- **5c's form.** It is a miss by the half-stack engine and then one by the runner's, the runner's loading the file (compiled 0, loaded 1, one file), not a comparison of names, so it runs and passes on `dev`'s code too, as Decision 5 expects. The second engine is `_like_the_runners` in the test file (Decision 5's helper); `_miss` takes an engine.
- **5e.** `_snapshot_name` and both `_name` helpers call `_engines._cwasm_name` with the runner's unmetered engine; the read file's unused `ffi` import went with it.
- **Deviation: the Fixed line is 60 words, not 62.** `test_the_news_files_have_their_shape` refuses past sixty; "now" and "can" were dropped ("file names carry a tag", "no longer loads code compiled the other way"). The meaning is unchanged.
- **Results** (EXECUTED, x86_64 Linux, root, `WASI_PYTHON_ARTIFACTS` the main tree's set): the two cache files and `test_runner_sets.py` 108 passed, 9 skipped (platform rows); 5d `test_runner_caches_the_compiled_module` passed; `tests/checks/test_rules.py -m "not slow"` 151 passed; `tests/lint` 14 passed; ruff check and format, `mypy` clean; `tests/unit -m "not slow"` 15 failed, 3733 passed, the 15 being the root-only rows that fail on `dev` too (`test_build_progress.py`'s 14, `test_runner_grants.py::test_the_walk_judges_links`).
- **The pull request's first run** (READ, run 47358634933 on `bfa85e0`): every leg green but Windows' `own-runner`, where 5b's `no-unwind-info` row ended in `OSError: access violation reading 0x0000000000000000` inside `wasmtime_module_new`: the engine it compiled with was a null pointer, since wasmtime makes no engine without native unwind information on Windows (INFERRED from the null read at the engine's first use, and the same read in the engine's deallocator). No such engine can write into a cache there, so the row is marked to skip on Windows with that reason, and `no-optimisation` still holds 5b on every system. Fixed in one commit.
- **The pull request's run on the fix** (READ, run 47372798934 on `b35080b`): every Linux and Windows own-shard leg green, 5b's `no-optimisation` row among them on Windows; the gather `1156/2422 pass · 0 fail`, nothing under `GROWTH`; `ci-status`'s only refusal was the review file. 5d ran on Linux and Windows there; a pull request runs no macOS leg, so criterion 3's third system is the post-merge run's.
- **Precheck** (`uv run python release/precheck.py`, EXECUTED): ruff, mypy, rules, rules budget and lint ok; "The unit tests that need no artifact set" FAILED with those same 15 root-only rows, which fail the same way on `dev`; the plan waits on the review file, as a branch before review does.
