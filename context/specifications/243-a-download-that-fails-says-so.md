# 243: A download that fails says so

- **Status:** drafted 2026-12-18 from the owner's ruling of that day; built 2026-12-18 and merged 2026-12-19 (landing notes below).
- **Owner:** Clay Gendron
- **Kind:** one new error of the front door and its name in every library. Not structural. No guest, artifact set or build recipe changes.
- **Depends on:** 238.
- **Research it stands on:** `../research/2026-12-18-the-night-of-milestones-2-and-3.md`, section 5, "Known faults left in the code" (READ).

## Intent

A network failure in `download` raises `NotInstalled`, the error a caller gets for a program that was never downloaded. A caller who catches `NotInstalled` to run a download would then catch the download's own failure and loop. The two are different facts and take different errors.

## Decisions

1. **The front door has a download error.** `wasiverse::Error` gains a variant for a download that failed, with the stable code `DOWNLOAD_FAILED`. It carries what was being fetched and why it failed, in words that name no secret: a URL's query string and any credential in it are not echoed.
2. **What it covers.** A failure to reach the host, a response that is not the file (a status that is an error, a body cut short), and a failure to write the fetched file where it goes. A file that arrives and does not match its pinned SHA-256 keeps the error it has today, since that is a verification failure and not a download's. A name the catalogue does not hold keeps `UnknownProgram`. The builder lists every way the download can fail today with the error each gives, and says which move.
3. **Python raises `DownloadFailed`**, a `RuntimeError`, exported from `wasiverse` beside its other errors and listed in `tests_wasiverse/public_api.txt`. Node gives an error with the code `ERR_WASIVERSE_DOWNLOAD_FAILED`, as its other codes are formed. The command prints the words and exits with the status it uses for a failure that is not the caller's argument.
4. **`NotInstalled` means one thing.** After the change it is raised only when a program's files are not in the store.

## Design

```
crates/wasiverse/src/error.rs        the variant and its code
crates/wasiverse/src/front_door.rs   the download maps its failures to it
crates/wasiverse-py/src/front.rs     the one error map gains a row
python/wasiverse/                    DownloadFailed, exported
crates/wasiverse-node/               the code, and the type in index.d.ts
docs/wasiverse/                      the errors page and the download's page
```

## Scope

In: the front door's download, the error map of both bindings, the Python and Node names, the command's message, their tests, and the pages that list the errors. Out: retries, mirrors, and resuming a download; the verification of a fetched file.

## Acceptance criteria

1. A Rust test downloads from a folder or an address that cannot answer and holds the code `DOWNLOAD_FAILED` and words that name the file. Seen failing first: `NOT_INSTALLED`. It reaches no third-party host: the test's source is a local folder or a closed local port.
2. The same through Python (`DownloadFailed`, a `RuntimeError`, and not a `NotInstalled`) and through Node (its code).
3. A fetched file that does not match its pin raises what it raises today, held by the existing test unchanged.
4. `tests_wasiverse/public_api.txt` gains `DownloadFailed` and nothing else.
5. `tests_wasiverse`, both conformance suites, the Node and Bun test files, `cargo test --workspace`, clippy, fmt, the declared Rust version, `ruff`, `mypy --strict python/wasiverse` and `tests/lint` are green.

## The owner's choices

None open. Ruled 2026-12-18: a new `DownloadFailed` (`../decisions.md`, "The gaps before 0.1.0").

## Landing notes

Built 2026-12-18 by an Opus builder in a worktree on the old names (`da9a9f4c`), and merged 2026-12-19 by cherry-pick onto the tree the glossary had renamed. Fourteen files conflicted; each took this change's side under the new names, so the error a download no longer raises is `NotDownloaded`, as the glossary's specification said the second to land would say.

- **What landed.** Rust `Error::DownloadFailed { program, reason }` with the code `DOWNLOAD_FAILED` and the words "downloading {program} failed: {reason}"; Python `DownloadFailed`, a `RuntimeError`; Node `ERR_WASIVERSE_DOWNLOAD_FAILED`. The command prints the library's words once and exits 1.
- **Every way a download fails, and its error now.** An empty list or an unknown name is `UnknownProgram`, as before. A file off its pin or of the wrong size, and a compressed file that will not unpack after its pin matched, are `NOT_DOWNLOADED`, as before. A compiled program the cache refuses, and a catalog that cannot be read, are `RUNTIME`, as before. Moved to `DOWNLOAD_FAILED`: a host not reached, an error status, a body cut short or past its limit, and a folder that lacks the file (each was `NOT_INSTALLED`); an address that is not HTTPS (was `NOT_INSTALLED`); a write, a rename, or a sync into the store (was `RUNTIME`).
- **A crate the design did not list.** `wasiverse-catalog` gained `CatalogError::Download`, since only it knows which kind of failure it met. The enum was already `#[non_exhaustive]`.
- **Messages.** A failed fetch says "cannot fetch '<file>' from '<address>'" with the address stripped of its credential, query, and fragment by `shown_url`. The command's line is "error: downloading X failed: ..." in place of a line that said "failed" twice.
- **Seen failing first.** The Rust test of four sources (`left: "NOT_INSTALLED"`, `right: "DOWNLOAD_FAILED"`), the command's test (the doubled words), the unit test of `shown_url` (it did not compile), Node's test (the code was missing). **Not seen failing first:** Python's test, which without the change fails on the missing name `DownloadFailed`.
- **A test changed.** `a_download_from_any_source_reports_its_progress_by_program` held that a refused `http://example.invalid` mirror was `Error::Store` with its exact words; it now holds `Error::DownloadFailed`, the code, and the new exact words. It is as strict as before.
- **Review.** `../reviews/243-a-download-that-fails-says-so-pr-2026-12-19.md`: "Lands", four Lows. The merge was read against the builder's commit and nothing was dropped. Low 1 said the HTTP client's words for a bad address repeat it whole: its example did not leak when run (the client answers "invalid format" for it, and five other malformed addresses gave no token either), so the fixed words for that one error are a guard for a case the HTTPS check lets nothing reach today, and the test case added for it passes with and without them. Low 2, fixed: the host shown on a run's first-download line is now built from `shown_url`, so it carries no credential or query, with two unit cases (not run before the fix; the old function returns the credential by its code). Low 3, answered: work on `wasiverse-build` carries no news file (the owner's ruling of 2026-12-16), and these notes are written. Low 4, answered above.
- **One probe reached for a host by mistake.** While checking Low 1 the orchestrator ran a probe list that included a made-up host name, and the session's proxy refused the connection. Nothing was sent, and the probe is not in the tree.
- **Left open, each a gap.** A compiled program whose install fails on a write stays `RUNTIME`, since that error is a plain string. No conformance row, since the session drivers never download.
- **Gates.** On the merged tree with the review's fixes, in one run from the top: fmt, clippy, and the 1.97.0 check pass; `cargo test --workspace` 281 passed, 3 ignored; `tests_wasiverse` 883 passed, 289 skipped; conformance 35 cases through Rust, Python, Node, and Bun, and 1 program through five hosts with 8 skipped as not built here; sessions 16 case runs with 13 skipped as not built here; Node's and Bun's three test files pass; ruff, ruff format, `mypy --strict python/wasiverse`, and `tests/lint` (14) pass; the adapter's fast slice 47 passed.
- **CI.** Run 50424992280 on `157b2e46` is red in one job, the Rust workspace on macOS, on a test of 244's first build (`a_waiter_wakes_only_once_the_timer_freed_the_session`); every other job is green, this change's own tests among them. Run 50432191856 on `2f45d1b9` is green in every job.
