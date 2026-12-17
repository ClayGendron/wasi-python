# Review of 222 — A call names its working directory

- **Date:** 2026-12-17
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `a3fab2a..b0d469a` on `claude/gracious-thompson-oz1qg2` (761ca9e, a7e42e0, 60eda24, 3cf07c4, d45b2e4, b0d469a), the whole diff, against specification 222, its pre-build review, `AGENTS.md`, this folder's README and the 2026-12-16 decisions. Read in place: `crates/wasiverse-core/src/{cwd,config,session,step}.rs`, `tests/cwd.rs`, `guests/common/start_dir.c`, the nine `build.sh` changes, `guests/perl/recipes/wasi-{reactor,stubs}.c`, `recipes/reactor_{bootstrap.py,main.c}`, `python/wasiverse/{_validate,_runner,_session,_snapshot,_wasm_run,_artifacts}.py`, `crates/wasiverse-{py,node,cli}`, the conformance drivers, `.github/workflows/wasiverse-ci.yml`, the five documentation pages.
- **Run:** none; the branch has no pull request run. Nothing dispatched, no `gh`.
- **Box:** 45 minutes (build-class); exceeded for probes.
- **Re-ran:** (EXECUTED) `pytest tests_wasiverse -q` → 290 passed, exit 0; `ruff check python tests_wasiverse release conformance` and `ruff format --check python tests_wasiverse conformance` → clean; `mypy --strict python/wasiverse` → 0 issues in 19 files; `pytest tests/lint -q` → 14 passed; `cargo fmt --all --check` → 0; `cargo clippy -p wasiverse-core -p wasiverse-py -p wasiverse-node -p wasiverse-cli -p wasiverse-tools --all-targets -- -D warnings` → 0; `cargo test -p wasiverse-core --test cwd` → 4 passed; `cargo test -p wasiverse-core --lib cwd` → 6 passed; `cargo test -p wasiverse-core --test repo_hygiene` → 2 passed; `cargo test -p wasiverse-cli` → 8 passed; `node --test crates/wasiverse-node/test/node_bun.test.mjs` (node 22) → the cwd case passes, 0 failed; `conformance/run_conformance.py` (bun 1.4.4, not the pinned 1.2.14) → 21 cases across rust, python, node, bun; `tests/checks/test_v1_4_embedding.py::test_runner_starts_in_the_folder_pwd_names` → 1 passed. Probes under `build/review-222/` (named below). Every file in `manifests/artifacts.toml` matches its local file by SHA-256 and size (23 of 23); the two manifest copies are byte-equal.

Labels: EXECUTED, I ran it; READ, I read the file cited; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. Nine programs, both Python binaries, both Perl modules, one `stat` — met here: 12 variants pass (EXECUTED); `probe_paths.py` prints each record, and `stat /work` comes first and once in each. The `python-plain` filter is honest: the nine dropped calls (`/usr/local/pyvenv.cfg`, `…/python.wasm._pth`, `…/lib-dynload`) are the interpreter's own path search, made before the step, at fixed absolute names (EXECUTED). The `import_path` case holds one `stat` (EXECUTED). Runs in CI: no (Finding 1).
2. Grant, root, `/` beside one grant, outside the grant — met here (EXECUTED). For `perl-command` at `/` only the mount-beside method is used; that is honest, since its library grant spends file calls as it starts, and a step that called `chdir("/")` there would fail and turn the run red (INFERRED). `probe_budget.py`: with `max_file_calls=1` and `cwd="/data"`, every variant but `sqlite3` exits 0 (EXECUTED). `sqlite3` spends two counted calls of its own on its argument name, with or without `cwd`, when a mount serves it; the provider sees only the step's `stat` (EXECUTED, `probe_sqlite*.py`). Not the step's.
3. `cwd` unset changes nothing — met: the existing suite and the 19 old conformance rows pass; `PWD` is absent (EXECUTED).
4. 125, the line, empty stdout, one call; `max_file_calls=0` — met here for all 12 (EXECUTED). Not in CI (Finding 1).
5. Refusals with zero calls and no module — partly met: the Rust tables cover both configs (EXECUTED); the Python table cannot see a load for `run`, `run_async` and `Session` (Finding 2). `make_snapshot` and `make_package_snapshot` refuse `PWD` (EXECUTED).
6. Session — met (EXECUTED), with one remainder (Finding 3).
7. Stored modules — met: `wasiverse-utils.wasm` enters, `cat_module` stays at `/`, `env_print` shows `PWD` (EXECUTED).
8. Conformance rows on every host; `--cwd` with `--grant` — met here (EXECUTED). The CLI's relative read passes silently when the guest is not built (Finding 4).
9. Planted names — met (EXECUTED). Python's `sys.path` holds only the zip for `-c`, a script and a session (`probe_paths.py`), so no planted module can load. For `sqlite3` and `jq` the real start files live under `HOME`, which these runs leave unset; planting them in `cwd` proves nothing either way, and Decision 13 asks only about `cwd` (INFERRED). I found no loader-at-start name missing for the nine.
10. Verification suites, patch lists, manifest, `wasi_python` — met: `build/b222/verify_all.log` and `verify_patches.log` pass (READ); no `patches/` file changed (EXECUTED, `git diff --stat`); digests match (EXECUTED); the `wasi_python` check passes (EXECUTED). It was not seen failing first; the old bootstrap has no `chdir` (READ, `git show a3fab2a:recipes/reactor_bootstrap.py`), so it would fail there (INFERRED).
11. Public API lines, lint, no elapsed time — met (READ, EXECUTED).

