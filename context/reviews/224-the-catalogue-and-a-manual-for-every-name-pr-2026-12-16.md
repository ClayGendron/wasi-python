# Review of 224 — The catalogue and a manual for every name

- **Date:** 2026-12-16
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** `f2fb282..12f19de` on `claude/gracious-thompson-oz1qg2` (`c8d13f3`, `3f944db`, `dcf6fd2`, `12f19de`), the whole diff, against specification 224, its pre-build review, `AGENTS.md`, this folder's README and the 2026-12-16 decisions. Read in place: `python/wasiverse/_artifacts.py`, `_process.py`, `_runner.py` (the Python and catalogue lookups, the library mount), `crates/wasiverse-manifest/src/lib.rs`, `crates/wasiverse-cli/src/catalog.rs`, `crates/wasiverse-py/src/lib.rs`, `release/generate_wasiverse_manifest.py`, `release/ci_classifier.py`, both workflows, `crates/wasiverse-core/tests/repo_hygiene.rs`.
- **Run:** none; the branch has no pull request run. Nothing dispatched, no `gh`.
- **Box:** 45 minutes (build-class); exceeded for probes.
- **Re-ran:** (EXECUTED) `pytest tests_wasiverse -q` → 131 passed, 1 skipped (built guests absent for `test_audit_regressions.py:78`), exit 0; `ruff check python tests_wasiverse release` and `ruff format --check` → clean; `mypy --strict python/wasiverse` → 0 issues in 19 files; `pytest tests/lint -q` → 14 passed; `cargo fmt --all --check` → 0; `cargo clippy -p wasiverse-manifest -p wasiverse-cli -p wasiverse-py -p wasiverse-core --all-targets -- -D warnings` → 0; `cargo test -p wasiverse-manifest -p wasiverse-cli` → 16 passed; `cargo test -p wasiverse-core --test repo_hygiene` → 2 passed; `cargo package -p wasiverse-manifest --list --offline` → 50 files, all 27 manuals and 17 fixtures; `cargo package -p wasiverse-manifest --offline --locked` (verified) → built. Example runner: `--programs utils --guests build/guests-unpinned --floor 34` → 43 from 17 manuals; `awk,sed,sqlite3,perl` on `build/guests` → 14; `js,jq,rg` on `build/guests-unpinned` → 16; Python's test with `-s` → 4 from 1 manual. Probes and mutants in `build/review-224/`.

