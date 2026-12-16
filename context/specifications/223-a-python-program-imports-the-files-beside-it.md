# 223: A Python program imports the files beside it

- **Status:** drafted 2026-12-16 on `wasiverse-build`; reviewed the same day (`context/reviews/223-a-python-program-imports-the-files-beside-it-spec-2026-12-16.md`) and rewritten against its nine findings; round 2 of the review found three more (its R2-1 to R2-3) and one note, all written in, and then said it lands. Not built.
- **Owner:** Clay Gendron
- **Kind:** build-class (`recipes/reactor_bootstrap.py`, so the Python set is rebuilt), the Python host. **Changes the public API:** one keyword-only argument, `local_imports: bool = False`, on `run`, `run_async` and `Session` (three lines of `tests_wasiverse/public_api.txt`, each allowed by specification 049, Decision 8). It loosens no default (constitution §4.15): the argument is off unless the embedder turns it on, and with it off nothing changes. Not structural.
- **Depends on:** Specification 222 (the working directory, and the reactor's rule for a run the program's own code starts). Specification 054, whose rules for `import_path` stay in force. Specification 226 covers the other interpreters.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 2, and its evidence (`p4_stored_modules_import`, `p6_source_only_finder_spike`, `p8_names_a_package_looks_for`, EXECUTED on `923fbb2`); the review's probes (EXECUTED, in its header). The owner's ruling of 2026-12-16 in `context/decisions.md`: files an embedder stores import one another.

## Decisions

1. **The surface is one switch, `local_imports`.** With it on, the program's own folder joins the import path. With it off, nothing changes. Why a switch and not an entry of `import_path`: only the guest knows what is being run, so a host that named the folder would have to repeat the guest's parsing of its arguments.
2. **Which folder.** For a script it is the folder that holds the script, with a relative script name resolved against the working directory. For `-c`, `-m`, standard input and a session it is the working directory as it stands at the start, after specification 222's step. The entry is a fixed absolute path: a later `os.chdir` does not move it. A script that is itself a folder or a zip is its own entry, first on the path as CPython places it; the switch adds no entry for it.
3. **The folder `/` is never added.** A script at the top level, or `-c` with no `cwd`, gets no entry. Why: with `/` on the path every grant and mount of the call is an importable package, and specification 054 refuses `/` as an entry.
4. **Any place may serve the folder.** A mount, read-only or writable, a grant, or the root. Specification 054's nesting checks do not apply to it; they still apply to every entry of `import_path`. Why: the owner ruled that stored files import one another, and an embedder's store is a mount its callers write to.
5. **The folder comes last.** The import path is the standard library, then `import_path` in the order given, then the folder. Why: a stored `random.py` must not replace the runtime's module, nor a stored file an embedder's helper, by taking its name. CPython puts the folder first; this differs on purpose.
6. **A name the runtime lacks can come from the folder.** `import pandas` looks for 13 top-level names the runtime lacks (`pyarrow`, `numexpr` and eleven more) on both binaries, and a stored `pyarrow.py` is imported by it and breaks it; from an image that already imported pandas none is looked for (`p8`, EXECUTED). An embedder's package that has no `__init__.py` also gains the modules of a same-named folder beside the program. The documentation states both.
7. **With the switch on, stored code is loaded from source.** In such a run the reactor serves every directory with a finder that loads `.py` files and nothing else, except the entries that are on the path when the run starts (the standard library and the `import_path` entries) and the paths under one, matched by path components. For those the stock finder serves as today, bytecode included. Why: a bytecode file planted in `__pycache__` with a header that matches the source runs in place of the source, while every reader of the source sees other code (the memo, EXECUTED). Why every directory: a script that is a folder, a sub-package, and a folder the program adds to `sys.path` itself would otherwise still run a planted file (the review, EXECUTED). What it costs in such a run: a module kept only as a `.pyc` outside `import_path` does not import. A zip archive is one stored file and is read as CPython reads it. It is also cheaper: 34 provider calls and not 60 for the memo's five modules. Why not with the switch off too: CPython's own tests run in this guest and import from bytecode alone in folders they make, and the other host of this set must see no change (the review's round 2, EXECUTED).
8. **Nothing is written.** The guest writes no bytecode today and writes none here.
9. **The switch reaches the guest as a leading host flag.** The host places its flags after the import-path prelude, so the run that parses the caller's program takes them, and the reactor takes every leading host flag in any order, where today it reads one position. Why not before it: the outer run would add the wrong folder, ahead of `import_path`. The host refuses the flag as the first item of a caller's `argv`, as it already refuses the results flags there, so a caller cannot turn on what the embedder left off. The same change repairs `results=` given with `import_path`, which the present order loses (the review, EXECUTED).
10. **A session's folder is set once.** The entry is appended at the opening, after the working directory is entered, and recorded. A session restored from a checkpoint with the switch on keeps the recorded folder, whatever directory a turn moved to; restored with the switch off it has no folder and no source-only finder. A starting image carries neither.
11. **A miss costs one file call.** Each import of a top-level name that the standard library and `import_path` lack makes one `stat` of the folder, counted against `max_file_calls`; the first also lists it. `import pandas` on the plain binary went from 25 provider calls to 51 (the review, EXECUTED). The documentation says so.
12. **What the security model says afterwards.** With `local_imports` off, nothing changes: the runtime puts no stored folder on the import path, except a script that is itself a folder, which is read with its bytecode as CPython reads it. With it on, the files beside the program are code, as the program file already is, and all stored code in the run comes from the source a reader sees. The sandbox, the limits and the grants are unchanged. The documentation says that the switch is what gives an embedder the source-only rule, and to turn it on only where whoever names the program may trust its folder.
13. **Only the Python program takes it, under any of its names.** `local_imports=True` with another `program` is refused with `ValueError`; `run_wasm` does not take it. Why: the other interpreters reach a file beside the program by their own rules, with no switch (specification 226).
14. **A session imports a module once.** A stored file changed between turns is read again only by `importlib.reload`.

## Intent

An embedder whose callers keep Python programs in its store lets one file import another with one switch, and a reader of a stored program can then trust that the source they read is the code that runs.

## Design

```
run(["/work/main.py"], local_imports=True, import_path=["/lib"], mounts=[Mount(p, "/")])
  guest argv: [argv0, -c <import-path prelude>, <host flags>, "/work/main.py"]
  outer run:  enters the working directory (222); runs the prelude: sys.path += ["/lib"]
  inner run:  takes the host flags; records the path it starts with: [stdlib zip, "/lib"]
              parses: mode "script", target "/work/main.py"; appends "/work"
              import helper -> provider.stat("/work/helper.py"), provider.read("/work/helper.py")
```

The source-only finder is the standard file finder given one loader for one suffix, `.py`, whose code comes from compiling the source it has just read. It is one path hook, placed ahead of the stock one when a start takes the flag; a start without the flag removes it, so an image or a checkpoint never hands it on. The set it stands aside for is recorded at each start, after a session's setup or an image's making has added its `import_path` entries. A module's `__file__` is its path in the folder, so a traceback names the stored file.

The check of `local_imports` runs with the other argument checks, before any work: its type, then the program. `docs/wasiverse/python.md` gains the argument and Decisions 2, 3, 5, 6 and 11 in plain words; the security model page gains Decisions 7 and 12.

## Scope

In scope: `recipes/reactor_bootstrap.py`, the Python set's rebuild and its digests in `manifests/artifacts.toml`, `python/wasiverse/_runner.py` (the flag and the order of the guest's arguments), `_validate.py`, the session, `tests_wasiverse/public_api.txt`, the documentation pages.

