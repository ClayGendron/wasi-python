# Review of 237 — The front door refuses a bad call before any work

- **Date:** 2026-12-18
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** round one, the working tree over 0fac55c, before its commit (`git diff HEAD`, seven files, and the untracked `crates/wasiverse/tests/refusals.rs` and specification), against specification 237, `AGENTS.md` and this folder's README. Round two, `899114f`, the build with the round's fixes and the specification's Kind line and Decision 2, plus its uncommitted Status and Landing notes: the head I sign.
- **Run:** none yet. This branch has no pull request; the push's CI run is read after the push. No run dispatched, no `gh`.
- **Box:** 25 minutes; exceeded for the probes.
- **Re-ran:** (EXECUTED, Rust 1.100.0) `cargo test -p wasiverse` → every binary green, `refusals.rs` 10 passed; `cargo fmt --all --check` → clean; `cargo clippy --workspace --all-targets -- -D warnings` → clean; `node test/node_bun.test.mjs` with the addon built from this tree → 38/38. Round two: `cargo test -p wasiverse --test refusals` on `899114f` → 10 passed. Round one: three probes through the installed wheel and `build/artifacts`: the native door's `start`, `open_session` and `make_snapshot`, and the public `run`, `open_session` and a turn, with the `loaded` and `compiled` counters read across each call.

Labels: EXECUTED, I ran it; READ, I read it; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. Each row has a Rust test of its code and words — met (READ `refusals.rs`, EXECUTED). Every row is there, A75 for a run, a session and a turn. "Seen failing first" is INFERRED from `git show HEAD:` of the three source files: each was accepted, failed in the engine, or answered "not installed" or a zip's read error. No test reads the counters (finding 6).
2. The store-less rows — met (READ, EXECUTED). Python over an empty store gives the cwd, `PWD`, library-folder and `/a/../b` refusals; `bare` and `quiet`, not in the store, give the sessions and snapshots refusals before a missing zip is read. At HEAD these were NOT_INSTALLED or the zip's error (INFERRED from HEAD's order).
3. The order of Decision 2 — met (READ, EXECUTED). The code puts the name, then sessions or snapshots, then Python's options, then the rest. A `jq` session with a gate and no tools, results with a host, idle 0 or memory 0 answers NOT_SUPPORTED (probe). So "no sessions" comes before tools, results and idle; the builder's report says the reverse in its point 5, wrongly. Two refusals of `start` still precede the name (finding 2).
4. Nested grants, a store grant and a mount beside a grant still accepted; existing tests unchanged — met (EXECUTED; `git status` shows no existing crate test changed).
5. The Node test of three refusals with codes — met (EXECUTED, 38/38).
6. `tests_wasiverse` 814 passed, 289 skipped — READ from the author's run on `899114f`, not re-run.
7. Conformance through four hosts — READ from the author's run on `899114f`, not re-run.
8. fmt, clippy — EXECUTED in round one. On `899114f`, `cargo test --workspace` (270 passed), fmt, clippy, Rust 1.97.0, ruff, mypy and `tests/lint` — READ from the author's run.

**Every path in front of the refusals** (READ). `Started::new` is called only by `start` and `start_wasm`, and `lower::mounts` only by `Started::new` and `lower_session`. `lower_session` is called only by `Session::open` and `make_snapshot`, both after `refuse`. A start from a snapshot, every form of `make_snapshot`, and `snapshot_after_a_turn` pass through `refuse_program_call`. The command and both bindings call only the public entries. Every check taken out of the four functions is now in `refuse_options` or `refuse_program_call`, with its words.

**No work** (EXECUTED). Against installed Python, refused calls left `loaded` and `compiled` unmoved: a session with memory 0, an env key `A=B`, a relative grant; `make_snapshot` from code with two grants at one path, from packages with 5 GiB, and from all packages with an unserved cwd. An accepted start then showed `loaded` +1. No folder is made (READ: `lower::root` runs only in `Started::new` and `lower_session`).

