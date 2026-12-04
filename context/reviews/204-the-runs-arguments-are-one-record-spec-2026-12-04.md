# Review of 204 — The run family's arguments are one record, and its later docstrings point at `run`'s (before it is built)

- **Date:** 2026-12-04
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01ThzDESWo7u8nC7qrVzAFZb; not the author
- **Reviewed:** the specification as drafted, `context/specifications/204-the-runs-arguments-are-one-record.md` at `f7917bb` on `spec/204-the-runs-arguments-are-one-record` (from `dev` at `f9bf678`). Read against `src/wasi_python/_entry.py`, `runner.py` (`run`, `run_async`, `Session.__init__`, `Session.run`, `Session.run_async`), `_snapshot_make.py`, `_limits.py`, `_call.py`. Also read: `tests/harness/api.py` (`doc_gaps`, the renderer), `tests/harness/calls.py`, `tests/checks/test_rules.py` (`LONG_FUNCTIONS`, `SEAM_ALLOWED`), `tests/unit/test_runner_package.py` and the three `_checked` callers. Specification 049 (Decision 11 and its review's F12), 055's departure 4, the 0.1.5 and 0.1.6 structural reviews' M2, `roadmap.md:19`, and the drafts 206 and 208 in the main tree.
- **Run:** none; a pre-build review has no pull request run. Nothing dispatched, no `gh`.
- **Box:** 45 minutes (structural); overran by about fifteen, on the mutants and the 206 overlap.
- **Re-ran:** the author's prototype (`scratchpad/proto`) served as evidence. Each number below is my own command, run against the base tree or the prototype's `src` through `PYTHONPATH` (EXECUTED unless marked):
  - Lengths by `ast`. Base: `run` 183, `run_async` 197 (doc 119), `Session.__init__` 187, `Session.run_async` 77, `_checked` 79 with 26 parameters. Prototype: 183, 138 (doc 61), 176, 75, `_checked` 57 with 3, `_Given` 31.
  - The README's commands, base → prototype: `runner.py` 1,125 → 1,053; `_entry.py` 419 → 436; `src/` 17,431 → 17,376; `Any` 407 → 385; `type: ignore` 4 → 4; mutables 0 → 0; private-API lines 90 → 90; platform reads 3 → 3; patched private names 37 → 37; `SEAM_ALLOWED` 18; `LONG_FUNCTIONS` 6.
  - Decision 5's rule (the prototype's `api.py`). On the base package: `'shared arguments': 35`, the first `run_async: argv (say 'As for `run`.')`. On the prototype: 0. Every `AS_FOR` row resolves to a name in the inventory.
  - Decision 6's row. Base: `AttributeError: … no attribute '_Given'`. Prototype: passes. With `novel: int = 0` added to `run_async`: `run_async takes ['novel'], which the record lacks`. With `deadline_s` and `memory_bytes` swapped in `_Given`: red on the order assert.
  - `_checked`'s body with `g.x`/`given.x` read as `x`, by `ast.dump`: 10 statements, identical; docstring identical. Call order: `_check_tools`, `_check_cancel`, `_check_limits`, `_start`, `_check_inputs`, `_check_places`, `_CheckedCall`, `_check_output_keep`, `_check_on_output`, `_check_results`.
  - The 24 fields' annotations equal `run`'s, `run_async`'s and `Session.__init__`'s as strings: 0 mismatches.
  - Runner unit files of Decision 7 (`-rA`, by node id): 191 passed and 2 skip lines on base and prototype, the same ids. `test_runner_package.py` + `test_v1_4_public_api.py`: base 16 passed; prototype 17 passed (the new row). One more failed on the prototype, `test_the_package_is_typed`, because the export is not a git checkout.
  - The prototype's `tests/harness/typecheck.py`: "both passes are clean". `ruff check src` is clean. The prototype's new test row has two E501 lines and is unformatted; that is the prototype's, not a defect of the specification.
  - `import wasi_python` loads neither `asyncio`, `concurrent.futures` nor `wasi_python.tools`; 181 modules on both.
  - Generated page: 12 lines differ, all in `Session`'s section; `tests/public_api.txt` identical.
  - `tests/lint` word count: 3,496 words, past 2,000.

Labels: EXECUTED, I ran it; READ, I read the file cited; INFERRED, my reasoning.

## Acceptance criteria against evidence

