# Review of 226 — Every interpreter loads the files beside its program

- **Date:** 2026-12-17
- **Reviewer:** an agent (Claude), a fresh sub-agent of https://claude.ai/code/session_01BD1pVHH8rHm6TApnVz8VM4; not the author
- **Reviewed:** specification 226's build, `242ebbd`, `6b4f9ce`, `329c87c`, on `claude/gracious-thompson-oz1qg2` (base `beb7e0c`), with the release step the orchestrator added to its scope. Specifications 222, 223, 224, 225, 227 and 228 are not reviewed here.
- **Run:** none; no pull request is open, nothing dispatched.
- **Re-ran (EXECUTED on `329c87c`):** `WASIVERSE_REQUIRE_TREE_PYTHON_SET=1 pytest tests_wasiverse -n 2` → 485 passed; `guests/verify_all.py --require-upstream` → all eight guests pass, exit 0; `manual_examples --programs js,perl,jq,awk,sqlite3,rg,sed --floor 21` → 33 examples from 9 manuals, exit 0; ruff check and format on `python tests_wasiverse release conformance guests` → clean; `mypy --strict python/wasiverse` → clean; `tests/lint` → 14 passed; `cargo fmt --all --check` → 0; `wasiverse-manifest` → 9 passed; `repo_hygiene` → 2 passed; `verify_patches.py --drafts-only` and `check_licenses.py --static-only` → pass. About 90 probe runs through a recording provider, logs in `build/review-226/`. Not run: clippy for `guests/js` (no Rust changed), any rebuild.
- **Box:** 45 minutes; I went over it.

## Acceptance criteria against evidence
1. JavaScript resolves from the importing file: met (EXECUTED). A script in a sub-folder, with `cwd` unset, resolves beside itself. `js-before.log` shows Decision 2 held on the old bytes; nothing needed repair.
2. Refusals: met for what the criterion lists (EXECUTED). A bare name is refused in `import`, `import()`, both re-export forms, `require` and `-e`, with no file call past the script's own; so are `file:///…`, `node:helper` and the empty name. All 15 extension pairs and two index files are refused, naming both. `.js` never reaches `.ts`, under `bun run` too. But a name that begins with `.` and not `./` loads (finding 1).
3. Perl's forms, both modules: met (EXECUTED). The bare `use` message lists exactly the four runtime folders (read-only mount only, finding 7).
4. `.pmc`: met (EXECUTED). A planted `Helper.pmc` never runs by any form or by `do`; a sourceless one is not found; no record holds a `.pmc`; the library holds none; `-V` lists the switch on both modules; 12 `stat`, 4 `read`. `require "Helper.pmc"` by name loads it, as a program that names a file may (finding 6).
5. jq and jaq: met (EXECUTED). Decision 10 re-measured: `$HOME/.jq` with `HOME`, also after a `search` key misses; `<cwd>/~` and `<cwd>/$ORIGIN` without; `-L` replaces both. The page says so.
6. Three layouts and no write: met for criteria 1 and 5 and most of 3 (EXECUTED; finding 7).
7. Environment and table: met (EXECUTED). Each variable loads its planted file; each row and example prints what its page says.
8. Patches, suites, digests: met (EXECUTED). The guests' suites pass; pins equal `build/guests` (unchanged by my runs); no test reads a clock.

**The release step (READ and EXECUTED).** `.github/workflows/wasiverse-release.yml` changes one thing. On the all-guests path of `build-guests-linux` (`contents: read`, no other token), it raises the manual floor to 21 and runs the two test files under `WASIVERSE_REQUIRE_BUILT_GUESTS=1`, before `GUEST_SHA256SUMS`. It touches no attestation, sum or upload. `set -euo pipefail` makes a red test stop the job. With the js, jq or Perl files moved aside, the checks skip naming that guest, and fail under the switch. With `build/artifacts` aside and the Python switch empty: 205 passed, 35 skipped, each naming the absent set. `test_check_glibc_floor.py` and `test_ci_python_set.py` are untouched and green.

**`_catalogue_of` under the switch.** It is honest for the release job. That job does not publish the tree's pins. `stage1-manifest-and-attest` writes `artifacts.toml` from the built files' digests (`generate_wasiverse_manifest.py --guests-dir`). `verify-guests-same-bytes` holds x86_64 and aarch64 to the same bytes. So pinning the catalogue to the built files tests what is published, and hides no pin that ships. On a developer's machine the switch silences only the digest check, in these two files; every other catalogue run in the suite still fails on a stale pin. No finding.

