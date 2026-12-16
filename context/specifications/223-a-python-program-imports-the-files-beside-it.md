# 223: A Python program imports the files beside it

- **Status:** drafted 2026-12-16 on `wasiverse-build`; reviewed the same day (`context/reviews/223-a-python-program-imports-the-files-beside-it-spec-2026-12-16.md`) and rewritten against its nine findings. Not built.
- **Owner:** Clay Gendron
- **Kind:** build-class (`recipes/reactor_bootstrap.py`, so the Python set is rebuilt), the Python host. **Changes the public API:** one keyword-only argument, `local_imports: bool = False`, on `run`, `run_async` and `Session` (three lines of `tests_wasiverse/public_api.txt`, each allowed by specification 049, Decision 8). It loosens no default (constitution §4.15): the argument is off unless the embedder turns it on, and Decision 7 tightens one. Not structural.
- **Depends on:** Specification 222 (the working directory, and the reactor's rule for a run the program's own code starts). Specification 054, whose rules for `import_path` stay in force. Specification 226 covers the other interpreters.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 2, and its evidence (`p4_stored_modules_import`, `p6_source_only_finder_spike`, `p8_names_a_package_looks_for`, EXECUTED on `923fbb2`); the review's probes (EXECUTED, in its header). The owner's ruling of 2026-12-16 in `context/decisions.md`: files an embedder stores import one another.

## Decisions

1. **The surface is one switch, `local_imports`.** With it on, the program's own folder joins the import path. With it off, the import path is what it is today. Why a switch and not an entry of `import_path`: only the guest knows what is being run (a script, `-c`, `-m` or standard input), so a host that named the folder would have to repeat the guest's parsing of its arguments.
2. **Which folder.** For a script it is the folder that holds the script, with a relative script name resolved against the working directory. For `-c`, `-m`, standard input and a session it is the working directory as it stands at the start, after specification 222's step. The entry is a fixed absolute path: a later `os.chdir` does not move it. A script that is itself a folder or a zip is its own entry, first on the path as CPython places it, with the switch or without; the switch adds nothing to it.
3. **The folder `/` is never added.** A script at the top level, or `-c` with no `cwd`, gets no entry, and the documentation says to give the call a `cwd`. Why: with `/` on the path every grant and mount of the call is an importable package, and specification 054 refuses `/` as an entry for that reason.
4. **Any place may serve the folder.** A mount, read-only or writable, a grant, or the root. None of specification 054's nesting checks apply to it; they still apply, unchanged, to every entry of `import_path`. Why: the owner ruled that files an embedder stores import one another, and an embedder's store is a mount its callers write to.
5. **The folder comes last.** The import path is the standard library, then `import_path` in the order given, then the folder. Why the runtime first: a stored `random.py` cannot replace the module the runtime ships. Why `import_path` before the folder: a stored file must not replace an embedder's helper by taking its name. This differs from CPython, which puts the folder first, on purpose.
6. **A name the runtime lacks can come from the folder.** `import pandas` looks for 13 top-level names the runtime does not have (`pyarrow`, `numexpr`, `bottleneck` and ten more), on both binaries; a stored `pyarrow.py` is imported by it and breaks it; from a starting image that already imported pandas, none is looked for (`p8`, EXECUTED). An embedder's package that has no `__init__.py` also gains the modules of a same-named folder beside the program. The documentation states both.
7. **Stored code is loaded from source, with the switch on or off.** The reactor serves every directory with a finder that loads `.py` files and nothing else, except the entries that are on the path when the run starts (the standard library and the `import_path` entries, whichever host placed them) and the paths under one, matched by path components. For those the stock finder serves as today, bytecode included. Why: a bytecode file planted in `__pycache__` with a header that matches the source runs in place of the source, while every reader of the source sees other code (the memo, EXECUTED: the program printed `PLANTED`). Why with the switch off too: a script that is a folder, and a folder a program adds to `sys.path` itself, read planted bytecode today (the review, EXECUTED). This is a tightening. What it costs: a module kept only as a `.pyc` outside `import_path` no longer imports. A zip archive is one stored file and is read as CPython reads it. It is also cheaper: the memo's five modules cost 34 provider calls and not 60.
8. **Nothing is written.** The guest writes no bytecode today and writes none here.
9. **The switch reaches the guest as a leading host flag.** The host places its flags after the import-path prelude, so the run that parses the caller's program takes them, and the reactor takes every leading host flag in any order, where today it reads one position. Why not before the prelude: the outer run would add the working directory, not the script's folder, and add it ahead of `import_path`. The same change repairs `results=` given with `import_path`, which the present order loses (the review, EXECUTED).
10. **A session's folder is set once.** The entry is appended at the opening, after the working directory is entered, and recorded. A session restored from a checkpoint keeps the recorded folder, whatever directory a turn moved to. A starting image carries no folder.
11. **A miss costs one file call.** Each import of a top-level name that the standard library and `import_path` lack makes one `stat` of the folder, counted against `max_file_calls`; the first also lists it. `import pandas` on the plain binary went from 25 provider calls to 51 (the review, EXECUTED). The documentation says so.
12. **What the security model says afterwards.** With `local_imports` off, the runtime puts no stored folder on the import path, except a script that is itself a folder. With it on, the files beside the program are code, as the program file already is. In both, stored code runs from the source a reader sees. The sandbox, the limits and the call's grants are unchanged. The documentation tells an embedder to turn the switch on only where whoever names the program may trust the folder it is in.
13. **Only the Python program takes it, under any of its names.** `local_imports=True` with another `program` is refused with `ValueError`; `run_wasm` does not take it. Why: the other interpreters reach a file beside the program by their own rules, with no switch (specification 226).
14. **A session imports a module once.** A stored file changed between turns is not imported again; `importlib.reload` reads it again.

