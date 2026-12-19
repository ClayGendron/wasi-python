# Review of 243 — A download that fails says so

- **Date:** 2026-12-19
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDEVT2VLeoUvT233humh; not the author
- **Reviewed:** `729368bc` (the cherry-pick onto the glossary change), compared line by line with the builder's `da9a9f4c`
- **Run:** none yet; the pull request is not open. The local verification on this tree (`build/logs/verify-rename.out`) had reported, when this review was written: fmt OK, clippy OK, cargo-test OK (281 passed, 0 failed, 3 ignored), msrv OK, maturin OK. Its later steps had not reported.
- **Re-ran:** `uv run --no-sync pytest tests_wasiverse/test_glossary.py -q` → 6 passed, exit 0. Time box: 15 minutes.

## The merge

The changed lines of `da9a9f4c` and `729368bc` differ only in the renames: `VerifiedFile` to `DownloadedFile`, `catalogue` to `catalog`, `NOT_INSTALLED` to `NOT_DOWNLOADED`, `NotInstalled` to `NotDownloaded`, and two comment rewordings ("The front door's error" to "Wasiverse's error", a semicolon in `index.d.ts` to a full stop). Nothing the builder wrote was dropped. The glossary change's words survive: `DownloadedFile` stays in `python/wasiverse/__init__.py` and `tests_wasiverse/public_api.txt`, the usage line of `crates/wasiverse/src/cli/download.rs` keeps `--store` and `--catalog`, and the pages keep "compiled program". A grep of the 25 touched files finds no `NotInstalled`, `NOT_INSTALLED`, `catalogue`, or `VerifiedFile`. The remaining "compiled module" hits are older code comments, and `--dir` at `tests_wasiverse/test_download_and_manifest.py:249` is the Python command's own older flag (`python/wasiverse/cli.py:278`); neither is this commit's.

## Acceptance criteria against evidence