**Still accepted** (EXECUTED). `memory_bytes` of exactly 4 GiB, an empty env value, and a mount at `/` without a root. No binding passes 0 or an empty value to mean unset (READ: both bindings send `None`, and the command refuses 0 itself).

**Code rules** (EXECUTED grep, READ). No specification or `context/` path in a code file. No `unsafe`, new dependency or global. The longest new function is 39 lines. `INVALID` and `INVALID_GRANT` both give Python `ValueError`.

Could not check: Windows, macOS, `js` and `perl` (not staged), and HEAD's wheel side by side (HEAD's answers are INFERRED from its code).

## Findings, most severe first

1. **Low: a Python caller does meet new refusals** (`crates/wasiverse/src/options.rs:531`, with `crates/wasiverse-py/src/front.rs:524`). Seconds that round to 0 ns pass Python's `> 0` check and are now refused. The specification's Kind line says no Python caller sees a change. Failure, EXECUTED through the public API: `wasiverse.run("python", ["-c","print(1)"], deadline_s=1e-12)`, `wasiverse.open_session("python", lifetime_s=1e-12)` and a turn's `deadline_s=1e-12` each raise `ValueError: … must be positive, or None for no bound`; at HEAD the first ran and stopped at its deadline (INFERRED). The builder named the run's deadline; the lifetime and the turn are the same case. Fix text, in the Kind line: "A Python caller sees one change: a `deadline_s` or `lifetime_s`, of a run, a session or a turn, so small it rounds to zero nanoseconds is refused as zero."
2. **Low: two pure refusals of `start` come before the name** (`crates/wasiverse/src/front_door.rs:417` and `:423`). Decision 2 puts the unknown name first, and `refuse_program_call`'s doc comment does not list these two. Failure, EXECUTED: `start("nope", …, entrypoint="reactor")` and `start("nope", …, allow_host_door=True)` answer INVALID, not UNKNOWN_PROGRAM. Fix text: move the two after `refuse_program_call`, or say in the landing notes, with the order, that a run's module-only options come before the name.
3. **Low: the early cwd check is stricter than the late one** (`crates/wasiverse/src/lower.rs:590`). The early list is the root, the grants and the mounts. The engine's late list also holds Python's home, `/tmp/.home-wasiverse`, a mount the front door adds with `MountSpec::new` (`program.rs:539`), so it counts as served. Failure, EXECUTED: the native door's `start("python", …, cwd="/tmp/.home-wasiverse")` with no root is refused; at HEAD the late check served it (INFERRED from `wasiverse-core/src/session.rs:181`, `step.rs:718`). The early answer is the documented rule ("a runtime's built-in mount does not serve one"), and Python refuses it too. Fix text, in the landing notes: "The early check does not count Python's home as serving a cwd. The late one does, so a Node or Rust caller can no longer start in it."
4. **Low: an empty root path takes a different code from an empty grant host path** (`crates/wasiverse/src/lower.rs:640`). Both are row A25. Decision 10 asks for the nearest existing refusal's code, and at HEAD both failed in the grant judge as INVALID_GRANT. Now the grant is INVALID_GRANT and the root is INVALID. Failure: `run("plain", …, root=Root::Folder(""))` gives `INVALID`, so Node's code differs from `grants[0]` with `""`. Python sees `ValueError` either way. Fix text: return `Error::InvalidGrant` for the root's empty path, or give the reason for INVALID in the landing notes.
5. **Low: the command loses a grant at `/` and has no root to use instead** (`crates/wasiverse/src/lower.rs:650`, `crates/wasiverse/src/cli/run.rs:116`). The refusal says "'/' is reserved for root", and `wasiverse run` has no root flag. Failure: `wasiverse run --grant-rw ./work:/ python -c 1` was accepted at HEAD and is refused now. The specification asks for this refusal; the user of the command is not told. Fix text, in the landing notes and the CHANGELOG line: "The `wasiverse` command refuses a grant at `/`, which it accepted before."
6. **Low: the tree holds "no work" for a session only where the store is empty** (`crates/wasiverse/tests/refusals.rs:326-364`). The session limit rows run against `toy`, which is in the store. A refusal moved after the load would still pass them. My probe shows the counters do not move today. Fix text: run the session rows of `a_limit_that_cannot_hold_is_refused_for_a_run_a_session_and_a_turn` against `quiet`, which has sessions and no file in the store, so a later step would say NOT_INSTALLED.
7. **Low: the landing notes are empty** (`context/specifications/237-the-front-door-refuses-a-bad-call-before-any-work.md:93`). Decision 2 asks for the order there. Fix text: copy the order from the doc comment, with findings 1, 3 and 5. Do not copy the report's sentence that tools, results and idle come before "no sessions"; the code does the reverse.

