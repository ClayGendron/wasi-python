# 243: A download that fails says so

- **Status:** drafted 2026-12-18 from the owner's ruling of that day; not built.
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

Not built.
