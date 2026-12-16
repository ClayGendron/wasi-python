# 222: A call names its working directory

- **Status:** drafted 2026-12-16 on `wasiverse-build`. Not reviewed, not built. It needs a review before build: it changes every guest's recipe and so every guest's bytes.
- **Owner:** Clay Gendron
- **Kind:** build-class (the nine guests' recipes and digests), the core (`crates/wasiverse-core`), the three hosts. **Changes the public API:** one keyword, `cwd`, on `run`, `run_async`, `run_wasm` and `Session`; one option on the Node binding; one option, `--cwd`, on the command line. Not structural.
- **Depends on:** Specifications 217 (the core's run configuration), 218 (the Python host), 220 (the Node host), 221 (the guests). Nothing in flight.
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 1, and its evidence (`p1_surface_and_utils`, `p2_python_guest`, `p5_start_directory_spike`, EXECUTED on `923fbb2`).

## Decisions

1. **The surface is one argument, `cwd`.** It is a guest path: a `str`, absolute, checked by the rule that already checks a grant's guest path (no NUL, no empty, `.` or `..` component, no trailing `/`), except that `/` is allowed. The default, `None`, keeps today's behaviour to the byte: the program starts at `/` and its environment holds no `PWD`. Why an argument and not a documented environment variable: a working directory is a fact about the call, like its arguments; an embedder should not have to learn which variable which guest reads.
2. **The value lives in the core.** `RunConfig` gains `cwd: Option<String>`. Every host passes its argument through, and the core alone turns it into what the guest sees. Why: three hosts would otherwise carry three copies of one rule.
3. **The guest enters the directory; the host cannot.** WASI preview1 has no current directory. wasi-libc keeps one in the guest's memory and makes each relative name absolute before it calls the host, so the host receives the same call for `data.txt` and `/data.txt` (the memo, section 1, READ and EXECUTED). The core therefore sets the guest's `PWD` to `cwd`, and each catalogue program enters that directory as its first act. Why `PWD`: the Perl guest already reads it, and it is the name a program expects to hold its directory. Why this is the lasting shape: wasi-libc on preview 2 starts the directory from a value the host supplies; when a later WASI layer exists here, `RunConfig.cwd` feeds that value and the step in each guest is deleted, with no change to any host's surface.
4. **`cwd` is the only way to say it.** A `PWD` key in `env=` is refused with `ValueError`, whose message names `cwd`. Why: two ways to say one thing can disagree, and a `PWD` that differs from the real directory lies to the program. The guests' own checks that pass `PWD` today pass `cwd` instead.
5. **A directory that cannot be entered ends the run.** The step writes one line to standard error, `wasiverse: cannot enter working directory <path>: <reason>`, and exits with status 125 before the program's own code runs. It never falls back to `/`. Why: a relative write or delete would otherwise land in a folder the caller did not name. This replaces the Perl guest's silent fallback. Why 125: it is the status `env --chdir` uses for the same failure, and no catalogue program uses it for a result of its own.
6. **The host does not check the directory first.** The guest's entry is the check, and it costs one file call, a `stat` of the directory, counted against `max_file_calls` like any other (the memo, EXECUTED). Why: a host-side check would cost a second call and could disagree with the first.
7. **The step runs when a run starts, never when an image is made.** A C guest takes it in a constructor that runs before `main`. A program started from a prepared image or driven as a reactor (the Python guest, the Perl reactor) takes it at its run entry, where the call's environment arrives. Why: a constructor has already run by the time an image is saved.
8. **One source where the toolchain allows it.** The C guests (`awk`, `sed`, `sqlite3`, `perl`, and the C entry of `js`) link one file, `guests/common/start_dir.c`; the Perl guest's own constructor is removed in its favour. The Rust guests take the same eleven lines at the top of `main`: in owned code for `utils`, as one recorded patch each for `rg` and `jq`. The Python guest takes it in `recipes/reactor_bootstrap.py`, for a run and for a session's opening. Why: one rule written nine ways would drift.
9. **A session's directory is set once, at its opening.** `Session(cwd=…)` enters it before the first turn. A turn that changes directory changes it for later turns, as any interpreter state persists, and a checkpoint carries it. `Session.run` takes no `cwd`.
10. **A stored module is given `PWD` and nothing more.** `run_wasm(…, cwd=…)` sets the variable. A module that reads it at start has a working directory; one that does not starts at `/`. The documentation says so and shows the step. Why: wasiverse cannot make a module it did not build honour a convention.
11. **A provider never learns the directory.** After the step every path a mount's provider receives is absolute (the memo, EXECUTED). No provider protocol changes.

## Intent

A caller that runs a command in a folder gets what a shell gives: relative names resolve against that folder, in every catalogue program, through any grant or mount, and a folder that does not exist is an error the caller sees.

## Design

```
host: run(argv, cwd="/work", mounts=[Mount(p, "/")])
  -> core: RunConfig { cwd: Some("/work"), .. }   env gains PWD=/work
     -> guest start: PWD absolute? enter it -> stat("/work") reaches the provider
          ok   -> main():  open("data.txt") -> provider.read("/work/data.txt")
          fail -> stderr "wasiverse: cannot enter working directory /work: ..."; exit 125
```

Checks run before any work, in this order: the type of `cwd`, its spelling, then `PWD` in `env=`. The check is one function shared by `run`, `run_async`, `run_wasm` and `Session`, beside the existing guest-path checks in `python/wasiverse/_validate.py`; the Node binding and the command line reuse the core's check. The core refuses a `RunConfig` whose `cwd` is not absolute, so a fourth host cannot skip it.

The start step, in words: read `PWD`; if it is absent or not absolute, do nothing; otherwise change directory to it; on failure write the line and exit 125. `guests/common/start_dir.c` holds it for C. Each guest's `build.sh` compiles and links that file with the guest's own flags, so no new tool is pinned.

Every guest's bytes change, so `manifests/artifacts.toml` takes the new digests and sizes, and the Python set is rebuilt. `docs/wasiverse/python.md`, `guests.md` and `cli.md` gain the argument; `guests.md` gains the convention for a stored module.

## Scope

In scope: `crates/wasiverse-core` (`RunConfig.cwd`, its check, `PWD`), `crates/wasiverse-py`, `crates/wasiverse-node`, `crates/wasiverse-cli` (`--cwd`), `python/wasiverse` (`_validate.py`, `_runner.py`, `_wasm_run.py`, the session), `guests/common/start_dir.c`, every guest's recipe and `build.sh`, `recipes/reactor_bootstrap.py`, `guests/_verify_oracles.py`, `manifests/artifacts.toml`, `tests_wasiverse/public_api.txt`, the three documentation pages, the conformance rows.

Out of scope: a relative `cwd`; `OLDPWD`; a `cwd` on `Session.run`; a WASI preview-2 layer; any change to a provider protocol; making a stored module honour the convention.

## Acceptance criteria

1. For each of the nine programs, and for the Python guest started from its image and the Perl reactor, a test mounts a recording provider at `/`, passes `cwd="/work"` and has the program read a file by a relative name. The provider's record holds `/work/<name>`, holds no call for `/<name>`, and holds exactly one call that the step made: `stat` of `/work`.
2. With `cwd` unset, the provider records and the guest environments of the existing checks are unchanged, and the guest's environment holds no `PWD`.
3. For each of the nine programs, a `cwd` that names a missing folder, and one that names a file, gives exit status 125, the one line on standard error, empty standard output, and a provider record of exactly one call.
4. A relative `cwd`, one with a `..` component, one with a trailing `/`, one that is not a `str`, and a `PWD` key in `env=` are each refused (`ValueError`, or `TypeError` for the type) with zero provider calls and no module compiled or loaded, counted through `stats()`.
5. A session opened with `cwd="/work"` resolves a relative name in its first turn; after a turn that changes directory, the next turn sees the new one; a state restored from a checkpoint keeps it.
6. `run_wasm` with `cwd` on a fixture module that reads `PWD` at start, and on one that does not, gives the two documented results.
7. The command line's `--cwd` and the Node binding's option produce the same provider record as the Python host for one program, as one conformance row each.
8. Every guest's own verification suite passes on the rebuilt bytes, `guests/_verify_oracles.py` passes `cwd` and no `PWD`, and `manifests/artifacts.toml` holds the rebuilt digests and sizes.
9. `tests_wasiverse/public_api.txt` shows `cwd` on `run`, `run_async`, `run_wasm` and `Session`, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