Decisions 1, 4, 5, 7, 8, 9, 10, 12, 13 and 14 hold (READ and EXECUTED above). Decision 2: the rule is whole in `cwd.rs`; Python and the command line call it, and Node reaches it through the core (READ). Python computes its own list of served paths, and the core recomputes from `count_calls`; for every mount kind the Python host sends, the two agree (READ, `_runner.py:406-532`). The reserved path is the one part outside the core (Finding 5). Decision 3 holds: `/wor` against `/work`, `/workx`, a parent of two grants, the HOME mount and the Python stdlib mount are each refused (EXECUTED, `probe_edges.py`). Decision 6: the line is exact and the C step reads `errno` before writing; no fall-back (READ, EXECUTED). Decision 11 holds but for Finding 3. Edges `"/work/"`, `"/work/."`, `"//work"`, `"/work\0x"`, `""`, a surrogate, `b"/work"` and `7` are each refused before the core runs (EXECUTED).

The C step: `write_all` handles short writes; `restore_root` frees only a value wasi-libc allocated; `strdup` failure exits 125 with no line, which needs a 2-byte allocation to fail (READ). The Python step runs at depth 1 only; a program's own `_reactor.run` takes none (READ). The Perl reactor takes it once, after `__wasilibc_initialize_environ`, and keeps `forget_cwd` in its image step (READ).

Judge: `test_v1_4_embedding.py` gains a check and loses nothing; `_verify_oracles.py` passes `cwd` in place of `PWD`. Nothing is weaker (READ). Mutation: with the Python host's early check replaced by a pass-through (`mut_nocheck.py`), 33 of 51 refusal tests turn red (EXECUTED).

Rules: no `unsafe`, no new global state in Rust; `cwd.rs` forbids `unsafe` (READ, grep). No function past 80 lines in a changed `python/wasiverse` file (EXECUTED, AST scan). Two functions outside `src/` that were already long grew (Finding 6). No code file or page names a specification, review or `context/` path (EXECUTED, grep and the hygiene scan). No `.github/` or `release/` file changed.

## Findings, most severe first