## Intent

An embedder whose callers keep Python programs in its store can let one file import another: the file beside it, a package, a sub-package. It turns this on with one switch, and a reader of a stored program can trust that the source they read is the code that runs.

## Design

```
run(["/work/main.py"], local_imports=True, import_path=["/lib"], mounts=[Mount(p, "/")])
  guest argv: [argv0, -c <import-path prelude>, <host flags>, "/work/main.py"]
  outer run:  enters the working directory (222); runs the prelude: sys.path += ["/lib"]
  inner run:  takes the host flags; records the path it starts with: [stdlib zip, "/lib"]
              parses: mode "script", target "/work/main.py"; appends "/work"
              import helper -> provider.stat("/work/helper.py"), provider.read("/work/helper.py")
```

The source-only finder is the standard file finder given one loader for one suffix, `.py`, whose code comes from compiling the source it has just read. It is one path hook, installed ahead of the stock one when the bootstrap loads, so both binaries and every image hold it; the set it stands aside for is recorded again at each start. A module's `__file__` is its path in the folder, so a traceback names the stored file.

The check of `local_imports` runs with the other argument checks, before any work: its type, then the program. `docs/wasiverse/python.md` gains the argument and Decisions 2, 3, 5, 6 and 11 in plain words; the security model page gains Decision 12; the `wasi_python` documentation gains Decision 7's sentence.

## Scope

In scope: `recipes/reactor_bootstrap.py`, the Python set's rebuild and its digests in `manifests/artifacts.toml`, `python/wasiverse/_runner.py` (the flag and the order of the guest's arguments), `_validate.py`, the session, `tests_wasiverse/public_api.txt`, the documentation pages.

Out of scope: an `import_path` entry served by a mount; the folder ahead of the standard library; a bytecode cache of any kind; an option on the Node binding or the command line, neither of which carries `import_path`; retiring the import-path prelude; the other interpreters.

## Acceptance criteria

1. The memo's layout (a script, a sibling module, a package with a relative import, a sub-package that imports from its parent) prints `42 tool+shared deep+shared` with `local_imports=True`, on a read-only mount, a writable mount, a read-only grant and a writable root, on both binaries, and with the script named relatively under `cwd`. `helper.__file__` is `/work/helper.py`.
2. The same call with the switch off fails with `ModuleNotFoundError`, and the guest's import path is the standard library alone. Every existing check of specification 054 passes unchanged, and an `import_path` entry that lies under the folder and holds only a `.pyc` still imports with the switch on.
3. With `cwd="/work"`, `python -c "import helper"` and `python -m pkg.tool` import from `/work`, and still do after the program calls `os.chdir`. A session opened with `cwd="/work"` imports `helper` in its first turn, and a session restored from a checkpoint taken after a turn changed directory imports from `/work`. With no `cwd`, and for a script at `/main.py`, the path gains no entry.
4. The path's order is the standard library, the `import_path` entries, the folder: for a script, for `-c` and for a session, each with `import_path` set, and once with `results=True`, whose value is returned. A stored `random.py` that would end the program is never imported. A module of one name in an `import_path` entry and in the folder is imported from the entry. A stored `pyarrow.py` is imported by `import pandas` on both binaries, and not from a starting image made by `import pandas`.
5. A bytecode file made by the guest's own interpreter with a header that matches the source is planted in four places: `__pycache__` beside the program, `__pycache__` in a sub-package, `__pycache__` of a script that is a folder (switch off), and `__pycache__` of a folder the program adds to `sys.path` itself (switch off). In each the output is the source's and the provider's record holds no path that contains `__pycache__` and none that ends in `.so`. A lone `helper.pyc` beside the program is not imported.
6. For the memo's layout the provider's record holds exactly 3 `list` calls and one `read` of each imported module; twenty imports of absent names add exactly twenty `stat` calls of the folder and no other call; on a writable mount the record holds no write, `mkdir`, `rename` or `remove`.
7. `local_imports` given a value that is not a `bool` raises `TypeError`; given `True` with another program it raises `ValueError`; `program="python3"` takes it; all with zero provider calls where refused.
8. A run from a starting image imports from the folder with `local_imports=True`, and has no folder on its path without it. After a stored file changes between two turns, the second turn's `import` returns the first version and `importlib.reload` the second.
9. `tests_wasiverse/public_api.txt` shows `local_imports`, the Python guest's own suite passes on the rebuilt set, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
