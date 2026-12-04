# Review of 206 — An engine outside its pin is named

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `f9bf678..ac098f1` on `spec/206-an-engine-outside-its-pin-is-named` (pull request #136), with the specification, its landing notes, the news file and the pull request's description. Box: 25 minutes (parallel-safe, not structural).
- **Run:** 47372492560 on `ac098f1` (READ, through the orchestrator and `build/136-*.log`): every Linux and Windows judge leg green; the gather reads `wasi_python v1: 1274/2424 pass · 136 gap · 6 blocked · 0 fail`, nothing under `GROWTH`; the plan's one refusal is this missing review file.
- **Re-ran:** with `WASI_PYTHON_ARTIFACTS` naming the main tree's set, as root: `tests/unit/test_wasmtime_ffi.py`, `tests/unit/test_runner_package.py`, `test_v1_4_embedding.py::test_a_wasmtime_outside_the_pin_is_named` (both parameters) and `::test_a_wasmtime_that_cannot_load_is_named` → 30 passed, exit 0; `tests/checks/test_rules.py -m "not slow"` → 151 passed, 4 skipped; `tests/lint` → 14 passed; `ruff check` and `ruff format --check` on `src tests scripts release` → clean, 250 files; `mypy --strict src` → no issues in 33 files (all EXECUTED). Probe: a stand-in `wasmtime-51.0.0.post1.dist-info` first on `sys.path`, two `run` calls under Python's default filters → one warning printed at `_wasmtime_ffi.py:230`, both calls end at `ArtifactsMissing` (EXECUTED).

## Acceptance criteria against evidence

1. 7a to 7d pass on three systems, each seen failing first; U2 to U4 pass — met: the run's legs are green (READ); the four checks and U2 to U4 pass here (EXECUTED); the landing notes quote each failing line on `dev`'s code (READ), and each quoted failure is what the code then lacked (INFERRED: no module, `check` of one argument, no warning).
2. With the real wasmtime-py 51.0.0 the fast tier passes and no run warns — met: the run is green with `0 fail` (READ); the builder's unit run under `-W error::RuntimeWarning:wasi_python._wasmtime_ffi` and its embedding-file run failed only rows that fail the same way on `dev` as root, and neither log held the warning (READ, landing notes); 7b's last block holds `51.0.0` silent under `simplefilter("error")` (EXECUTED).
3. The pin is spelled once under `src/` — met: `grep -rn "wasmtime>=" src/` names only `_wasmtime_pin.py:16` (EXECUTED); the seam binds `PIN = _wasmtime_pin.PIN` and `_engines._wasmtime` reads it (READ); the pin rule reads the new file (READ, passes EXECUTED).
4. The documents say it; no public name, signature, default or `Raises` line moved — met: install page, support page, security model and `SECURITY.md` say it, the install page with the filter (READ); `tests/public_api.txt`, `docs/reference/python-api.md`, `tests/known_gaps.toml` and `tests/upstream/` unchanged (EXECUTED, `git diff --quiet`).
5. News file, claim block, ruff, mypy, rules and lint — met (EXECUTED above).

The code against the specification (READ unless marked):
- `check(holders, installed)` raises the `ImportError` first, now naming `installed` or "of unknown version", and warns only when every name is there; 7b holds the order for each outside version and `None` (EXECUTED).
- The warning's two texts are Decision 4's word for word, category `RuntimeWarning`, `stacklevel=1`. An empty version reads as "could not be read" in both texts, a sensible choice the landing notes record.
- `_installed_version()` turns `PackageNotFoundError` into `None`, so a missing record no longer escapes from inside the error.
- Once per process: under `simplefilter("always")`, two calls give exactly one warning (7c, EXECUTED), so "once" is the import cache's, not a flag's or the warning registry's.
- No lock held: the seam's first import is `_engines._wasmtime()`, at the top of `run`, `run_async` and `Session()`. The other lazy imports (`_call`, `_fs_table`, `_outputs`, `_platform_posix._wasmtime_base`, `_engines._engine`) run later in a call, after that import has succeeded and been cached (INFERRED from the call sites).

The tests hold what they claim (READ). 7c's children run with `-I`, so no `PYTHON*` variable or user site leaks in. The stand-in record is first on `sys.path`, so `importlib.metadata` reads it while the real wasmtime-py loads. An empty artifact folder stops each call at `ArtifactsMissing` after the engine has loaded. The second child shows that the documented filter alone silences the warning. 7d imports the leaf with `sys.modules["wasmtime"] = None`, which also shows that `import wasi_python` needs no wasmtime.

## Findings, most severe first

1. **The warning calls a post or local release of 51 "outside" the pin** (`src/wasi_python/_wasmtime_ffi.py:225-236`, `_wasmtime_pin.py:21-29`) — Decision 2 chose to warn on these, but the text then states a falsehood, and its remedy does nothing. Failure: wasmtime-py `51.0.0.post1` or `51.0.0+local` → "wasmtime-py 51.0.0.post1 is installed, outside wasmtime>=51,<52"; yet `packaging` reads both as inside `>=51,<52` (EXECUTED: `{'51.0.0.post1': True, '51.0.0+local': True}`), so `pip install "wasmtime>=51,<52"` installs nothing and the warning stays until filtered. Low: such builds are rare, and the owner's rule (warn) is kept. Fix text: answer in writing, or in a later change word the clause for a non-final 51 as "is not a final release within wasmtime>=51,<52".
2. **The self-check's Windows box is unticked** (the pull request's description) — run 47372492560's Windows legs are green (READ, the orchestrator). Low. Fix text: tick "The Windows legs of the newest run on this pull request's head were read" in one edit, naming run 47372492560.
3. **7c spells the pin and its outside versions by hand** (`tests/checks/test_v1_4_embedding.py:848,898`) — at the bump to 52, the `52.0.0` parameter becomes inside and the check fails until edited. Low: the bump's step 4 runs it, so the failure is loud, and the neighbouring check spells the pin the same way. Fix text: answer in writing, or derive the parameters and the asserted range from `_wasmtime_pin.PIN`.

