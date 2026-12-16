# What a shell embedder needs from wasiverse in the code

- **Status:** research, 2026-12-16. A work record at the owner's request: what the code on `wasiverse-build` must add or change before the first embedder can build its program host on it. Specifications 222 to 226 follow from it. It commits the project to nothing beyond those five. Specifications 222 to 226 were each reviewed on 2026-12-16 by an agent that did not write them, and revised; the reviews are in `context/reviews/`.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude), session https://claude.ai/code/session_01BD1pVHCgwxD28BML2GbrPY.
- **Stands on:** [the plan after the owner's rulings](2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md); specifications 054 (read-only code on the import path), 217 to 221; the owner's rulings of 2026-12-16 in [decisions.md](../decisions.md).
- **Sources:** `wasiverse-build` at `923fbb2` (2026-12-15), read and run on 2026-12-16 on Linux x86-64 with cargo 1.97 and CPython 3.13. The wheel was built from that commit with maturin in release mode. The utilities guest was built from `guests/utils` for `wasm32-wasip1`. The Python guest is the `v0.1.8` release set, SHA-256 `643b8c25f532ddfdeb078aba2f23082a8d26847ec0f0852e14e8188296f3a332`, fetched by `fetch_python_set.py`. For section 8 the Perl guest (Perl 5.42) and the jq guest (jaq 3.2.0 with this repository's one patch) were built from `guests/perl` and `guests/jq` with wasi-sdk 34; a guest built here does not carry the catalogue's pinned digest, so jq was run as a stored module. The JavaScript guest was not built: its build needs SQLite's sources, and `sqlite.org` cannot be reached from this machine. Upstream wasi-libc was read at its `main` branch on 2026-12-16 (`libc-bottom-half/sources/getcwd.c` and `chdir.c`). The embedder's plans were read in the `vfs` repository at `29591618` and on its branch `a-tool-is-a-file-a-grant-names-and-exec-runs`.

Labels: **EXECUTED** means run here, with the script and its output in [the evidence folder](2026-12-16-what-a-shell-embedder-needs-in-the-code/). **READ** means read in the named file. **INFERRED** means reasoned from the two. Every script runs as `uv run --no-sync python <script>` from the repository root; each `pN_*.py` has its output beside it as `pN_*.txt`.

## The short version

The first embedder runs a shell. A caller types a command line, and each command word is a program that wasiverse runs over the embedder's own file store. The store is served through one provider mounted at `/`.

Four things in the code stand in its way. Each is small. None is a defect in the engine.

1. **There is no working directory.** A relative file name always resolves against `/`. A shell cannot run `rev data.txt` in `/work`.
2. **One stored Python file cannot import the file beside it.** The import path holds the standard library and nothing else, and a mount may not serve an entry.
3. **Nothing public lists the catalogue, and no program has a manual.** An embedder cannot ask which command words exist, which are installed, or what a word does.
4. **A stored module has no async call.** `run_wasm` is sync only, and a sync call given an async provider runs to the end with every file call failing; the cause is one line deep in the result.

Everything else the embedder planned for already works. Section 5 lists it, so that nobody specifies it twice.

A fifth piece of work came from the owner's later ruling that imports work in every interpreter, not Python alone. Section 8 holds it. The short version: JavaScript, Perl and jq each already have a rule of their own that reaches the file beside a program, the rule works through a mount, and Perl has one hazard of the kind Python has, a planted file that runs in place of the source.

Release pipelines, news files and guest licence work are left out by the owner's ruling of 2026-12-16. This record covers the code alone.

## What the embedder asks for

The embedder is `vfs`. Its plan for running programs binds it to four facts (READ, its `agents/2026-12-15-a-tool-is-a-file-a-grant-names-and-exec-runs/part-19-*.md`, decisions 18 to 21, and `agents/2026-12-08-ten-specs-stand-between-the-tree-and-0-1-0/work.md`).

- A wasiverse command word is one entry of the embedder's `/bin`. It is listed only where the program's files are already present. No verb call fetches anything.
- Each command word carries one manual, pinned in the wasiverse release.
- `sed` and `jq` come from wasiverse, as do Python, JavaScript and stored WebAssembly modules.
- A stage of a pipeline receives its standard input whole, captured up to a bound before the program starts.

It also assumed, wrongly, that a provider could make a relative operand absolute by itself. Section 1 shows why it cannot.

## 1. No working directory

**EXECUTED** (`p1_surface_and_utils.py`, parts B and C; `p2_python_guest.py`). With one provider mounted at `/` holding `/work/data.txt`:

- `rev data.txt` asks the provider for `/data.txt` and fails. `rev /work/data.txt` works.
- With `env={"PWD": "/work"}` nothing changes. `rev data.txt` still asks for `/data.txt`, and `realpath .` prints `/`.
- In the Python guest `os.getcwd()` is `/`, and `open('data.txt')` asks for `/data.txt`. `os.chdir('/work')` inside the program works, and a relative open after it asks for `/work/data.txt`.
- `run`, `run_wasm` and `Session` take no `cwd` argument. `RunConfig` in `crates/wasiverse-core/src/config.rs` has no such field (READ).

**READ.** WASI preview1 has no current directory. wasi-libc keeps one in the guest's own memory, starts it at `/`, and makes every relative name absolute before it calls the host (`getcwd.c`: `char *__wasilibc_cwd = "/";`). So the host receives the same call for `data.txt` and for `/data.txt`. No host, and no provider, can tell them apart. On preview 2 and 3 the same file starts the directory at `wasi:cli/environment.initial-cwd`, a value the host gives. Upstream's direction is therefore: the host names the directory, the guest's libc enters it.

**READ.** One guest already does this on preview1. `guests/perl/recipes/wasi-stubs.c` runs a constructor before `main`: if `PWD` is an absolute path it calls `chdir(PWD)`, and ignores a failure. `guests/perl/recipes/wasi-reactor.c` does the same for the reactor, and `guests/_verify_oracles.py` passes `PWD=/work` for the Perl cases. No other guest has the step, and no page under `docs/wasiverse` describes it.

**EXECUTED** (`p5_start_directory_spike.py`, with `p5_utils_spike.diff`). The same step was added to a throwaway copy of the utilities guest: eleven lines at the top of `main`. Run as a stored module with `PWD=/work`:

- `rev data.txt` reads `/work/data.txt`. `rev sub/deep.txt`, `rev ../top.txt` and `rev /top.txt` each reach the provider as the right absolute path. `realpath .` prints `/work/sub` when `PWD=/work/sub`.
- The step costs one provider call, `stat` of the directory.
- With `PWD=/nowhere`, and with `PWD` naming a file, the spike prints one line and exits 125 before the program reads anything. The provider saw the one `stat`.

**INFERRED.** A provider never needs to know the directory: once the guest enters it, every path the provider sees is absolute. The step belongs in each guest's start, the value belongs in the core's run configuration, and the day a preview-2 layer exists the same value feeds `initial-cwd` and the step is deleted. A directory that cannot be entered must end the run, not start it at `/`: a relative write or delete would land in the wrong folder. Status 125 is what GNU `env --chdir` gives for the same failure (recalled from the coreutils manual, not re-read here).

## 2. A stored Python file cannot import the file beside it

**EXECUTED** (`p4_stored_modules_import.py`). A provider at `/` holds `/work/main.py`, `/work/helper.py` and a package `/work/pkg` with a sub-package and relative imports.

- `python /work/main.py` fails at `import helper` with `ModuleNotFoundError`, on a read-only and on a writable mount. The provider is never asked for `helper.py`.
- The guest's import path is `['/usr/local/lib/python315.zip']`, with `safe_path`, `isolated`, `no_site` and `dont_write_bytecode` all set (step 8).
- `python -c "import helper"` fails. `PYTHONPATH=/lib` in `env=` changes nothing.
- `import_path=["/work"]` is refused before the guest starts: `import_path[0] '/work' is served by mounts[0]; only a read-only grant may serve it`.
- When the program adds `/work` to `sys.path` itself, everything imports: the sibling, the package, the relative imports. Output `42 tool+shared deep+shared`. A mount can serve imports today; nothing puts its folder on the path.

**READ.** Both refusals are deliberate. Specification 054 allows an import-path entry only from a read-only grant, so that "code one call plants never runs in a later call by being imported", and refuses a mount because its provider may sit over a writable store (`python/wasiverse/_validate.py`, `_check_import_path`). The interpreter is isolated in `recipes/reactor_main.c`. For an embedder whose store holds the caller's own programs, that rule refuses the feature itself: the owner ruled on 2026-12-16 that stored files import one another.

**READ.** Only the guest knows what is being run. `recipes/reactor_bootstrap.py` parses the arguments into a script, `-c`, `-m` or standard input. A host that wanted to add the script's folder would have to repeat that parsing.

**EXECUTED** (`p6_source_only_finder_spike.py`). Two facts about cost and safety once a folder is on the path.

- With the stock finder the five modules cost 60 provider calls: 12 are `stat` calls for extension-module names such as `/work/pkg/__init__.abi3.so`, which the guest cannot load, and 6 are reads of `__pycache__` files.
- A bytecode file planted at `/work/__pycache__/helper.cpython-315.pyc`, with a header that matches the source's size and time, **runs in place of the source**. The program printed `PLANTED tool+shared deep+shared` while `helper.py` still read `return 2 * x`. Whoever can write beside a program can hide code from every reader of its source.
- A finder that reads source only ignores the planted file, asks for no extension name, and costs 34 calls. Fifty repeat imports add none.
- The guest wrote nothing in any run, on a writable mount included.

**READ** (`guests/js/c/bootstrap.js`, `__resolve_module_specifier`). The JavaScript guest resolves a specifier that begins with `.` or `/` against the importing file and reads it through the file system, so `import "./b.js"` from a stored file should work through a mount with no change. It was not run here: `js.wasm` is not built on this machine. Section 8 corrects this record's first reading of a bare specifier.

**EXECUTED** (`p8_names_a_package_looks_for.py`). A folder placed last on the path is asked for every top-level name the runtime lacks. `import pandas` asks it for 13 such names, 23 times in all, on both binaries: `pyarrow`, `numexpr`, `bottleneck`, `fcntl`, `grp`, `pwd`, `nt`, `msvcrt`, `_decimal`, `_hashlib`, `_interpreters`, `_winapi` and `_wmi`. A stored `pyarrow.py` is imported by `import pandas` and breaks it (`AttributeError: module 'pyarrow' has no attribute '__version__'`). From a starting image made by `import pandas` the folder is asked for nothing. The runtime ships `pytz`, so a stored `pytz.py` is never reached.

## 3. Nothing public lists the catalogue, and no program has a manual

**EXECUTED** (`p1_surface_and_utils.py`, parts A, D and G).

- No public name of the `wasiverse` module contains `catalog`, `program` or `manual`.
- `rev --help` prints `rev: --help: cannot read`. `du --help` prints `du: .: No such file or directory`. The sixteen utilities have no help text at all.
- Three `run(program="rev")` calls parse the catalogue's TOML six times, twice a call. A program whose files are absent raises `ArtifactsMissing`, so an embedder that wants to know what is installed must attempt a run of each word.

**READ.** The data exists one layer down. `crates/wasiverse-manifest/src/lib.rs` has `CatalogManifest::embedded()`, `resolve_program` and `alias_map`; each `ProgramEntry` carries its name, aliases, version, licence, description and execution model. The command line has `wasiverse catalog [--json]`. `python/wasiverse/_artifacts.py` reads the same TOML through a private function. The catalogue answers to 31 names: 9 programs and 22 aliases (`manifests/artifacts.toml`). The Node binding has no catalogue function.

## 4. A stored module has no async call

**EXECUTED** (`p1_surface_and_utils.py`, parts A and F; `p3_errors_async_cancel.py`).

- `run_wasm_async` does not exist. `run_async` does, for catalogue programs, and works with an async provider at `/`. The Node binding already has both `runWasm` and `runWasmAsync` (READ, `crates/wasiverse-node/index.d.ts`), so the gap is the Python host's alone.
- Sync `run_wasm` given a provider whose methods are `async def`: the guest prints `cannot read`, no method body runs, and no exception or warning is raised. Sync `run` behaves the same: the guest sees `[Errno 29] I/O error`.
- The cause is recorded, not raised: `Completed.files.faults` holds `FileFault(method='read', path='/work/data.txt', error='bad answer: coroutine')` (run by hand on the same build; `_call_sync` in `python/wasiverse/_mounts.py` closes the coroutine and answers `EIO`, READ).

**INFERRED.** An embedder whose store is async can run every catalogue program and no stored module. The recorded fault is right for a provider that answers badly once. For a method that is a coroutine function it is certain before the guest starts, and the program still runs to its end on files it cannot read.

## 5. What already works

Each line was run here unless it says READ. None needs a specification.

- A mount at guest `/` (`root=False`), read-only or writable, sync or async.
- A script run from a mount: `python /work/s.py a b`, with the right `sys.argv`.
- Aliases: the word typed is the guest's `argv[0]`, so `python3`, `node` and the sixteen utility names dispatch (READ, `guest_argv0`).
- A provider's `FileNotFoundError(errno.ENOENT, …)` reaches the guest as errno 44.
- Cancelling a `run_async` task raises `CancelledError` and leaves no session and no tool thread behind.
- Standard input as bytes, with `run`, `run_async` and `run_wasm`.
- Output while a call runs (`on_output=`, `OutputFeed`), every limit the embedder planned (`fuel`, `deadline_s`, `memory_bytes`, `output_bytes`, `max_file_calls`, `max_tool_calls`, `max_open_files`), refused writes in `Completed.files.refused`, tools through the host door, sessions and snapshots (READ, `tests_wasiverse/public_api.txt`).

## 6. Standard input arrives whole

**EXECUTED.** `stdin=iter([b"ab\n"])` raises `TypeError: stdin must be bytes-like or None`. `RunConfig.stdin` is a `Vec<u8>` (READ).

A streamed input would let the host hand over a reader, and the guest's reads would pull from it as they happen. Three things need it: an input larger than the embedder is willing to hold in memory, a pipeline whose stages run at the same time so that a later stage can stop an earlier one, and a program a person types into. The embedder plans none of the three: it captures each stage's input whole, up to a bound, before the stage starts, and a large input reaches a program as a file through the mount.

**INFERRED.** Widening `stdin=` later breaks no caller, because everything but bytes is refused today. Its right shape depends on how stages are scheduled, and it belongs in one design with output: a pipe between two runs, with a rule for the deadline while a guest waits. Specifications 222 to 226 leave it out and say so. The owner asked to understand the choice before ruling on it, and then ruled on 2026-12-16: "Keep whole bytes".

## 7. What else was left out, and why

- **A store directory per call.** Catalogue programs are found through one process-wide location. One embedder in one process needs no more.
- **A bound on compiling a stored module.** `run_wasm` compiles before the deadline starts (READ). An embedder can refuse a module by its size before the call.
- **A catalogue function in the Node binding.** No Node embedder asks for one, and the command line's `catalog --json` serves a script.
- **Release, news and licence work**, by the owner's ruling.

## 8. The other interpreters and the file beside a program

The owner ruled on 2026-12-16 that imports work in every code interpreter. Three catalogue programs besides Python load code from other files: Perl, jq and the JavaScript guest. Each was asked one thing: can a stored program load the file beside it, through a mount, and by what rule?

**EXECUTED** (`p7_other_interpreters_import.py`, Perl section). A provider is mounted at `/` and holds `/work/main.pl`, `/work/Helper.pm` and a nested `/work/Pkg/Tool.pm`.

- `@INC` holds the runtime's four folders and nothing else. `perl /work/main.pl` with a bare `use Helper;` fails with `Can't locate Helper.pm in @INC`. Perl on any machine does the same: it has never put the program's folder in `@INC`.
- Every form Perl itself offers works: `perl -I/work`, `PERL5LIB=/work` in `env=`, `use lib '/work'`, and `use FindBin; use lib $FindBin::Bin;`. With `PWD=/work`, which the Perl guest already honours, `perl -I. main.pl` and `FindBin` with a relative script name work too.
- `require './old.pl'` resolves against the working directory: it fails with no directory set (the guest asks for `/old.pl`) and works with `PWD=/work`.
- A file planted at `/work/Helper.pmc` **runs in place of `Helper.pm`**: the program printed `PLANTED tool+shared`. Perl looks for a `.pmc` beside every module first. This is the hazard section 2 found for Python's `__pycache__`.
- The four-module layout under `-I/work` costs 21 provider calls, 17 of them `stat`; part of that is the `.pmc` lookup.

**READ** (`pp_ctl.c` and `perl.c` in the Perl 5.42 sources). The `.pmc` lookup is compiled out when Perl is built with `PERL_DISABLE_PMC`, and `perl -V` then lists the name among its compile-time options. It was not built that way here.

**INFERRED.** `PERL5LIB` and `PERL5OPT` in `env=` load code ahead of or beside the runtime's library. That is the caller's own choice, but an embedder that forwards a user's variables forwards these with them.

**EXECUTED** (`p7`, jq section). The provider holds `/work/main.jq`, `/work/helper.jq`, `/work/inc.jq` and a sub-folder.

- jq's own way to say "beside this file" works with no change: `import "helper" as h {search: "./"};` and `include "inc" {search: "./"};` in `/work/meta.jq` print `41`, and a file in `/work/sub` imports beside itself and from `"../"`. In a filter given on the command line the key resolves against the working directory.
- `-L /work` adds a search folder, and a bare module name is found there.
- A path such as `import "./helper"` with no `search` key is looked for in the search folders, not beside the importing file: `/work/sub/main.jq` under `-L /work` read `/work/helper.jq`. With no `-L` it fails with `file not found`.
- With no `-L`, an import that is not found asks the provider for `/~` and `/$ORIGIN`: the default search folders, whose prefixes nothing here expands. A filter with no import asks for neither. The review of specification 226 ran the rest (EXECUTED there): with `HOME` set, `~` expands and `$HOME/.jq` is searched, after a `search` key that misses as well as for a bare name; with no `HOME`, a folder literally named `~` under the working directory is searched.

**READ** (`jaq-core/src/load/mod.rs` at the jaq 3.2.0 tag). Search folders from the `search` key are joined to the importing file's folder; search folders from `-L` are not. That is the behaviour run above.

**READ** (`guests/js/c/bootstrap.js`). A specifier that begins with `.` or `/`, and a `require` of one, resolve against the importing file, trying the name as given, then `.ts`, `.tsx`, `.js`, `.mjs`, `.cjs`, `.json`, then `/index.ts` and `/index.js`. Code given with `-e` resolves against the working directory. There is no `node_modules` search. None of this was run; the probe's JavaScript cases are written and wait for a built guest.

**READ, corrected by the review of specification 226** (`bootstrap.js`, `__resolve_module_specifier`, `resolveFilePath`, `__load_module_source` and `makeRequire`). This record first said that a bare specifier resolves to nothing. It does not. `import "x"` returns the name as it is and then opens `x` in the working directory; `require("x")` passes the name to the same resolver as a relative one, so it finds `x` beside the requiring file. Node refuses both. Three more facts were read there: for a name with no extension the resolver takes `.ts` before `.js`, so a planted `helper.ts` runs in place of a stored `helper.js`; the `import` path turns a `.json` file into `export default <its text>`, so the text is compiled as code, where `require` parses it; and a `.js` name is not mapped to a `.ts` file.

**INFERRED.** The three need no switch and no new search path. Each language already has a rule that reaches the file beside a program, and the rule works through a mount today, or will once a call can name its working directory. What is missing is proof kept as tests, one line of documentation per language, for Perl the build switch that stops a planted `.pmc`, and for JavaScript three repairs to the resolver this repository owns: refuse a bare name, refuse a name that matches two files, and parse an imported `.json`. Adding the program's folder to Perl's `@INC`, or to jq's search folders, would make programs that run here and fail on every other machine. Python is different only because CPython itself adds the folder and the isolated runtime here takes it away.

## The specifications that follow

| Specification | What it adds | Rebuilds guests |
| --- | --- | --- |
| 222 | `cwd=`: a call names its working directory | all nine |
| 223 | `local_imports=`: a Python program imports the files beside it | Python |
| 224 | `catalog()` and `manual()`: the catalogue and a manual for every name | none |
| 225 | `run_wasm_async`, and a loud refusal of an async provider in a sync call | none |
| 226 | proof that JavaScript, Perl and jq load the file beside a program by their own rules; Perl built never to load a `.pmc`; three repairs to the JavaScript resolver | Perl, JavaScript |

223 depends on 222, because `python -c` and `python -m` import from the working directory. 226 depends on 222 for the forms that resolve against the working directory, and on 224 for the manuals that gain an example. 224 and 225 stand alone. 222 and 223 both change the Python guest's bootstrap, and 222 and 226 both change the Perl guest, so each pair can share one rebuild.
