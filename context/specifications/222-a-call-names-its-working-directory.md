# 222: A call names its working directory

- **Status:** drafted 2026-12-16 on `wasiverse-build`; reviewed the same day (`context/reviews/222-a-call-names-its-working-directory-spec-2026-12-16.md`) and revised against its eleven findings; round 2 of the review says it lands, and its three Low notes are folded in. Not built.
- **Owner:** Clay Gendron
- **Kind:** build-class (the nine guests' recipes and digests, and the Python set), the core (`crates/wasiverse-core`), the three hosts. **Changes the public API:** one keyword-only argument, `cwd: str | None = None`, on `run`, `run_async`, `run_wasm` and `Session` (four lines of `tests_wasiverse/public_api.txt`, each allowed by specification 049, Decision 8: a keyword-only argument whose default keeps today's behaviour); `cwd` in the Node binding's `RunOptions`; `--cwd` on the command line. Not structural.
- **Depends on:** Specifications 217 (the core's run configuration), 218 (the Python host), 220 (the Node host), 221 (the guests). Nothing in flight. Whichever of this and specification 225 lands second gives `run_wasm_async` the argument.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 1, and its evidence (`p1_surface_and_utils`, `p2_python_guest`, `p5_start_directory_spike`, EXECUTED on `923fbb2`); the review's own probes (EXECUTED, listed in its header).

## Decisions

1. **The surface is one argument, `cwd`.** It is a guest path: a `str`, absolute, checked by the rule that checks a grant's guest path (no NUL, no empty, `.` or `..` component, no trailing `/`, and for a Python run not the reserved runtime path), except that `/` is allowed. The default, `None`, does nothing at all: a fresh instance is at `/`, an instance from an image or a checkpoint is where its maker left it, and the environment holds no `PWD`. Why an argument: a working directory is a fact about the call, like its arguments.
2. **The rule lives in the core, whole.** `RunConfig` and `SessionConfig` each gain `cwd: Option<String>`. The core checks the spelling, refuses a `PWD` key in either config's `env`, refuses a `cwd` nothing serves (Decision 3), and sets the guest's `PWD`. The Python host calls the same rule first only so that it raises before a module is compiled. Why: three hosts would otherwise carry three copies of one rule.
3. **A `cwd` must be served.** A `cwd` other than `/` that no root, grant or mount of the call serves is refused with `ValueError` and no file call, by the matching that already finds the server of an `import_path` entry. Only the call's own root, grants and mounts serve a `cwd`; a runtime's built-in mount does not. A folder that exists only as the parent of two grants is refused in the same way: no provider answers for it. `cwd="/"` is always accepted. Why: without this, the natural value `/` and any uncovered folder end the run with status 125 in the default layout, where `cwd=None` runs (the review, EXECUTED).
4. **The guest enters the directory; the host cannot.** WASI preview1 has no current directory. wasi-libc keeps one in the guest's memory and makes each relative name absolute before it calls the host (the memo, section 1). So the core sets `PWD`, and each catalogue program enters that directory as its first act. Why `PWD`: the Perl guest already reads it, and it is the name a program expects. Why this lasts: on WASI preview 2 the host supplies the starting directory; `cwd` then feeds that value and the step in each guest is deleted, with no change to any host's surface.
5. **`cwd` is the only way to say it.** A `PWD` key in `env=` is refused with `ValueError`, whose message names `cwd`. `make_snapshot` and `make_package_snapshot` take no `cwd` and refuse `PWD` too: an image carries no directory of a call. Why: two ways to say one thing can disagree.
6. **A directory that cannot be entered ends the run.** The step writes one line to standard error, `wasiverse: cannot enter working directory <path>: <reason>`, and exits with status 125 before the program's own code runs. It never falls back to `/`. Why: a relative write or delete would otherwise land in a folder the caller did not name. The line is what marks the step: 125 is also any program's own `exit 125`.
7. **The step's cost is one counted file call.** The guest's entry is the check: one `stat` of the directory, counted against `max_file_calls`. Two edges are stated, not prevented. For `/` the step makes no call: it restores wasi-libc's starting value, as the Perl reactor's `forget_cwd` does. With `max_file_calls=0` the run traps `out of file calls` before the step can report.
8. **One source, linked by every guest built here.** `guests/common/start_dir.c` holds the step as a function, and a second object holds a constructor that calls it. The C guests (`awk`, `sed`, `sqlite3`, `perl.wasm`, the C entry of `js`) link both. The Rust guests (`utils`, `rg`, `jq`) link both through `-C link-arg` in the `RUSTFLAGS` their `build.sh` already sets. No guest carries a patch for it, and one message serves all. Why: the review ran a constructor linked into an unmodified Rust binary and got the same record and the same 125, so a patch would be an avoidable one.
9. **A reactor takes the step at its run entry, once.** `perl-reactor.wasm` links the function without the constructor, calls it at the top of `run()`, and keeps `forget_cwd` in its image step; the old silent constructor in `wasi-stubs.c` is removed. The Python guest takes the step in `recipes/reactor_bootstrap.py`, in the run or the first turn that the host starts, and never in a run the program's own code starts (the host's import-path prelude starts one). For `/` the bootstrap calls a function in `recipes/reactor_main.c` that restores the starting value, since `os.chdir("/")` fails where nothing is granted at `/`. Why the bootstrap and not a host prelude: a session has no prelude, the command line would need a second copy, and every other guest enters its own directory.
10. **The Python set is rebuilt, and its other host is told.** The bootstrap is frozen into both Python binaries, so this is a new set. The `wasi_python` host passes a caller's `PWD` through today; with the new set that call enters the directory or exits 125. Its documentation says so and one check pins it.
11. **A session's directory is set once, at its opening.** A session whose directory cannot be entered ends before its first turn's code runs: the bootstrap ends the session when the step fails in the first turn's setup, and for that case alone the first `Session.run` raises `SessionEnded` whose reason is the line. A turn that changes directory changes it for later turns, and a checkpoint carries it. `PWD` stays the opening's directory; a turn's `chdir` does not update it. `Session.run` takes no `cwd`.
12. **A stored module is given `PWD` and nothing more.** A module that reads it at start has a working directory; one that does not starts at `/`. The documentation shows the step.
13. **No program loads code from its working directory at start.** That holds today for all nine, and a check keeps it. Why it is said here: this specification lets a caller name a writable store as the directory.
14. **A provider never learns the directory.** After the step every path a provider receives is absolute. No provider protocol changes.

