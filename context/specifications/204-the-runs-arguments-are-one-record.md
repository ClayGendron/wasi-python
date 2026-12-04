# 204: The run family's arguments are one record

- **Status:** drafted 2026-12-04; reviewed before it is built the same day, round 1 (`../reviews/204-the-runs-arguments-are-one-record-spec-2026-12-04.md`: one Medium, six Lows), and revised against it and the owner's two answers that followed (`../decisions.md`, "0.1.7: …", "Asked later the same day", on `spec/203-url-2-5-9`): the docstring half is dropped, and 115's line is kept, narrowed. Waits on the reviewer's second signature. Asked for by the owner on 2026-12-04 (the same section: 115's second half stays in 0.1.7 and comes before the runtime's items). Its check is named in Decision 5 and not yet written: the builder writes it first and sees it fail where Decision 5 says, then builds.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **structural**, runner code, parallel-safe, **a judge change** for one new unit row, one harness helper, three test call sites and two lengths of the long-function list. By AGENTS.md's letter it adds no module-level mutable or lock, no private-API use, no platform branch and no seam, and takes no module or function past its ceiling. It is structural by its subject and its reservation: it closes the 0.1.5 and 0.1.6 structural reviews' Medium M2, and the roadmap marks it structural (`../roadmap.md:81` on `spec/203-url-2-5-9`). Code: `src/wasi_python/_entry.py`, `runner.py`. Judge: `tests/harness/calls.py`, `tests/checks/test_v1_4_public_api.py`, `tests/checks/test_rules.py`, `tests/unit/test_runner_package.py`, `test_runner_limits.py`, `test_runner_tools.py`. No public name, signature, default, failure, message or docstring changes, and no verdict moves.
- **Depends on:** landed: 178 (the first half of 115: `_entry.py`, and `_checked` taking the `limits` its entry point read), 049 (its Decision 11 and rule: `run` and `run_async` describe a shared argument by the same text, which stands), 106, 108 and 142. In flight: 203 touches no file here, but carries the owner's 0.1.7 decision and the roadmap section this cites; 204 merges after 203, or rebases onto it before its review file. The 0.1.7 runtime specifications that edit `runner.py` or `_entry.py` follow this one, as the roadmap orders, and rebase on it. 206, as revised, changes no `Raises` line (READ, its draft `206-an-engine-outside-its-pin-is-named.md:78`, on its own branch), so it moves no length here.
- **Research it stands on:** `../reviews/0.1.5-structural-review-2026-11-16.md` and `../reviews/0.1.6-structural-review-2026-11-22.md` (M2); `../roadmap.md:19`; `178-the-runners-entry-points-share-one-check.md` and its two reviews; this specification's pre-build review; a record-only prototype of Decisions 1 to 7, built by a script in a scratch export of `dev` at `f9bf678` outside the repository, measured and run ("prototype" below).

Labels: EXECUTED, run and seen; READ, read from a file, cited; INFERRED, reasoned. Read at `f9bf678` (`dev`), from which this branch is made; the files cited are identical at `764186d`, 203's head, where the first draft was read (EXECUTED, `git diff --stat`: only `scan.py`, `test_scan.py` and `test_v1_5_rebuild_from_pins.py` differ).

## The problem

`_entry._checked` takes 26 parameters in 79 lines (EXECUTED, an `ast` walk). Eight are positional: `argv, env, stdin, fuel, deadline_s, memory_bytes, output_bytes, cancel` (READ, `_entry.py:256-284`). Three neighbours, `deadline_s`, `memory_bytes` and `output_bytes`, default to `_UNSET`, so two of them traded at a call site would pass every type check and every test that leaves them unset (INFERRED). Every parameter is typed `Any`: `_entry.py` holds 38 of the package's 407 `Any` lines (EXECUTED, the README's `grep -c`).

The next public argument of the run family takes `_checked` to 80 lines; the one after takes it past, and `LONG_FUNCTIONS` may not list a new name (READ, `tests/checks/test_rules.py:1681-1702`). The roadmap holds that 115's second half lands "before any new public argument of the run family" (READ, `../roadmap.md:19`).

## Decisions

### 1. One record of what the caller passed: `_entry._Given`

```python
@dataclass(frozen=True, kw_only=True, slots=True)
class _Given:
    """The run family's arguments as the caller passed them, before any check, in `run`'s order
    without `cache_dir` and `artifacts`, which no check here reads. Each field is typed as the
    public signature types it, so the type checker reads every entry point's hand-off; each is
    required and named, so a new argument is a field every entry point must pass, and no two
    can trade places. A limit left `_UNSET` takes its value from the defaults `_checked` gets."""

    argv: Iterable[str]
    root: str | os.PathLike[str] | bool | None
    # ... 22 more, each annotated exactly as `run`'s parameter of the same name
```

