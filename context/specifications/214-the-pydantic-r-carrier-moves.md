# 214: The pydantic-r carrier moves

- **Status:** built 2026-12-05 on `spec/214-the-pydantic-r-carrier-moves`, from `dev` at `eb012454`, not landed. It is the step the class's own comment provides for: the test that carries a failed event loop's report moves when packages join the set, and the class names the test a release run shows carrying it, as its own judge change with its reason, as 196 did for jinja2-r and 212's fix did for pydantic-smoke.
- **Date:** 2026-12-05
- **Owner:** Clay Gendron
- **Kind:** a judge change (`tests/upstream/pydantic.toml`, `tests/known_gaps.toml`, a release ledger file). Not structural: nothing under `src/` or `tests/harness/` changes. No pre-build review: it touches neither the guest's imports or exports, the artifact set nor the build recipe (constitution §5.6).
- **Depends on:** landed: 194 (pydantic's suites and this class), 209 to 212 (the packages whose joining moved the carrier). Blocks: the 0.1.7 release pull request, #145.
- **Research it stands on:** the 0.1.7 release pull request's run 47487470930 on `eb012454`, job 145580185577 (`upstream-release-070`, groups pydantic-core-r and pydantic-r), its failure section (READ). The job log is the source.

Labels: EXECUTED, run and seen; READ, read from a file or a log, cited; INFERRED, reasoned.

## The problem

In run 47487470930, shard `upstream-release-070` failed two checks (READ):

- `test_upstream_class[pydantic-r-no-asyncio-loop]`: `2 finding(s), digest b15aa454ce13: tests/test_deprecated_validate_arguments.py::test_async; -tests/test_deprecated_validate_arguments.py::test_string_annotation`, where its gap holds `2 finding(s), digest 77bd930229c2`.
- `test_upstream_suite[pydantic-r]`: `passed tests/test_deprecated_validate_arguments.py::test_string_annotation, which class no-asyncio-loop says fails; unexpected failed tests/test_deprecated_validate_arguments.py::test_config_title_cls — ExceptionGroup: multiple unraisable exception warnings (2 sub-exceptions)`, and so `RED: 1 accepted pass(es) lost`, the suite check's own pass.

The group's counts were `failed 8, passed 8234, skipped 81, xfailed 20` (READ), and its accepted passes are 8234 (READ, `context/progress/accepted.json`). So one test left the failures and one joined them, and the count of passes did not move.

`test_async` fails on its event loop, as before. Its failed loop's report used to land on `test_string_annotation`. On this set, with 209 to 212's packages in the zip, it lands on `test_config_title_cls` instead, as an exception group of unraisable warnings (READ). That is the move the class's comment names: which test carries the report moves when packages join the set. pydantic-r is release tier, so the post-merge runs of 209 to 212 did not run it, and the release pull request's run is the first to see the move (INFERRED, from the tier).

## Decisions

### 1. The class names `test_config_title_cls` in place of `test_string_annotation`

The class stays node-limited, with two nodes: `test_async`, and the test that carries the report. `test_string_annotation` passes now, and a node-limited class may not hold a test that passes, so it leaves. `test_config_title_cls`'s failure is `unraisable exception warnings`, which the class's match already names. The comment and the reason name the new carrier and say it moves.

### 2. The gap is re-pinned to 2, `2ab77c7b8d49`

The judge's own `class_findings` and `report` give `2 finding(s), digest 2ab77c7b8d49` over the new nodes and the run's two failures (EXECUTED). The accepted digest, `77bd930229c2`, and the run's red digest, `b15aa454ce13`, were reproduced first from the old nodes and the run's one member (EXECUTED), so the members the new gap rests on are the run's.

### 3. No pass count moves

`test_string_annotation` passes and `test_config_title_cls` leaves the passes, so pydantic-r stays at 8234. The group's `passed_digest` moves. That is a fact the record keeps, not a ratcheted row (READ, `tests/harness/plugin.py`). No `passes` claim is needed.

## Intent

The release pull request's run judges pydantic-r's asyncio-loop class on this set, and goes green.

## Design

Data only: one node in `tests/upstream/pydantic.toml` changes, with its comment and reason, and one gap's match moves. The harness reads them unchanged.

## Scope

In: pydantic-r's `no-asyncio-loop` class, its gap and their claims. Out: every other class, the harness, and a move to `collector_moves`, which a node-limited class may not name (its list is its nodes); that is for 0.1.8 to weigh, if the carrier moves again.

## Acceptance criteria

1. The head's judge code reproduces the accepted and the red digests, and gives the new gap over the run's members. EXECUTED (above).
2. `tests/unit/test_upstream.py`, `tests/checks/test_rules.py`, `tests/lint` and `release/precheck.py` are green, or fail only as on `origin/dev`.
3. The news file claims the class check under `changed` and each verdict-bearing file under `[claim.judge]`; the release ledger file carries the release-tier block.
4. The release pull request's next run passes `upstream-release-070`. Not judged here: this pull request's own run judges the normal tier.

## Landing notes

### What is inferred, and what the next run gives

The carrier is the test seen in one run. pydantic-smoke's carrier was the same on Linux and Windows on one set (212's fix), so a set's carrier is taken as fixed for that set. The release tier runs on Linux alone. #145's next run, on this merge, is the first to judge the new gap.
