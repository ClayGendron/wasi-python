# Review of 214 — The pydantic-r carrier moves

- **Date:** 2026-12-05
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `eb012454..39b48afa`, one commit (trailer Claude Opus 5.5), with `tests/harness/upstream.py`'s class code and node rules, `scan.py`'s `digest` and `report`, and the job log of run 47487470930, job 145580185577 (`upstream-release-070`).
- **Run:** none of this head was read. pydantic-r is release tier, so this pull request's own run (normal tier) does not judge the change. #145's next run is the first to judge the new gap.
- **Re-ran** (EXECUTED):
  - The judge's own `class_findings` and `scan.report`: old nodes → `77bd930229c2` (accepted); `test_async` alone against them → `b15aa454ce13` (the run's); new nodes → `2ab77c7b8d49`. The suite's two logged findings give the log's `8f65dfbb9e92`, so `ExceptionGroup: multiple unraisable exception warnings (2 sub-exceptions)` is the whole reason read, and `_limited_finding` with the class's match takes it as a member.
  - `uv run pytest -n 2 tests/unit/test_upstream.py tests/checks/test_rules.py tests/lint` → 274 passed, 5 skipped; exit 1 only from 5 blocked rows (git history, artifact dir, prior-art clones).
  - `uv run python release/precheck.py` → ruff, mypy, rules, lint ok; unit 15 failed (14 in `test_build_progress.py`, and `test_runner_grants.py::test_the_walk_judges_links` as root), the same 15 as at `eb012454` by node id; the plan waited only for this file.
- **Box:** 25 minutes; about 35 used. Not structural, no `-spec` review needed; I agree.

## Acceptance criteria against evidence

1. **Digests reproduced.** Met, EXECUTED. `2ab77c7b8d49` admits exactly the two new nodes as members.
2. **Tests and precheck as on `dev`.** Met, EXECUTED. The nodes are sorted and unique; no other class or `collector_moves` names them; no list file exists for the class.
3. **Claims.** Met, READ. All three verdict-bearing files (`paths.py:415`) are under `[claim.judge]`; `changed` names the class check; the ledger block has the claim shape. No `passes` claim is right: the log's `passed 8234` equals `accepted.json:10665`, and `passed_digest` is a fact, never ratcheted (`plugin.py:387`), compared only between systems in one run (`gather.py:521`).
4. **#145's next run passes `upstream-release-070`.** Not judged here, as the specification says.

**Writing rules** (READ). The comment names no specification or `context/` path. The changelog entry is 49 words, lead, fact, link last.

**The design** (INFERRED). Swapping the node keeps the class strict: both tests must fail for its cause every run. `collector_moves` would survive the next move but drop passing carriers from the count, a `fewer` claim and an owner's choice; too much for a release blocker. This is the third carrier in three sets (finding 3).

**What is inferred.** (a) The merge changes no build input, so #145's rerun sees the same set. (b) A set's carrier is fixed from run to run (212's one digest on two systems); I did not establish whether the guest's hash seed is fixed for these suites. (c) 0.1.7's `bump` and `date` have run, and #145 reads every ledger file, so the claim reaches the release.

## Findings, most severe first

1. **The self-check has the Windows box unticked and an incomplete precheck account** (#146's description). Low. The Windows legs box is empty "until this pull request's run is read". The description says the precheck fails 14 tests. It fails 15: `test_runner_grants.py::test_the_walk_judges_links` also fails, as root, the same way on `dev`. Fix text: tick the box once the run's Windows legs are read, and change "14 tests" to "14 tests, and `test_runner_grants.py::test_the_walk_judges_links` as root".
2. **The changelog line will read wrongly in 0.1.8's notes** (`context/changes/214-the-pydantic-r-carrier-moves.md:7`). Low. 0.1.7's `bump` has run, so this line first appears in 0.1.8's section. There, "the new packages moved it" reads as 0.1.8's packages. Fix text: "the packages 0.1.7 added moved it". It touches only `context/`.
3. **The deferred design has no roadmap line** (`context/specifications/214-the-pydantic-r-carrier-moves.md`, Scope). Low. Scope leaves the move to `collector_moves` "for 0.1.8 to weigh, if the carrier moves again". No line in `context/roadmap.md` holds it. The carrier has now moved in each of three sets. So the next package that joins can turn the release shard red again, at release time. Fix text for the roadmap's 0.1.8 section: "pydantic-r's `no-asyncio-loop` carrier moved in each of three sets (194, 209, 214); weigh an ordinary class with `collector_moves` naming its carriers, with the owner's choice on counting their passes, as jinja2-r's (182, 196)." It touches only `context/`.

## Constitution checks

- §4: nothing under `src/`, no artifact, recipe or patch. The comment gives its reason in words.
- §7: no check is weakened. One node is swapped for the test the run saw carrying the report. The class still claims only failed or error outcomes that match its causes, and never a pass. The lost suite pass is not cleared by a reason: the judge change makes the suite row pass again on the same 8,234 passes. It is its own claimed change. The trailer is Claude Opus 5.5.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. —
2. —
3. —

## Verdict

Lands on `39b48afa`: the judge reproduces the accepted, red and suite digests and gives the new gap over the run's members, the passes stay 8,234, the claims are whole, and the three Lows are write-ins; no run of this head was read, and #145's next run is the first to judge the gap.
