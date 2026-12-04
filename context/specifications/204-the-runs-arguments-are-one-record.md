# 204: The run family's arguments are one record, and its later docstrings point at `run`'s

- **Status:** drafted 2026-12-04, to be reviewed before it is built (its Kind is **structural**); asked for by the owner on 2026-12-04 (`../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages": 115's second half stays in 0.1.7 and comes before the runtime's items). Its checks are named in Decisions 5 and 6 and not yet written: the builder writes them first and sees them fail where each says, then builds.
- **Date:** 2026-12-04
- **Owner:** Clay Gendron
- **Kind:** **structural**, runner code, parallel-safe, **a judge change** for the documentation rule of the run family's shared arguments, the long-function list, one harness helper and three test call sites. By AGENTS.md's letter it adds no module-level mutable or lock, no private-API use, no platform branch and no seam, and it takes no module or function past its ceiling. It is structural by its subject and by its reservation: it closes the 0.1.5 and 0.1.6 structural reviews' Medium M2, the argument list of the run family, and the roadmap marks it structural (`../roadmap.md:81`). Reviewed before it is built against the eight rows of `../reviews/README.md` (Decision 9). Code: `src/wasi_python/_entry.py` and `runner.py`. Judge: `tests/harness/api.py`, `tests/harness/calls.py`, `tests/checks/test_v1_4_public_api.py`, `tests/checks/test_rules.py`, `tests/unit/test_runner_package.py`, `tests/unit/test_runner_limits.py`, `tests/unit/test_runner_tools.py`. Generated: `docs/reference/python-api.md`. No public name, signature, default, failure or message changes, and no verdict moves.
- **Depends on:** nothing unlanded. Landed: 178 (the first half of 115: `_entry.py`, `_checked` taking the `limits` its entry point read), 049 (the public API frozen, and Decision 10's rule that `run` and `run_async` describe a shared argument by the same text), 055 (Decision 4: a session's shared arguments use `run`'s text where the meaning is the same), 106 (the type checker), 108 and 142 (the structural rules and the 80-line allowance). In flight: 203 touches nothing here. The 0.1.7 runtime specifications that edit `runner.py` or `_entry.py` (the output feed claimed after the checks above all) follow this one, as the roadmap orders, and rebase on it. 206, drafted the same day, rewrites the `ImportError` entry of the `Raises:` sections of `run`, `run_async` and `Session.__init__`, which this leaves alone; whichever of the two lands second re-measures the `LONG_FUNCTIONS` lengths it touches.
- **Research it stands on:** `../reviews/0.1.5-structural-review-2026-11-16.md` (M2 and its fix text) and `../reviews/0.1.6-structural-review-2026-11-22.md` (M2 carried, deferred to 0.1.7 by the owner); the roadmap's reservation (`../roadmap.md:19`); `178-the-runners-entry-points-share-one-check.md` and its two reviews, `../reviews/178-the-runners-entry-points-share-one-check-spec-2026-11-14.md` and `-pr-2026-11-14.md`, the model of this one; `src/wasi_python/_entry.py`, `runner.py` and `_snapshot_make.py`, and the judge files above, read on `dev` at `764186d`; a prototype of Decisions 1 to 8, built by a script in a scratch export of `764186d` outside the repository, measured and run (its numbers are marked "prototype").

Labels: EXECUTED, run and seen; READ, read from a file, cited; INFERRED, reasoned. Line numbers are those of `764186d` unless a file says otherwise.

## The problem

`_entry._checked` takes 26 parameters in 79 lines (EXECUTED, an `ast` walk). Eight are positional: `argv, env, stdin, fuel, deadline_s, memory_bytes, output_bytes, cancel` (READ, `_entry.py:256-284`). Three neighbours, `deadline_s`, `memory_bytes` and `output_bytes`, are each passed `_UNSET` by default, so two of them traded at a call site would pass every type check and every test that leaves them unset (INFERRED). Every parameter is typed `Any`: `_entry.py` holds 38 of the package's 407 `Any` lines (EXECUTED, the README's `grep -c`).

The next public argument of the run family costs `_checked` one parameter line, which takes it to 80; the one after takes it past 80, and `LONG_FUNCTIONS` may not list a new name (READ, `tests/checks/test_rules.py:1681-1702`). The roadmap holds that 115's second half lands "before any new public argument of the run family" (READ, `../roadmap.md:19`).

The docstrings repeat themselves. `run_async`'s `Args:` copies `run`'s text word for word for all 25 arguments they share, as spec 049's rule requires; `Session.__init__` copies 6 of `run`'s entries and `Session.run_async` 4 of `Session.run`'s (EXECUTED, a scratch script comparing `api.sections` of each docstring). `run_async` is 197 lines, 119 of them docstring (EXECUTED). `make_snapshot` already writes the short form, "As for `run`.", and the generated page already prints `run_async`'s shared arguments as "`run`'s arguments except `cancel`, plus" (READ, `_snapshot_make.py:60-75`, `tests/harness/api.py:999-1001`). So the copies serve no reader of the page; they serve the equality rule, and they cost each new argument about ten lines in three places.

## Decisions

### 1. One record of what the caller passed: `_entry._Given`

`_entry.py` gains a frozen dataclass, beside `_checked`:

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
    # ... grants, mounts, import_path, env, stdin, host, snapshot, fuel, deadline_s,
    # memory_bytes, output_bytes, cancel, max_file_calls, tools, gate, max_tool_calls,
    # max_tool_request_bytes, max_open_files, on_output, output_keep, results, figures:
    # 24 fields, each annotated exactly as `run`'s parameter of the same name
```

- **24 fields, in `run`'s order.** `run`'s 26 parameters but `cache_dir` and `artifacts`, which the entry points hand past the check (READ, `runner.py:315-316`). The order lets a reader hold a call site against the signature line by line.
- **Every field required, keyword only.** A field with a default would let an entry point forget an argument silently. `Session.__init__` names the five it has no argument for (`argv=()`, `stdin=None`, `cancel=None`, `on_output=None`, `output_keep="head"`), as it passes three of them positionally today (READ, `runner.py:705-729`). `argv=()` and today's `[]` give the same checked `()` (READ, `_limits.py:139-141`).
- **No check inside it.** No `__post_init__`: building it raises only Python's own `TypeError` for a missing or unknown keyword, a programming error no embedder can provoke. Every check stays in `_checked`, in today's order.
- **Its annotations are the public ones**, under `TYPE_CHECKING` where they name `Grant`, `Mount`, `Snapshot`, `OutputChunk`, `Tool`, `ToolCall` and `os`; `from __future__ import annotations` keeps them strings, so `import wasi_python` imports nothing new (INFERRED; criterion 9 holds it).
- **The name.** `_Given` against `_CheckedCall`: what was given, and what was checked. Weighed and refused: building the record from `locals()` in one line. It binds parameters to fields by string, hides each hand-off from the type checker, and breaks if a local is bound before the call; the line count it saves is the call site's alone.

### 2. `_checked(given, limits, *, asynchronous=False)`

Three parameters where there were 26. `limits` stays as 178 made it: required, the one `Defaults` the entry point read. `asynchronous` stays a parameter, since it is the entry point's kind, not the caller's argument. The body reads `given.` where it read a parameter, and runs the same calls in the same order: `_check_tools`, the three defaults, `_check_cancel`, `_check_limits`, `_snapshot._start`, `_check_inputs`, `_check_places`, then, inside the `_CheckedCall`, `_check_output_keep`, `_check_on_output`, `_check_results`. So a call with two bad arguments raises the same error first. Its docstring keeps what it says today. Prototype: 57 lines (EXECUTED). `_check_tools` keeps its signature: the unit rows call it directly (READ, `tests/unit/test_runner_tools.py:180-186`).

### 3. The entry points build the record, then check it

`run`, `run_async` and `Session.__init__` each build `given = _entry._Given(argv=argv, ...)`, one field a line, then call `_entry._checked(given, _current_defaults())` (`run_async` adds `asynchronous=True` and passes `cancel=event`; `Session.__init__` passes the `limits` it already read). Each still reads the defaults once, before any check. Prototype: `run` 183 lines, unchanged, since the record's 26 lines and the call's one replace the call's 27 (EXECUTED).

### 4. Later docstrings say "As for `run`." where they copied

An `Args:` entry of a later docstring that repeats the earlier one's text word for word becomes one line that says "As for `run`." (or "As for `Session.run`."), the form `make_snapshot` uses:

| docstring | points at | entries | prototype length |
|---|---|---|---|
| `run_async` | `run` | all 25 shared | 197 → 138 lines |
| `Session.__init__` | `run` | `grants`, `mounts`, `import_path`, `cache_dir`, `artifacts`, `gate` | 187 → 176 |
| `Session.run_async` | `Session.run` | `code`, `fuel`, `deadline_s`, `output_bytes`, and `stdin` and `output_keep`, which say "as for `run`" today and mean `Session.run` | 77 → 75 |

Lengths EXECUTED on the prototype, with Decision 3. `Session.__init__`'s 15 entries whose text differs from `run`'s keep their own text, since each says what the argument means for a session or a turn (spec 055's rule, READ, `055-bounded-sessions.md:446`). `Raises:` sections are untouched: their keys are a rule of their own (`EXACT_RAISES`), and their copies are a line or two each. `run`'s docstring is the source and does not change.

What a reader sees: `help()` prints the pointer, and help text is not promised (READ, `docs/reference/python-api.md`, "What is promised"). The generated page changes 12 lines, all in `Session`'s section; its `run_async` section is unchanged, since the renderer never printed those entries (EXECUTED, `api.py --write` on the prototype, then `diff`). `tests/public_api.txt` is unchanged (EXECUTED, the same).

### 5. The documentation rule holds one copy, not two equal ones (a judge change)

`tests/harness/api.py`'s "shared arguments" count (`:448-455`) compares `run`'s and `run_async`'s entries for equality. It becomes a table and one function:

```python
# A later docstring of the run family points at the earlier one's entry for an argument both
# take, rather than copy it: (later, earlier, strict). A strict later says exactly "As for
# `<earlier>`." for every shared argument, since its meaning is the same; any other may give
# text of its own where the meaning differs, but never the earlier's text word for word.
AS_FOR = (
    ("run_async", "run", True),
    ("Session.__init__", "run", False),
    ("Session.run_async", "Session.run", False),
    ("make_snapshot", "run", False),
    ("make_package_snapshot", "make_snapshot", False),
)
```

`shared_argument_gaps(inv)` names, for each row, every shared argument whose entry is not the pointer (strict) or is the earlier's text (not strict). For `run_async` it is today's guarantee made stronger: the two cannot drift, because there is one text. The two `make_*` rows hold what is already true, so a copy cannot grow back there either.

**Seen failing first.** With the rule written and the docstrings as they are, `test_every_public_name_is_documented` is red with `'shared arguments': 35`, the first `run_async: argv (say 'As for `run`.')` (EXECUTED, the rule in a scratch export of `764186d`). It is green once Decision 4 is made (EXECUTED, prototype). The same test gains three stand-ins, as its reading rule has one: a strict later that copies is named, a later that points is not, and a non-strict later with its own text is not.

### 6. A row holds the record to the signatures (written first)

`tests/unit/test_runner_package.py` gains `test_the_run_familys_arguments_reach_the_check_as_one_record`: the fields of `_entry._Given` are `run`'s parameters in order without `cache_dir` and `artifacts`; `_checked`'s parameters are `given`, `limits`, `asynchronous`; and every parameter of `run_async` and `Session.__init__` is a field or one of their own (`executor`; `self`, `idle_s`, `lifetime_s`, `shutdown_s`; `cache_dir`, `artifacts`). So a new argument added to one entry point and not to the record is red here, not silently dropped.

**Seen failing first:** on `764186d` it fails with `AttributeError: module 'wasi_python._entry' has no attribute '_Given'`; on the prototype it passes; with a parameter `novel` added to `run_async` alone it fails with `run_async takes ['novel'], which the record lacks` (all EXECUTED).

### 7. The tests follow the signature

No test patches a moved or changed name (EXECUTED, `grep -rnoE 'setattr\(\s*(runner|_entry)\s*,\s*"\w+"' tests`: none of `_checked`, `_Given`). The three callers of `_checked` change their call, not their assertions:

- `tests/harness/calls.py` gains `given(**fields)`: the record with `run`'s own defaults, read from `inspect.signature(runner.run)`, `argv` the one-line `pass`, and `fields` laid over; an unknown field is the record's `TypeError`. It sits beside `checked_call`, the harness's one hand-built `_CheckedCall`.
- `tests/checks/test_v1_4_public_api.py:399-401`: `_entry._checked(calls.given(), read)`. Its assertion, the record has `new.memory_bytes` after `set_defaults(new)`, stands, and so does the same test's count of one read per entry point.
- `tests/unit/test_runner_limits.py:123` and `tests/unit/test_runner_tools.py:859`: `_entry._checked(calls.given(**kw), read)`, the second with `tools=[lookup]`. Each still reads `wasi_python.defaults()` at each call, as its `set_defaults` rows need (178's pre-build review, READ). Each loses its `unset = _limits._UNSET` line.

Prototype: the runner's unit files (`test_runner_limits`, `_tools`, `_streaming`, `_async`, `_sessions`, `test_lifecycles`, `test_snapshot`) gave 191 passed, 25 skipped on both the base's export and the prototype, the same node ids (EXECUTED, a `diff` of the `-rA` lists).

### 8. What the judge's lists need

- `LONG_FUNCTIONS` (`tests/checks/test_rules.py:1691-1702`): `runner.py:run_async` 197 lowered to its measured length (prototype 138), `runner.py:Session.__init__` 187 lowered (prototype 176), `runner.py:run` 183 unchanged. None leaves the list: each still spells a public signature of 25 or 26 parameters, one a line (29 lines for `run` and `run_async`, 28 for `Session.__init__`), and builds the record, one field a line (26 lines). The comment above them says a reason that is now false ("a shared argument object would carry the checks out of them"), so it becomes: "The two entry points and the session's opening each spell their public signature and build the one record their check reads, a line each; their docstrings point at `run`'s for what they share." A lowered length needs no claim (`../reviews/README.md`, checklist item 4); the news file names it anyway.
- `SEAM_ALLOWED` unchanged at 18. `_current_defaults` stays: it is how the judge counts one read of the defaults per call (READ, `test_v1_4_public_api.py:412-433`), and the record does not change who reads them. The other 17 are outside the argument list.
- Unchanged: `ALLOWED`, `LINE_CEILING`, `ORDER`, `LATE`, `MAY_IMPORT_MOUNTS`, `RUNNER_FILES`, `UNTYPED`, `tests/public_api.txt`, `tests/release_shards.toml`, the `ignores` count.

### 9. The eight rows

Measured on `764186d` and on the prototype, by the README's commands (EXECUTED):

| measurement | before | after (prototype) |
|---|---|---|
| `runner.py` / `_entry.py` lines | 1,125 / 419 | 1,053 / 436 |
| all of `src/` | 17,431 | 17,376 |
| `_checked` lines / parameters | 79 / 26 | 57 / 3 |
| `LONG_FUNCTIONS` | 6 entries; `run_async` 197, `Session.__init__` 187 | 6 entries; 138, 176 |
| `Any` / `type: ignore` | 407 / 4 | 385 / 4 |
| mutables and locks; private-API lines; platform reads | 0; 90; 3 | 0; 90; 3 |
| `SEAM_ALLOWED`; distinct private names the tests patch | 18; 37 | 18; 37 |

- **R1 Contract** (Strong): unchanged. No public name, signature, default or failure moves; the snapshot is byte-identical; the shared-argument rule is stronger (one text, not two kept equal).
- **R2 Safety** (Strong): unchanged in behaviour, safer in form. Every check runs before any effect, in today's order; the eight positional arguments, three of them `_UNSET` neighbours, become named fields that cannot trade places.
- **R3 Layering** (Strong): unchanged. No new module or edge; `_entry`'s new names under `TYPE_CHECKING` point at modules it may name.
- **R4 Process state** (Strong): unchanged. The record is a frozen value made per call.
- **R5 Portability** (Strong): untouched.
- **R6 Testability** (Adequate): unchanged. No seam; the record gives the judge a typed way to build `_checked`'s input, through one harness helper.
- **R7 Evolvability** (Adequate): moves toward Strong. `_checked` 79 → 57 lines and 26 → 3 parameters; `Any` −22; 70 listed long-function lines fewer; the next public argument costs a field and a line per entry point, not a parameter of `_checked` and ten docstring lines in three places. M2 is closed. Not Strong: six functions are still listed.
- **R8 Operability** (Strong): unchanged; no message, trap string or `stats()` key moves.

### 10. What the owner decides: 115's roadmap line after this

115's reserved line names spec 108's two allowances as its subject, `SEAM_ALLOWED`'s 18 names and `LONG_FUNCTIONS`, and calls the record and the docstrings its second half (READ, `../roadmap.md:19`). The 0.1.0 structural review named 115 the numbered closer of the 18 names (its M1). This specification closes M2 and leaves both lists as they are in count: 18 names, six functions. The line is the release preparation's to rewrite, and what it says is the owner's.

- **Recommended: keep 115 reserved, narrowed** to what is left: the 18 names, each with the closer its comment names, and the six long functions; no release named, since both lists only shrink by rule. The 0.1.0 review's M1 keeps its numbered closer.
- Retire 115 with this specification, and let the two lists stand as ratchets with no reserved specification. A later structural review would then find M1 unnumbered again.

The specification builds the same either way.

## Design

### Files

- `src/wasi_python/_entry.py` (prototype 436 lines): `_Given` before `_checked`; `_checked`'s new signature and body (Decisions 1, 2). Its imports gain `dataclass` and `Literal`, and under `TYPE_CHECKING` `os`, `Grant`, `Snapshot` and `Mount`. The module docstring adds one sentence: the entry points hand the check one record of what they were given.
- `src/wasi_python/runner.py` (prototype 1,053 lines): the three call sites (Decision 3) and the docstrings (Decision 4).
- The judge: Decisions 5 to 8. `docs/reference/python-api.md`: regenerated by `uv run python tests/harness/api.py --write`.
- `context/changes/204-the-runs-arguments-are-one-record.md`: the news file.

Comments and docstrings name no specification, review or `context/` path.

### The order of the work

1. **The checks first.** Write Decision 6's row and Decision 5's rule with its stand-ins; record each failing as Decisions 5 and 6 say.
2. **The record.** Add `_Given`, change `_checked`, rewrite the three call sites and the test call sites with `calls.given`; Decision 6's row goes green, the rest of the runner's rows stay as they were.
3. **The docstrings.** Rewrite the 37 entries of Decision 4; regenerate the page; Decision 5's rule goes green; `api.py --check` exits 0.
4. **The lists.** Set `LONG_FUNCTIONS` to the measured lengths and its comment (Decision 8).
5. **A record, not a rewrite.** A scratch script outside the repository compares `ast.dump` of `_checked`'s calls in order, on the base and the branch, with each `given.x` read as `x`: they must be the same calls in the same order.

### The news file

Under `### For contributors`, one entry: the run family's entry points hand their argument check one typed record, and the later docstrings point at `run`'s for the arguments they share; nothing an embedder can call changes. No package row. `units = 1`. `[claim.judge]` names `tests/harness/api.py` (the shared-argument rule: one text, not two kept equal), `tests/checks/test_v1_4_public_api.py` (its stand-ins, one retargeted call), `tests/checks/test_rules.py` (two lengths lowered, the comment's reason), `tests/harness/calls.py` (the helper), each with its reason.

## Intent

The run family's arguments travel to their check as one typed, named record, so `_checked` stays small however many arguments the family gains, and no two arguments can trade places on the way. Each argument is described once, in `run`'s docstring, and the later ones point at it, held by a rule that refuses a copy. Nothing an embedder can call changes.

## Scope

**In:** Decisions 1 to 9, and the news file.

**Out:** any change of behaviour, message or public text beyond Decision 4's pointers; `Session.__init__`'s 15 entries with their own meaning, and every `Raises:` section; `_check_tools`'s signature; the turn methods' own checks (`Session._turn_args`, `_turn_io`); `make_snapshot` (79 lines) and `make_package_snapshot` (80), which pass keywords to `Session` and are under the ceiling; `_current_defaults` and the other 17 names of `SEAM_ALLOWED`; L7 (the output feed claimed after the checks, `output_keep`'s `TypeError`), which is a 0.1.7 specification of its own; `../roadmap.md`, whose 115 line is the release preparation's (Decision 10).

## Acceptance criteria

1. **The checks seen failing first.** Decision 6's row red on the base with the `AttributeError`, and red under the `novel` mutant; Decision 5's rule red on the base with `'shared arguments': 35`; each failure line recorded, then green.
2. **The record.** `_entry._Given` holds 24 fields in `run`'s order; `_checked` takes `given`, `limits`, `asynchronous` and is at most 60 lines (EXECUTED, an `ast` walk); Decision 6's row green.
3. **The same checks in the same order.** Step 5's script reports `_checked`'s calls unchanged in kind and order; its output recorded.
4. **Long functions.** `test_no_function_is_over_eighty_lines` green; `LONG_FUNCTIONS` holds six entries, `run` 183, `run_async` at most 140 and `Session.__init__` at most 178 at their measured lengths, the comment as Decision 8 says.
5. **The docstrings.** `test_every_public_name_is_documented` green with its three stand-ins; `test_generated_pages_are_current` green; the page's diff only in `Session`'s section; `test_public_docs_name_nothing_internal` green.
6. **Nothing public.** `uv run python -I tests/harness/api.py --check` exits 0 with `tests/public_api.txt` unchanged; `test_the_public_api_matches_its_snapshot` green.
7. **No seam, no state.** `test_the_judge_patches_the_runner_only_through_the_process_object` with `SEAM_ALLOWED` unchanged, the lock and mutable rules, `test_no_module_level_name_is_bound_twice`, the four shape checks of `test_runner_package.py` and `test_api_lists_every_module_of_the_package` green.
8. **The defaults.** `test_set_defaults_changes_what_run_reads` and `test_the_pool_takes_the_newest_size` green, with only Decision 7's edit to the first.
9. **Types and words.** `test_src_type_checks_under_mypy_strict` green and `tests/harness/typecheck.py` reports both passes clean; `Any` lower than 407, `type: ignore` 4; `import wasi_python` loads neither `wasi_python.tools` nor `asyncio` (EXECUTED, `sys.modules`); `ruff check`, `ruff format --check` and `uv run pytest tests/lint` green.
10. **Behaviour.** The runner's unit files of Decision 7, `tests/unit` whole, and `tests/checks/test_v1_4_public_api.py`, `test_v1_4_sessions.py` and `test_v1_4_embedding.py` give the same pass and skip counts on the base and the branch, by node id; the pull request's run green on Linux and Windows with no `GROWTH` line, its id recorded.

## Landing notes

(Empty until built.)
