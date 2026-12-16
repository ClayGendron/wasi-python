# 224: The catalogue and a manual for every name

- **Status:** drafted 2026-12-16 on `wasiverse-build`. Not reviewed, not built. No review before build is required: it changes no guest's bytes, imports or recipe.
- **Owner:** Clay Gendron
- **Kind:** the manifest crate (`crates/wasiverse-manifest`), the Python host, the command line. **Changes the public API:** `catalog()`, `manual()` and the `Program` type in Python; `wasiverse manual <name>` on the command line; `CatalogManifest::manual` in Rust. Adds one top-level folder, `manuals/`. Not build-class. Not otherwise structural.
- **Depends on:** Specifications 219 (`manifests/artifacts.toml`, the command line) and 221 (the catalogue's programs). Nothing in flight.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 3, and its evidence (`p1_surface_and_utils`, parts A, D and G, EXECUTED on `923fbb2`).

## Decisions

1. **`catalog()` returns the catalogue as data.** It returns a tuple of `Program`, a frozen dataclass, one for each program in the manifest's order: `name`, `aliases`, `version`, `licence`, `description`, `host_door`, `sessions`, `snapshots`, `installed`. Why public: the data is embedded in every wheel already, and the only way to reach it today is a private function or a second process running the command line (the memo, READ). Files, digests and download sizes stay out of `Program`; they are delivery, and `artifacts()` and the command line carry them.
2. **`installed` is presence, and it is cheap.** It is true when every file the program needs on this machine is found by the lookup `run` itself uses. It hashes nothing, opens no network connection, loads no engine and compiles nothing. A true value does not promise a digest; `run` still verifies as it does today. It is read afresh on each call, since a download can complete while the process lives. Why: an embedder asks on every listing of its commands, so the answer must cost a few file-system lookups and nothing more. Why it matters: today the only way to learn what is installed is to attempt a run of each name and catch `ArtifactsMissing` (the memo, EXECUTED).
3. **The catalogue is parsed once in a process.** The manifest is compiled into the binary and cannot change while the process lives. Today each `run` parses it twice (the memo, EXECUTED: six parses in three calls).
4. **`manual(name)` returns one name's manual as text.** `name` is any name the catalogue answers to, a program or an alias. An unknown name raises the `ValueError` that `run` raises for an unknown program, with the same message. It returns a `str` and no wrapper: a caller that wants a digest hashes the text.
5. **Every name has a manual.** The catalogue answers to 31 names today, 9 programs and 22 aliases, and the check counts them from the manifest. Names that behave alike share one text (`python` and `python3`; `jq` and `jaq`; `rg` and `ripgrep`; `js` and `qjs`). Names that take different forms have their own (`node`, `bun`, each of the sixteen utilities). The multi-call name `utils` has one that lists the sixteen. The manifest maps each name to its file.
6. **A manual is written here, not taken from `--help`.** Why: the sixteen utilities print no help at all (the memo, EXECUTED), and an upstream help text describes the native tool, not the build in the sandbox, which differs in what it refuses.
7. **Manuals ship inside the binary.** They are plain files under `manuals/`, UTF-8 with LF line ends, compiled into the manifest crate. So every host has them with nothing fetched, and a manual is readable whether or not its program is installed. Why: an embedder shows a manual at the moment it lists a command, and a call that lists must fetch nothing.
8. **Each manual is pinned.** `manifests/artifacts.toml` records the SHA-256 of each manual file, and a check recomputes it. Why: a manual is part of what a release promises about a program, so an edit must show as a changed digest in the diff that makes it.
9. **One shape, with a bound.** A manual has these sections, in this order, each headed by its name in capitals on a line of its own: `NAME` (the name and one line), `SYNOPSIS`, `DESCRIPTION`, `OPTIONS` (the options this build accepts), `DIFFERENCES` (which implementation it is, how it differs from the native tool of that name, and what the sandbox refuses), `EXIT STATUS`, `EXAMPLES`. It is at most 8,192 bytes. Why a bound: its reader is often a model that reads it whole, on every first use of a command.
10. **An example is run.** In `EXAMPLES`, each example is a command line, an optional standard input, and the exact standard output, in one fixed layout the check parses. Every manual has at least two. A check runs each example against the built guest and compares the output byte for byte. Why: a manual that cannot drift from the program it describes; the prose can still be wrong, the examples cannot.
11. **A manual names no host.** It says what the program does with its arguments, its input and the files it is given. It does not say how a host grants a folder. Why: the same text serves every host and every embedder.
12. **The command line prints it.** `wasiverse manual <name>` writes the same bytes to standard output and exits 0; an unknown name exits 2 with the list of names.

## Intent

An embedder can ask, in one cheap call, which programs exist, under which names, and which are present on this machine; and it can hand the reader of any name a short, tested account of what that name does in the sandbox.

## Design

```
manifests/artifacts.toml   [[programs]] ... manuals = { jq = "jq.txt", jaq = "jq.txt" }, manual_sha256 = { "jq.txt" = "…" }
manuals/*.txt  --compiled into-->  wasiverse-manifest:  CatalogManifest::manual(name) -> Option<&'static str>
                                   wasiverse-py:        catalog() -> (Program, ...);  manual(name) -> str
                                   wasiverse-cli:       wasiverse manual <name>
```

`catalog()` builds its tuple from the parsed manifest, held once for the process, and fills `installed` from the same private lookup that `run` uses to find a program's files, called for presence only. The Python program's presence is read the way `artifacts()` finds its set. `Program` and both functions are exported from `python/wasiverse/__init__.py`.

Two kinds of check, in two tiers. The shape check needs no guest: every name maps to a manual, every manual has the seven sections in order, is within the bound, holds at least two examples in the fixed layout, and matches its digest. The example check needs the built guests, so it runs where the guests' own verification runs, and reports how many examples it ran.

The thirty-one manuals are written from the programs as built: each option listed is one the guest accepts, and each difference is one the guests' documentation or verification already records (onetrueawk, jaq, FreeBSD sed, QuickJS-ng, the refused modules and commands).

## Scope

In scope: `manuals/`, `manifests/artifacts.toml` (the name map and digests), `crates/wasiverse-manifest`, `crates/wasiverse-py`, `python/wasiverse/_artifacts.py` and `__init__.py`, `crates/wasiverse-cli`, `tests_wasiverse/public_api.txt`, the example runner beside `guests/verify_all.py`, `docs/wasiverse/python.md`, `guests.md` and `cli.md`.

Out of scope: a catalogue function in the Node binding (the command line's `catalog --json` serves a script); a `--help` option added to any guest; manuals in another language; a manual for a stored module; any change to how a program is downloaded, verified or found.

## Acceptance criteria

1. `catalog()` returns nine `Program` values whose names, aliases, versions, licences and descriptions equal the manifest's, in its order.
2. With an empty store every `installed` is false. With one program's files put in place, that program's is true and the other eight are false. Across both calls a spy counts zero digests computed, zero network connections and zero files opened for reading, and `stats()` shows nothing compiled and nothing loaded.
3. A spy on the manifest parser counts one parse across one hundred `run` attempts and one hundred `catalog()` calls in one process.
4. `manual(name)` returns text for every name the manifest answers to, counted from the manifest (31 today). An unknown name raises `ValueError` and reads no file.
5. Every manual passes the shape check, and its SHA-256 equals the one in `manifests/artifacts.toml`.
6. With an empty store, `manual(name)` still returns every manual.
7. The example check runs every example of every manual against the built guests, at least 62 in all, and every output matches byte for byte.
8. `wasiverse manual jq` prints the bytes `manual("jq")` returns; `wasiverse manual nosuch` exits 2.
9. `tests_wasiverse/public_api.txt` shows `catalog`, `manual` and `Program`; the repository's hygiene check passes over `manuals/`; `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