- **24 fields, in `run`'s order**: `run`'s 26 parameters but `cache_dir` and `artifacts`, which the entry points hand past the check (READ, `runner.py:315-316`).
- **Every field required, keyword only.** A default would let an entry point forget an argument silently. `Session.__init__` names the five it has no argument for (`argv=()`, `stdin=None`, `cancel=None`, `on_output=None`, `output_keep="head"`); `argv=()` and today's `[]` check to the same `()` (READ, `_limits.py:139-141`).
- **No check inside it.** No `__post_init__`: building it raises only Python's `TypeError` for a missing or unknown keyword, which no embedder can provoke. Every check stays in `_checked`.
- **Its annotations are the public ones**, under `TYPE_CHECKING` where they name `Grant`, `Mount`, `Snapshot`, `OutputChunk`, `Tool`, `ToolCall` and `os`; `from __future__ import annotations` keeps them strings, so `import wasi_python` imports nothing new (EXECUTED, prototype: neither `asyncio`, `concurrent.futures` nor `wasi_python.tools` in `sys.modules`).
- **The name**: `_Given` against `_CheckedCall`, what was given and what was checked. Refused: a record built from `locals()`, which binds parameters to fields by string and hides the hand-off from the type checker.

### 2. `_checked(given, limits, *, asynchronous=False)`

Three parameters where there were 26. `limits` stays as 178 made it, the one `Defaults` the entry point read; `asynchronous` stays a parameter, since it is the entry point's kind. The body reads `given.` where it read a parameter and makes the same calls in the same order: `_check_tools`, the three defaults, `_check_cancel`, `_check_limits`, `_snapshot._start`, `_check_inputs`, `_check_places`, then, inside the `_CheckedCall`, `_check_output_keep`, `_check_on_output`, `_check_results`. So a call with two bad arguments raises the same error first. Its docstring is unchanged. Prototype: 57 lines (EXECUTED). `_check_tools` keeps its signature, which the unit rows call (READ, `tests/unit/test_runner_tools.py:180-186`).

### 3. The entry points build the record, then check it

`run`, `run_async` and `Session.__init__` each build `given = _entry._Given(argv=argv, ...)`, one field a line, then call `_entry._checked(given, _current_defaults())`; `run_async` passes `cancel=event` and `asynchronous=True`, and `Session.__init__` the `limits` it already read. Each still reads the defaults once, before any check.

### 4. The docstrings stay complete

The owner's answer to the pre-build review's finding 1: "Keep full docstrings". Spec 049's line stands: `run_async` keeps every argument's full text for `help()` and an editor's hover, and the judge keeps holding the two texts equal (`../decisions.md`, as cited in Status). So no docstring, no rule of `tests/harness/api.py` and no line of the generated page changes; M2's fix text asked for pointers, and the owner chose the record alone.

### 5. A row holds the record to the signatures (written first)

`tests/unit/test_runner_package.py` gains `test_the_run_familys_arguments_reach_the_check_as_one_record`. It holds:

- the fields of `_entry._Given` are `run`'s parameters in order without `cache_dir` and `artifacts`, and each field's annotation equals, as a string, `run`'s parameter's of the same name;
- `_checked`'s parameters are `given`, `limits`, `asynchronous`;
- every parameter of `run`, `run_async` and `Session.__init__` is a field or one of its own (`cache_dir`, `artifacts`; `executor`; `self`, `idle_s`, `lifetime_s`, `shutdown_s`);
- each of the three builds the record once, and, read by `ast`, passes every field the parameter of the same name, but for `run_async`'s `cancel=event` and `Session.__init__`'s `argv=()`, `stdin=None`, `cancel=None`, `on_output=None`, `output_keep="head"`.

So a new argument added to one entry point and not to the record, a narrowed type, or two keywords traded at a call site is red here.

**Seen failing first** (all EXECUTED, prototype): on `f9bf678` it fails with `AttributeError: module 'wasi_python._entry' has no attribute '_Given'`; on the prototype it passes; with `novel: int = 0` added to `run_async` alone it fails with `run_async takes ['novel'], which the record lacks`; with `memory_bytes=output_bytes, output_bytes=memory_bytes` in `run`'s call it fails at the hand-off assert naming `run`; with `fuel: int` in `_Given` it fails at the annotation assert.

### 6. The tests follow the signature