## Intent

A caller that runs a command in a folder gets what a shell gives: relative names resolve against that folder, in every catalogue program, through any grant or mount, and a folder that does not exist is an error the caller sees.

## Design

```
host: run(argv, cwd="/work", mounts=[Mount(p, "/")])
  -> core: check spelling; no PWD in env; "/work" served by mounts[0]
           RunConfig { cwd: Some("/work"), .. }   env gains PWD=/work
     -> guest start: PWD absolute? enter it -> stat("/work") reaches the provider
          ok   -> main():  open("data.txt") -> provider.read("/work/data.txt")
          fail -> stderr "wasiverse: cannot enter working directory /work: ..."; exit 125
```

Checks run before any work, in this order: the type of `cwd`, its spelling, `PWD` in `env=`, then whether anything serves it.

The step, in words: read `PWD`; if it is absent or not absolute, do nothing; if it is `/`, restore the starting value; otherwise change directory to it; on failure write the line and exit 125. Each guest's `build.sh` compiles `start_dir.c` with the guest's own compiler flags, so no new tool is pinned.

Every guest's bytes change, so `manifests/artifacts.toml` takes the new digests and sizes. `docs/wasiverse/python.md`, `node.md`, `cli.md` and `guests.md` gain the argument; `guests.md` gains the convention for a stored module.

## Scope

In scope: `crates/wasiverse-core` (the two configs, the rule, `PWD`), `crates/wasiverse-py`, `crates/wasiverse-node` (`RunOptions.cwd` for `runWasm`, `runWasmAsync` and `openSession`, and `index.d.ts`), `crates/wasiverse-cli` (`--cwd`), `python/wasiverse` (`_validate.py`, `_runner.py`, `_wasm_run.py`, the session, the two snapshot makers' refusal), `guests/common/start_dir.c`, every guest's `build.sh`, the Perl guest's `wasi-stubs.c` and `wasi-reactor.c`, `recipes/reactor_bootstrap.py` and `recipes/reactor_main.c`, the `wasi_python` documentation line and check, `guests/_verify_oracles.py`, `manifests/artifacts.toml`, `tests_wasiverse/public_api.txt`, the four documentation pages, the conformance rows.

Out of scope: a relative `cwd`; `OLDPWD`; a `cwd` on `Session.run` or on a snapshot maker; a WASI preview-2 layer; any change to a provider protocol; making a stored module honour the convention; a patch to any upstream program.

## Acceptance criteria

1. For each of the nine programs, with Python from both binaries and Perl from both modules, a test mounts a recording provider at `/`, passes `cwd="/work"` and has the program read a file by a relative name. The record holds `/work/<name>`, no call for `/<name>`, and exactly one call the step made: `stat` of `/work`. The Python case is repeated with `import_path` set and holds one `stat` still.
2. The same read works with no mount at `/`: under a grant with `cwd` a folder inside it, and with `root=True`. With `root=False` and one grant, `cwd="/"` runs with no call made by the step, and a `cwd` outside the grant raises `ValueError` with zero file calls.
3. With `cwd` unset, the provider records and guest environments of the existing checks are unchanged, and the environment holds no `PWD`.
4. For each of the nine programs, a `cwd` that names a missing folder, and one that names a file, gives exit status 125, the one line on standard error, empty standard output, and a provider record of exactly one call. With `max_file_calls=0` the run reports `out of file calls`.
5. A relative `cwd`, one with a `..` component, one with a trailing `/`, one that is not a `str`, and a `PWD` key in `env=` are each refused with zero provider calls and no module compiled or loaded, counted through `stats()`. A Rust test shows the core refusing each in `RunConfig` and in `SessionConfig`. `make_snapshot` refuses `PWD`.
6. A session opened with `cwd="/work"` resolves a relative name in its first turn; after a turn that changes directory the next turn sees the new one and `PWD` still names the first; a state restored from a checkpoint keeps the directory. A session opened on a missing folder raises `SessionEnded` carrying the line at its first `run`, and its code has not run.
7. `run_wasm` with `cwd` on a fixture module that reads `PWD` at start, and on one that does not, gives the two documented results.
8. A conformance row whose `.wat` fixture prints its environment shows `PWD=/work` on every host, and a row with a relative `cwd` is refused on every host. The command line's `--cwd` with `--grant` reads a file by a relative name in a folder under the grant.
9. Each of the nine programs, run with a file planted in `cwd` under every name it could load at start, runs none of it.
10. Every guest's own verification suite passes on the rebuilt bytes, `guests/_verify_oracles.py` passes `cwd` and no `PWD`, no guest's patch list grows, and `manifests/artifacts.toml` holds the rebuilt digests and sizes. A `wasi_python` call with `PWD` in `env` starts in that directory.
11. `tests_wasiverse/public_api.txt` shows `cwd` on `run`, `run_async`, `run_wasm` and `Session`, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
