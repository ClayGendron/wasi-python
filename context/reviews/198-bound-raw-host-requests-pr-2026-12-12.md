# Review of 198 — Bound raw host requests

- **Date:** 2026-12-12
- **Reviewer:** an agent (Antigravity), a fresh sub-agent of v1/default/jetski_remote_agents_3p_devbox/a615bed8-b6ad-4b5a-88ae-d11e63d4bf15; not the author
- **Reviewed:** `9822cde..40c19b7` (`40c19b7aa3260e890238feafa7e72b36ea4fb87e`, 15 files, +243/-15)
- **Run:** 48920244099 (gather job 150463676547: 1,310/2,484 pass, 145 gap, 6 blocked, 0 fail, 1,023 deselected; unit suite 4,831/4,941, 110 skipped; all 11 Windows shards, all 32 Linux shards, `quick`, `verify`, and docs build 48920244017 passed; only `review` and `ci-status` failed for the missing review file)
- **Box:** 25 minutes; finished within box
- **Re-ran:** `uv run pytest tests/unit/test_runner_tools.py::test_raw_request_limit_precedes_the_copy tests/unit/test_runner_tools.py::test_raw_request_limit_arguments tests/unit/test_lifecycles.py::test_a_checked_call_is_frozen_with_every_field_required tests/checks/test_rules.py::test_no_function_is_over_eighty_lines -q` → 4 passed, exit 0; `uv run pytest tests/checks/test_rules.py -q` → 151 passed, 5 skipped (local prerequisites only), 0 failed; `uv run pytest tests/lint -q` → 14 passed, exit 0; `uv run python release/precheck.py --plan-only` → exit 0

## Acceptance criteria against evidence

1. **The raw door refuses an oversize frame without a read, response allocation or callback; equality, zero and the opt-out are covered** — met (EXECUTED/READ): `_door` (`src/wasi_python/_call.py:1331-1337`) masks `ptr` and `length` to unsigned 32-bit, checks memory bounds, then refuses `admit is None and max_host_request_bytes is not None and length > max_host_request_bytes` with `HOST_FAULT` before `memory.read`, `home.call`, or `host_alloc`; `test_raw_request_limit_precedes_the_copy` passed locally and in run 48920244099, asserting `(memory.reads, seen, caller.next) == (0, [], 2048)` on oversize, admission on equality, `0` admitting only empty requests, and `None` removing the cap.
2. **Each public entry point validates its argument before running guest code; the public API page and its snapshot include the option and the new default** — met (EXECUTED/READ): `Defaults.host_request_bytes` defaults to `1 << 20` and validates in `__post_init__`; `run`, `run_async`, and `Session` forward `max_host_request_bytes` through `_entry._Given` to `_entry._checked` and `_raw_request_limit` before any runtime work; `test_raw_request_limit_arguments`, `tests/public_api.txt`, `docs/reference/python-api.md`, `tests/checks/test_rules.py`, and docs build 48920244017 all pass.
3. **An ordinary callback's request and answer still cross the door with a bounded call and the callback runs on its home thread** — met (EXECUTED/READ): `test_each_entry_limits_raw_host_requests` passed across `run`, `run_async`, `Session.run`, and `Session.run_async` (including opening-time default capture after restoring process defaults) on Linux and Windows in run 48920244099; `_Call.__init__` still passes `home if admit is None else None` to `_door`, and `test_host_functions_run_on_the_callers_thread` passed on Linux and Windows in run 48920244099.

## Findings, most severe first

1. **Low: Stale landing notes and dangling review link in spec 198** (`context/specifications/198-bound-raw-host-requests.md:3,37`) — After rebasing onto `dev` (`9822cde`, head `40c19b7`), the specification still names pre-rebase base `a85cac7f`, links to the absent file `../reviews/198-bound-raw-host-requests-pr-2026-11-17.md`, and cites pre-rebase commit `29981e7f` and runs `44235027050` and `44318019012`. Failure: clicking the review link hits a missing file, and the landing notes do not record the green run `48920244099` on `40c19b7`. Fix text: update line 3 to `built on spec/198-bound-raw-host-requests from dev at 9822cde` and line 37 to cite `[independent review](../reviews/198-bound-raw-host-requests-pr-2026-12-12.md)` and run `48920244099` on `40c19b7` (1,310 goal passes, 0 failures, 4,831 unit passes, all 11 Windows shards green).
2. **Low: Stale Windows-run citation in PR #126 self-check** (PR #126 description) — Every self-check box is checked, but the Windows-legs item still cites pre-rebase run `44318019012` (1,263 goal passes, 4,786 unit passes) instead of run `48920244099` on head `40c19b7`. Failure: the self-check records an older head's run rather than the newest run on the PR head. Fix text: update the Windows bullet in the PR description to cite run `48920244099` (1,310 goal passes, 0 failures, 4,831 unit passes, all 11 Windows shards passing).

## Constitution checks

- **§4 constraints:** hold — §4.4 unchanged (no third guest import; door ABI unchanged; tool and display admission remains owned by `admit`), §4.15 strengthened (raw `host=` now defaults to a 1 MiB cap checked before reading guest memory; `make_snapshot` inherits the bound via `Session`), §4.13 green (`quick` and all judge shards pass).
- **§7 never-do list:** nothing tripped — no upstream source patched, no import added, no check weakened, no unexecuted result claimed.
- **News file and claims:** `context/changes/198-bound-raw-host-requests.md` claims the new check (`test_each_entry_limits_raw_host_requests`), `units = 2`, `tests/public_api.txt`, `tests/unit/test_lifecycles.py`, and the `LONG_FUNCTIONS` raises in `tests/checks/test_rules.py` (`runner.py:run` 183→188, `run_async` 195→200, `Session.__init__` 189→194, `_call.py:_instance` 146→147, each verified exact by AST); run 48920244099 has zero unclaimed `GROWTH` rows.
- **Structure (4a):** not structural — improves R2 Safety without adding a concern, lifecycle flag, module-level mutable, test seam, platform branch, private wasmtime API use, or new function over 80 lines (only four existing `LONG_FUNCTIONS` entries grew and are claimed).
- **Workflows and release (4b):** no files changed under `.github/` or `release/`.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Low 1 (stale spec 198 landing notes and dangling review link) — fixed in this `context/`-only commit: `context/specifications/198-bound-raw-host-requests.md` now cites `dev` at `9822cde`, `[independent review](../reviews/198-bound-raw-host-requests-pr-2026-12-12.md)`, and run `48920244099` on `40c19b7`.
2. Low 2 (stale run citation in PR #126 description) — fixed in the PR #126 description to cite run `48920244099` on `40c19b7`.

## Verdict

Lands: the implementation bounds raw `host=` requests before reading guest memory across `run`, `run_async`, and `Session` with opening-time default capture, every acceptance criterion and claim is verified against run 48920244099 and local probes, and only two non-blocking Low documentation/PR-text updates stand.
