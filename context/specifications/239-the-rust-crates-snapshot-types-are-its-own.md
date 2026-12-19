# 239: The Rust crate's snapshot types are its own, under names that last

- **Status:** drafted 2026-12-18 from the owner's rulings of that day; built 2026-12-18 and landed on `wasiverse-build`; two of its three renames wait for the glossary's specification (Landing notes).
- **Owner:** Clay Gendron
- **Kind:** the public surface of the Rust crate `wasiverse`, and three public names in every library. Not structural by `AGENTS.md`: no `unsafe`, nothing added to the crates below the front door but a rename, no global state. No guest, artifact set or build recipe changes.
- **Depends on:** 238.
- **Research it stands on:** `../research/2026-12-18-a-structural-review-of-wasiverse-before-0-1-0.md`, finding H3, the part the night left open (READ), and its finding M6 on retired words (READ).

## Intent

A crate's public surface is a promise from its first release. Today `wasiverse::Snapshot`, `wasiverse::SnapshotOrigin` and `wasiverse::VerifiedFile` are types of the crates below the front door, handed out by re-export. A snapshot's `load`, `save` and `check` answer with the engine's error type, which `wasiverse` does not even name. And the origin's fields `image_bytes`, `image_sha256` and `guest_paths` carry two words the project retired.

Why own types and not re-exports. A re-exported type is the lower crate's promise, not the front door's. Any field the engine adds, renames or removes becomes a breaking change of `wasiverse`, so the engine could never again change its own snapshot type without a major version of the crate callers use. The front door exists so that what is below it can change. An own type costs one conversion at the boundary and buys that freedom. The owner ruled for this on 2026-12-18. The file-system types of 236 were ruled the other way for a reason that does not hold here: a caller must build those to write a mount provider, while a caller only reads a snapshot's origin and passes a snapshot back.

## Decisions

1. **`wasiverse::Snapshot` is the crate's own type.** It wraps the engine's snapshot, hides it, and offers what callers use today: `load`, `save`, `check`, `origin`, the bytes where they are offered today, and what a start from a snapshot needs. Every method answers with `wasiverse::Error`. The functions `wasiverse::internal::snapshot_file_error` and the binding arms that existed to turn the engine's error into the front door's go, where the own type makes them needless. Python's and Node's messages for a snapshot's `load`, `save` and `check` do not change.
2. **`wasiverse::SnapshotOrigin` is the crate's own type**, `#[non_exhaustive]`, with public fields or accessors as the builder judges best for a type callers only read, under the new names.
3. **`wasiverse::VerifiedFile` is the crate's own type**, `#[non_exhaustive]`, or it leaves the public surface if no public function hands one out.
4. **The names.** `image_bytes` becomes `snapshot_bytes`, `image_sha256` becomes `snapshot_sha256`, and `guest_paths` becomes `sandbox_paths`, in Rust and in Python, with `snapshotBytes`, `snapshotSha256` and `sandboxPaths` in Node. Node's `Snapshot.image` and `Completed.imageSha256` follow (`Completed.snapshotSha256`; the builder proposes the name for `Snapshot.image` from what it holds and reports it). The command's JSON keys of the same meaning follow. The engine's own field names follow too, so one word names one thing through the stack; if the snapshot file stores these names as keys, the file's keys change and its version field says so, since no released reader exists.
5. **No other public name changes.** The other names left for the owner (`has_host_door`, `guest_sha256`, `allow_host_door`, the mount source types, `SnapshotFrom`) are not touched.
6. **The reader's test holds it.** `crates/wasiverse/tests/reader_surface.rs` gains a test that names every public type a snapshot call takes or returns from `wasiverse::` alone, and `examples/embedder_check` builds with `wasiverse` as its only dependency on this workspace if the change makes that possible; if not, the builder says what still stands in the way.

## Design

```
crates/wasiverse/src/                     Snapshot, SnapshotOrigin and VerifiedFile as the crate's own types
crates/wasiverse/src/lib.rs               the three re-exports gone
crates/wasiverse/src/internal.rs          the snapshot error helper gone where it is needless
crates/wasiverse-core/src/snapshot.rs     the three fields under their new names
crates/wasiverse-py, crates/wasiverse-node   the new names, and the front door's snapshot type
python/wasiverse, index.cjs, index.d.ts   the new names
crates/wasiverse/tests/reader_surface.rs  a snapshot's life written with wasiverse names alone
docs/                                     the pages that name the fields
```

## Scope

In: `crates/wasiverse` (the types, `lib.rs`, `internal.rs`, `error.rs`), the engine's field names, both bindings, the command's JSON, `python/wasiverse` (`_types.py`, `_snapshot.py`, `_native.pyi`), Node's `index.cjs` and `index.d.ts`, every test and conformance case that names the three fields, `tests_wasiverse/public_api.txt`, and the pages under `docs/` that name them. Out: every other name; the session's phases; the mount source types.

## Acceptance criteria

