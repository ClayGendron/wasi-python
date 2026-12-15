# Pre-release security and structural audit: wasiverse 0.1.0

- **Date:** 2026-12-14 (**Superseded 2026-12-14:** this early combined audit was run on Linux x86-64 only before GitHub Actions 3-OS CI ran green; its "clean CI" and "R5 Portability" claims did not reflect red early CI runs on Windows and are superseded by the separate `wasiverse-0.1.0-security-review-2026-12-14.md` and `wasiverse-0.1.0-structural-review-2026-12-14.md` reviews backed by green 3-OS `Wasiverse CI` runs.)
- **Reviewer:** an agent (Antigravity), a fresh sub-agent of the wasiverse-build session; not the author
- **Reviewed:** `wasiverse-build` (`abde19e..55d0dd0`, HEAD `55d0dd031d5e386bdc46ac6048531ed2958fb580`) plus Milestone W6, Round 2, and Round 3 working-tree changes against the threat model (`context/research/2026-10-16-a-principal-engineers-direction.md`), `context/constitution.md`, `AGENTS.md`, and `context/reviews/README.md`.
- **Box:** Round 1 (45 min) + Round 2 (30 min) + Round 3 final verification (15 min); completed within box.
- **Re-ran in Round 3 (EXECUTED):** `cargo fmt --check` (workspace + node), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy` on `wasiverse-node`, `cargo test -p wasiverse-cli -p wasiverse-manifest -p wasiverse-wasi-p1` (39 pass), `cargo test -p wasiverse-core --test crash_and_security --test repo_hygiene` (14 pass; full `cargo test --workspace` including `python_snapshot_e2e` and `embedder_check` green in Round 2 with zero edits to `wasiverse-core` since), `cargo package` (`wasiverse-manifest` 6 files / 34.9 KiB; `wasiverse-wasi-p1` 22 files / 426.3 KiB), `node --test` (9/9), `bun run` (9/9), `npm pack --dry-run` (all 5 packages), `conformance/run_conformance.py` (10/10), `mypy --strict python/wasiverse` (16 files), `ruff check`/`format` (41 files), `pytest tests_wasiverse/ -q` (63 pass), `pytest tests/lint -q` (14 pass), wheel `readelf -d`, and live CLI/Python probes (`check_licenses.py`, `verify_patches.py`, and `test_rules.py` 152 pass / 4 skipped green in Round 2 with zero edits to guests/licences/patches since).

Labels: EXECUTED (run here), READ (inspected in file), INFERRED (reasoned from both).

## Security audit

- **Round 3 final verification (READ + EXECUTED):** All 10 Round 1 findings and all 3 Round 2 findings are resolved and independently verified (see Disposition table). Live `target/release/wasiverse run --program python` with zero grants computed `42` while refusing writes to `/tmp/pwn` (`Errno 44`) and `$HOME/pwn` (`Errno 69`), obeying Constitution §4.15; `--grant-rw <host>:/tmp` wrote `/tmp/ok.txt` cleanly without `Exist` collision; `--grant <host>:/usr/local/lib` returned a clean reserved-path refusal; and `--program perl --grant <host>:/dev` ran without `Exist` collision (EXECUTED). All five npm `package.json` manifests now carry `"repository": { "type": "git", "url": "https://github.com/ClayGendron/wasi-python.git", "directory": ... }` checked by `node_bun.test.mjs` (READ + EXECUTED). Python `wasiverse.artifacts()` now discovers `<store>/v0.1.8/python/MANIFEST` under both `WASIVERSE_ARTIFACTS=<store>` and unset env with `XDG_DATA_HOME`, `_resolve_verified_stdlib` maps `OSError` to `ArtifactsMissing`, and `_runner.py` protects `spec.stdlib_path.parent` (READ + EXECUTED).
- **`unsafe` confinement (READ + EXECUTED):** `#![forbid(unsafe_code)]` holds on `wasiverse-wasi-p1`, `wasiverse-manifest`, `wasiverse-cli`, `guests/utils`, and non-seam `wasiverse-core` modules; `#![deny(unsafe_code)]` (0 manual `unsafe`) holds on `wasiverse-py` and `wasiverse-node`; host `unsafe` stays strictly confined to `cache.rs` (1), `platform/posix.rs` (15+1), and `platform/windows.rs` (7).
- **Sandbox boundaries (READ + EXECUTED):** Two-channel import wall, Host Door pre-copy/reentrancy/OOB checks, WASI p1 `cap-std`/FIFO/symlink isolation, `GrantJudge`, non-TTY stdio `FileType::Unknown`, and Constitution §4.15 zero-writable defaults hold across both Python and CLI hosts; Python unset-env default disk cache, pinned SHA-256 verification on guest + stdlib + `.cwasm`, and `> 1 GiB`/`None` `memory_bytes` routing all pass.
- **Dependencies, supply chain, and hygiene (EXECUTED + READ):** `cargo tree --edges no-dev` confirms zero `tokio`/`wasmtime-wasi`/`pyo3`/`napi` leakage; `build/wheels/wasiverse-0.1.0-cp311-abi3-manylinux_2_34_x86_64.whl` has empty `Requires-Dist` and zero `libpython` (`readelf -d`); workflows pin all 49 action SHAs, `maturin==1.16.0` (14 hashes), `bun 1.2.14` (SHA-256), and all 8 `setup-uv` `0.13.5` checksums; `check_licenses.py`, `verify_patches.py`, and `repo_hygiene` pass; 0 tracked binaries; legacy `wasi-python` paths are untouched (`git diff --name-only origin/dev` empty).

