# Review of 209 — jsonschema, referencing and rpds-py

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** `origin/dev...adef4f51` (merge base `e9f7ce6c`), pull request #139; the specification, its pre-build review, the news file, the release ledger's file, the diff and the run
- **Run:** 47426832416 on `8206523` (82 jobs: 66 success, 14 skipped, `review` red waiting for this file, `ci-status` waiting on it). Its build job reused the set of 47387619546, whose build job built from the pins (READ, the jobs' steps).
- **Re-ran:** `uv run pytest tests/lint` → 14 passed; `uv run pytest tests/unit -n 2 -q` → 15 failed, 3,748 passed, 104 skipped, the 15 root-run rows that fail on `dev` too; `tests/checks/test_rules.py -m "not slow" -n 2` → 151 passed, 5 skipped; by node id `test_rpds_py_carries_the_patches_the_owner_chose`, `test_the_rust_lock_keeps_the_packages_versions`, `test_the_pinned_jsonschema_wheels_require_what_the_set_pins`, `test_source_tree_matches_its_tarball[rpds-py]` → 4 passed (EXECUTED).
- **Box:** 45 minutes (a package, build-class); finished inside it.

## Acceptance criteria against evidence
1. The owner's answers to Decisions 3, 4 and 11 followed; §4.12 amended — met: `decisions.md` holds "Approve all three", "Newer if out, else patch" and the licence answer (READ); the constitution's Status line and §4.12 quote them (READ, the diff). The metaschemas' notice as shipped is Finding 1.
2. Pins match; patches apply; Decision 10's rules seen failing first — met: 11 new pins with their `get` lines; the probes above pass; 47387619546's build job printed `46 passed` for the tree check (READ); seen-failing output is in the worktree's `build/` (READ).
3. Step 52's line, the entropy count, `inits` — met, READ, not only implied: 47387619546's build log has `ok 52_rust: rust: orjson 3.13.0, pydantic-core 2.50.4, rpds-py 2026.9.1, _rust_probe, panic=unwind, 2 kept, 1 dropped, 2 shimmed`; two shimmed is 190's count, unchanged, and step 52 passes only after the `inits` gate. The lock's diff and the one `--precise` are named (READ).
4. Imports and exceptions on both binaries — met for imports (`test_imports_are_wasi_and_the_door_only`, plain and snapshot, three systems, READ, records); the rest INFERRED from the guest checks.
5. The run green on Linux and Windows; suites' groups with measured fuel; classes reasoned; golden job — met for the normal tier, green on 8206523 (READ). Every fuel and byte figure claimed is in its named record (EXECUTED, a search of the records and local streams). `jsonschema-r` has never run in the guest (Finding 4).
6. Two archive builds and `same-bytes` — not met here; §5.7 puts it at the release and the weekly run, as the notes say.
7. Bytes and fuel claimed; the licence sweep — met (READ).
8. Fast tier, lint, `ci-status`, `review`, news file — met but for `review`, which this file answers.

**The moved asyncio classes.** pydantic-smoke's list keeps four members, its match and its counts; the move was seen on Linux and Windows, is green on 8206523, and 212's branch reaches the same list and digest from other packages (READ). An observed membership, not a loosened one. pydantic-r's class turns node-limited: both nodes must still fail or error for the cause every run (`_limited_finding`), and it gains `error` and the never-awaited match because `test_string_annotation` now fails and errors in one run, seen by node id on the PR's set (READ, `build/139-green-r2.txt` and its stream). Both carry claim reasons; nothing is weakened beyond what was seen. The stated cause outruns the evidence (Finding 3).

**The two package-in-zip classes.** Each matches one narrow message, has a gap with its closer and a claim line, and follows pydantic's and scikit-learn's class of that id. Honest.

## Findings, most severe first
1. **Medium: the metaschemas' notice ships SPDX's template line** (`scripts/assemble_artifacts.py:1218-1222`, `:1677-1682`) — `LICENSES/jsonschema-specifications.txt` in the built set reads, after the holder sentence, `Copyright (c) <year> <owner>.` (READ, `build/pr139-set/…/LICENSES/jsonschema-specifications.txt:24`), so the release would carry a placeholder where upstream's copyright line belongs, against §4.12's "their notices are inside the release". Failure: any reader of the wheel's or the release's LICENSES sees an unfilled template for the one third-party notice this change adds. Evidence that closes it, any one: upstream's `LICENSE` pinned at a commit (URL and SHA-256) and shipped as it is; or the template's first line replaced by the holder line the specification READ ("the JSON Schema Specification Authors"); or the owner's answer, by AskUserQuestion, that this text stands until a named change before 0.1.7's tag.
2. **Low: the self-check is stale** (pull request #139's description) — the Windows box is unticked and the gap box says "No gap added or moved", where four gaps are added and two moved; the paragraph on provisional fuel predates the measured figures. Fix text: tick the Windows box, citing 47426832416's 13 Windows judges and `verify`; replace the gap note with "four gaps added (two jsonschema-smoke classes, two package-in-zip), two moved (pydantic's asyncio classes), each closing with limitations"; say the smoke figures are measured in 47387619546 and only `jsonschema-r`'s is provisional.
3. **Low: the asyncio move's cause is written as fact** (`tests/upstream/pydantic.toml:110`; `context/changes/209-jsonschema-referencing-and-rpds-py.md:90`; `context/release-claims/209-jsonschema-referencing-and-rpds-py.toml:24`) — "adding packages to the set moved it", while the landing notes' two strikes show this branch's zip entries alone do not move it. Suggested words: "moved when packages joined the set, on this branch and on 212's; the mechanism is not isolated (INFERRED)". An answer in writing suffices.
4. **Low: `jsonschema-r` has never run in the guest** (`tests/upstream/jsonschema.toml:44-49`, `tests/release_shards.toml`'s `upstream-release-071`) — its fuel, cap, minutes and any guest-only class are a native estimate; with `same-bytes` and Decision 12's `random_get` count it waits for the release-shape run. One node-id run on `build/pr139-set`, as was done for `pydantic-r`, would give its record now. An answer in writing suffices.
5. **Low: stale commit ids in the landing notes** (`context/specifications/209-jsonschema-referencing-and-rpds-py.md:195`, `:295`) — `fe8a656` and `9baa34d` are pre-rebase (on the branch: `fe1aa08c`, `cb393fd2`), and the merge base is `e9f7ce6c`, not `cac6956c`. Context only.

## Constitution checks
- §4 constraints: 4.1 holds (two patch files, MANIFEST `recipe` hashes equal to the files', the news file's line, 0001's pull request drafted, 0002's facts sheet naming upstream's move, the tree check at 46). 4.2 to 4.6 hold. 4.7 holds: `recipes/rpds_package_init.py` is our own. 4.9, 4.10 hold. 4.12: the owner's approval is recorded and quoted; the notice's text is Finding 1. 4.13 holds.
- §7 never-do list: nothing tripped; the constitution's amendment carries the owner's recorded answer.
- Structure (4a): nothing under `src/`; not structural, as its Kind line says.
- `.github/` and `release/` (4b): `.github/workflows/release.yml` changes only the three zero-patch steps (the build job on a source run and the two rebuild jobs): a comment and the required count from `^45 passed` to `^46 passed`. No permission, token or selection changes; nothing under `release/`.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Finding 1 — fixed in `82a10f6a`: `metaschemas_bsd_3_text()` writes `Copyright (c) the JSON Schema Specification Authors.` in place of SPDX's template line, and stops unless the pinned text has exactly one. Confirmed: on the pinned download the text opens with the holder line (EXECUTED); ruff clean, `test_artifact_rules.py` and `test_scan.py` pass. The next run on the pushed head rebuilds the set and judges it; upstream's year line stays unread, as the landing notes say.
2. Finding 2 — answered: the description is updated before the push (the author's word; read on the pushed pull request).
3. Finding 3 — fixed in `82a10f6a`: `pydantic.toml`'s reason, the news file's claim and the ledger's now say the move came when packages joined the set and the mechanism is not isolated (INFERRED). Membership, match and digests unchanged. Confirmed.
4. Finding 4 — answered in writing in the landing notes: the owner's release-shape run measures `jsonschema-r`, claimed in the ledger. Accepted.
5. Finding 5 — fixed in `82a10f6a`: `fe1aa08c`, `cb393fd2` and the rebase onto `e9f7ce6c`. Confirmed.

Round 2 (re-ran on `82a10f6a`): `tests/lint`, `tests/unit/test_artifact_rules.py` and `tests/unit/test_scan.py` → 650 passed; `tests/checks/test_rules.py -m "not slow"` → 151 passed, 5 skipped; `ruff check scripts tests` clean (EXECUTED).

## Verdict
Lands on `82a10f6a`: Medium 1 is fixed in code and read, the Lows are fixed or answered, and the pushed head's run must be green, with only `review` waiting, before the merge.
