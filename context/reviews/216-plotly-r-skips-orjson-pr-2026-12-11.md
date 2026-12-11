# Review of 216 — plotly-r skips orjson tests

- **Date:** 2026-12-11
- **Reviewer:** an agent, a fresh sub-agent of v1/default/jetski_remote_agents_3p_devbox/7af54a64-b43f-48cc-a02b-b789f511b0c8; not the author
- **Reviewed:** origin/dev..HEAD (`b6e3f67..9e836de`, 3 files under `context/`)
- **Run:** 48877949673 (0.1.8 release run gather job 150359536152, upstream-release-067 job 150327581019); PR CI pending
- **Box:** 25 minutes; finished within box
- **Re-ran:** `PYTHONPATH=tests uv run python -c 'from pathlib import Path; from harness import news; print(news.reason(news.ledger_claims(Path(".")), "passes", "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[plotly-r]"))'` → printed `216: removing orjson 3.13.0 in 215 caused plotly's 55 orjson-specific tests to skip, returning plotly-r from 2,117 to its exact pre-orjson count of 2,062 passes (0 new failures; run 48877949673, job 150327581019)`, exit 0; `uv run pytest tests/lint/test_writing_conventions.py -q` → 12 passed, exit 0; `uv run pytest tests/unit/test_news.py -q` → 52 passed, exit 0; `uv run python release/precheck.py --plan-only` → exit 0 (waits only on this review file)

## Acceptance criteria against evidence

1. **News, ledger, lint, and rules checks pass** — met (EXECUTED): `tests/lint/test_writing_conventions.py` (12/12) and `tests/unit/test_news.py` (52/52) pass; `release/precheck.py --plan-only` exits 0, waiting only for this review file. `git diff origin/dev..HEAD` confirms only `context/specifications/216-plotly-r-skips-orjson.md`, `context/release-claims/216-plotly-r-skips-orjson.toml`, and `context/changes/216-plotly-r-skips-orjson.md` changed.
2. **`news.reason(news.ledger_claims(Path(".")), "passes", "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[plotly-r]")` returns the 216 reason** — met (EXECUTED/READ): returns the non-None 216 reason verbatim. `context/release-claims-history.md:484` confirms `plotly-r`'s pre-orjson baseline of `2,062 passes` (167), and `context/progress/accepted.json:10678` confirms the current accepted count of `2,117` (`2,117 - 2,062 = 55`).
3. **PR CI into `dev` is green and 0.1.8 release PR (`#149`) passes `gather`** — pending (INFERRED): PR CI has not run yet; `plotly-r` is release-tier, so `#149`'s next run after merge is the first to exercise this ledger claim.

## Findings, most severe first

None.

## Constitution checks

- **§4 constraints:** hold — zero changes to `src/`, `recipes/`, `scripts/`, `tests/`, pins, or patches; no code files touched.
- **§7 never-do list:** nothing tripped — no check or allowance weakened, no lost pass cleared; the release-ledger claim records an expected pass-count return (`2,117 → 2,062`) caused by 55 skipped `orjson`-gated tests after 215 removed `orjson`.
- **News file and claims:** `context/changes/216-plotly-r-skips-orjson.md` claims `passes` for `test_upstream_suite[plotly-r]`, `units = 0`, and `[claim.judge]` for `context/release-claims/216-plotly-r-skips-orjson.toml`, matching the sole verdict-bearing file added.
- **Structure (4a):** not structural — zero `src/` changes; no rubric row (R1–R8) affected.
- **Workflows and release (4b):** zero `.github/` or `release/` changes; CI selection, refusals, and tokens are untouched.

## Disposition

None.

## Verdict

Lands: the diff adds only the 216 specification, news file, and release-ledger claim, `news.reason` resolves the `plotly-r` claim matching the `2,117 → 2,062` pre-orjson baseline (`context/release-claims-history.md:484`), all local lint/news/precheck probes pass, and zero code, test, or workflow files change.
