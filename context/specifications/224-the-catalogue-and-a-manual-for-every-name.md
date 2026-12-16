# 224: The catalogue and a manual for every name

- **Status:** drafted 2026-12-16 on `wasiverse-build`; reviewed before build the same day (`../reviews/224-the-catalogue-and-a-manual-for-every-name-spec-2026-12-16.md`, "Does not land yet": three High, two Medium, five Low); revised against all ten findings, and the review's Disposition says where each went. Round 2 of the review asked for two more changes (its R2-1 and R2-2) and two notes, all written in, and then said it lands. Not built.
- **Owner:** Clay Gendron
- **Kind:** build-class, the release's manifest step (`release/generate_wasiverse_manifest.py` must carry two new keys); the manifest crate; the Python host; the command line. **Changes the public API:** `catalog()`, `manual()` and the `Program` type in Python; `wasiverse manual <name>` on the command line; `CatalogManifest::manual` in Rust. It changes no guest's bytes. Not structural: the one new cache is held on the process object (decision 3).
- **Depends on:** Specifications 219 (`manifests/artifacts.toml`, the command line, the release's manifest step) and 221 (the catalogue's programs). Nothing in flight.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 3, and its evidence (`p1_surface_and_utils`, parts A, D and G, EXECUTED on `923fbb2`); the pre-build review's probes (EXECUTED there: the manifest generator drops unknown keys; `artifacts()` passes on a store that holds only `MANIFEST`).

## Decisions

1. **`catalog()` returns the catalogue as data.** It returns a tuple of `Program`, a frozen dataclass, in the order the command line's `catalog` prints (by tier, then name). Its fields use the manifest's own names: `name`, `aliases` (a tuple), `tier`, `version`, `licence`, `description`, `exec_model`, `has_host_door`, `supports_sessions`, `supports_snapshots`, and `installed`. Why public: the data is in every wheel already, and the only way to reach it today is a private function or a second process (the memo, READ). Why the manifest's names: one vocabulary across Rust, the command line's JSON and Python. Files, digests and sizes stay out; they are delivery.
2. **`installed` means a default `run` would find its files.** One function owns the answer to "which files does a default run of this program need, and where are they looked for"; `run` asks it for paths and `catalog()` asks it for presence, so the two cannot disagree. Today that is: for `python`, `MANIFEST`, `SHA256SUMS`, the standard-library zip and the snapshot binary, in the roots `run` searches for the Python set; for every other program, the first guest file found in the role order `run` uses, plus the program's library file where it has one (`perl-lib.zip`), in the roots `run` searches for catalogue programs. Notices and precompiled `.cwasm` files never count, since `run` does not need them. The check is presence only: it opens and hashes no file, opens no network connection, loads no engine and compiles nothing, and `run` still verifies digests as today. It is read afresh on each call. Why defined by `run`: an answer that disagrees with `run` is worse than none (the review, EXECUTED: a `MANIFEST`-only store looks installed through `artifacts()`).
3. **The catalogue is parsed once in a process**, and held on the process object beside its other caches. A check that supplies another manifest resets it there. Today each `run` parses it twice (the memo, EXECUTED).
4. **`manual(name)` returns one name's manual as a `str`.** `name` is any name the catalogue answers to. An unknown name raises `ValueError` whose message lists every name, programs and aliases alike.
5. **Every name has a manual; there are 27 texts for 31 names.** Names that behave alike share one text (`python` and `python3`; `jq` and `jaq`; `rg` and `ripgrep`; `js` and `qjs`). `node`, `bun`, each of the sixteen utilities and the multi-call name `utils` have their own. The manifest maps each name to its file, and the checks count from that map.
6. **A manual is written here, not taken from `--help`.** The sixteen utilities print no help (the memo, EXECUTED), and upstream help describes the native tool, not the sandboxed build.
7. **Manuals live inside the manifest crate and ship in every binary.** They are files under `crates/wasiverse-manifest/manuals/`, UTF-8 with LF line ends. The crate holds a table of `include_str!` lines, one per file, and a check holds that table equal to the manifest's map. Why inside the crate: a published crate packs only its own folder, so a file outside it would compile here and fail for everyone who builds the crate from the registry (the review). Why a table and a check, not a build script: the crate has none, and the check is ten lines. A manual is readable whether or not its program is installed.
8. **Each manual is pinned in the manifest, and the release keeps the pin.** Each program's entry gains `manuals`, the name-to-file map, and `manual_sha256`, a digest per file, in `manifests/artifacts.toml` and in the crate's mirror of it. The release's manifest generator carries both keys through unchanged. Why: a manual is part of what a release promises, and the generator today writes a fixed list of keys and would drop them (the review, EXECUTED).
9. **One shape, with a bound.** A manual has these sections in this order, each headed by its name in capitals on its own line: `NAME`, `SYNOPSIS`, `DESCRIPTION`, `OPTIONS` (those this build accepts), `DIFFERENCES`, `EXIT STATUS`, `EXAMPLES`. It is at most 8,192 bytes. `DIFFERENCES` names the implementation and the classes of thing the sandbox refuses; it points to the documentation for a full list and never enumerates modules. Why a bound: its reader is often a model that reads it whole.
10. **An example is run, and its layout makes that possible.** Each example states its arguments, an optional standard input, the expected exit status and the exact standard output, and may state an output cap, in which case the output is compared up to the cap. Every example runs with one fixture folder, kept beside the manuals, granted read-only at `/examples`, through the Python host, with `DeterminismConfig.deterministic` at the all-zero seed, so that folders are sorted and file times normalised. An example does not depend on a working directory, and the runner supplies a program's library file as `run` does. Each manual has at least two. Why the fixture, the status and the cap: nine utilities show nothing without files, and `yes` never ends (the review).
11. **Where the examples run.** The utilities' examples run in the pull request's guest job, which builds that guest and, to run them, the wheel. The other seven guests' examples run in the release's guest verification. Python's run in the Python host's checks against the built set. Each place reports how many it ran.
12. **A manual names no host and no embedder, and the hygiene scan reads it.** The scan gains the manuals folder and the `.txt` extension, and reads every file under the fixture folder, whatever its extension. Why: a manual is the most widely shown text the project ships.
13. **The command line prints it.** `wasiverse manual <name>` writes the same bytes and exits 0; an unknown name writes decision 4's list to standard error and exits 2, as `wasiverse run` does for an unknown program.

