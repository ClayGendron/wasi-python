# Python API

Install with `pip install wasiverse`, `npm install wasiverse` or `cargo install wasiverse`; every route is on [Install](install.md).

The `wasiverse` Python package wraps `wasiverse-core` as a `cp311-abi3` native extension. Its Linux wheels need glibc 2.28 or later (`manylinux_2_28`), or musl 1.2 or later. Importing `wasiverse` loads no WebAssembly engine until you execute code, load a snapshot, or read engine statistics.

## Downloading verified artifacts

Install `wasiverse` and download the pinned Python runtime (or any other catalog program) with `wasiverse.download()` or the `wasiverse download` command, which the wheel puts on your path:

```python
import wasiverse

files = wasiverse.download("python")
```

```bash
wasiverse download python
```

Downloaded files are verified against the SHA-256 digests embedded in the wheel's manifest. Re-running `download()` against a verified store performs zero HTTP requests. `download(..., from_dir=folder)` reads the release's files from a folder and opens no connection. `$WASIVERSE_BASE_URL` names a mirror. A `run` never downloads; a missing program raises `ArtifactsMissing`, naming `wasiverse download <program>`.

## The catalogue and manuals

`wasiverse.catalog()` returns a tuple of `Program`, one per catalogue program, ordered by tier and then name. Each has the manifest's fields: `name`, `aliases`, `tier`, `version`, `licence`, `description`, `exec_model`, `has_host_door`, `supports_sessions` and `supports_snapshots`. `installed` is true when a default `run` of the program would find its files. A `run` from Python finds files in a source checkout's build folder and in the wheel's own folder as well as in the store, so `installed` here can be true where Node's and Rust's `catalog()` say false. Checking it opens no file, makes no network request and compiles nothing. `run` still verifies the files' digests.

`wasiverse.manual(name)` returns the manual of any name the catalogue answers to, programs and aliases alike, as a `str`. It works whether or not the program is installed. An unknown name raises `ValueError` listing every name.

`wasiverse.packages("python")` returns the packages the Python program carries, as a tuple of `Package` with `name`, `version`, and `imports`. It reads them from the standard library zip and starts no guest. Only `python` and its alias `python3` have a package listing today. Any other catalogue name raises `ValueError`, and so does an unknown name.

```python
import wasiverse

ready = [p.name for p in wasiverse.catalog() if p.installed]
print(wasiverse.manual("jq"))
```

## One-shot execution

`wasiverse.run(program, argv)` runs a program synchronously and returns a `Completed` object with `exit_code`, `stdout`, `stderr`, `trapped`, `fuel_used`, `truncated`, `files`, `tools`, `image_sha256`, `value`, and `displays`.

```python
import wasiverse

res = wasiverse.run("python", ["-c", "import numpy as np; print(int(np.arange(5).sum()))"])
assert res.exit_code == 0
assert res.stdout == b"10\n"
```

The first argument names the program. It is `"python"` or any other downloaded catalog guest (`"awk"`, `"sed"`, `"sqlite3"`, `"rg"`, `"jq"`, `"perl"`, `"js"`, `"utils"`). The second is its arguments, a list of strings, and may be left out. Call `wasiverse.run_wasm(wasm_bytes, ...)` to execute an arbitrary WebAssembly module inside an in-memory cache without persisting it to disk.

## Async execution and streaming output

`wasiverse.run_async()` and `Session.run_async()` yield back to the event loop across guest fuel slices, async tools, and virtual filesystem providers without holding worker threads across `await`. Pass `on_output=` (a synchronous callback or an `OutputFeed` async iterator) to read stdout and stderr chunks while the guest runs.

`wasiverse.run_wasm_async(wasm, ...)` is the async form of `run_wasm`. It takes the same arguments, with `executor=` in place of `cancel=`, and returns the same `Completed`. It reads and compiles the module on the executor, then runs it on the loop. Cancelling the task ends the guest; a cancel during the compile waits for the compile to finish and then raises `CancelledError`.

```python
res = await wasiverse.run_wasm_async(wasm_bytes, ["prog", "data.txt"], mounts=[mount])
```

Mount providers may define `async def` methods in either async entry. `host=` stays synchronous in every entry; async work through the Host Door goes through `tools=`. The synchronous `run` and `run_wasm` raise `TypeError` at once when a provider method the run can reach is `async def`, and the message names the async entry to use instead.

## Grants, virtual mounts, and limits

Guests start with no writable directories and no host paths visible. Use `Grant(host_path, guest_path, writable=False)` to expose a host directory, or `Mount(provider, guest_path, writable=False)` and `HandleMount` to serve in-memory or custom Python providers.

Pass `cwd=` to name the working directory. It is an absolute guest path that the call's root, a grant or a mount serves, or `/`. The guest gets `PWD` set to it, and every catalogue program enters it before anything else, so a relative name such as `data.csv` is read there. `run`, `run_async`, `run_wasm`, `run_wasm_async` and `Session` take it. A session enters it once, when it opens.

```python
res = wasiverse.run("python", ["-c", "print(open('data.csv').read())"], grants=[wasiverse.Grant("./data", "/data")], cwd="/data")
```