## Constitution checks

- §4 constraints: §4.13 holds; no runtime dependency is added, and `packaging` is declined in writing (Decision 2). §4.14 holds: the branch is from `dev`'s tip and carries one specification. No guest import or export, artifact or recipe changes, so no pre-build review is due (§5.6). Code speaks for itself: the new module, the seam's docstring, the tests and the four documents name no specification, review, finding or `context/` path (READ; lint EXECUTED).
- Structure (4a): not structural, and rightly so. R3: a new standard-library-only leaf, imported by the seam and by `_engines`, importing neither; the graph stays acyclic, and private-API use stays in `_wasmtime_ffi.py`. R4: `PIN`, `_LOW` and `_HIGH` are a string and two ints, with no mutable and no lock. R5: no platform branch. R6: no seam; the input is a parameter, and 7c stands in a file the standard library reads. R7: `_wasmtime_ffi.py` is 456 lines, the leaf 29, and `check` about 30. R8: the warning is given outside every runner lock (all READ or EXECUTED above).
- The claim block (READ): `new` names both 7c rows, the check tier's only new rows. `changed` names the pin rule, whose source file moved. `units = 3` matches 7a, 7b and 7d. No verdict-bearing judge file changes, so no `[claim.judge]` is due. No release-tier row moves, so no release-claims file is due. `GROWTH` is empty.
- The news file has its shape. The entry is under Upgrading, since it asks the embedder to act. It is 55 words without the link (EXECUTED, `wc -w`). It names no private module, and it links the install page's section. The deviation from the specification's 73-word line is recorded in the landing notes and keeps the lead and the facts.
- §7 never-do list: nothing tripped. No check, golden output, gap or upstream allowance was weakened. The judge changes are the three module lists and the pin rule's file, each needed by the new module.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Post or local release called "outside" —
2. Windows box unticked —
3. 7c spells the pin by hand —

## Verdict

Lands: the code is the specification's, the checks hold what they claim on three systems, and the three Lows may be answered in writing or ticked without a second signing.