No test patches `_checked` or `_Given` (EXECUTED, `grep -rnoE 'setattr\(\s*(runner|_entry)\s*,\s*"\w+"' tests`). The three callers of `_checked` change their call, not their assertions:

- `tests/harness/calls.py` gains `given(**fields)`: the record with `run`'s own defaults, read from `inspect.signature(runner.run)`, `argv` the one-line `pass`, `fields` laid over; an unknown field is the record's `TypeError`. It sits beside `checked_call`.
- `tests/checks/test_v1_4_public_api.py:399-401`: `_entry._checked(calls.given(), read)`; its assertion and the same test's count of one defaults read per entry point stand.
- `tests/unit/test_runner_limits.py:123` and `test_runner_tools.py:859`: `_entry._checked(calls.given(**kw), read)`, the second with `tools=[lookup]`; each still reads `wasi_python.defaults()` at each call, and loses its `unset = _limits._UNSET` line.

Prototype: the runner's unit files (`test_runner_limits`, `_tools`, `_streaming`, `_async`, `_sessions`, `_package`, `test_lifecycles`, `test_snapshot`), 197 passed and 25 skipped, the new row among them (EXECUTED).

### 7. What the judge's lists need

- `LONG_FUNCTIONS` (`tests/checks/test_rules.py:1691-1702`): `run` 183, unchanged; `run_async` 197 → 196; `Session.__init__` 187 → 189, a rise claimed in the news file: it now names the five fields it passed positionally or left to defaults (prototype, EXECUTED). The comment's reason, "a shared argument object would carry the checks out of them", is false once the object exists; it becomes "The two entry points and the session's opening each spell their public signature, their full docstring and the one record their check reads, a line each." That comment covers `run`, `run_async` and `Session.__init__`; `_sessions.py:_open_session`, which builds no record, gets a comment of its own, above it: "A session's opening: find the set, judge the folders, make the store and instantiate it, in that order."
- `SEAM_ALLOWED` unchanged at 18: `_current_defaults` is how the judge counts one defaults read per call (READ, `test_v1_4_public_api.py:412-433`), which the record does not change; the other 17 are outside the argument list.
- Unchanged: `ALLOWED`, `LINE_CEILING`, `ORDER`, `LATE`, `MAY_IMPORT_MOUNTS`, `RUNNER_FILES`, `UNTYPED`, `tests/public_api.txt`, `docs/reference/python-api.md`, the `ignores` count.

### 8. The eight rows

Measured on `f9bf678` and on the prototype, by the README's commands (EXECUTED):

| measurement | before | after (prototype) |
|---|---|---|
| `runner.py` / `_entry.py`; all of `src/` | 1,125 / 419; 17,431 | 1,126 / 436; 17,449 |
| `_checked` lines / parameters | 79 / 26 | 57 / 3 |
| `LONG_FUNCTIONS` | 6: `run` 183, `run_async` 197, `Session.__init__` 187 | 6: 183, 196, 189 |
| `Any` / `type: ignore` | 407 / 4 | 385 / 4 |
| mutables; private-API lines; platform reads; `SEAM_ALLOWED` | 0; 90; 3; 18 | 0; 90; 3; 18 |

R1 Contract (Strong): unchanged; nothing public or printed moves. R2 Safety (Strong): unchanged in behaviour, safer in form: the same checks in the same order, and arguments that can no longer trade places, by position or, under Decision 5's row, by keyword. R3 Layering, R4 Process state, R5 Portability (Strong): unchanged; no module, edge, mutable or branch; the record is a frozen value made per call. R6 Testability (Adequate): unchanged; no seam. R7 Evolvability (Adequate): toward Strong: `_checked` −22 lines and −23 parameters, `Any` −22, and the next public argument costs a field and a line per entry point, not a parameter of `_checked`; M2 is closed. Not Strong: six functions stay listed, one line longer net. R8 Operability (Strong): unchanged.

### 9. 115's roadmap line: the owner's answer