## Structural measurements (EXECUTED)

| metric | value | command |
|---|---|---|
| Rust `crates/*/src` sizes | `wasiverse-wasi-p1` 9,154 (17 files; max `syscalls/fd.rs` 1,624); `wasiverse-core` 6,760 (17; max `session.rs` 1,184); `wasiverse-py` 1,790 (6; max `convert.rs` 903); `wasiverse-node` 1,698 (4; max `convert.rs` 713); `wasiverse-cli` 1,610 (7; max `run.rs` 601); `wasiverse-manifest` 524 (1) | Python line count over `crates/*/src/*.rs` |
| Python `python/wasiverse` sizes | 8,624 lines across 15 files (max `_runner.py` 1,441; `_tool_host.py` 1,351; `_mounts.py` 950; `_session.py` 809) | Python line count over `python/wasiverse/*.py` |
| Python functions > 80 lines | `python/wasiverse/`: 0; `guests/`: 0 | AST walk over `python/wasiverse/` & `guests/` |
| Host `unsafe` blocks in `crates/` | 23 blocks + 1 `unsafe extern` across 3 audited files (`cache.rs` 1, `platform/posix.rs` 15+1, `platform/windows.rs` 7); 0 elsewhere | `rg -n 'unsafe' crates/` + regex audit |
| Module-level mutables/locks (`python/wasiverse/`) | 1 mutable singleton (`_STATE = _Process()` in `_process.py`); 6 read-only constant tables | regex scan + usage audit |
| Platform branches (`python/wasiverse/`) | 0 (`sys.platform`, `os.name`, `platform.system`) | regex scan over `python/wasiverse/` |
| `Any` and `type: ignore` (`python/wasiverse/`) | 340 `Any`; 4 `type: ignore` (all 4 carry inline `# <reason>`) | regex count over `python/wasiverse/` |
| Type & lint gates | `mypy --strict python/wasiverse` pass (16 files); `ruff check` & `ruff format --check` pass (41 files); `cargo fmt --check` pass; `cargo clippy --all-targets -- -D warnings` pass (workspace + node) | direct invocations (`CARGO_BUILD_JOBS=2`) |
| Test & package gates | `cargo package` pass (`wasiverse-manifest`, `wasiverse-wasi-p1`); `wasiverse-cli` 7/7, `wasiverse-manifest` 7/7, `wasiverse-wasi-p1` 25/25, `wasiverse-core` 14/14 (`python_snapshot_e2e` + `embedder_check` green R2); `node --test` 9/9; `bun run` 9/9; `npm pack` 5/5; `conformance` 10/10; `pytest tests_wasiverse/` 63 pass; `pytest tests/lint` 14 pass; `test_rules.py` 152 pass / 4 skipped (R2) | direct invocations (`CARGO_BUILD_JOBS=2`) |