1. Seen failing first — met on the prototype, all three as stated (EXECUTED). I added one mutant: field order swapped, red.
2. The record — met: 24 fields in `run`'s order; `_checked` is 57 lines, under 60 (EXECUTED).
3. Same checks, same order — met, by my own `ast` comparison (EXECUTED).
4. Long functions — met on the prototype at 183/138/176 (EXECUTED). `run` 183 is wrong once 206 lands (finding 3).
5. The docstrings — met on the prototype; the page diff is only in `Session`'s section (EXECUTED). The stand-ins are not in the prototype yet, and one is missing (finding 5).
6. Nothing public — met: the snapshot is identical (EXECUTED).
7. No seam, no state — met: the rules subset passes on both trees (EXECUTED).
8. The defaults — met: both rows pass on the prototype. The read moves after `_Given(...)`, which reads nothing and checks nothing, so it is still once and before any check (EXECUTED, READ).
9. Types and words — met (EXECUTED).
10. Behaviour — the unit half is met (EXECUTED). The rows that need the artifact set and the pull request's run can only be shown on CI.

The specification's own numbers all agree with mine. Its line numbers say `764186d`, but that is 203's branch head, not `dev` (finding 2). The cited files are identical on `f9bf678`.

## Findings, most severe first

There is no High. No public name, signature, default, error type, message or check order moves (EXECUTED above). The record is typed as the public signatures (24 of 24). `kw_only`, `slots` and `frozen` are sound here. They are on the floor `requires-python = ">=3.11"`, `kw_only` and `slots` exist from 3.10, and CI runs 3.14. `_CheckedCall` and `_results` already use `frozen=True, slots=True`. Under `from __future__ import annotations`, nothing evaluates the annotations at runtime: no `get_type_hints` reads a private class (READ). The judge change is honest. For `run_async`, 049's rule ("the two cannot drift") gets stronger: there is now one text, not two kept equal.

1. **Medium: Decision 4 reverses one of 049's recorded decisions and does not name it** (`049-the-public-api-is-frozen.md:152`; its review's F12 disposition, `../reviews/049-the-public-api-is-frozen-spec-2026-10-18.md:219`). 049 decided that `run_async` "is shown short" on the page, and that "its docstring stays complete, for `help()` and an editor's hover; the render alone shortens it." 204 says the copies "serve no reader of the page; they serve the equality rule". That is true of the page. But it leaves out the two readers 049 kept the copies for. After 204, `help(run_async)` and an editor's hover show "As for `run`." for 25 arguments. So an embedder who calls only `run_async` has to read `run`'s docstring for every argument. Help text is not promised, so this is not a contract break (READ, `python-api.md`, "What is promised"). But a recorded decision is reversed silently. The owner's 0.1.7 entry names only "the typed argument record for `_checked`". The pointers come from `roadmap.md:19` and M2's fix text (READ). Fix text, a paragraph at the end of Decision 4: "This reverses 049's Decision 11 line that `run_async`'s docstring 'stays complete, for `help()` and an editor's hover' (its review's F12). What a reader loses: `help(run_async)` and the hover show the pointer for 25 arguments. What it buys: one text, and no ten-line copy in three places per new argument. Authority: the roadmap's 115 line, which names these pointers. The owner's decision of 2026-12-04 names the record only, so Decision 10's question also asks this one ('pointers', recommended; or keep `run_async`'s copies, held equal as today, and point only in `Session`'s)."

2. **Low: the base and two citations are on 203's unlanded branch.** `764186d` is `spec/203-url-2-5-9`'s head; this branch is from `f9bf678` (EXECUTED, `git merge-base --is-ancestor`). The two trees differ only in files 204 does not touch, so every line number holds. But two citations exist only on 203's branch: the Status line's `decisions.md` entry "0.1.7: the url fix, …" and `roadmap.md:81`, the "structural" mark (EXECUTED, `git branch --contains d8c97e2`). On `dev` today, line 81 is blank. Fix text: in the header, "read at `f9bf678` (`dev`); the files cited are identical at `764186d`". In Depends on, replace "203 touches nothing here" with "203 touches no file here, but carries the owner's 0.1.7 decision and the roadmap section this cites; 204 merges after 203, or rebases onto it before its review file".

