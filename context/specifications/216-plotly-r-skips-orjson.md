# 216: plotly-r skips orjson tests

- **Status:** built 2026-12-11 on `spec/216-plotly-r-skips-orjson`, following 0.1.8 release pull request run `48877949673`.
- **Date:** 2026-12-11
- **Owner:** Clay Gendron
- **Kind:** **a judge claim** (adds `context/release-claims/216-plotly-r-skips-orjson.toml` and `context/changes/216-plotly-r-skips-orjson.md` claiming the expected pass-count change on `plotly-r` in the release tier). Not structural: nothing under `src/`, `recipes/`, `scripts/`, or `tests/` changes.
- **Depends on:** `dev` at `b6e3f67` (after 215 and 0.1.8 preparation #148).
- **Research it stands on:** 0.1.8 release pull request run `48877949673` (`gather` job `150359536152`, `upstream-release-067` job `150327581019`, EXECUTED 2026-12-11); `context/release-claims-history.md:484` recording `plotly-r`'s pre-orjson baseline of 2,062 passes (READ).

Labels: EXECUTED, run and seen; READ, read from a file, cited; INFERRED, reasoned.

## Intent

Claim the expected pass-count change on `tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[plotly-r]` (from 2,117 to 2,062 passes) in the release ledger so the 0.1.8 release pull request (`#149`) passes `gather` and accepts cleanly.

When `plotly 7.1.0` joined the artifact set before `orjson` existed, `plotly-r` measured **2,062 passes** with its eight expected failure classes (`context/release-claims-history.md:484`, READ). When `orjson 3.13.0` was added in 0.1.5, `plotly`'s 55 `orjson`-gated tests ran and raised `plotly-r` from 2,062 to 2,117 passes. After 215 removed `orjson 3.13.0`, run `48877949673` (job `150327581019`, `upstream-release-067`) passed all 8 failure classes with zero new failures and returned `plotly-r` to its exact pre-orjson count of **2,062 passes** (`gather` job `150359536152`, EXECUTED).

## Design

Add a release-ledger claim file (`context/release-claims/216-plotly-r-skips-orjson.toml`) and matching news file (`context/changes/216-plotly-r-skips-orjson.md`) claiming `passes = ["tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[plotly-r]"]` with `fewer` explaining the 55 skipped `orjson` tests.

## Decisions

1. **Ledger-only claim, no code or TOML change.** `plotly-r` has zero new failures and all eight failure-class digests match `accepted.json`. Recording the pass-count drop (`2,117 → 2,062`) in `context/release-claims/216-plotly-r-skips-orjson.toml` lets `gather` accept the 0.1.8 release run without touching `tests/upstream/plotly.toml` or `tests/known_gaps.toml`.

## Scope

- **In:** `context/release-claims/216-plotly-r-skips-orjson.toml`, `context/changes/216-plotly-r-skips-orjson.md`, this specification, and its pull request review.
- **Out:** changing any code, build script, or upstream test configuration.

## Acceptance criteria

1. `context/release-claims/216-plotly-r-skips-orjson.toml` and `context/changes/216-plotly-r-skips-orjson.md` pass all news, ledger, lint, and rules checks (`uv run python release/precheck.py`).
2. `news.reason(news.ledger_claims(Path(".")), "passes", "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[plotly-r]")` returns the 216 reason (non-None).
3. Pull request CI into `dev` is green and the subsequent 0.1.8 release pull request run (`#149`) passes `gather` cleanly.

## Landing notes

- Follows the exact pattern of `214-the-pydantic-r-carrier-moves` during the 0.1.7 release pull request.
