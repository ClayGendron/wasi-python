# Review of 215 — Remove orjson

- **Date:** 2026-12-11
- **Reviewer:** an agent, a fresh sub-agent of v1/default/jetski_remote_agents_3p_devbox/7af54a64-b43f-48cc-a02b-b789f511b0c8; not the author
- **Reviewed:** origin/dev..06acdb0 (with landing notes in context/specifications/215-remove-orjson.md)
- **Run:** 48847852639
- **Box:** 45 minutes; finished within box
- **Re-ran:** `uv run pytest tests/checks/test_rules.py --partial "no local artifacts" -q` → 151 passed, 5 skipped, exit 0; `uv run pytest tests/lint/test_writing_conventions.py tests/unit/test_scan.py tests/unit/test_artifact_rules.py -q` → 652 passed, exit 0; `uv run python release/precheck.py --plan-only` → exit 0 (waits only on PR review file)

## Acceptance criteria against evidence

1. **No `orjson` pin, module, or patch remains across recipes, scripts, pins, and oracle; patch folders deleted** — met (READ/EXECUTED): full diff of `origin/dev..06acdb0` and `git grep -inE 'orjson|yyjson'` confirm no remaining `orjson` pin, crate, module, or patch in `recipes/`, `scripts/`, `downloads/SHA256SUMS`, or `tests/jobs/oracle/`; `recipes/patches/orjson-3.13.0/`, `context/upstream/patches/orjson-3.13.0/`, and `tests/jobs/orjson_json.{py,expected}` are absent, leaving 41 carried patches.
2. **`uv run python release/precheck.py` passes** — met (EXECUTED): `quick` (job `150205233210` in run `48847852639`) passed; locally `release/precheck.py --plan-only` exited 0 (waiting only on this review file), `test_rules.py` passed 151/156 (5 skipped locally), and `test_writing_conventions.py`, `test_scan.py`, and `test_artifact_rules.py` passed 652/652.
3. **CI builds cleanly without `orjson`, passes `crate_notice_errors`, 48 zero-patch checks, `test_orjson_is_absent`, and updated Rust panic checks, green in `ci-status` and `review`** — met pending this review commit (EXECUTED/READ): build job `150169950134` (run `48832783761`) built `python.wasm` (111,234,551 B), `python-snapshot.wasm` (118,592,564 B), and `python-stdlib.zip` (78,545,909 B), passed step 90 `crate_notice_errors`, and logged `48 passed, 30 deselected` for `zero-patch.txt`. Run `48847852639` reused that set and passed `verify` on Linux/macOS/Windows, all 59 judge shards (including `own-guest-c`, 23/23 in `test_v1_3_rust.py`, `gained 2`), and `gather` (`1308/2483 pass · 145 gap · 7 blocked · 0 fail`, `unit suite 8688/8810, 122 skipped`). Only `review` and `ci-status` (`150221079465`) failed, solely for the missing PR review file.
4. **Docs, `SECURITY.md`, `README.md`, and news file accurate and lint-clean** — met (READ/EXECUTED): `README.md` (41 patches), `SECURITY.md` (all five CVEs and removal after 0.1.7), `docs/reference/{packages,limitations}.md`, `docs/contributing/building.md`, and `context/changes/215-remove-orjson.md` (46, 28, and 35 words per entry, naming all three dropped patch paths) are accurate and pass `tests/lint/test_writing_conventions.py`. PR #147's self-check has `Author:`, `Specifications:`, and all four boxes checked with evidence.

## Findings, most severe first

1. **Low: landing notes quote `ok 52_rust:` differently from both the build summary and step output** (`context/specifications/215-remove-orjson.md:95`) — the uncommitted landing notes write `ok 52_rust: ... python-calamine 0.10.0`, whereas build job `150169950134` truncated the summary at 120 columns (`... python-calamin [1m57s]`) and `scripts/steps/52_rust.sh:185` prints `, _rust_probe` at the end. Failure: minor transcript mismatch in `context/` only (no code or runtime impact). Fix: quote either the verbatim summary (`ok 52_rust: rust: panic=unwind, 1 kept, 1 dropped, 2 shimmed, 10561708 bytes; pydantic-core 2.50.4, rpds-py 2026.9.1, python-calamin [1m57s]`) or the full step line ending in `python-calamine 0.10.0, _rust_probe`.

## Constitution checks

- **§4 constraints:** §4.1 improves (carried patches 44 → 41); §4.2 holds (8 exclusive crates and `orjson-3.13.0.tar.gz` dropped across `Cargo.lock`, `SHA256SUMS`, and `00_download.sh`; `zmij` pinned at `1.0.6`); §4.3–§4.4 hold (single `wasm32-wasip1` target, no new imports/exports); §4.12 holds (no new licence; `libc`/`once_cell`/`pyo3-ffi` moved to `PYO3_CRATES`, `zmij 1.0.6` to `PYDANTIC_CORE_CRATES`, unlinked `simdutf8` dropped); §4.13–§4.15 hold.
- **§7 never-do list:** nothing tripped; owner's decision recorded in `context/decisions.md` (2026-12-11); pre-build review landed in round 2 (`215-remove-orjson-spec-2026-12-11.md`).
- **News file and claims:** `context/changes/215-remove-orjson.md` claims `new` (2), `retired` (5, matching all 295 absent rows in `gather`), `grows = ["tests/checks/*"]` (matching all 29 displayed macOS `grew` rows, 0 unclaimed), `units = 0`, and `[claim.judge]` for `tests/upstream/packages.toml` (the only changed `VERDICT_BEARING` file; `LONG_FUNCTIONS` unchanged).
- **Structure (4a):** not structural — zero files under `src/` changed; no rubric row (R1–R8) affected.
- **Workflows and release (4b):** no file under `release/` changed. Under `.github/`, only `.github/workflows/release.yml` changed (`build` lines 383–394, `rebuild-linux-x86-64` 494–505, `rebuild-macos-arm64` 598–609), updating the `zero-patch.txt` grep and comment from `49` to `48` (`len(needs.SOURCE_COMPONENTS) == 48`). What runs: `plan`, `quick`, `review`, `gather`, `ci-status`, and shard selection are unchanged. What is refused: the three build/rebuild jobs now require 48 passed zero-patch checks instead of 49. Tokens: all three modified jobs hold only `contents: read`; write/OIDC tokens stay untouched on `red-run-issue` (`issues: write`, `actions: read`), `attest` (`id-token: write`, `attestations: write`, `contents: read`), `publish` (`contents: write`), and `pypi` (`contents: read`, `id-token: write`), with top-level, `review`, and `ci-status` at `permissions: {}`.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Finding 1 (Low, `context/`-only) — fixed by author in the landing-notes commit (verbatim summary quote applied); needs no second signing.

## Verdict

Lands: every acceptance criterion is verified by run 48847852639 (reusing build 48832783761) and local probes, the news file claims match the diff and gather summary with zero unclaimed rows, `.github/workflows/release.yml` changes only the 49 → 48 zero-patch count under read-only tokens, and only one `context/`-only Low finding stands.
