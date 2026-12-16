# 223: A Python program imports the files beside it

- **Status:** drafted 2026-12-16 on `wasiverse-build`. Not reviewed, not built. It needs a review before build: it changes the Python guest's recipe, and it narrows a sentence of the security model.
- **Owner:** Clay Gendron
- **Kind:** build-class (`recipes/reactor_bootstrap.py`, so the Python set is rebuilt), the Python host. **Changes the public API:** one keyword, `local_imports`, on `run`, `run_async` and `Session`. It loosens no default (constitution §4.15): the keyword is off unless the embedder turns it on. Not structural.
- **Depends on:** Specification 222 (`python -c` and `python -m` import from the working directory). Specification 054, whose rules for `import_path` it leaves in force.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 2, and its evidence (`p4_stored_modules_import`, `p6_source_only_finder_spike`, EXECUTED on `923fbb2`). The owner's ruling of 2026-12-16 in `context/decisions.md`: files an embedder stores import one another.

## Decisions

1. **The surface is one switch, `local_imports: bool = False`.** With it on, the program's own folder joins the import path. With it off, the import path is what it is today, exactly. Why a switch and not an entry of `import_path`: only the guest knows what is being run (a script, `-c`, `-m` or standard input), so a host that named the folder would have to repeat the guest's parsing of its arguments (the memo, READ).
2. **Which folder.** For a script it is the folder that holds the script, with a relative script name resolved against the working directory. For `-c`, `-m`, standard input and every turn of a session it is the working directory as it stands when the run starts. The entry is always a fixed absolute path. A script that is itself a folder or a zip is unchanged: it already goes on the path. Why a fixed path where CPython uses the empty string for `-c`: an entry that follows later changes of directory makes the same import find different files in one run.
3. **Any place may serve it.** A mount, read-only or writable, a grant, or the root. None of specification 054's nesting checks apply to it. They still apply, unchanged, to every entry of `import_path`. Why: the owner ruled that files an embedder stores import one another, and an embedder's store is a mount its callers write to.
4. **The folder comes last.** The import path is the standard library, then `import_path` in the order given, then the folder. Why the runtime first: specification 054's reason, unchanged; a stored `random.py` cannot replace the module the runtime ships, and both binaries answer alike. Why `import_path` before the folder: its entries are the embedder's own read-only code, and a stored file must not replace an embedder's helper by taking its name. This differs from CPython, which puts the folder first, on purpose.
5. **A name the runtime lacks can come from the folder.** Specification 054 states this rule for an entry and pins it; it holds here too. A stored `pytz.py` is imported by `import pandas` on the plain binary. The documentation says so.
6. **Source only.** The folder is served by a finder that loads `.py` files and nothing else. It never reads a `__pycache__` folder and never asks for an extension-module name. Why: a bytecode file planted beside a program, with a header that matches the source, runs in place of the source while every reader of the source sees other code (the memo, EXECUTED: the program printed `PLANTED`). Why it is also cheaper: the same five modules cost 34 provider calls and not 60, since the guest can load no extension module and nothing writes a bytecode file. Packages, sub-packages, relative imports and folders without `__init__.py` work as in CPython.
7. **Nothing is written.** The guest writes no bytecode today and writes none here.
8. **The guest sets the entry, at the start of a run.** `recipes/reactor_bootstrap.py` learns one leading flag, passed as the results flag is passed, and appends the entry after it has parsed its arguments, for a run and for a session's opening. Why not in the host's one-line prelude: decision 1. Why at run start: an image made earlier must not carry a folder.
9. **What the security model says afterwards.** With `local_imports` off, nothing writable is on the import path the runtime sets up, as today. With it on, the files beside the program are code, as the program file already is: a call that runs `/work/main.py` already runs stored bytes, and now also runs what that file imports from `/work`. The sandbox, the limits and the call's grants are unchanged. The documentation tells an embedder to turn it on only where whoever names the program may trust the folder it is in.
10. **Only the Python program takes it.** `local_imports=True` with any other `program` is refused with `ValueError`. `run_wasm` does not take it. Why: the other programs load a file by a path the program itself names, which is no import path.
11. **JavaScript and Perl need no switch, only proof.** A JavaScript file's `import "./b.js"` resolves against the importing file (the memo, READ, not run). A Perl program's `require "./lib.pl"` resolves against the working directory. This specification adds the checks that run both through a mount.
12. **A session imports a module once.** A stored file changed between turns is not imported again, as in any interpreter; `importlib.reload` reads it again.