3. **Low: the overlap with 206 is larger than the specification says.** 206 rewrites the `ImportError` line to "wasmtime-py cannot load, or the installed one is outside the range this release requires; a load error is chained as the cause." At `run`'s indent that is 148 characters, so it wraps to two lines (EXECUTED). That makes `run`, `run_async` and `Session.__init__` each one line longer. `run` goes from 183 to 184, a rise someone must claim. 206 never names `LONG_FUNCTIONS` (READ). Criterion 4 pins `run` at 183. Fix text: in Depends on, "206's `ImportError` entry wraps to two lines, so each of `run`, `run_async` and `Session.__init__` is one line longer with it. The second of the two to land lists all three lengths as measured. `run`'s rise is 206's to claim." In criterion 4, "`run` at its base length (183; 184 once 206 has landed)". The limits "at most 140" and "at most 178" still hold with 206 (139, 177; INFERRED).

4. **Low: Decision 6 holds the record's names, not its types or the hand-off.** R2 says the arguments "cannot trade places". That holds for position. A keyword swap such as `memory_bytes=output_bytes` passes mypy (both `int | None`) and passes Decision 6's row (INFERRED). Also, nothing holds the record's annotations equal to `run`'s. If `run` narrows a type, nothing turns red. Both are cheap to hold, and the annotations match today (EXECUTED, 24 of 24). Fix text, at the end of Decision 6: "The row also holds each field's annotation equal, as a string, to `run`'s parameter of the same name. It reads each entry point's `_Given(...)` call by `ast`: every keyword passes the entry point's parameter of the same name, except `run_async`'s `cancel=event` and `Session.__init__`'s `argv=()`, `stdin=None`, `cancel=None`, `on_output=None`, `output_keep="head"`."