The owner answered "Keep 115, narrowed": 115 stays reserved as the closer of spec 108's two allowances, the 18 seam names and the six long functions, with no release named; 204 closes the structural reviews' M2 (`../decisions.md`, as cited in Status). A reserved line with no release is what the 0.1.4 and 0.1.5 reviews flagged for this line; the owner chose it (`../decisions.md`, as cited); both lists only shrink by rule (`LONG_FUNCTIONS`' comment: "none is ever added"). Both of 115's lines, 19 and 81 (on 203's branch), still name the docstrings that point at `run`'s; the 0.1.7 preparation rewrites both to the record alone. This specification does not edit the roadmap.

## Design

### Files

- `src/wasi_python/_entry.py` (prototype 436 lines): `_Given` before `_checked`; `_checked`'s signature and body. Imports gain `dataclass` and `Literal`, and under `TYPE_CHECKING` `os`, `Grant`, `Snapshot` and `Mount`. The module docstring gains one sentence: the entry points hand the check one record of what they were given.
- `src/wasi_python/runner.py` (prototype 1,126 lines): the three call sites.
- The judge: Decisions 5 to 7.
- `context/changes/204-the-runs-arguments-are-one-record.md`: the news file.

Comments and docstrings name no specification, review or `context/` path.

### The order of the work

1. **The check first.** Write Decision 5's row; record it red on the base.
2. **The record.** Add `_Given`, change `_checked`, rewrite the three call sites and the test call sites with `calls.given`; the row goes green; record its three mutants red, then revert them.
3. **The lists.** Set `LONG_FUNCTIONS` to the measured lengths and its comment.
4. **The same checks.** A scratch script outside the repository compares `ast.dump` of `_checked`'s statements on the base and the branch, each `given.x` read as `x`: the same calls in the same order.

### The news file

Under `### For contributors`, one entry: the run family's entry points hand their argument check one typed record; nothing an embedder sees changes. No package row. `units = 1`. `[claim.judge]` names `tests/checks/test_rules.py` (`run_async` lowered by one; `Session.__init__` raised by two, since it names five record fields it passed positionally or left to defaults; the comment's reason), `tests/checks/test_v1_4_public_api.py` (one retargeted call) and `tests/harness/calls.py` (the helper).

## Intent

The run family's arguments travel to their check as one typed, named record, so `_checked` stays small however many arguments the family gains, and no two arguments can trade places on the way. Nothing an embedder sees changes, the docstrings included.

## Scope

**In:** Decisions 1 to 8, and the news file.

**Out:** any change of behaviour, message or public docstring; spec 049's equality rule and the generated page; `_check_tools`'s signature; the turn methods' own checks (`Session._turn_args`, `_turn_io`); `make_snapshot` (79 lines) and `make_package_snapshot` (80), under the ceiling; `_current_defaults` and the rest of `SEAM_ALLOWED`; L7 (the feed's claim, `output_keep`'s error), its own 0.1.7 specification, which leaves `_serving` where it is; `../roadmap.md` (Decision 9).

## Acceptance criteria

1. **The check seen failing first.** Decision 5's row red on the base with the `AttributeError`, and red under each of its three mutants; each failure line recorded, then green.
2. **The record.** `_entry._Given` holds 24 fields in `run`'s order and types; `_checked` takes `given`, `limits`, `asynchronous` and is at most 60 lines (EXECUTED, an `ast` walk).
3. **The same checks in the same order.** Step 4's script reports `_checked`'s calls unchanged in kind and order; its output recorded.
4. **Long functions.** `test_no_function_is_over_eighty_lines` green; `LONG_FUNCTIONS` holds six entries at their measured lengths (`run` 183, `run_async` at most 197, `Session.__init__` at most 190, its rise claimed), the comment as Decision 7 says.
5. **Nothing public.** `uv run python -I tests/harness/api.py --check` exits 0 with `tests/public_api.txt` and `docs/reference/python-api.md` unchanged; `test_every_public_name_is_documented` and `test_the_public_api_matches_its_snapshot` green.
6. **No seam, no state.** `test_the_judge_patches_the_runner_only_through_the_process_object` with `SEAM_ALLOWED` unchanged, the lock and mutable rules, `test_no_module_level_name_is_bound_twice`, the shape checks of `test_runner_package.py` and `test_api_lists_every_module_of_the_package` green.
7. **The defaults.** `test_set_defaults_changes_what_run_reads` and `test_the_pool_takes_the_newest_size` green, with only Decision 6's edit to the first.
8. **Types and words.** `test_src_type_checks_under_mypy_strict` green and `tests/harness/typecheck.py` reports both passes clean; `Any` lower than 407, `type: ignore` 4; `import wasi_python` loads neither `wasi_python.tools` nor `asyncio` (EXECUTED, `sys.modules`); `ruff check`, `ruff format --check` and `uv run pytest tests/lint` green.
9. **Behaviour.** Decision 6's unit files, `tests/unit` whole, and `tests/checks/test_v1_4_public_api.py`, `test_v1_4_sessions.py` and `test_v1_4_embedding.py` give the same pass and skip counts on the base and the branch, by node id, but for the one new row; the pull request's run green on Linux and Windows with no `GROWTH` line, its id recorded.

## Landing notes

(Empty until built.)