A relative path, a `..` part, a trailing `/`, a folder nothing serves, or `PWD` in `env=` raises `ValueError` before anything runs. A folder that is missing, or a file, ends the run with exit status 125 and one line on standard error: `wasiverse: cannot enter working directory <path>: <reason>`. A session raises `SessionEnded` with that line at its first `run`. With no `cwd`, the environment holds no `PWD`. A fresh instance starts at `/`, and one from an image or a checkpoint starts where its maker left it.

Limits are passed on each call. `run` and `run_async` take `fuel`, `deadline_s`, `memory_bytes`, `output_bytes`, `output_keep`, `max_file_calls`, `max_open_files`, `max_tool_calls`, `max_host_request_bytes`, and `max_tool_request_bytes`. `run_wasm`, `run_wasm_async`, and `Session` take the ones that apply to them. A limit you leave out takes its built-in value. Fuel has no limit, the deadline is 60 seconds, memory is 1 GiB, output is 16 MiB, a call may make 10,000 file calls and hold 1,024 files open, a call may make 1,000 tool calls, a host request may be 1 MiB, and a tool request may be 16 MiB. To use the same limits on many calls, keep them in one dictionary.

```python
limits = {"fuel": 5_000_000_000, "deadline_s": 10, "memory_bytes": 256 << 20}
res = wasiverse.run("python", ["-c", "print(sum(range(10)))"], **limits)
```

The async entries share a pool of worker threads, one per CPU and at most 8. Pass `executor=` to run a call on a pool of your own.

## Imports from the program's folder

Pass `local_imports=True` to let a Python program import the files beside it. `run`, `run_async` and `Session` take it. It is off by default, and with it off the import path is the standard library and `import_path` alone.

```python
res = wasiverse.run("python", ["/work/main.py"], mounts=[wasiverse.Mount(store, "/work")], local_imports=True)
```

The folder is the one that holds the script. A relative script name is read against `cwd`. For `-c`, `-m`, standard input and a session, the folder is the working directory as the call starts. It is fixed then, so a later `os.chdir` does not move it. A session restored from a checkpoint with `local_imports=True` keeps the folder its opening recorded, or, if it was opened without the switch, takes the directory it is in when it is restored. A script that is itself a folder or a zip is already first on the path, as in CPython, and gains no other folder. The folder `/` is never added: a script at the top level, or `-c` with no `cwd`, imports from no folder.

The folder comes last. The import path is the standard library, then `import_path` in the order given, then the folder. A stored `random.py` never replaces the runtime's module, and a module in an `import_path` entry wins over a stored file of the same name. This differs from CPython, which puts the folder first.

A name the runtime lacks can still come from the folder. `import pandas` looks for names it does not ship, such as `pyarrow` and `numexpr`, so a stored `pyarrow.py` is imported by pandas and breaks it. A starting image that already imported pandas looks for none. A package in `import_path` that has no `__init__.py` also takes the modules of a folder of the same name beside the program.

Each miss costs one file call. An import of a top-level name that the standard library and `import_path` lack makes one `stat` of the folder, counted against `max_file_calls`, and the first one also lists it. `import pandas` on the plain binary makes 26 more file calls with the folder than without it.

Stored code is read from its `.py` source alone and nothing is written; [the security model](security.md) says why. A session imports a module once: a stored file changed between turns is read again only by `importlib.reload`. A value of `local_imports` that is not a `bool` raises `TypeError`. `local_imports=True` with any program but Python raises `ValueError`, and so does an `argv` that begins with `-Xhost-local-imports`, the flag that carries the switch to the guest. A Python set built before the switch refuses it with `ArtifactsMissing`.

## Sessions, snapshots, and tools

- **`Session`** keeps one interpreter alive across turns. It takes the program's name first, as in `wasiverse.Session("python")`, and runs one turn with `session.run(code)` or `await session.run_async(code)`. It ends when you close it, or after 15 minutes with no call. Pass `idle_s` to change that bound, or `idle_s=None` for none. It has no age limit unless you pass `lifetime_s`. `session.checkpoint()` captures the live interpreter's memory as a reusable `Snapshot`. A program whose catalogue entry has no sessions raises `ValueError`, which lists the programs that have them. `import_path`, `local_imports`, `results`, `figures`, `artifacts`, and `snapshot=False` are for Python alone, and `run` and `Session` raise `ValueError` for each with another program. `checkpoint()` and a `Snapshot` to start from need a program whose catalogue entry has snapshots.
- **A fork** is a session or a run started from a checkpoint, as in `wasiverse.Session("python", snapshot=image)`. It starts with the memory the checkpoint captured, so imports and variables are already there. A snapshot's `origin.program` names the program that made it, and a session or a run of another program raises `SnapshotMismatch`, which names both programs.
- **`make_snapshot()` and `make_package_snapshot()`** run a deterministic prelude once and save a verified `Snapshot` whose starting image is checked by SHA-256 on load.
- **`wasiverse.tools`** exposes typed host functions to guest code through the Host Door protocol (`@tool`, `Tool`, `ToolCall`, `gate=`), and `results=True` / `figures=True` capture structured display records and Matplotlib PNG figures alongside stdout.
