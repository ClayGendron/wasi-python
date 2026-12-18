# Review of 240 — A snapshot's deadline is the one its caller named

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** `7e62c5c5` over `39806903`, on branch `wt/tool-waits`, read whole with `git show`
- **Run:** none. This lands by direct commit to a build branch by the owner's ruling, so there is no pull request run to read.
- **Re-ran:** `cargo test -p wasiverse --test sessions a_snapshots_deadline` → 1 passed, exit 0. `cargo test -p wasiverse --lib snapshot_deadline` → 1 passed, exit 0. `pytest tests_wasiverse/test_runner_and_limits.py` (with `test_tools_results_output.py` and `test_crate_layers.py`) → 53 passed. `node test/node_bun.test.mjs` → 40/40, `a_snapshots_deadline_is_the_one_its_caller_named` among them. I also probed `native_settled_limits` and `snapshotDeadlineMs` by hand (below). Box: 25 minutes.

## Acceptance criteria against evidence
1. A Rust test names 60 s and gets 60, and names nothing and gets 600. It counts no time. **Met, with a Low (finding 1).** EXECUTED: `sessions.rs::a_snapshots_deadline_is_the_one_its_caller_named_or_ten_minutes` and `front_door.rs::snapshot_deadline` pass. READ: the unit test drives `with_snapshot_deadline`, which `make_snapshot` calls (`front_door.rs:533`). That function's `Some(snapshot_deadline())` reaches the engine through `lower_session`'s `turn_deadline()` (`session.rs:124`, `:146`). Neither test makes a snapshot. "Seen failing first" is the author's claim (a named 60 gave 600). It is INFERRED to be true, because the old body compared the value with the default.
2. The same through Python and Node, by read-back. **Met.** EXECUTED probe: `native_settled_limits({}, snapshot=True)` gives 600.0, `{"deadline_s": 60.0}` gives 60.0, and `{"deadline_s": None}` gives None. With `session=True`, `{}` still gives 60.0. For Node, `snapshotDeadlineMs({})` and `({deadlineMs: undefined})` give 600000, `60000` gives 60000, `null` gives null, and `0` is refused as not positive. READ: Python's `make_snapshot` leaves `deadline_s` at `_UNSET`, and `_validate._check_limits` drops it (`_validate.py:292`). So an omitted deadline is still not named, and `deadline_s=None` is still "no limit". Node's `index.cjs` passes `deadlineMs: o.deadlineMs`, and an undefined value reaches Rust as an absent key (EXECUTED above).
3. The gates are green. **Partly checked.** EXECUTED: the files above. NOT RUN by me: the whole workspace, clippy, fmt, 1.97.0, ruff, mypy, `tests/lint` and the conformance suites. I take those from the builder's report.

Other claims I tested:
- `None` is resolved in exactly one place for each use. READ: `SessionOptions::turn_deadline` uses `Defaults::default().deadline_s`, and `snapshot_deadline` uses `SNAPSHOT_DEADLINE`. The other readers either flatten for the zero check only (`Limits::of_session`) or go through `turn_deadline`. The front door and both bindings have no other test of a default against its value. I grepped for `== …default()` and `== d.` and found none (READ).
- A caller can still lift the limit with `Some(None)`, and can still name exactly 60 or 600 with `Some(Some(d))`. EXECUTED through the read-backs and the unit test's loop over 5, 60 and None.
- `snapshotDeadlineMs` is not public. READ: it is not in `index.d.ts` or in `index.cjs`'s exports. Only the raw `.node` module has it, as with `stagedBytesLimit`.
- Changed tests are at least as strict. READ: in `refusals.rs`, `None` became `Some(None)` and `Some(ZERO)` became `Some(Some(ZERO))`, which keep their meaning. The single `options.rs` assertion became three, and the old one is kept as `turn_deadline() == run.deadline`.

## Findings, most severe first
1. **Low: the Rust check reads the options, not a snapshot made** (`crates/wasiverse/tests/sessions.rs:409`). The criterion asks for a test that "makes a snapshot". The test reads `snapshot_deadline()`, and the unit test reads `with_snapshot_deadline`. The step from there to the engine's `cfg.deadline` is read, not tested. Failure: a later change to `make_snapshot` that stops calling `with_snapshot_deadline` keeps both tests green. Fix: answer this in the landing notes as the equivalent the criterion allows, or add a one-line `#[cfg(test)]` read-back of the deadline `make_snapshot` hands `lower_session`.
2. **Low: Decision 3's grep is not yet reported** (`context/specifications/240-a-snapshots-deadline-is-the-one-its-caller-named.md`, Landing notes). The decision asks the builder to report each default-compared-as-unset it finds. Fix: in the landing notes, name the patterns grepped and say that none was found beside this one, which matches my own grep.
3. **Low: a Rust caller's code breaks quietly in meaning, not only in type** (`crates/wasiverse/src/options.rs:421`). Old code that wrote `deadline: None` to lift the limit now compiles and means "the default minute". Failure: an embedder upgrading from an earlier build gets a 60 s turn where they had none. The crate is unreleased, so this is a note only. Fix: one line in the landing notes or the CHANGELOG at release: "`SessionOptions.deadline: None` now means the default; write `Some(None)` to lift it."

## Constitution checks
- §4 constraints: there is no new `unsafe`, dependency, static or lock. Code comments name no specification. Not structural, which is right. Public names: `turn_deadline` and `snapshot_deadline` are new Rust methods, documented in `docs/wasiverse/rust.md`. The doc sentence keeps the writing rules.
- §7 never-do list: nothing tripped. No check was weakened.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. Answered in the landing notes: the criterion is met by its equivalent, and the step from the resolved deadline to the engine's limit is read. A test that made a snapshot and waited a minute would count wall-clock.
2. Answered in the landing notes: the builder's read and the reviewer's grep both found this place alone.
3. Answered in the landing notes: `deadline: None` now means the default, and `Some(None)` lifts the limit. The release's notes carry the line.

## Verdict
Lands: a named minute now reaches a snapshot as a minute through Rust, Python and Node, and three Lows are left for the landing notes.

## Reading of the merge (`a874fca1`)

Reader: an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author of any of the five commits.

- EXECUTED: `git show c940a9c0` against `7e62c5c5`, with hunk headers and `index` lines dropped. The only difference is two context lines of `front_door.rs`'s `use` block, which 239 changed. The change itself is the same.
- READ: 239 adds `Snapshot::of` and the crate's own types in the same files. It does not touch `deadline`, `with_snapshot_deadline` or `make_snapshot`'s options. The `Option<Option<Duration>>` change compiles with 239's tests (EXECUTED below).
- EXECUTED: `cargo test -p wasiverse --test sessions` 23 passed (with `a_snapshots_deadline_is_the_one_its_caller_named_or_ten_minutes`); `--test reader_surface` 9 passed.

Findings:
1. Accepted as answered. The answer argues against a wall-clock test, which the finding did not ask for; a `#[cfg(test)]` read-back was the other way. `make_snapshot` calls `with_snapshot_deadline` in one place (`front_door.rs:540`, READ), so the risk is small and the note is honest.
2. Accepted as answered.
3. Accepted as answered.

No new finding.

Lands: the pick carries the reviewed change, and 239's types sit beside it without conflict.