1. A Rust test holds `DOWNLOAD_FAILED` from a folder and a closed local port, with words that name the file — met (READ; EXECUTED by the verification's cargo-test step): `crates/wasiverse/tests/front_door.rs:357` covers an empty folder, a closed loopback port with `?token=hidden`, a URL with `someone:hidden@`, and a store folder that is a file; it reaches no third-party host. Seen failing first: the builder's report says so; not re-checked here.
2. The same through Python and Node — met (READ): `test_a_download_that_cannot_reach_its_file_raises_download_failed` asserts `DownloadFailed`, `RuntimeError`, not `NotDownloaded`, the file named, the token absent; `programs.test.mjs` asserts the code for a folder and a closed port and the `index.d.ts` rows. Not run here.
3. A file that does not match its pin raises what it raises today — met (READ): every pin check in `crates/wasiverse-catalog/src/download.rs` stays `CatalogError::Artifact`, so `NOT_DOWNLOADED`; the new Rust test ends on that case. The changed existing test (below) is not this criterion's.
4. `public_api.txt` gains `DownloadFailed` and nothing else — met (READ, and the diff of that file is one line).
5. The suites green — partly evidenced: fmt, clippy, cargo test, and the declared Rust version, and maturin reported OK on this tree; the Python suite, ruff, mypy, `tests/lint`, conformance, Node, and Bun had not reported. The author reports them.

Decisions. Decision 1: `Error::DownloadFailed { program, reason }`, code `DOWNLOAD_FAILED`, Display "downloading {program} failed: {reason}" (READ). Decision 2: unreachable host, error status, body read error, refused URL, and any write, sync, or rename into the store become `DOWNLOAD_FAILED`; a size or SHA-256 mismatch and bytes that will not unpack stay `NOT_DOWNLOADED`; the compiled-program cache's refusal stays `RUNTIME` (READ). Decision 3: Python, Node, and the command are as specified; the command prints `error: downloading demo failed: …` once and exits 1, held by `crates/wasiverse/tests/command.rs:473` including a 404 (READ). Decision 4: holds.

## The builder's calls

- A refused non-HTTPS URL as `DOWNLOAD_FAILED` rather than `INVALID`: agreed. The URL often comes from `$WASIVERSE_BASE_URL`, not the call's argument, and the message names that source.
- A write, rename, or sync failure into the store moving from `RUNTIME` to `DOWNLOAD_FAILED`: agreed; decision 2 asks for exactly this ("a failure to write the fetched file where it goes"). The `failed` flag on `HashingWriter` tells a full disk from a bad zstd stream correctly.
- `CatalogError::Download` in `wasiverse-catalog`, a crate the design did not list: agreed. The store is where the failure is known; the alternative is matching on message text. The variant is `#[non_exhaustive]`-safe.
- Field names `program` and `reason`: agreed; they match `SessionEnded { reason }` and `NotDownloaded { program }`.
- No conformance row: agreed for now; the spec asks for none, and each library has its test.

## Findings, most severe first

1. **Low: ureq's own error text can still echo a URL** (`crates/wasiverse-catalog/src/download.rs:184`) — the reason appends `{e}`, and ureq 3.6's `Error::BadUri` prints the whole URI. Failure: `WASIVERSE_BASE_URL=https:///rel?token=t` passes `validate_download_url` and ureq answers "bad uri: https:///rel/…?token=t is missing host", which is shown. Fix: map `ureq::Error::BadUri(_)` to fixed words ("the address has no host") before formatting, and add that case to `a_shown_url_keeps_its_host_and_path_and_drops_any_credential_query_or_fragment`. Every other ureq 3.6 variant's text names no URL (READ, `ureq-3.6.0/src/error.rs`), and redirects add none.
2. **Low: the first-run line can show a credential or query** (`crates/wasiverse-catalog/src/download.rs:40`, `url_host`, used at `crates/wasiverse/src/cli/run.rs:508`) — pre-existing. Failure: `WASIVERSE_BASE_URL=https://who:secret@host/rel` prints "fetching 1 file, … from who:secret@host"; `https://host?token=t` prints `host?token=t`. Fix: build `url_host` from `shown_url` (drop up to the last `@` of the authority, cut at `?` or `#`), with one assertion each. Cheap, and on the same path the spec cleans; it should ride in this pull request's fix commit rather than wait.
3. **Low: the news file and the landing notes are not on the branch** — `context/changes/243-a-download-that-fails-says-so.md` is absent, and `ci-status` refuses without it; decision 2 asks the builder to list every way a download fails with its error, and the specification's landing notes still say "Not built." Fix: add the news file (its CHANGELOG lines name the new error in Rust, Python, and Node) and copy the builder's failure table into the landing notes, which this review's decision 2 paragraph matches.
4. **Low: the Python test was not seen failing first** (`tests_wasiverse/test_download_and_manifest.py:625`) — without the change `wasiverse.DownloadFailed` does not exist and `pytest.raises` fails on the attribute, so the test cannot pass on the old code; the Rust test, which was seen failing with `NOT_INSTALLED`, carries the behaviour. Answer in writing in the self-check; no code change.

The builder's third note, a compiled-program install that fails on a write staying `RUNTIME`, may wait: the program's own files are already kept, the run works without it, and the spec's scope is the program's file. Write it as a gap with its closer.

The changed existing test `a_download_from_any_source_reports_its_progress_by_program` is stricter than before: it now holds the variant, the code, and the exact words, where it held only `Error::Store` and the words.

## Constitution checks

- §4 constraints: no upstream patch, no new pin, no artifact in git. Not structural: no `unsafe`, no module-level mutable or global state, no new dependency (ureq was already the catalog crate's), no `pyo3` or `napi` in core; the Kind line's "Not structural" holds, and no pre-build review was owed.
- Code speaks for itself: no touched code file names a specification, memo, review, finding id, or `context/` path. Pages: short sentences, a serial comma, no em dash, no colon-built prose, no spec number; the glossary test passes.
- §7 never-do list: nothing tripped; no judge file, golden output, or known gap edited.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. ureq `BadUri` text — not reachable today, kept as a guard: `validate_download_url` passes only addresses with a scheme, and the `http` crate will not parse a URI that has a scheme and no authority, so ureq answers `http: invalid format` and its `BadUri` path (`ureq-3.6.0/src/util.rs`, `ensure_valid_url`) is never met. The arm in the `Source::Url` arm of `download.rs` and the `https:///base?token=hidden` case in `front_door.rs` hold it if that changes. Accepted.
2. `url_host` on the first-run line — fixed in the working tree: built from `shown_url`, returns a `String`, two unit cases (a credential with a query and fragment, and a query with no path). Accepted.
3. News file and landing notes — answered: work on `wasiverse-build` carries no news file by the owner's ruling of 2026-12-16, as the landing notes of specifications 235 to 242 also say; 243's landing notes now list every way a download fails and its error, and match this review's decision 2 paragraph. Accepted.
4. Python test not seen failing first — answered in the landing notes. Accepted.

## Second reading

Read on 2026-12-19: `git diff HEAD` on top of `729368bc` (uncommitted), three files: `crates/wasiverse-catalog/src/download.rs`, `crates/wasiverse/tests/front_door.rs`, and the specification's landing notes. Nothing was run by the reviewer.

The `BadUri` arm replaces the client's words with fixed ones and changes nothing else; I agree no address that passes the HTTPS check reaches it, since ureq builds `BadUri` only for a parsed URI with no scheme, an unknown scheme, or no authority, and none of those parses with `https://` or `http://` on loopback. The new `url_host` strips the credential, query, and fragment through `shown_url`, and its one caller in `run.rs` formats the `String` as before. The landing notes' failure table agrees with the code I read in the first reading.

The landing notes' Gates line still holds the placeholder `GATES_LINE`, and their CI line waits for the push; both are the author's to fill before the commit that carries them. When this was read, `build/logs/verify-rename.out` held fmt, clippy, cargo-test (281 passed, 0 failed, 3 ignored), and msrv OK for the fixed tree, with later steps not yet reported.

## Third reading

Read on 2026-12-19: the fixes are committed as `bb787878` on top of `729368bc`, and `git diff --stat 729368bc bb787878` touches only the two code files read in the second reading. `build/logs/verify-rename.out` holds one run from the top on that tree, every step OK: fmt, clippy, msrv, `cargo test --workspace` 281 passed and 3 ignored, maturin, `tests_wasiverse` 883 passed and 289 skipped, conformance 35 cases, sessions 16 runs, Node's and Bun's files, ruff, ruff format, mypy, `tests/lint` 14 passed, and the adapter's fast slice 47 passed. The specification's Gates line is filled with that run. Both conditions of the second reading are met.

## Verdict

Lands: the four Lows are fixed or answered, the full verification run of `bb787878` is green, and nothing High or Medium stands.