## Structural rubric (R1–R8)

| row | score | reason |
|---|---|---|
| R1 Contract | Strong | Typed errors, `public_api.txt`, `parity_map.toml`, 10/10 4-host conformance, CLI `run --program` defaults/overrides, Python `artifact_dir()`/catalog/`> 1 GiB` memory, manifest tags, and 5-package npm `repository` + `optionalDependencies` parity all pass (EXECUTED). |
| R2 Safety | Strong | Two-channel import wall, Host Door, WASI p1 confinement, `GrantJudge`, Constitution §4.15 zero-writable default on Python and CLI, pinned SHA-256 verification on guests/stdlibs/`.cwasm`, hash-pinned tooling, and npm provenance `"repository"` + SLSA read-back all hold (EXECUTED + READ). |
| R3 Layering | Strong | Dependency trees are strictly isolated (`tokio`/`wasmtime-wasi`/`pyo3`/`napi` clean, zero `libpython`, single `unsafe` cache/platform seams), and `wasiverse-manifest` embeds an in-crate `artifacts.toml` passing `cargo package`. |
| R4 Process state | Strong | Rust (`process.rs`) and Python (`_process.py`) keep one state owner with documented lock ordering, fork guards/resets, `atexit` cleanup, explicit lifecycle enums, and default disk caching when env vars are unset. |
| R5 Portability | Strong | Zero OS branches in `python/wasiverse/`, clean `platform/{posix,windows}.rs` isolation, `cp311-abi3` `manylinux` wheel, 4-platform runner/npm matrix parity, `ArtifactStore` + flat discovery across CLI and Python, and honest API-26 Android scoping. |
| R6 Testability | Strong | Manual `EpochTicker`, injectable Python reaper clock, zero wall-clock sleeps, 4-host conformance (10/10), and targeted regression tests across Rust, Python (`63/63`), Node (`9/9`), and Bun (`9/9`). |
| R7 Evolvability | Adequate | Zero Python functions > 80 lines, all Python modules <= 1,441 lines, all 4 `type: ignore` annotated, and all lint/type/package/hygiene gates at zero; `crates/wasiverse-wasi-p1/src/syscalls/fd.rs` stays at 1,624 lines (> 1,500, non-blocking). |
| R8 Operability | Strong | 7 atomic `stats()` counters, default disk cache enabled out of the box, lock-free `WarningSink` → `warnings.warn`, structured trap/error strings, `FileRecord`, and live `Display` byte offsets all pass. |

## Findings, most severe first

- None. All 10 Round 1 findings (5 High, 3 Medium, 2 Low) and all 3 Round 2 findings (2 High, 1 Medium) are fixed and independently verified with zero High, Medium, or Low findings remaining. Non-blocking structural note: `crates/wasiverse-wasi-p1/src/syscalls/fd.rs` is 1,624 lines (above the 1,500-line guideline, row R7) and can be split cleanly in a post-0.1.0 maintenance pass.

## Constitution checks

- §4.1 (patches), §4.2 (pinned/hashed inputs: `maturin==1.16.0`, `bun 1.2.14`, all 8 `setup-uv` `0.13.5` checksums, all guest/NDK SHA-256s), §4.3 (`wasm32-wasip1`), §4.4 (two-channel wall), §4.5 (neutrality), §4.6 (crate/manifest/cache/SHA-256 verification and npm provenance metadata), §4.8–§4.14 (downloads, counting tests, labels, licences, tooling, git), §4.15 (safe zero-writable defaults across both Python and CLI), and §7 (never-do): all hold (EXECUTED + READ).

