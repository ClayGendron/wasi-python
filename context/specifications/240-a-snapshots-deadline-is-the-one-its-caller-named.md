# 240: A snapshot's deadline is the one its caller named

- **Status:** drafted 2026-12-18; not built.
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

Not built.