Out of scope: an `import_path` entry served by a mount; the folder ahead of the standard library; a bytecode cache; an option on the Node binding or the command line, neither of which carries `import_path`; retiring the prelude; the other interpreters; any change with the switch off.

## Acceptance criteria

1. The memo's layout (a script, a sibling module, a package with a relative import, a sub-package that imports from its parent) prints `42 tool+shared deep+shared` with `local_imports=True`, on a read-only mount, a writable mount, a read-only grant and a writable root, on both binaries, and with the script named relatively under `cwd`. `helper.__file__` is `/work/helper.py`.
2. The same call with the switch off fails with `ModuleNotFoundError`, and the guest's import path is the standard library alone. Every existing check of specification 054 passes unchanged, and an `import_path` entry that lies under the folder and holds only a `.pyc` still imports with the switch on.
3. With `cwd="/work"`, `python -c "import helper"` and `python -m pkg.tool` import from `/work`, and still do after the program calls `os.chdir`. A session opened with `cwd="/work"` imports `helper` in its first turn, and a session restored from a checkpoint taken after a turn changed directory imports from `/work`. With no `cwd`, and for a script at `/main.py`, the path gains no entry.
4. The path's order is the standard library, the `import_path` entries, the folder: for a script, for `-c` and for a session, each with `import_path` set, and once with `results=True`, whose value is returned. A stored `random.py` that would end the program is never imported. A module of one name in an `import_path` entry and in the folder is imported from the entry. A stored `pyarrow.py` is imported by `import pandas` on both binaries, and not from a starting image made by `import pandas`.
5. With the switch on, a bytecode file made by the guest's own interpreter with a header that matches the source is planted in four places: `__pycache__` beside the program, `__pycache__` in a sub-package, `__pycache__` of a script that is a folder, and `__pycache__` of a folder the program adds to `sys.path` itself. In each the output is the source's and the provider's record holds no path that contains `__pycache__` and none that ends in `.so`. A lone `helper.pyc` beside the program is not imported. With the switch off, `sys.path_hooks` is what it is today and a module kept only as a `.pyc` in a folder the program adds still imports, in a run, in a session, and in a session restored without the switch from a checkpoint of one that had it.
6. For the memo's layout the provider's record holds exactly 3 `list` calls and one `read` of each imported module; twenty imports of absent names add exactly twenty `stat` calls of the folder and no other call; on a writable mount the record holds no write, `mkdir`, `rename` or `remove`.
7. `local_imports` given a value that is not a `bool` raises `TypeError`; given `True` with another program it raises `ValueError`; a caller's `argv` that begins with the host's flag raises `ValueError`, switch on or off; `program="python3"` takes it; all with zero provider calls where refused.
8. A run from a starting image imports from the folder with `local_imports=True`, and has no folder on its path without it. After a stored file changes between two turns, the second turn's `import` returns the first version and `importlib.reload` the second.
9. `tests_wasiverse/public_api.txt` shows `local_imports`, the Python guest's own suite passes on the rebuilt set, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
