- **Project:** python-calamine (https://github.com/dimastbk/python-calamine)
- **Against:** 0.10.0 (the pinned sdist, after 0001)
- **Status:** drafted
- **Title:** Require calamine 0.39.0, which fixes RUSTSEC-2026-0628
- **Files:** Cargo.toml, Cargo.lock
- **Why we carry it:** calamine 0.38.0, which python-calamine 0.10.0 requires, panics or allocates without bound on crafted `.xls`, `.xlsb` and `.ods` files (RUSTSEC-2026-0628, published 2026-11-24); calamine 0.39.0, released 2026-11-29, fixes it, and no python-calamine release on PyPI asks for it yet.

**This is a draft for the owner to send, not a pull request yet.** Before sending it, look at the project's default branch and open pull requests: a dependency bot or the maintainer may already have moved calamine to 0.39, and then nothing needs sending. Nothing on GitHub was read for this draft, nothing has been sent, and no agent will send anything to the project. The owner chose the patch on 2026-12-04 (`../../../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked overnight": "Patch to calamine 0.39 (Recommended)"; specification 210, Decision 3). It is deleted once a python-calamine release on PyPI requires calamine 0.39.0 or later.

## The facts

**The advisory.** RUSTSEC-2026-0628, "calamine: crafted .xls / .xlsb / .ods files cause panics and unbounded allocations (DoS)", published 2026-11-24, CVSS 3.1 `AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H`. Affected: every calamine before 0.39.0; fixed in 0.39.0 (READ, OSV's record, fetched 2026-12-04). An OSV batch query of the build's Rust lock named it against calamine 0.38.0 (EXECUTED, api.osv.dev, 2026-12-04).

**The change.** In `Cargo.toml`, `calamine = { version = "0.38.0", features = ["chrono"] }` becomes `version = "0.39.0"`. In `Cargo.lock`, calamine moves to 0.39.0 and the three crates it newly depends on join: `cfb` 0.16.0, `fnv` 1.0.7 and `web-time` 1.1.0; calamine 0.39 replaced its own Compound File Binary reader with the `cfb` crate. `uuid`, which `cfb` also needs, is taken at 1.23.4, the version the build already holds, so no other crate moves. No source file changes.

**What calamine 0.39 changed that could meet it.** Its changelog lists as breaking: `Range::from_sparse()` returns a `Result`; the error enums `Error`, `XlsxError`, `XlsbError`, `XlsError`, `OdsError`, `DeError` and `VbaError` and `CellErrorType` become `#[non_exhaustive]`, and `XlsError::InvalidFormat`, `OdsError::AttrError` and `OdsError::EncodingError` are removed; `VbaProject::new()` changes and `VbaProject::from_cfb()` goes; the MSRV rises from 1.88 to 1.89 (READ, the crate's `Changelog.md`). python-calamine 0.10.0 calls none of the changed functions, names none of the removed variants, and every match it makes on the error enums ends in `_` (READ, `src/types/errors.rs`).

**Checked.** With 0001 and this patch, `cargo check --locked` compiles python-calamine with no error and no warning on Rust 1.97 (EXECUTED, 2026-12-04). Built natively with maturin for CPython 3.15.2, its own suite gives 69 passed and 1 xfailed, as with calamine 0.38.0, and the build's Excel golden job, whose expected output was written with the PyPI wheel, reproduces byte for byte (EXECUTED, 2026-12-04).

## The pull request text

> **Require calamine 0.39.0**
>
> calamine 0.39.0 fixes RUSTSEC-2026-0628: crafted `.xls`, `.xlsb` and `.ods` files made 0.38.0's readers panic or allocate without bound. This moves the requirement in `Cargo.toml` from 0.38.0 to 0.39.0 and updates `Cargo.lock`, where calamine's new dependency `cfb` brings `fnv` and `web-time`.
>
> No source change is needed. 0.39's breaking changes are `Range::from_sparse()` returning a `Result`, `#[non_exhaustive]` error enums with three variants removed, and the `VbaProject` constructors; python-calamine uses none of them, and its matches on the error enums already end in a wildcard. `cargo check` is clean and the test suite passes as before (69 passed, 1 xfailed, on CPython 3.15).
