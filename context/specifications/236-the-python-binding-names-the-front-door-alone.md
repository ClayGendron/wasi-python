# 236: The Python binding names the front door alone

- **Status:** landed 2026-12-18 on `wasiverse-build` at `2f812d5`; drafted the same day as the second part of the owner's choice of "Thin Python"; the review is `../reviews/236-the-python-binding-names-the-front-door-alone-pr-2026-12-18.md`.
- **Owner:** Clay Gendron
- **Kind:** the inside of the binding crate `wasiverse-py`, additions to `wasiverse::internal`, the module the front door keeps for its own bindings, and ten type names added to the Rust crate's public surface (Decision 3). No Python name, signature, exception type or message changes. Not structural by `AGENTS.md`: no `unsafe`, no `tokio` or `wasmtime-wasi` added to `wasiverse-core` or `wasiverse-wasi-p1`, no `pyo3` in `wasiverse-core`, no global state added. No guest, artifact set or build recipe changes.
- **Depends on:** 235.
- **Research it stands on:** `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`, finding H6, its part on the Python binding (READ: the code and `tests_wasiverse/test_crate_layers.py`).

## Intent

The Python binding is a client of the front door, `wasiverse`, and of nothing below it. Today it names the engine, the manifest crate and the system-call crate in six files, and it keeps three maps from an error to a Python exception. After this change its `Cargo.toml` names `wasiverse` alone among the workspace's crates, and one map turns the front door's error into a Python exception.

## Decisions

1. **The binding depends on `wasiverse` alone.** `crates/wasiverse-py/Cargo.toml` drops `wasiverse-core`, `wasiverse-manifest` and `wasiverse-wasi-p1`, and no file of the binding names one, in code or in a comment. The Python binding's entry in `STILL_REACHING_PAST` (`tests_wasiverse/test_crate_layers.py`) is deleted. That list is built to shrink: an entry that is gone but still listed fails.
2. **One error map.** `front::error_to_py` maps a `wasiverse::Error` on its stable code. `convert::core_err_to_py` is deleted, and so is the binding's sight of the engine's own error type; `EngineError::into_core`, which nothing else called, goes with it. Every engine error keeps the Python exception type and the message it has today, byte for byte. Three things were needed to keep them.
   - `EngineErrorKind` gains `Io` and `Config`, because Python raises `OSError` for a host file-system failure and `ValueError` for a setting the engine refused, and the front door could not tell either from any other failure. Both keep the code `RUNTIME`.
   - `wasiverse::internal::engine_error_detail` gives those two kinds' messages without the words the engine puts first to name the kind, which is how Python has always worded them.
   - A snapshot's own `load`, `save` and `check` say a file that does not match, and a folder a live session may write to, by the reason alone. `Error::from` would put the kind's words first, as a start from a snapshot does and as Node does. `wasiverse::internal::snapshot_file_error` and one arm in the binding's `snapshot.rs` keep the bare reason. Wording these three as the rest are worded is a change a caller can see, and is not made here.

   One small map stays in the download: a failure to build its front door is a `ValueError` with the error's own words. Sending it through the one map would change some of those to `RuntimeError` or `OSError`.
3. **The file-system types a mount provider answers with are public names of `wasiverse`.** `FsRequest`, `FsReply`, `FsError`, `Errno` and `FileRecord` already are. Their parts (`AccessMode`, `DirEntry`, `DirPage`, `FdFlags`, `FileStat`, `FileType`, `OpenFlags`, `OpenedHandle`, `TimeSpec`, `WriteTarget`, and any other type a field of those three needs) are re-exported beside them, by the owner's ruling of 2026-12-18 ("make them public"). Why: `MountSource::Provider` is public and documented, and its trait answers with `FsReply::Stat(FileStat { … })`, so a Rust caller could not write a provider without a second dependency on the system-call crate. The binding takes them from the same place. A test in the crate writes a provider with `wasiverse` names alone.
4. **What the binding asked the engine's process state for, it asks the front door for.** `wasiverse::internal` gains what is missing, each written once as a function with a doc comment and none of them a re-export of an engine module: the process's counters (the function `Wasiverse::stats` already wraps), the adjustment of the count of tool threads that Python's own tool threads make, the reset of the counters for tests, and the warning hook with its category. `Wasiverse::on_cache_warning` passes on the cache's warnings alone, and Python forwards every category, so the binding uses `internal::on_warning`. This grows `wasiverse::internal`, where H6's table would shrink it: the engine's process state has no public home yet, and moving the counters, the warning hook and the catalogue's text onto the public surface is left for a later part.
5. **The catalogue's text and the manuals come through the front door.** The built-in catalogue's TOML, a manual's text by file name, and a catalogue parsed from TOML or from the JSON Python sends are functions of `wasiverse::internal`. The two parsers answer with the manifest's own words and no prefix, so the binding keeps the three prefixes its messages have. The JSON is read, written as TOML and read again, as before, so `wasiverse` now names `toml` as a dependency of its own; it was already in the crate's tree through the manifest crate, and the third-party notices do not change. The download builds its store from a `Catalogue`, and expands "all" from the front door's own list of programs.
6. **The binding's dead arms go.** `convert::host_request_to_py` served every kind of host request and its callers pass only a file-system one. It takes a `FsRequest`, and the arms and helpers nothing reaches are deleted.
7. **Nothing a Python caller can see changes.** `tests_wasiverse/public_api.txt` is unchanged. The names of the native module's functions and classes are unchanged, so `python/wasiverse/` changes only if a native function's signature must.