Labels: EXECUTED, I ran it; READ, I read the file cited; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. Nine `Program` values in the command line's order — met: the test compares with `wasiverse catalog --json` and every field with `manifests/artifacts.toml` (EXECUTED).
2. Presence only — met, and the test can fail: the mutants `manifest_only` (Python counts `MANIFEST` alone), `no_stdlib` (Perl's library ignored), `hash` (a digest per found file) and `open` (one read per found file) each turn it red (EXECUTED, `mutants.py`). It counts opens and connects by audit hook, digests by spy, and checks `stats()` and the engine maps.
3. `installed` equals `run` getting past the lookup — met: `manifest_only` and `no_stdlib` turn it red too (EXECUTED); the wrong-bytes case asserts `run` refuses each of the nine.
4. One parse across 100 runs and 100 `catalog()` calls — met: the `nocache` mutant turns it red (EXECUTED). It counts the Python parse only (Finding 3).
5. `manual()` for 31 names, an empty store, an unknown name — met: `manual_reads` (the unknown path reads a file) and `manual_fewnames` (only programs listed) each turn it red (EXECUTED).
6. Shape, table, digests in both copies — met: the shape check refuses a missing section, 10,188 bytes, one example, CRLF, a foreign name and a missing status line (EXECUTED, `probe_shape.py`); a byte appended to `jq.txt` and a stray `zz.txt` each fail the Rust table test (EXECUTED, undone, `git diff` empty after).
7. The generator keeps both keys — met: the test asserts equality per program (READ, EXECUTED in the suite).
8. `cargo package --list` and one verified package — met here (EXECUTED above); no check holds it (Finding 4).
9. Every example in its place, each place at its floor — met here: 43 ≥ 34, 30 ≥ 18, 4 ≥ 2, 77 in all (EXECUTED). CI runs the utilities with `--floor 34`; the full release runs the other seven with `--floor 18`; the Python job stages v0.1.8 so its test runs (READ). The single-guest release lane runs its guest's examples with no floor; the specification sets floors for the three places only, so that is not a gap.
10. Planted name and classifier — met: `a_name_planted_in_a_manual_or_an_example_file_fails_the_scan` plants in a `.txt` and a `.csv` and expects two violations (EXECUTED); the classifier cases set `guests` (EXECUTED).
11. CLI, snapshot, lint — met: same bytes, exit 2, the full list on standard error (EXECUTED); three `public_api.txt` lines (READ); lint passes; no elapsed-time assertion (READ).

Decisions: 1, 4, 5, 7, 8, 10, 11, 12 and 13 hold (READ and EXECUTED above). 2 holds: `default_run_files` is the one owner; `_found_and_checked` (every Python run, session and snapshot path) and `_resolve_non_python_program` call it, and `catalog()` reads only `.missing` (READ). The runner's library grant matches `run`'s zip mount on a `/dev/null` probe of the pinned Perl (EXECUTED, `probe_perl_dev.py`). 3 holds for the Python side; the Rust side parses per `manual()` call (Finding 3). 9 holds for shape and bound, not for "never enumerates modules" (Finding 2).

Judge: `repo_hygiene.rs` is a refactor into `collect_scanned_files` and `scan_violations` with the same directories, the same per-line checks and the same self-skip; it now also reads `.txt` everywhere and every fixture file. Nothing is weaker (READ). `crash_and_security.rs` only fills the two new fields with defaults (READ).

Rules: no module-level mutable or lock added under `python/`; the cache is on the process object and cleared after fork by the new `_Process` (READ, grep). No platform branch, no private API. No function past 80 lines in the changed Python files; the largest new one is under 60 (EXECUTED, AST scan). No changed code file, manual or doc names a specification, review or `context/` path, or an embedder (EXECUTED, grep and the hygiene scan). Trailers name Claude Opus 5.5 (READ).

`.github/` and `release/` (READ): `wasiverse-ci.yml` adds to the `guests` job (`contents: read`, `persist-credentials: false`, no secret) the same `setup-uv` pin and wheel build the Python job uses, then the utilities' examples. `wasiverse-release.yml` adds the examples after `verify_all.py` in the guest stage, with no token use. `ci_classifier.py` sets `guests` for the manuals folder and the runner, without `continue`, so the other rules still apply. The generator writes the two inline tables after `description`. No new action.

## Findings, most severe first

1. **Low: two manuals say what the program does not do** (`crates/wasiverse-manifest/manuals/python.txt:29`, `jq.txt:53`). The Python manual says "no ctypes or mmap". Both import; using them raises `OSError` (EXECUTED: `import ctypes; ctypes.c_int(3).value` prints 3, `import mmap` exits 0, `ctypes.CDLL(None)` and `mmap.mmap(-1, 16)` raise `OSError`). Failure: a program written from the manual guards with `except ImportError` and then dies on `OSError`. The jq manual gives status 2 for input that cannot be parsed. jaq exits 5 for that, and 4 for `-e` with no output, which is not listed (EXECUTED on the unpinned `jq.wasm` of the same source: `printf '{bad' | jq .` → 5, `printf '' | jq -e .` → 4). Fix text: in `python.txt`, "ctypes and mmap import, but loading a library or mapping memory raises OSError"; in `jq.txt`, "2 A usage error, or a file that could not be read", "4 With -e, no value was produced", "5 The filter raised an error, or the input could not be parsed"; then update both digests in both manifests.
2. **Low: four manuals enumerate modules, which Decision 9 forbids** (`python.txt:28-29`, `js.txt:32-35`, `node.txt:34-37`, `bun.txt:41-44`). `DIFFERENCES` lists `subprocess`, `os.fork`, `ssl`, `ctypes`, `mmap`, and nine `node:` modules plus `fetch` and three `Bun` names. The decision says it "never enumerates modules" and points to the documentation. Finding 1 shows the drift this invites. The bound still holds (largest manual 3,124 bytes). Fix text: name the classes ("processes, sockets and the network") and keep the pointer, or answer in writing that a short illustrative list is meant and amend Decision 9 to say so.
3. **Low: `manual()` parses the whole manifest in Rust on every call** (`crates/wasiverse-py/src/lib.rs:85-89`, called from `python/wasiverse/_artifacts.py:538-549`). `native_manual` calls `CatalogManifest::embedded()`, which runs `toml::from_str` and validation each time (READ, `lib.rs:205-207`). Decision 3 says the catalogue is parsed once in a process; criterion 4 counts only `run` and `catalog()`, so its test cannot see this. Failure: 31 `manual()` calls parse the manifest 31 times. Fix text: look the file up in the cached catalogue (`_catalog().by_name[name]["manuals"][name]`) and call a native function that returns `manual_text(file)` with no parse; or answer in writing that `manual()` is outside Decision 3.
4. **Low: criterion 8 has no standing check** (`.github/workflows/wasiverse-ci.yml:160`). CI runs `cargo package ... --no-verify --list >/dev/null` and reads nothing; the release packs with `--no-verify` too (READ). Failure: a later `include` or `exclude` in `crates/wasiverse-manifest/Cargo.toml` that drops `manuals/` keeps CI green and publishes a crate whose `include_str!` fails for every registry user. Fix text: in CI, compare the `--list` output for `wasiverse-manifest` with `git ls-files crates/wasiverse-manifest/manuals`, or run `cargo package -p wasiverse-manifest --locked` without `--no-verify`.

## Constitution checks

- §4.1, §4.2: no upstream patch, no new download; the setup step reuses a pinned action (READ).
- §4.9, §4.10: tests count opens, connects, digests and parses; no wall-clock assertion (READ).
- §4.15: no default loosened; `installed` opens nothing and `run` still verifies (EXECUTED).
- §5.6: the pre-build review exists and landed; not structural (above).
- §7: no judge weakened; no `known_gaps`, upstream allowance or `context/progress/` edit (READ). No news file or CHANGELOG edit, as the 2026-12-16 decision expects.

## Disposition (filled in by the author, then confirmed by the reviewer)

1.
2.
3.
4.

## Verdict

Lands: every criterion is met with a test that a mutation turns red, the one lookup is shared by `run` and `catalog()`, the judge is not weakened, and the four Lows (two manual texts, one per-call parse, one missing packaging check) need fix text or a written answer only.