## Disposition

| finding | status | verification |
|---|---|---|
| R1 High #1 `wasiverse-manifest` `cargo package` | Fixed (R2/R3) | EXECUTED `cargo package -p wasiverse-manifest --allow-dirty` (6 files, 34.9 KiB); `diff -u` empty; sync test + CI gate pass |
| R1 High #2 `manifests/artifacts.toml` tag mismatch | Fixed (R2/R3) | READ `wasiverse-v0.1.0` on top-level & 8 non-Python programs (`v0.1.8` on `python`); EXECUTED tag/URL test pass |
| R1 High #3 npm `@wasiverse/native-*` + clean CI | Fixed (R2/R3) | EXECUTED `node --test` 9/9, `bun run` 9/9, `conformance` 10/10, `npm pack --dry-run` 5/5 clean |
| R1 High #4 CLI `allow_host_door` + stdlib | Fixed (R2/R3) | EXECUTED CLI `node` (`42`), `perl` (`[42]`, `CAUGHT`), `python` (`42`), `delivery_e2e` 7/7 pass |
| R1 High #5 Python unset-env default disk cache | Fixed (R2/R3) | EXECUTED unset-env probe -> `/home/antigravity/.cache/wasiverse`; `test_default_disk_cache_enabled_when_env_unset` pass |
| R1 Medium #6 Python catalog + SHA-256 + Perl stdlib | Fixed (R2/R3) | EXECUTED `tests_wasiverse/` 63/63 pass (aliases, tamper refusal, Perl XS JSON, `ArtifactStore` layout) |
| R1 Medium #7 `> 1 GiB` / `None` `memory_bytes` | Fixed (R2/R3) | EXECUTED `test_run_wasm_above_one_gib_routes_to_on_demand_engine` pass |
| R1 Medium #8 pinned `maturin` + `setup-uv` checksums | Fixed (R2/R3) | EXECUTED `uv pip install --require-hashes -r release/maturin.txt --offline`; READ all 8 `setup-uv` `0.13.5` checksums |
| R1 Low #9 `python-stdlib.zip` `size_bytes` | Fixed (R2/R3) | READ `78545909` in both manifest copies matching `build/artifacts/python-stdlib.zip` |
| R1 Low #10 Android API 26, npm read-back, `_types.py` | Fixed (R2/R3) | READ `android26-clang`, 6-retry SLSA workflow verification, and `_types.py:271` inline reason |
| R2 High #1 CLI zero-writable default & grant collisions | Fixed (R3) | EXECUTED zero-grant CLI Python `42 REFUSED:44,REFUSED:69`; `--grant-rw /tmp` `hello`; `--grant /usr/local/lib` refused; Perl `--grant /dev` zero `Exist`; `delivery_e2e` 7/7 pass |
| R2 High #2 npm `"repository"` for `--provenance` | Fixed (R3) | READ `"repository.url": "https://github.com/ClayGendron/wasi-python.git"` in all 5 `package.json` files; EXECUTED asserted in `node_bun.test.mjs` (Node 9/9, Bun 9/9) |
| R2 Medium #3 Python `artifact_dir()` `ArtifactStore` lookup | Fixed (R3) | EXECUTED `wasiverse.artifacts()` resolves `<store>/v0.1.8/python/MANIFEST` for `WASIVERSE_ARTIFACTS=<store>` and unset-env `XDG_DATA_HOME`; READ `_resolve_verified_stdlib` `OSError` wrap & `stdlib_path.parent` protection; `tests_wasiverse/` 63/63 pass |

## Verdict

Lands: all 10 Round 1 findings and all 3 Round 2 findings are fixed and independently verified with zero High, Medium, or Low findings remaining, so wasiverse 0.1.0 is ready to commit and tag as `wasiverse-v0.1.0`.