## Constitution checks
- §4 constraints: §4.1 holds. §4.9 holds; the tests compare codes and words, not time. No guest, artifact set or recipe changes, and the change is not structural, so no pre-build review is owed.
- §7 never-do list: none tripped. No existing check, golden output or allowance was edited.

## Disposition (filled in by the author, then confirmed by the reviewer)
1. A Python caller meets a refusal for seconds that round to zero — fixed in writing: the specification's Kind line carries the reviewer's text.
2. Two refusals of `start` came before the name — fixed in code: `entrypoint` and `allow_host_door` are refused after `refuse_program_call`, the doc comment and Decision 2 say so, and `the_name_and_what_the_program_lacks_come_before_the_options` holds an unknown name with each option as UNKNOWN_PROGRAM, and a known name as INVALID. Seen failing first: INVALID for the unknown name.
3. The early cwd check does not count Python's home — answered in the landing notes with the reviewer's text. The early answer is the documented rule and Python's.
4. An empty root path had another code than an empty grant host path — fixed in code: the root's is `InvalidGrant`, and the test holds INVALID_GRANT for it.
5. The command refuses a grant at `/` — answered in the landing notes. This branch carries no CHANGELOG line, by the owner's ruling of 2026-12-16; the line is in `../decisions.md` among the defaults the owner is asked to confirm.
6. The session limit rows ran against a program in the store — fixed in code: they run against `quiet`, which has sessions and no file in the store.
7. The landing notes were empty — written, with the order from the doc comment and findings 1, 3 and 5.

Reviewer's confirmation, round two (READ `git show 899114f`, the specification's working-tree diff, `../decisions.md`'s diff; EXECUTED the `refusals` test binary):
1. Confirmed. The Kind line carries the text, and the landing notes repeat it.
2. Confirmed. `start` calls `refuse_program_call` first and refuses the two options after it (`front_door.rs:417-433`). The doc comment and Decision 2 say so. The test holds UNKNOWN_PROGRAM for `nope` and INVALID for `plain` with each option.
3. Confirmed. The landing notes carry the text.
4. Confirmed. `lower.rs:641` returns `Error::InvalidGrant`, the test holds INVALID_GRANT, and the landing notes give both empty paths the invalid-grant code.
5. Confirmed. The landing notes say it, and the default in `../decisions.md` names the command.
6. Confirmed. The session rows open `quiet` (`refusals.rs:363-365`).
7. Confirmed. The order in the landing notes matches the doc comment and the code. The sentence on "no sessions" now says what the code does. I found nothing untrue in the notes, with one exception, below.

A note on the commit, not a finding of the code. The landing notes say a Claude Opus sub-agent built the change. `899114f`'s trailer is `Co-Authored-By: Claude Fable 5.2`. AGENTS.md asks the trailer to name the model that wrote the commit. One of the two is wrong. If it is the trailer, rewrite it while the commit is unpushed. This verdict stands for the same tree.

The author's answer to the note on the commit: the trailer was wrong. The commit was rewritten before any push to carry `Co-Authored-By: Claude Opus 5.5` for the builder beside the session's own line, since the session wrote the round's three fixes. It is now `b8c584b`, with the tree of `899114f` (`48e1683b`), so the verdict below is on the same files.

## Verdict
Lands on `899114f`: every entry runs the pure refusals before any work, as the counters and the empty store show. Three Lows are fixed in code and confirmed, and four are answered in writing and confirmed.