## Design

```
crates/wasiverse-py/Cargo.toml          wasiverse alone
crates/wasiverse-py/src/convert.rs      file-system types from wasiverse; no engine error
crates/wasiverse-py/src/front.rs        the one error map
crates/wasiverse-py/src/snapshot.rs     wasiverse::Snapshot
crates/wasiverse-py/src/lib.rs          counters, warnings, catalogue text, cwd check by the front door
crates/wasiverse/src/internal.rs        what was missing, each a documented function or re-export
crates/wasiverse/src/lib.rs             the parts of FsRequest and FsReply, public
crates/wasiverse/tests/reader_surface.rs   a provider written with wasiverse names alone
crates/wasiverse/src/error.rs           two engine error kinds and their bare messages
crates/wasiverse/src/front_door.rs      the counters, read in one place
crates/wasiverse/Cargo.toml, Cargo.lock toml named; the binding's five edges gone
```

## Scope

In: the binding crate, `crates/wasiverse/src/internal.rs`, `error.rs`, `lib.rs` and `front_door.rs`, `crates/wasiverse/Cargo.toml` and `Cargo.lock`, one test of the crate, the Rust page's sentence on a provider, the Python binding's entry in the layer check. Out: the command's eleven uses of the crates below; the refusals Python makes from the catalogue it reads; Python's copies of the front door's argument checks, the working-directory check among them, which this change only re-routes; the session's phases and idle timer; the Node binding, which already depends on the front door alone.

## Acceptance criteria

1. `test_the_bindings_and_the_command_reach_past_the_front_door_no_further` passes for the Python binding with no entry listed for it. Seen failing first: with the entry deleted and the code unchanged, it names every file that still reaches.
2. `cargo tree -p wasiverse-py --depth 1` lists `wasiverse` and no other crate of this workspace.
3. A table in the landing notes, or in the review, gives each engine error variant the binding could meet, with its Python exception type and message before and after. Every row is equal.
4. `tests_wasiverse` passes with the counts 235 landed with (779 passed, 324 skipped on the Linux container that built it), and `public_api.txt` is unchanged.
5. A snapshot saved to a name the host's file system refuses raises `OSError` in the system's own words: `test_session_multi_turn_async_quit_checkpoint_and_reaper`, which already saves a snapshot, holds the engine's file-failure arm of the one map.
6. The conformance runner and the session conformance suite pass through Rust, Python, Node and Bun.
7. A test of the `wasiverse` crate implements `MountProvider` and builds a `FsReply::Stat` and a `FsReply::DirPage` with names of `wasiverse` alone. Seen failing first: it does not compile before the re-export.
8. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` under Rust 1.100.0; the published crates build under the Rust they declare; `ruff check`, `ruff format --check`, `mypy --strict python/wasiverse` and `pytest tests/lint` stay green.

## The owner's choices

None open. Asked on 2026-12-18 whether the parts of `FsReply` stay in `wasiverse::internal` or become public names before 0.1.0, the owner answered "make them public" (`../decisions.md`, the section of that day on Thin Python). Their fields are a promise of the crate from 0.1.0 on.

## Landing notes

Built 2026-12-18 by a sub-agent (Claude) of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh, which wrote this specification and read the diff; landed by direct commit to `wasiverse-build`. No pull request, no news file and no CHANGELOG line, by the owner's ruling of 2026-12-16 for this work.

- **Commit.** `2f812d5`, the build and the first review round's fixes in one.
- **The review.** `../reviews/236-the-python-binding-names-the-front-door-alone-pr-2026-12-18.md`, by a fresh sub-agent on Claude Opus, two rounds, "Lands" on `2f812d5` with five Lows, each fixed. It carries criterion 3's table: every engine error the binding can meet, with its Python exception and its words before and after, every row equal. The builder's probe ran 57 cases against the wheel before and the wheel after and the two outputs were the same bytes.
- **Not reached from Python.** A setting the engine refuses and a full pool: no call from Python was found that raises either, so those two rows rest on reading and on the Rust tests of the two kinds.
- **Runs on this machine** (Linux, Rust 1.100.0, a wheel built from the tree): `tests_wasiverse` 779 passed and 324 skipped with no Node addon in the tree, the counts and the skips of 235; 814 passed and 289 skipped with the addon built. `cargo test --workspace` 259 passed; clippy and fmt clean; the published crates check under Rust 1.97.0; both conformance suites and the Node and Bun test files pass.
- **Not run here.** Windows, macOS, the glibc 2.28 wheel build, the TypeScript check.
- **CI.** Run 50358132645 on `0fac55c`: green in every job that ran, Linux, macOS and Windows among them; the guest build is skipped when no guest changes.
- **Left as it is.** `examples/embedder_check` still names the system-call crate in its own `Cargo.toml`. `wasiverse::Snapshot`'s `load`, `save` and `check` still answer a Rust caller with the engine's error type, which the crate does not name; the binding turns it into the front door's error.