## Intent

An embedder whose callers keep Python programs in its store can let one file import another: the file beside it, a package, a sub-package. It turns this on with one switch, and a reader of a stored program can trust that the source they read is the code that runs.

## Design

```
run(["/work/main.py"], local_imports=True, mounts=[Mount(p, "/")])
  guest argv: [argv0, <local-imports flag>, "/work/main.py"]
  reactor: parse -> mode "script", target "/work/main.py"
           sys.path = [stdlib zip, *import_path, "/work"]     "/work" served by the source-only finder
           import helper -> provider.stat("/work/helper.py"), provider.read("/work/helper.py")
```

The finder is the standard file finder given one loader for one suffix, `.py`, whose code comes from compiling the source it has just read. It is installed for the one entry and for the folders under it, and for nothing else on the path, so the standard library's zip and every `import_path` entry are served as today. A module's `__file__` is its path in the folder, so a traceback names the stored file.

The check of `local_imports` runs with the other argument checks, before any work: its type, then the program. `docs/wasiverse/python.md` gains the argument and decisions 2, 4 and 5 in plain words; the security model page gains decision 9.

## Scope

In scope: `recipes/reactor_bootstrap.py`, the Python set's rebuild and its digests in `manifests/artifacts.toml`, `python/wasiverse/_runner.py` and `_validate.py`, the session, `tests_wasiverse/public_api.txt`, the documentation pages, and checks for the JavaScript and Perl guests.

Out of scope: an `import_path` entry served by a mount (a program that wants a second folder adds it to `sys.path` itself, which works today); the folder ahead of the standard library; a bytecode cache of any kind; an import path for another language; an option on the Node binding or the command line, neither of which carries `import_path` today.

## Acceptance criteria

1. The memo's layout (a script, a sibling module, a package with a relative import, a sub-package that imports from its parent) prints `42 tool+shared deep+shared` with `local_imports=True`, on a read-only mount, a writable mount, a read-only grant and a writable root, on the plain binary and on the image.
2. The same call with the switch off fails with `ModuleNotFoundError`, and the guest's import path is the standard library alone. Every existing check of specification 054 passes unchanged.
3. With `cwd="/work"`, `python -c "import helper"` and `python -m pkg.tool` import from `/work`; a session opened with `cwd="/work"` imports `helper` in its first turn.
4. A stored `random.py` that would end the program is never imported. A module of one name in an `import_path` entry and in the folder is imported from the entry. A stored `pytz.py` is imported by `import pandas` on the plain binary and not on the image.
5. With a bytecode file planted at `__pycache__/helper.cpython-315.pyc`, made by the guest's own interpreter with a header that matches the source, the program's output is the source's, and the provider's record holds no path that contains `__pycache__` and none that ends in `.so`.
6. For that layout the provider's record holds exactly 3 `list` calls and exactly one `read` of each imported module, fifty repeat imports add no call, and on a writable mount the record holds no write, `mkdir`, `rename` or `remove`.
7. `local_imports` given a value that is not a `bool` raises `TypeError`; given `True` with another program it raises `ValueError`; both with zero provider calls.
8. A JavaScript file on a mount imports `./b.js`, requires `./c.js` and imports `./d.ts`, and a Perl program requires `./lib.pl` under `cwd`; each prints the expected line and the provider's record names the file by its absolute path.
9. `tests_wasiverse/public_api.txt` shows `local_imports`, the Python guest's own suite passes on the rebuilt set, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