1. **Medium: CI runs none of the nine-program checks, and four Python checks would fail there** (`.github/workflows/wasiverse-ci.yml:235`, `tests_wasiverse/test_cwd.py:90`). The Python job stages the published v0.1.8 set and builds no guest (READ). The discovered set is checked against its own `SHA256SUMS`, not the manifest (READ, `_artifacts.py:240-273`), so the old bootstrap runs. Failure: on the pull request, every `catalogue` test skips (criteria 1, 2, 4, 9), and `test_a_cwd_inside_a_fresh_root_serves_a_relative_name`, `test_python_sees_no_pwd_without_cwd_and_pwd_with_it`, `test_a_session_keeps_its_directory_across_turns_and_checkpoints` and `test_a_session_on_a_missing_folder_ends_at_its_first_run` fail, since the v0.1.8 bootstrap never enters `PWD` (INFERRED from the old bootstrap; I could not fetch v0.1.8). Fix text: stage a Python set that has the step (the branch's own build, or a release cut from it), and run `test_cwd.py` in a job that builds the eight guests; or, until then, skip the Python step checks with a reason when the staged set predates the step, and say in the pull request that criteria 1, 2, 4 and 9 are evidenced locally only. Evidence that closes it: a pull request run where `test_cwd.py` runs with no skip.
2. **Medium: the Python refusal table cannot see a load for `run`, `run_async` and `Session`** (`tests_wasiverse/test_cwd.py:341-353`). After the first Python run in a process, a second run loads nothing new (`probe_stats.py`: `loaded` 0, 1, 1). Failure: with the host's early check removed, the 18 cases for those three entries still pass when the file runs whole, though the core then refuses only after the module is loaded; run alone, the same cases fail with `(0, 1) == (0, 0)` (EXECUTED, `mut_nocheck.py`). Fix text: make the check independent of order: spy on the call that resolves or loads the module (for example patch `_artifacts._found_and_checked` and the stored-module compile to raise) and assert it is not reached, or run each case in a fresh process.
3. **Low: a first turn can still pass for the step** (`crates/wasiverse-core/src/cwd.rs:124`, `session.rs:838-850`). Failure: `Session(cwd="/work")`, first turn writes the exact line for `/work` and `exit(125)` → `SessionEnded` "cannot enter working directory /work", though the record shows the `stat` succeeded (EXECUTED, `probe_session.py`). The session ends either way; only the reason and the exception type differ. That is outside "for that case alone", but narrowly. A tighter design the specification allows: the bootstrap's step failure returns a marker of its own (it already returns early, before `_turns += 1`), which `reactor_main.c` reports to the core apart from `quit`, so no text is matched. Fix text: that, or answer in writing that the remainder is accepted.
4. **Low: the command line's relative read is skipped silently** (`crates/wasiverse-cli/tests/delivery_e2e.rs:1180`). Without `build/guests/wasiverse-utils.wasm` the test returns early and passes; the CLI job builds no guest (READ). Failure: criterion 8's "reads a file by a relative name" is never checked in CI. Fix text: link the step into a small fixture the test builds, or say in the pull request that this part runs locally only.
5. **Low: the reserved runtime path is outside the core, checked last, and missing on the command line** (`python/wasiverse/_validate.py:285-289`, `crates/wasiverse-cli/src/run.rs:558-566`). Decision 1 makes it part of the spelling; Python checks it after "served", so `cwd="/usr/local/lib"` with `env={"PWD": …}` reports `PWD` first (EXECUTED). The CLI refuses a grant there but not `--cwd` (READ). Failure: `wasiverse run --program python --grant <dir>:/ --cwd /usr/local/lib` is accepted, and the guest enters the read-only stdlib folder with no counted call (INFERRED). Fix text: give `check_cwd` a reserved prefix argument that the Python host and the CLI pass for a Python run, checked with the spelling.
6. **Low: two long functions grew** (`recipes/reactor_bootstrap.py:285`, `conformance/run_conformance.py:130`). `run` (94 lines) became `run` plus `_run` (98); `_run_python_host` went from 108 to 116 (EXECUTED, AST scan). Neither file is under the 80-line rule's letter. Fix text: move the step and refusal handling into helpers, or answer in writing.
7. **Low: one page says more than is true** (`docs/wasiverse/python.md:70`). "With no `cwd`, a program starts at `/`." A session restored from a checkpoint with no `cwd` keeps the checkpoint's folder, as the suite asserts (EXECUTED). Fix text: "With no `cwd`, a fresh program starts at `/` and has no `PWD`; one from a snapshot or checkpoint starts where its maker left it."

Outside this change, for the owner: with a mount at `/`, `python.wasm` without the snapshot reads `/usr/local/bin/python.wasm._pth` from the caller's provider, and a planted one sets `sys.path` (EXECUTED, `probe_pth.py`: `['/evil', …]`). That predates this branch and does not depend on `cwd`.

## Constitution checks

- §4.1 upstream patches: no patch added or changed; the step is a recipe file linked by flags (READ).
- §4 pinned inputs: no new download or tool; `start_dir.c` builds with each guest's own compiler (READ).
- Tests count operations: file calls and counters, no elapsed time (READ).
- Artifacts never in git: only digests changed (READ).
- Code speaks for itself: clean (EXECUTED).
- §7: nothing tripped. The judge change (`test_v1_4_embedding.py`) adds a check; the owner asked for no news file on this branch, so its claim is not looked for.

## Disposition (filled in by the author, then confirmed by the reviewer)

1.
2.
3.
4.
5.
6.
7.

## Verdict

Does not land yet: Medium findings 1 (CI runs none of the nine-program checks and four Python checks would fail on the staged v0.1.8 set) and 2 (the refusal table cannot see a load for `run`, `run_async` and `Session`) must be closed or answered in writing first.