1. A test fails to compile before the change and passes after: a snapshot is loaded, checked, saved and its origin read with names of `wasiverse` alone, and each error is a `wasiverse::Error`.
2. `grep` finds `image_bytes`, `image_sha256`, `guest_paths` and their camelCase forms nowhere under `crates/`, `python/`, `tests_wasiverse/`, `conformance/`, `docs/` or the READMEs, apart from a test that holds the old names are gone.
3. Python's and Node's exception types and messages for a snapshot's `load`, `save` and `check` are unchanged: the existing tests of them pass unchanged, apart from the renamed fields.
4. `tests_wasiverse/public_api.txt` changes by the three names alone.
5. A snapshot saved by Python is read by Node and by Rust, and the other ways round, as the session conformance suite holds today.
6. `tests_wasiverse`, both conformance suites through four hosts, the Node and Bun test files, `cargo test --workspace`, clippy, fmt, the published crates under the Rust they declare, `ruff`, `mypy --strict python/wasiverse` and `tests/lint` are green.

## The owner's choices

None open. Ruled 2026-12-18: the crate's own types, and the rename (`../decisions.md`, "The gaps before 0.1.0").

## Landing notes

Built 2026-12-18 by a sub-agent (Claude Opus) of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh in a worktree, read by that session, and brought to `wasiverse-build` by cherry-pick; landed by direct commit. No pull request, no news file and no CHANGELOG line, by the owner's ruling of 2026-12-16 for this work.

- **Commits.** `e43d273f`, the build. `a8572e55`, the review round's fixes in one commit. `a874fca1`, the merge's fix commit, touches nothing of this specification.
- **What the Rust crate hands out now.** `wasiverse::Snapshot`, `SnapshotOrigin` and `VerifiedFile` are the crate's own types (`crates/wasiverse/src/snapshot.rs`), and every snapshot method answers `wasiverse::Error`. The conversions from the engine's and the store's types are private to the crate; a test in `crates/wasiverse/tests/reader_surface.rs` holds that no public `From` makes one.
- **The names it landed with.** `guest_paths` is `sandbox_paths`. `image_bytes` is `snapshot_bytes`. Node's `Snapshot.image` is `Snapshot.memory`, and Rust's accessor is `memory()`. `image_sha256` is unchanged.
- **Criterion 2 is not met in full, and why.** The ruling was to rename `image_sha256` to `snapshot_sha256`. The origin already has a field of that name, the digest of the WebAssembly file the session ran. The builder stopped on the collision and reported it. The owner then ruled the three names `memory_sha256`, `memory_bytes` and `wasm_sha256` (`../decisions.md`, "The words of wasiverse, assessed whole"). `snapshot_bytes` is the length of the raw memory and not of the snapshot file, so it is a wrong name and goes too. The glossary's specification makes all three changes. Until it lands, `image_sha256` and `snapshot_bytes` stay in the tree. The criterion's grep also names all of `docs/`, where wasi_python's own reference page keeps `image_bytes` and `guest_paths` for its own type; this specification does not rename those.
- **The file's format is 2.** The header's keys changed, so the version moved. A file of another version is refused by its number, read before the rest of the header. A header that names no program is refused; the default that read it as Python is gone.
- **Seen failing first.** The surface test did not compile before the change. In the review round: the format test ("corrupt snapshot header JSON: missing field `snapshot_bytes`" for a format-1 file), and the public-`From` test on the conversion from the engine's origin.
- **Not seen failing first.** The guards that pin the message of a save into a live writable grant's folder, in Rust, Python and Node; the `#[cfg(feature = "download")]` on one surface test, which holds a signature only.
- **Tests changed.** `an_origin_saved_before_programs_were_named_reads_as_python` is now `an_origin_that_names_no_program_is_refused`. Python's test of a snapshot saved before images named their program now holds that it is refused as `SnapshotMismatch`. `tests_wasiverse/public_api.txt` changed by the renamed names alone.
- **Review.** `../reviews/239-the-rust-crates-snapshot-types-are-its-own-pr-2026-12-18.md`: "Does not land yet" on the build, two Mediums and three Lows fixed in `a8572e55`, then "Lands".
- **Gates on the merged tree** at `a874fca1`: fmt, clippy and the 1.97.0 check pass; `cargo test --workspace` 278 passed, 3 ignored; `tests_wasiverse` 876 passed, 289 skipped; conformance 35 cases through Rust, Python, Node and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 16 case runs with 13 skipped as not built here; the Node and Bun test files pass; ruff, `mypy --strict` and `tests/lint` (14) are green; the fast slice of the legacy parity run, 47 passed.
- **CI.** Run 50413385272 on `e31491db` is red: its lint job, and no other but the summary that reads it, failed, because it refused three review files whose paragraphs ran over one line (239's, 242's, and 245's pre-build review). The commit that carries the glossary change puts them on one line each, and its run, 50419614593 on `8a0d8398`, is green.
