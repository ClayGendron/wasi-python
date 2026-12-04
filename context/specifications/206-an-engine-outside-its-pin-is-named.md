# 206: An engine outside its pin is named

- **Status:** **built 2026-12-04 on `spec/206-an-engine-outside-its-pin-is-named`, awaiting its pull request's run on three systems and its review** (the landing notes). Before: drafted 2026-12-04; revised the same day to the owner's answer on an engine outside the pin ("Warn on both"; `../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", "Asked later the same day"). Asked for by the owner on 2026-12-04, one of the four runtime items chosen for 0.1.7 ("the runner refuses a wasmtime-py outside its pin when it runs (the 0.1.6 security review's L1)"), with the 0.1.6 structural review's L14, which the roadmap's 0.1.7 section joins to it. The owner's later answer turns the refusal into a warning (Decision 1). Not structural (Decision 8), and it changes no import or export of the guest, no artifact and no build recipe, so **no pre-build review is required** (constitution §5.6). Its checks are named in Decision 7 and not yet written: the builder writes them first and sees each fail where the row says, then builds. A different agent reviews the pull request.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **parallel-safe**, **not structural** (Decision 8), a runner change and **a judge change** (three lists and one rule name the new module; none is verdict-bearing). It touches `src/wasi_python/` (a new leaf module `_wasmtime_pin.py`, `_wasmtime_ffi.py`'s `check`, its import-time call and its bump steps, `_engines._wasmtime`'s message), `tests/` (Decision 7), `docs/get-started/install.md`, `docs/reference/support-and-versioning.md`, `docs/explanation/security-model.md`, `SECURITY.md`, and its news file. An embedder can observe one change: the first call that needs the engine gives one `RuntimeWarning` when the installed wasmtime-py is outside `wasmtime>=51,<52` or its version cannot be read. The call goes on as before.
- **Depends on:** landed and unchanged: 103 (the engine seam and its import-time `check`), 202 (the pin `wasmtime>=51,<52` and the fix it carries), 028 (wasmtime-py a plain dependency, and `ImportError` the one type for an engine that cannot serve). On nothing in flight, but it shares files with two drafts: 204 (115's second half, first in the roadmap's order) edits `tests/harness/api.py` and `tests/unit/test_runner_package.py`, whose module lists this one extends; and 207 edits `_engines.py`'s cache name, where this one edits its `_wasmtime` message. Whichever lands second rebases.
- **Research it stands on:** `../reviews/0.1.6-security-review-2026-11-22.md` (L1), `../reviews/0.1.6-structural-review-2026-11-22.md` (L14), the owner's answer in `../decisions.md`, and the scratch runs below.

Labels: EXECUTED, run and seen; READ, read from a file or a page, cited; INFERRED, reasoned.

## The problem

The fix for GHSA-f2pq-268w-886c, the Windows escape 0.1.6 closed, lives in the engine. `pyproject.toml` requires `wasmtime>=51,<52`, but nothing looks at the installed engine when the runner runs. `_wasmtime_ffi.check` refuses only a wasmtime-py that lacks one of the private names the seam reads, and `PIN` appears only in that refusal's text (READ, `_wasmtime_ffi.py:131,200-208`).

Some installs skip the resolver: `pip install --no-deps`, which the install page documents for embedders (READ, `docs/get-started/install.md:36-44`), a frozen or vendored tree, or a lock file kept from 0.1.5 with only `wasi-python` moved by hand. Such an install can hold wasmtime-py 50.0.1, which has every name the seam reads (READ, the security review's L1). It runs with the escape open on Windows, and nothing says so.

Seen here: a child process puts a stand-in `wasmtime-50.0.1.dist-info` (a `METADATA` file with `Version: 50.0.1`) first on `sys.path`, beside the real wasmtime-py 51.0.0. `importlib.metadata.version("wasmtime")` then answers `50.0.1`. Two calls of `wasi_python.run(["-c", "pass"])` import the seam, pass `check` and stop only at `ArtifactsMissing` for want of a set, with every warning recorded under `simplefilter("always")`: none (EXECUTED, `scratchpad/s206/standin.py` and `warns.py`).

L14 is the pin's second spelling. `_engines._wasmtime` raises an `ImportError` when wasmtime-py cannot load, and it spells `wasmtime>=51,<52` by hand, because the seam, which holds `PIN`, cannot be imported then (READ, `_engines.py:31-40`). The seam's bump steps say the bump is done "here, in one place", and 202 changed two places (READ, `_wasmtime_ffi.py:58-60`; 202's Decision 1). One correction to the review: a row already holds the two equal, `test_the_pin_is_written_the_same_in_three_places`, which asserts `f"({ffi.PIN})"` in that message (READ, `tests/unit/test_wasmtime_ffi.py:156-162`; EXECUTED, it passes), and the bump's step 4 runs it. So a missed message fails at the bump; the duplicate still costs an edit, and the steps do not name it.

## Decisions

### 1. The owner's answer: warn, never stop

The security review's L1 asked for a refusal. The owner answered, on 2026-12-04: "I think we should always run with warning, if the version is absent or not there. If a dev wants to run this in their own runtime choice, we should warn them, but not stop them"; and, asked whether that covers a known version outside the pin such as 50.0.1: "Warn on both" (`../decisions.md`, "Asked later the same day").

So the runner refuses nothing for the version. A wasmtime-py outside the pin, or one whose version cannot be read, runs with one `RuntimeWarning`. A wasmtime-py that lacks a private name the seam reads still fails with `ImportError`, as today: the runner cannot drive it at all. No `Raises` line changes, and the generated API page does not move.

### 2. "Outside the pin" means: not a final release of the pinned major

The installed version is read from wasmtime-py's distribution metadata, `importlib.metadata.version("wasmtime")`, which the seam's `version()` already reads. It is the only record: wasmtime-py has no `__version__` and its library exposes no version call (EXECUTED: `wasmtime.__dict__.get("__version__")` is `None`; READ, `_bindings.py` has no version function). No metadata (`PackageNotFoundError`) is "cannot be read".

A version is inside the pin when it is a *final release*, only digits and dots (`51.0.0`, `51.2.1`), and its first number is at least the pin's lower bound and below its upper one. The pin is one major by construction: `test_the_builds_wasmtime_is_the_runners_line` holds `PIN` to `wasmtime>=N,<N+1` (READ, `tests/checks/test_rules.py:1061-1066`). So today the rule is "major 51". The bounds are parsed from `PIN`, never written twice. Both sides warn: below 51 lacks the Windows fix, and 52 or later is an engine this release was never judged on (the seam's step 7 names one behaviour a new engine could change silently; READ, `_wasmtime_ffi.py:73-77`). A pre-release, development, post or local version warns too. PEP 440 would admit a post or local version of 51, but reading them needs `packaging`, a dependency without need here (constitution §4.13), and a warning that errs costs only a line.

### 3. Once per process, at the seam's import, with no lock held

The warning is given where `check` already runs: at the seam's import. `_engines._wasmtime()` makes that import at the top of `run`, `run_async` and `Session()`, before any engine, store or instance, before the artifact set is looked up, and outside every runner lock (READ, `runner.py:287,515,703`; EXECUTED: in the stand-in run the seam was in `sys.modules` when `ArtifactsMissing` was raised). So an embedder's `showwarning` may take any lock it likes (R8). A successful import stays in `sys.modules`, so the warning comes once per process with no flag to keep: no module-level mutable and nothing on the process object. `import wasi_python` and `artifacts()` load no wasmtime (EXECUTED: after `import wasi_python`, neither `wasmtime` nor the seam is in `sys.modules`), so they never warn.

`check(holders, installed)` takes the version as a parameter. It checks the names first and raises the `ImportError` as today, whose text already names the version and the pin, now reading `installed` (or "of unknown version"), so a missing metadata no longer escapes as `PackageNotFoundError` from inside the error. Only when every name is there does it warn about the version. So an engine is never both warned about and refused.

An embedder whose filter turns `RuntimeWarning` into an error (`simplefilter("error")`) gets the warning raised at the first call. The seam's import then fails and is not cached, so every call raises it, until the filter or the engine changes. That is what such a filter asks for, and the runner does not catch it.

### 4. The category, the filter and the text

The category is `RuntimeWarning`, the runner's one category for what it tells an embedder in passing (READ: `_engines._cache_warning`, `_private_dirs`, `_outputs`, `_platform_common` all use it). A subclass would be a new public name, and the frozen API has none to spare. The location is the seam's line (`stacklevel=1`), since the import machinery stands between it and the embedder's call; the location is not promised.

An embedder filters it by category and by the message's start, which the install page documents and which is the one part of the text promised:

```python
warnings.filterwarnings("ignore", message="wasi_python: wasmtime-py", category=RuntimeWarning)
```

The text, with the version found:

`wasi_python: wasmtime-py 50.0.1 is installed, outside wasmtime>=51,<52, the range this release was built and tested with; the pinned engine carries the security fixes this release relies on. Running anyway. To install it: pip install "wasmtime>=51,<52"`

And when the version cannot be read:

`wasi_python: wasmtime-py's version could not be read, so it may be outside wasmtime>=51,<52, the range this release was built and tested with; the pinned engine carries the security fixes this release relies on. Running anyway. To install it: pip install "wasmtime>=51,<52"`

### 5. The pin is one constant that imports no wasmtime

A new leaf module, `src/wasi_python/_wasmtime_pin.py`, imports only the standard library. It holds `PIN = "wasmtime>=51,<52"` and one pure function, `inside(version: str | None) -> bool`, Decision 2's rule. Its docstring says why it is apart: the message raised when wasmtime-py cannot load must name the pin, and the seam cannot be imported then.

- The seam binds `PIN = _wasmtime_pin.PIN`, so its table of names, and U2's use of `ffi.PIN`, do not change. Its import-time call passes the metadata's version, or `None`.
- `_engines._wasmtime`'s message reads `_wasmtime_pin.PIN`.
- The seam's bump steps: step 1 names `_wasmtime_pin.PIN` and `pyproject.toml`; the docstring's stale `runner._wasmtime()` becomes `_engines._wasmtime()` (READ, `_wasmtime_ffi.py:15`), and its paragraph on `check` says it also warns.
- `test_the_builds_wasmtime_is_the_runners_line` reads the pin from the new file.

Rejected: the pin in `_engines.py`, which the seam would then import, upward against the package's written order and into the filesystem group's only runner import (READ, `tests/unit/test_runner_package.py:26-50`; `tests/checks/test_rules.py:1469-1489`); and in `_limits.py`, which holds the limits of a call, not the engine's range.

### 6. The documents

- `docs/get-started/install.md`, "Install without wasmtime-py": `run` uses whatever wasmtime-py is installed; one outside `wasmtime>=51,<52`, or one whose version cannot be read, gives one `RuntimeWarning` per process and runs; the pinned engine carries the security fixes; the filter above silences it. `artifacts()` needs no wasmtime-py at all.
- `docs/reference/support-and-versioning.md`, the engine row and the sentence at line 22: the same, in one sentence.
- `SECURITY.md`'s upstream paragraph and `docs/explanation/security-model.md`'s wasmtime section: the fixes they list are only as present as the installed engine; the runner warns, once per process, when it is outside the pin, and does not stop.
- The `Raises` lines of `run`, `run_async` and `Session`, `docs/reference/results-and-errors.md` and the generated API page stay as they are.

### 7. The checks first

None measures time.

- **7a. The rule.** `tests/unit/test_wasmtime_ffi.py::test_a_version_is_inside_the_pin_only_as_a_final_release_of_its_major`: `inside` is true for `51.0.0` and `51.3.1`, false for `50.0.1`, `52.0.0`, `51.0.0rc1`, `51.0.0.dev0`, `51.0.0.post1`, `51.0.0+local`, `""` and `None`. **Seen failing first:** the module does not exist.
- **7b. The warning's text, and the order.** `tests/unit/test_wasmtime_ffi.py::test_check_warns_of_a_version_outside_the_pin`: `ffi.check(real_holders(), v)` warns one `RuntimeWarning` whose message starts `wasi_python: wasmtime-py`, names `v` (or "could not be read" for `None`) and `PIN`, and says "security fixes", for each refused version of 7a; with `simplefilter("error")`, it gives nothing for `51.0.0`. With a name missing and `v` outside, it raises the `ImportError` naming `v` and gives no warning. U2 passes the version. **Seen failing first:** `check` takes one argument.
- **7c. The runner warns once and runs, end to end.** `tests/checks/test_v1_4_embedding.py::test_a_wasmtime_outside_the_pin_is_named`, beside `test_a_wasmtime_that_cannot_load_is_named`, parametrized over `50.0.1` and `52.0.0`. A child process (`-I`) puts a stand-in `wasmtime-<v>.dist-info` holding only a `METADATA` file first on `sys.path`, so the real wasmtime-py loads and its metadata reads `<v>`. Under `catch_warnings(record=True)` and `simplefilter("always")`, two calls of `wasi_python.run(["-c", "pass"])` give exactly one `RuntimeWarning` naming `<v>` and the pin, and neither call raises `ImportError` (each returns, or raises `ArtifactsMissing` where no set exists). A third child does the same under Decision 4's filter and records none. Nothing in `wasi_python` is patched and no seam is added. **Seen failing first:** on `dev`'s code the two calls record no warning (EXECUTED, `warns.py`: `{"calls": ["ArtifactsMissing", "ArtifactsMissing"], "warnings": []}`).
- **7d. The pin imports nothing.** `tests/unit/test_wasmtime_ffi.py::test_the_pin_needs_no_wasmtime`: in a child with `sys.modules["wasmtime"] = None`, `from wasi_python import _wasmtime_pin` succeeds and its `PIN` is `pyproject.toml`'s one dependency. U4 stays, now true by construction. **Seen failing first:** the module does not exist.
- **The judge's lists.** `_wasmtime_pin.py` joins the seam in `tests/harness/api.py`'s `INTERNAL_FILES` and `INTERNAL_MODULES`, and `_wasmtime_pin` stands first in `tests/unit/test_runner_package.py`'s `ORDER`, since it imports nothing of the package; `test_api_lists_every_module_of_the_package` and `test_the_runner_modules_import_in_the_written_order` are red until it does (READ, `tests/checks/test_rules.py:1712-1724`, `tests/unit/test_runner_package.py:188`). The builder follows the package's import-form rules for how the seam and `_engines` import it.

Nothing in `tests/known_gaps.toml`, no golden output and no upstream allowance changes.

### 8. The shape of the change (not structural)

A new module of about 30 lines with one string constant and one pure function; one parameter, one `warnings.warn` and about 15 lines in `check`; one message in `_engines.py`. No module-level mutable or lock (a `str` is neither, and "once" is the import cache's, not a flag's), no private name outside the seam, no platform branch, and no test seam: the check's input is a parameter, and 7c stands in a file the standard library reads, in a child. `_wasmtime_ffi.py` is 419 lines and `_engines.py` 388 (EXECUTED, `wc -l`); neither nears 1,500, and no function nears 80 lines. The import graph stays acyclic: the leaf is imported by the seam and by `_engines`, and imports neither. A new module is not on AGENTS.md's structural list; the pull request's reviewer reads it under rows R3, R7 and R8 (`../reviews/README.md`, item 4a).

## Design

- `src/wasi_python/_wasmtime_pin.py` (new), `_wasmtime_ffi.py`, `_engines.py`: Decisions 2 to 5.
- `tests/unit/test_wasmtime_ffi.py`, `tests/checks/test_v1_4_embedding.py`, `tests/checks/test_rules.py`'s pin rule, `tests/harness/api.py`, `tests/unit/test_runner_package.py`: Decision 7.
- `docs/get-started/install.md`, `docs/reference/support-and-versioning.md`, `docs/explanation/security-model.md`, `SECURITY.md`: Decision 6.
- `../changes/206-an-engine-outside-its-pin-is-named.md`: the news file.

### The CHANGELOG lines

Under **Upgrading**, since it asks the embedder to act and closes no hole (Security is for a hole closed or a guest's reach narrowed; `../changes/README.md`):

- **A wasmtime-py outside the pin is named in a warning.** The first call gives one `RuntimeWarning` when the installed wasmtime-py is not 51, or its version cannot be read, as after `pip install --no-deps` or with a lock file kept from an older release. The call runs on, but the pinned engine carries the security fixes this release relies on, the Windows one among them. Install it with `pip install "wasmtime>=51,<52"`. [Install](https://claygendron.github.io/wasi-python/get-started/install/)

## Intent

An embedder who runs guests on another engine is told so, once, with what to install, and is not stopped. The engine's range is written once, so the next bump edits one constant and `pyproject.toml`.

## Scope

In: the leaf module, the version rule and its warning, the message's pin, the bump steps' text, the checks and lists of Decision 7, the documents of Decision 6, and the news file, whose claim block names 7c under `new`, the pin rule under `changed`, and the unit rows under `units`. Out: a refusal for the version (the owner's answer, Decision 1); a warning subclass (Decision 4); a switch to turn the warning off other than Python's own filters; `packaging` as a runtime dependency; L15, the harness's three copies of the engine configuration, which is its own judge change.

## Acceptance criteria

1. 7a, 7b, 7c and 7d pass on three systems, each seen failing first on `dev`'s code (the landing notes quote the failing line); U2, U3 and U4 pass.
2. With the real wasmtime-py 51.0.0, the whole fast tier passes as on `dev` and no run gives the warning.
3. `PIN` is spelled once under `src/` (EXECUTED by the builder: `grep -rn "wasmtime>=" src/` names only `_wasmtime_pin.py`), and `test_the_builds_wasmtime_is_the_runners_line` reads it there.
4. The documents of Decision 6 say it, the install page with the filter; no public name, signature, default or `Raises` line changed (`tests/public_api.txt` unchanged; the generated API page current).
5. The news file and its claim block are present; `ruff check`, `ruff format --check`, `mypy --strict`, the rules checks and `uv run pytest tests/lint` pass.

## Landing notes

Built 2026-12-04 on `spec/206-an-engine-outside-its-pin-is-named`, from `dev`'s tip `f9bf678` with the draft as its one commit (`a54b326`), by a sub-agent builder of the orchestrating session. Not landed: the pull request, its run and its review are to come.

- **What was built.** `src/wasi_python/_wasmtime_pin.py` (29 lines, the standard library only): `PIN = "wasmtime>=51,<52"`, its two bounds parsed from it once, and `inside(version)`, Decision 2's rule (`[0-9]+(\.[0-9]+)*`, first number in `[low, high)`). The seam binds `PIN = _wasmtime_pin.PIN` and imports the leaf as `from wasi_python import _wasmtime_pin` (a module, so the by-name rule holds); `check(holders, installed)` raises the `ImportError` first, now reading `installed` or "of unknown version", and only then warns with `warnings.warn(..., RuntimeWarning, stacklevel=1)` in Decision 4's exact text; the import-time call passes `_installed_version()`, a private helper that answers `None` on `PackageNotFoundError`. The seam's docstring: `runner._wasmtime()` became `_engines._wasmtime()`, the paragraph on `check` says it warns, once per process and with no runner lock held, and bump step 1 names `_wasmtime_pin.PIN`. `_engines._wasmtime`'s message reads `_wasmtime_pin.PIN`. The judge's lists: `_wasmtime_pin.py` in `tests/harness/api.py`'s `INTERNAL_FILES` and `INTERNAL_MODULES` beside the seam, `_wasmtime_pin` first in `tests/unit/test_runner_package.py`'s `ORDER` (so it is in `RUNNER_MODULES` and `BY_NAME_MODULES` too, and the once-bound and by-name rules read it), and the pin rule reads `_wasmtime_pin.py`. The four documents of Decision 6; the `Raises` lines, `tests/public_api.txt` and `docs/reference/python-api.md` are unchanged (EXECUTED, `git diff --quiet`).
- **Criterion 3.** `grep -rn "wasmtime>=" src/ --include=*.py` names only `src/wasi_python/_wasmtime_pin.py:16` (EXECUTED).
- **Seen failing first** (criterion 1), every check and list change written before any `src/` change and run on `dev`'s code, the output kept in the worktree's `build/206-seen-failing.txt` (EXECUTED, 9 failed, 1 passed): 7a, `ImportError: cannot import name '_wasmtime_pin' from 'wasi_python'`; 7b and U2, `TypeError: check() takes 1 positional argument but 2 were given`; 7c, both parameters, `AssertionError: {'version': '50.0.1', 'calls': ['ArtifactsMissing', 'ArtifactsMissing'], 'warnings': []}` and the same for `52.0.0`; 7d, the child's `ImportError: cannot import name '_wasmtime_pin' from 'wasi_python'`; the pin rule, `FileNotFoundError` for `_wasmtime_pin.py`; `test_api_lists_every_module_of_the_package`, "api.py lists _wasmtime_pin.py, not one file under the package"; and the by-name rule, "_wasmtime_pin.py does not exist" (the order check passed, since a module that does not exist imports nothing). After the build all of them pass (EXECUTED, 32 passed over the two unit files, both 7c parameters, the cannot-load check and the two rules).
- **Choices within the spec.** 7b is one test that loops over Decision 2's refused versions and `None` rather than a parametrized one, so its node id is the one the spec names; it also holds the order (a missing name with an outside version raises and warns nothing) and the silence for `51.0.0` under `simplefilter("error")`. An empty version string is read as "could not be read" in both texts, so neither says "wasmtime-py  is installed". 7c runs two children per version, one under `simplefilter("always")` and one with Decision 4's filter added after it, rather than one filtered child in all; and each child's `WASI_PYTHON_ARTIFACTS` names an empty folder, so both calls end at `ArtifactsMissing` after the engine has loaded on every system, whether or not a set is built, and no guest runs (the spec allows either ending). U2 also asserts "of unknown version" for `check(holders, None)`.
- **Deviation: the CHANGELOG line.** The spec's line is 73 words, and `test_the_news_files_have_their_shape` holds an entry to 60 (EXECUTED, it failed so). The news file's line keeps its lead and facts, drops "or with a lock file kept from an older release", says "this release's security fixes" and "Install `wasmtime>=51,<52`", and links the install page's section.
- **Commands and results** (EXECUTED, Linux x86_64, wasmtime-py 51.0.0, as root, `WASI_PYTHON_ARTIFACTS` naming the main tree's set): `uv run ruff check src tests scripts release` and `uv run ruff format --check src tests scripts release`, clean (250 files); `uv run mypy`, no issues in 33 files; `uv run pytest tests/lint`, 14 passed; `uv run pytest tests/checks/test_rules.py`, 151 passed, 4 skipped; the two touched unit files with both 7c parameters, the cannot-load check and the two list rules, 32 passed; `uv run pytest tests/unit -m "not slow" -W error::RuntimeWarning:wasi_python._wasmtime_ffi`, 3811 passed, 25 skipped, 15 failed, and `tests/checks/test_v1_4_embedding.py -m "not slow"` under the same filter, 199 passed, 2 failed. Every failure is one the brief names as failing on `dev` in a container that runs as root: the 14 rows of `tests/unit/test_build_progress.py`, `tests/unit/test_runner_grants.py::test_the_walk_judges_links`, and `test_the_removal_never_deletes_what_the_guest_may_not[home]` and `[private]` ("skipped without a known need: modes refuse nothing to root"). The filter turns the new warning into an error wherever it is given, and neither run failed on it, nor did either log hold its text: with the real wasmtime-py 51.0.0 no run gives it (criterion 2). The first two runs of the embedding file were killed at its twentieth test (exit 137) while other worktrees' release shards held 10 GiB of the machine's 15; the third, with memory free, completed.
- **The precheck** (`uv run python release/precheck.py`, on `740339a` with these notes uncommitted): ruff, mypy, the rules checks (151 passed), their times against the budget and lint pass; "The unit tests that need no artifact set" fails on exactly the 15 root failures above, which fail the same way on `dev`; and the plan waits only on this pull request's review file, which keeps `review` red without failing the run. `--plan-only` says "passed".
- **No release-tier row moves**, so no release-claims file is written. No verdict-bearing judge file changes (`tests/harness/paths.py`'s `VERDICT_BEARING` names none of the five touched). Nothing in `tests/known_gaps.toml`, no golden output and no upstream allowance changes.

## One line

At the first call that needs the engine, name once, in a `RuntimeWarning` an embedder can filter, any wasmtime-py that is not a final release of the pinned major or whose version cannot be read, and run on; and write that pin once, in a module that imports no wasmtime.