**Judgement calls.** The two-match message names both files and the remedy; the manual sentences are true but for finding 1. **Structure:** the resolver's new functions are each under 25 lines. The comments say why. No rubric row moves. The "Criterion N" headings in the test file follow the precedent of `test_cwd.py`.

## Findings, most severe first
1. **A name that begins with `.` but not with `./` or `../` is taken as a path** (`guests/js/c/bootstrap.js`, `refuseBareName`, about line 1075) — Medium. The check tests `startsWith(".")`, Decision 3's loose wording. Decision 2, `docs/wasiverse/guests.md`, the js manual and the test module's docstring all say a path begins with `./`, `../` or `/`, and "any other name … is refused". Failure (EXECUTED): `import {f} from ".hidden.mjs"`, `import(".hidden.mjs")`, `require(".hidden.cjs")` and `import … from "..."` each read and run `/work/.hidden.mjs` (or `/work/...`) and print `RAN 42`. Node takes all four as package names and refuses them. So a program runs here and fails under Node, which is the hazard Decision 3 exists to close. Fix: treat a name as a path exactly when it begins with `./`, `../` or `/`, or is `.` or `..` alone. Today `.` and `..` load the folder's `index.js`, as Node's `require` does; Node's ESM refuses them. Either answer is defensible: write the one chosen into the two pages and the landing notes, and say that Decision 3's "does not begin with `.`" is read through Decision 2. Add `.hidden.mjs`, `.hidden.cjs` and `...` to `test_a_bare_name_is_refused_with_no_file_call` (both doors, no file call) and to `_verify_js_module_names`. Correct the comment above `refuseBareName`. Rebuild `js.wasm` and re-pin both manifests.
2. **A trailing slash still reaches the file beside the folder** (`resolveFilePath`) — Low, from before this change. `nodePath.resolve` drops the slash, so `require("./lib/")` and `import "./lib/"` load `lib.js` when `lib.js` and `lib/index.js` are both stored (EXECUTED). Node loads `lib/index.js`. A planted `lib.js` runs where the reader names the folder, the class Decision 4 closes. Fix: a name ending in `/` tries only the index files. Or, since Decision 2 limits repairs, name it in the landing notes as the next specification's.
3. **A `.json` file with a byte-order mark fails in both doors** — Low. Failure (EXECUTED): `SyntaxError: Unexpected token '\ufeff' in JSON`. Node strips a leading BOM before it parses. Fix: drop one leading U+FEFF before `JSON.parse` on both paths, with a check; or name it in the landing notes.
4. **`with { type: "json" }` does not make a file data** — Low. Failure (EXECUTED): `import c from "./h.mjs" with { type: "json" }` runs `h.mjs` (`RAN`), and `type: "css"` is accepted. Node refuses both. Decision 5 speaks only of `.json` files, so the letter holds. But the attribute is the program saying it expects data. Fix: under that attribute, refuse a file whose name does not end in `.json`, with a check; or defer in writing.
5. **A `.json` file that failed under `require` is cached as `{}`** (`makeRequire`) — Low, from before this change. Failure (EXECUTED): a second `require("./cfg.json")` after a caught `SyntaxError` returns `{}`. The module enters the cache before it loads, and the entry stays when loading throws. Node removes it. Nothing of the file runs. Fix: delete the cache entry when loading throws; or name it in the landing notes.
6. **The guest page says Perl never loads a `.pmc` file** (`docs/wasiverse/guests.md`, the Perl paragraph) — Low. `require "Helper.pmc"` loads and runs one on both modules (EXECUTED). The manual's sentence is exact: it "never loads a .pmc file in place of a module's .pm source". Fix: use that wording on the page.
7. **Criterion 6 is not run on the bare `use` message** (`test_a_bare_use_fails_and_names_only_the_runtimes_four_folders`) — Low. That check runs on the read-only mount only. Criterion 6 asks for criterion 3 on all three layouts. Fix: parametrize it over `LAYOUTS`.

## Constitution checks
- §4 constraints: no patch added (`PERL_DISABLE_PMC` is a recipe line); downloads unchanged; no artifact in git; no code file cites `context/`; no proof of origin touched; no news file, by the owner's ruling.
- §7 never-do list: nothing tripped. No check, golden or allowance was weakened; the floors only rose.

## Disposition (filled in by the author, then confirmed by the reviewer)
1.
2.
3.
4.
5.
6.
7.

## Verdict
Does not land yet: finding 1 (Medium) needs a change to the resolver, a rebuilt `js.wasm` and its checks; the Lows may be fixed in the same commit or answered in writing.