5. **Low: the `AS_FOR` table can go quiet, and it misses one stand-in and one row** (Decision 5). `shared_argument_gaps` skips any row whose name the inventory lacks (`continue`). A renamed method or a typo would empty that row without a red check (READ, the prototype's `api.py`). The three stand-ins never show that a non-strict later which copies is named, and that is the non-strict rule's one guarantee. `Session.run` shares seven arguments with `run` and has no row. Adding `("Session.run", "run", False)` holds green today (EXECUTED). Fix text: "A row whose later or earlier is not in the inventory is itself a gap (`AS_FOR names <x>, which is not documented`). The table gains `("Session.run", "run", False)`. The stand-ins are four: a strict copy named, a strict pointer not, a non-strict copy named, and a non-strict text of its own not."

6. **Low: the specification is 3,496 words** (EXECUTED, `tests/lint`'s warning). That is past the 2,000 at which the lint warns, and the README asks for about 1,500 (READ, `context/README.md:35`). Fix: cut Decision 9 to its measurement table plus one line that points here for the rows. Cut Decision 7's prototype paragraph and the "Weighed and refused" sentence of Decision 1 to one clause each. Shorten "Research it stands on" to its file names. Move Decision 10's argument into the question itself (finding 7).

7. **Low: Decision 10 is framed fairly, but its recommended option hides one cost, and the question has no channel.** Both readings are stated. The recommended option comes first. "The specification builds the same either way" is true: nothing built reads the roadmap (READ). Missing: the recommended option keeps 115 as a reserved line with no release. The 0.1.4 and 0.1.5 structural reviews each flagged exactly that, for this line (0.1.5 M2: "its roadmap line still names no release"). And AGENTS.md requires that a question for the owner go through AskUserQuestion, not sit in a specification. Fix text, under the recommended option: "Its cost: a reserved line with no release, which the 0.1.4 and 0.1.5 reviews flagged for this line. Kept, it says its trigger in place of a release: before either list is next touched by a specification." Then add: "Asked of the owner with AskUserQuestion, together with finding 1's question, before the preparation of 0.1.7." Whether to keep or retire the line is the owner's choice, and I do not take a side.

Note, not a finding: 208 asks this review to say that 204 leaves `_serving` and the feed's claim alone. In the prototype it does: `_entry.py`'s diff touches only imports, `_Given` and `_checked`, and `run_async` still opens `with _entry._serving(on_output)` (EXECUTED, `diff`). Scope Out's L7 entry covers this. The builder keeps it so. The prototype aliases `g = given`, where Decision 2 says the body reads `given.`. Either way is fine; step 5's script must read the one chosen.

## Structure

Measured on the base and the prototype by the README's commands (EXECUTED, Re-ran above).

| measurement | before | after (prototype) |
|---|---|---|
| `runner.py` / `_entry.py` | 1,125 / 419 | 1,053 / 436 |
| `src/` | 17,431 | 17,376 |
| `_checked` lines / parameters | 79 / 26 | 57 / 3 |
| `LONG_FUNCTIONS` | 6; `run_async` 197, `Session.__init__` 187 | 6; 138, 176 |
| `Any` / `type: ignore` | 407 / 4 | 385 / 4 |
| mutables; private-API lines; platform reads | 0; 90; 3 | 0; 90; 3 |
| `SEAM_ALLOWED`; patched private names | 18; 37 | 18; 37 |

- R1 Contract: unchanged. The snapshot is identical. The run_async rule is stronger. Help text moves (finding 1), and help text is not promised.
- R2 Safety: unchanged in behaviour. Same checks, same order, one defaults read before any check. Positional trades are gone; keyword trades are not yet held (finding 4).
- R3 Layering: unchanged. The new names are `TYPE_CHECKING`-only, which the order check skips. No edge is added.
- R4 Process state: unchanged. The record is a frozen value made per call, held only for the call.
- R5 Portability: untouched.
- R6 Testability: unchanged. No seam. One harness helper reads `run`'s own defaults.
- R7 Evolvability: moves toward Strong and closes M2. `_checked` drops 22 lines and 23 parameters; `Any` drops 22. Not Strong while six functions stay listed.
- R8 Operability: unchanged. No message, trap string or `stats()` key moves.

## Constitution checks

- §4.10: claims are labelled, and every number I re-measured agrees.
- §4.13: ruff and the type checker are green on the prototype's `src/` (EXECUTED).
- §5.6: this is the structural pre-build review. Nothing touches the guest, the artifact set or the recipe.
- §7: nothing tripped. The judge change is named and claimed. It weakens no check: the rule is stronger for `run_async`, new for `Session`, `make_*`.

## Disposition (filled in by the author, then confirmed by the reviewer)

1. Medium, Decision 4 reverses 049's "stays complete" line — fixed in the revision, by the owner's answer, not the fix text: asked by AskUserQuestion, the owner chose "Keep full docstrings" (`../decisions.md`, 0.1.7, "Asked later the same day", on `spec/203-url-2-5-9`). The docstring half is dropped: no pointers, no `AS_FOR` table, 049's equality rule and the generated page unchanged; Decision 4 now says so. The lengths are re-measured on a record-only prototype: `run` 183, `run_async` 196, `Session.__init__` 189 (a rise of two, claimed).
2. Low, the base and two citations on 203's branch — fixed in the revision: the labels line names `f9bf678` (`dev`) as the base and the files identical at `764186d`; Depends on says 203 carries the decision and the roadmap section cited, and that 204 merges after 203 or rebases onto it before its review file; the Kind and Status lines name `spec/203-url-2-5-9` where they cite it.
3. Low, the overlap with 206 — not fixed, moot: 206 was revised and changes no `Raises` line (its draft's line 78), so it moves no length of `run`, `run_async` or `Session.__init__`; Depends on says so, and criterion 4 keeps `run` at 183.
4. Low, the row holds names, not types or the hand-off — fixed in the revision: Decision 5's row also holds each field's annotation equal to `run`'s, and reads each entry point's `_Given(...)` call by `ast`, every keyword passing the parameter of the same name but for the listed six. Seen red on a prototype under a keyword swap in `run` and a narrowed `fuel` (EXECUTED), beside the base's `AttributeError` and the `novel` mutant.
5. Low, the `AS_FOR` table can go quiet — not fixed, moot: the table, its rule and its stand-ins left the specification with the docstring half (finding 1).
6. Low, 3,496 words — fixed in the revision: the docstring half removed, Decision 9 (now 8) cut to its table and one paragraph, Decisions 1 and 6 and the research line shortened; about 2,400 words.
7. Low, Decision 10's cost and channel — fixed in the revision: the owner was asked by AskUserQuestion and answered "Keep 115, narrowed"; Decision 9 records the answer, with the cost the finding named (a reserved line with no release, which the 0.1.4 and 0.1.5 reviews flagged) and the owner's reason that both lists only shrink by rule.

## Verdict

Does not land yet: finding 1 (Medium) — Decision 4 must name its reversal of 049's "stays complete, for `help()` and an editor's hover" line and put the docstring half to the owner beside Decision 10; once that text is in, the specification may be built, with the fix text of Lows 2 to 7 written in.