## Intent

An embedder can ask, in one cheap call, which programs exist, under which names, and which a run would find on this machine; and it can hand the reader of any name a short, tested account of what that name does in the sandbox.

## Design

```
crates/wasiverse-manifest/manuals/*.txt + examples/   --include_str! table-->  CatalogManifest::manual(name)
manifests/artifacts.toml (and the crate's mirror):   [[programs]] manuals = { jq = "jq.txt", jaq = "jq.txt" }
                                                                  manual_sha256 = { "jq.txt" = "…" }
release/generate_wasiverse_manifest.py:              carries both keys from the template to the release manifest
wasiverse-py:   catalog() -> (Program, ...)     manual(name) -> str        wasiverse-cli:  wasiverse manual <name>
```

The function of decision 2 lives in `python/wasiverse/_artifacts.py`; the two existing lookups are refactored to call it, and no third copy of the file list exists. The native module gains one function that returns a manual, declared in `_native.pyi`. The classifier in `release/ci_classifier.py` gains a rule so that a change to a manual or a fixture starts the guest job.

Two kinds of check. The shape check needs no guest: every name maps to a manual; the crate's table equals the map; every manual has the seven sections in order, is within the bound, holds at least two examples in the layout, and matches its digest. The example check is decision 11's.

## Scope

In scope: `crates/wasiverse-manifest` (the manuals, the fixtures, the table, the mirror of the manifest), `manifests/artifacts.toml`, `release/generate_wasiverse_manifest.py` and its check in `tests_wasiverse/test_download_and_manifest.py`, `release/ci_classifier.py`, `crates/wasiverse-py`, `python/wasiverse/_artifacts.py`, `_native.pyi`, `__init__.py` and its docstring, `crates/wasiverse-cli`, `crates/wasiverse-core/tests/repo_hygiene.rs`, the example runner, the guest job in `.github/workflows/wasiverse-ci.yml` (it builds the wheel to run the utilities' examples), `docs/wasiverse/python.md`, `guests.md` and `cli.md`. `tests_wasiverse/public_api.txt` gains three entries: `def catalog()`, `def manual(name)`, and the frozen dataclass `Program` with decision 1's eleven fields.

Out of scope: a catalogue function in the Node binding; a `--help` option in any guest; manuals in another language; a manual for a stored module; any change to how a program is downloaded or verified.

## Acceptance criteria

1. `catalog()` returns nine `Program` values whose fields equal the manifest's, in the order `wasiverse catalog --json` prints.
2. With every search root stubbed to an empty folder, every `installed` is false. Then, one case each: the utilities' guest file put in place makes `utils` true and the other eight false; a Python store holding only `MANIFEST` stays false; the full Python set makes it true; `perl.wasm` without `perl-lib.zip` stays false. Across all cases a spy counts zero digests computed, zero network connections and zero files opened for reading, and `stats()` shows nothing compiled or loaded.
3. For each of the nine programs, on the same stubbed roots, `installed` is true exactly when a default `run` gets past the file lookup: it raises no `ArtifactsMissing` that names a file not found. A placed file with the wrong bytes reads as installed, and `run` still refuses it.
4. A spy on the manifest parser counts one parse across one hundred `run` attempts and one hundred `catalog()` calls.
5. `manual(name)` returns text for every name in the manifest's map (31 today), with an empty store too. An unknown name raises `ValueError` listing all the names and reads no file.
6. Every manual passes the shape check; the crate's table equals the map; each digest matches in both copies of the manifest.
7. The release's generator, given the repository's template, renders a manifest whose `manuals` and `manual_sha256` equal the template's.
8. `cargo package -p wasiverse-manifest --list` names every manual and fixture, and one verified `cargo package -p wasiverse-manifest` builds.
9. Every example of every manual runs in its place of decision 11 and matches. Each place reports its count and meets its own floor: the utilities' 17 texts at least 34, the other seven guests' 9 texts at least 18, Python's text at least 2; 54 in all.
10. A manual with an embedder's name planted in it fails the hygiene scan; a changed manual path sets the guest job in the classifier's check.
11. `wasiverse manual jq` prints the bytes `manual("jq")` returns; `wasiverse manual nosuch` exits 2 with the list. `tests_wasiverse/public_api.txt` shows the three entries, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
