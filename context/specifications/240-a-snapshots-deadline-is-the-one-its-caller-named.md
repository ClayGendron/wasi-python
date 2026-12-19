# 240: A snapshot's deadline is the one its caller named

- **Status:** drafted 2026-12-18; built 2026-12-18 and landed on `wasiverse-build`.
- **Owner:** Clay Gendron
- **Kind:** a fault in the front door's options. Not structural. No guest, artifact set or build recipe changes.
- **Depends on:** 238.
- **Research it stands on:** `../research/2026-12-18-the-night-of-milestones-2-and-3.md`, section 5, "Known faults left in the code" (READ).

## Intent

`make_snapshot` with an explicit deadline of 60 seconds runs for up to 600. A session's default deadline is 60 seconds and a snapshot's is 600, and the front door tells "the caller named 60" from "the caller named nothing" by comparing the value to 60. A caller who names 60 is read as naming nothing.

## Decisions

1. **The front door knows whether a deadline was named.** The options a snapshot is made from say "not named" as a value of their own, never as a number that means it. The builder chooses the smallest change to `SessionOptions` or to `make_snapshot`'s own argument that does this, keeps `SessionOptions::default()` meaning what it means today for a session, and reports the shape. A public field's type may change: the crate is unreleased.
2. **Every library sends what its caller named.** Python and Node send a named 60 as 60 and an omitted deadline as not named, as 235 made Python do for a session.
3. **Any other limit read the same way is fixed the same way.** The builder greps the front door and both bindings for a default compared against a value to mean "unset", and reports each one it finds; it fixes those that are the same fault.

## Design

```
crates/wasiverse/src/options.rs, session.rs   a deadline that is named or not, never guessed from its value
crates/wasiverse-py, crates/wasiverse-node    send a named deadline as named
crates/wasiverse/tests/sessions.rs            the check
```

## Scope

In: the front door's options for a snapshot, both bindings' conversion of them, and their tests. Out: every other default; the session's phases.

## Acceptance criteria

1. A Rust test makes a snapshot with a named deadline of 60 seconds and holds that the deadline the engine is given is 60, and with none named that it is 600. Seen failing first. It counts no wall-clock time.
2. The same through Python and through Node, by the read-back the binding already offers the checks or by an equivalent that counts no time.
3. `tests_wasiverse`, both conformance suites, the Node and Bun test files, `cargo test --workspace`, clippy, fmt, the declared Rust version, `ruff`, `mypy --strict python/wasiverse` and `tests/lint` are green.

## The owner's choices

None open.

## Landing notes

Built 2026-12-18 by a sub-agent (Claude Opus) of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh in a worktree, read by that session, and brought to `wasiverse-build` by cherry-pick; landed by direct commit. No pull request, no news file and no CHANGELOG line, by the owner's ruling of 2026-12-16 for this work.

- **Commits.** `c940a9c0`, the build. `a874fca1`, the merge's fix commit, touches nothing of this specification.
- **The shape.** `SessionOptions.deadline` is `Option<Option<Duration>>`, as `TurnOptions` has it. `None` means the caller named nothing. `Some(None)` lifts the limit. `turn_deadline()` gives 60 s when nothing is named, and `snapshot_deadline()` gives 600 s. `make_snapshot` asks `snapshot_deadline()`.
- **A Rust caller's code changes meaning.** `deadline: Some(d)` no longer compiles and becomes `Some(Some(d))`. `deadline: None`, which lifted the limit before, compiles and now means the default minute. Write `Some(None)` to lift it. The crate is unreleased. The release's notes say this line.
- **Decision 3's grep.** The builder read every place under `crates/wasiverse/src` where an option is compared with its default and found this one alone. The reviewer's own grep agreed.
- **Seen failing first.** The unit test in `front_door.rs`: a named 60 s gave 600 s.
- **Not seen failing first.** `sessions.rs::a_snapshots_deadline_is_the_one_its_caller_named_or_ten_minutes`, which could not compile before the change; Python's and Node's read-backs (`native_settled_limits(snapshot=True)`, `snapshotDeadlineMs`), which did not exist.
- **Criterion 1 is met by its equivalent.** The Rust tests read the deadline `make_snapshot` resolves and do not make a snapshot. The step from `with_snapshot_deadline` to the engine's limit is read, not tested (the review's first Low). A test that made a snapshot and waited a minute would count wall-clock.
- **Tests changed.** `refusals.rs`: a zero deadline is `Some(Some(ZERO))` and the lifted one `Some(None)`. The defaults test in `options.rs`: a session's deadline defaults to not named and resolves to 60 and 600.
- **Out of scope, seen.** Python's `make_snapshot` has `fuel=None` and not the unset marker. It does no harm while the front door's default fuel is none.
- **Review.** `../reviews/240-a-snapshots-deadline-is-the-one-its-caller-named-pr-2026-12-18.md`: "Lands", three Lows answered here.
- **Gates on the merged tree** at `a874fca1`: fmt, clippy and the 1.97.0 check pass; `cargo test --workspace` 278 passed, 3 ignored; `tests_wasiverse` 876 passed, 289 skipped; conformance 35 cases through Rust, Python, Node and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 16 case runs with 13 skipped as not built here; the Node and Bun test files pass; ruff, `mypy --strict` and `tests/lint` (14) are green; the fast slice of the legacy parity run, 47 passed.
- **CI.** Run 50413385272 on `e31491db` is red: its lint job, and no other but the summary that reads it, failed, because it refused three review files whose paragraphs ran over one line (239's, 242's, and 245's pre-build review). The commit that carries the glossary change puts them on one line each, and its run, 50419614593 on `8a0d8398`, is green.
