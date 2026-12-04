# Review of 207 — A cached module is named for its engine

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `git diff f9bf678..b35080b` on `spec/207-a-cached-module-is-named-for-its-engine` (pull request #133), with the specification, its landing notes, the news file and the pull request's description
- **Run:** 47372798934 on `b35080b` (READ, the gather's log: `wasi_python v1: 1156/2422 pass · 0 gap · 6 blocked · 0 fail · 1260 deselected`, records of every Linux and Windows own shard, `own-runner` included; ci-status refuses only the missing review file). Run 47358634933 on `bfa85e0` (READ, the Windows `own-runner` log: 833 passed, 1 failed, the `no-unwind-info` row).
- **Re-ran:** with `WASI_PYTHON_ARTIFACTS` the main tree's set, as root on x86_64 Linux, wasmtime-py 51.0.0:
  - The four new rows on `dev`'s `_engines.py` (written over the branch's, then restored; `git status` clean after) → 3 failed, 1 passed. 5a: four turns of `{'compiled': 1, 'loaded': 0, 'written': 1}`; 5b: both rows `{'compiled': 0, 'loaded': 1, 'written': 0}`; 5c passed (EXECUTED).
  - `tests/unit/test_runner_module_caches.py` and `test_runner_module_cache_read.py`, `-n 2` → 94 passed, 9 skipped, exit 0 (EXECUTED).
  - `tests/lint` → 14 passed; `tests/checks/test_rules.py -m "not slow" -n 2` → 151 passed, 4 skipped, `test_the_news_files_have_their_shape` among them; `ruff check src tests` and `ruff format --check` clean; `mypy --strict src` → no issues in 32 files (EXECUTED). `ruff check` at the root finds one E501 in `recipes/setuptools_scm_stand_in/`, unchanged since `dev`.
  - Two probes of wasmtime-py 51 (EXECUTED, scratch scripts): a `Config` wasmtime refuses (SIMD off, relaxed SIMD on) gives an `Engine` whose `ptr()` is null, and its deallocator segfaults; and a module serialized under `cranelift_opt_level` "none" or "speed_and_size", `cranelift_nan_canonicalization`, `native_unwind_info` off or `cranelift_debug_verifier` loads under a default engine.
- **Box:** 25 minutes (parallel-safe); overran by about 10 on the Windows probes.

Labels: EXECUTED, I ran it or read the run's log; READ, I read the file or page cited; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. The name is `{digest[:32]}-wasmtime{version}-{flavor}-{tag}.cwasm`, the tag the first 16 hex digits of the SHA-256 of `_EMPTY_MODULE` serialized by the engine — met (READ, `_engines.py:234-251`; 5a's regex holds the shape, EXECUTED).
2. 5a and 5b fail on `dev`'s code as stated and pass on the branch; 5c passes on both — met (EXECUTED, above; it matches `build/207-seen-failing.txt`).
3. 5d passes on three systems in the branch's run — met for Linux and Windows (READ, the gather: every own shard green). The pull request's run has no macOS leg; macOS is the post-merge run's. Finding 4.
4. The 5e helpers call `_engines._cwasm_name` with the runner's unmetered engine, and every other row passes — met (READ, the diff; EXECUTED, 94 passed).
5. The three pages say what Decision 6 says; the news file carries the lines — met (READ). Finding 3 on one word.
6. ruff, format, mypy, rules, lint — met (EXECUTED).

### The Windows fix

- **The reason is true.** wasmtime 51's library holds the message "`native_unwind_info` cannot be disabled on Windows" (EXECUTED, `strings` on the bundled `_libwasmtime.so`; the check is compiled in for every host). wasmtime-py's `Engine` stores whatever `wasm_engine_new_with_config` returns, unchecked (READ, `wasmtime/_engine.py`), and a refused config returns null (EXECUTED, the probe on Linux). The Windows log shows exactly that: a null read at the engine's first use, `wasmtime_module_new`, and again in `wasm_engine_delete` when the engine was collected during `test_runner_package.py` (READ).
- **The skip is honest.** The row was added by this pull request and never passed on Windows, so no accepted pass is lost. It is skipped with a true reason, not to hide a fault in our code: the setting cannot exist on Windows, so no file of that kind can reach a Windows cache. The property the row holds is still held there by `no-optimisation`, which passed on Windows in both runs (READ). Asserting the refusal instead would build a null engine whose collection crashes a later test, as the first run showed, so a skip is the safer form.
- **An alternative row.** `cranelift_nan_canonicalization` is accepted on every system and is not checked at load (EXECUTED, the probe), so it would give Windows a second row of 5b. Optional: Finding 1.

## Findings, most severe first

1. **Low: 5b has one row on Windows** (`tests/unit/test_runner_module_caches.py:389-403`). Fix text, optional: add `pytest.param({"cranelift_nan_canonicalization": True}, id="nan-canonicalization")`, seen failing on `dev` first. Keep `no-unwind-info` on POSIX, since it is the setting 126 met.
2. **Low: a wasmtime `OSError` from the name is reported as a cache-folder fault** (`src/wasi_python/_engines.py:212-218`). `_cwasm_name` runs inside the `try … except OSError` that guards the folder walk. On Windows the null engine's access violation was raised first there, as an `OSError`, and turned into "not using the module cache at …" before `_compile` raised the same fault (INFERRED: the name is computed before `_compile`, and the log has two violation dumps for the one test). It needs a broken engine, which the runner never builds. Fix text: answer in writing, or compute the name after the `try`.
3. **Low: "an engine with other settings never loads it" is wider than the tag** (`docs/explanation/how-it-works.md:82`, the news file's Fixed lead). 5c holds that an engine with another wasm stack does load it, rightly. Fix text, optional: "an engine whose settings change the compiled code never loads it".
4. **Low: criterion 3 says three systems in the branch's run.** The pull request runs Linux and Windows only. Fix text: in the landing notes, "5d passed on Linux and Windows in run 47372798934; macOS is the post-merge run's".
5. **Low: the self-check and landing notes predate the green run.** The Windows box is unticked, and no landing note names run 47372798934. Fix text: tick the box with "run 47372798934, every Windows own leg green"; add the run id to the landing notes.

## Constitution checks

- §4.6: a `.cwasm` stays outside the artifact set; the set is unchanged (READ, the gather reuses it). Holds.
- §4.9: no check measures time. Holds.
- §4.1, §4.2: no patch, no new input. Holds.
- Structure (4a): one module-level constant, `_EMPTY_MODULE`, immutable bytes. `_cwasm_name` is 14 lines, `_module_miss` 37 (EXECUTED, an `ast` walk); `_engines.py` 405 lines. `Module` and `serialize` are public; `ffi.version()` goes through the seam as before. No platform branch in `src/`; the `POSIX` skip is in a test file, which already branches on it. No seam: the rows pass an engine through `_module_miss`'s parameter. Not structural holds. 4b: nothing under `.github/` or `release/` changes.
- Code speaks for itself: no specification, review or `context/` path in the code, tests or docs (READ; `tests/lint` EXECUTED).
- Judge: no verdict-bearing file changes. The claim block's `units = 4` counts the four new rows, one skipped on Windows, and its comment says the helpers move no verdict. That is honest.
- §7: nothing tripped.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Finding 1 —
2. Finding 2 —
3. Finding 3 —
4. Finding 4 —
5. Finding 5 —

## Verdict

Lands: the name follows the engine as the specification says, the new rows were seen failing on `dev`'s code and pass on every Linux and Windows leg, and the Windows skip has a true reason that I confirmed in wasmtime's own library; the five findings are Lows.
