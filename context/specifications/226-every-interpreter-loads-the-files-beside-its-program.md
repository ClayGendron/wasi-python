# 226: Every interpreter loads the files beside its program

- **Status:** drafted 2026-12-16 on `wasiverse-build`; reviewed the same day (`context/reviews/226-every-interpreter-loads-the-files-beside-its-program-spec-2026-12-16.md`) and rewritten against its eleven findings. Not built.
- **Owner:** Clay Gendron
- **Kind:** build-class: one compiler definition in the Perl guest's recipe, and the module resolver in `guests/js/c/bootstrap.js`, so both guests' bytes change. Checks for the JavaScript, Perl and jq guests; documentation. No change to the public API. Not structural.
- **Depends on:** Specification 222 (the working directory, which the relative forms below resolve against), 223 (the Python program), 224 (the manuals, which gain one example each).
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 8, and its evidence (`p7_other_interpreters_import`, EXECUTED on `923fbb2` for Perl and jq); the review's probes (EXECUTED for Perl and jq, READ for JavaScript, listed in its header). The owner's ruling of 2026-12-16 in `context/decisions.md`: imports work for every code interpreter, not Python alone.

## Decisions

1. **Each language's own rule, made to work on stored files.** An interpreter finds the code beside a program by the rule its language already has. Wasiverse makes that rule work through any grant or mount, proves it with checks, and adds no search path of its own. Why: a program written here then runs unchanged on any other machine, and a program from elsewhere runs unchanged here. A search path only wasiverse has would produce programs that fail everywhere else. The Python program is the one exception, and specification 223 holds it: CPython itself puts the program's folder on the path, the isolated runtime here removes it, and the switch puts it back.
2. **JavaScript: a relative name resolves against the importing file.** A name that begins with `./`, `../` or `/`, in `import` and in `require`, is resolved from the folder of the file that holds it: the name as given, then with `.ts`, `.tsx`, `.js`, `.mjs`, `.cjs`, `.json`, then `/index.ts` and `/index.js`. Code given with `-e` resolves from the working directory. This is READ in `guests/js/c/bootstrap.js` and was not run: the guest could not be built where the memo was written, so criterion 1 is its first execution. A rule that criterion 1 shows to differ from this text is repaired to this text in that file; any other change is a new specification.
3. **JavaScript: a bare name is refused.** A name that is not a built-in and does not begin with `.` or `/` fails with `Cannot find module '<name>'` and no file call, in `import` and in `require`. Today `import "x"` opens `x` in the working directory and `require("x")` finds `x` beside the requiring file (the review, READ), so a program runs here and fails under Node. There is no `node_modules` search: that belongs with a package layout, a larger piece of work.
4. **JavaScript: a name that matches two files is refused.** When a name with no extension matches more than one candidate, the import fails with an error that names them. The name as given, when it is a file, always wins. Why: with `helper.js` stored, a planted `helper.ts` would otherwise run in its place, the hazard Decision 8 closes for Perl. What it costs: an extensionless import checks every candidate, at most eight more file calls.
5. **JavaScript: an imported `.json` is parsed, never compiled.** Both paths use `JSON.parse`. Today the `import` path compiles the file's text as code, so a statement in a data file runs (the review, READ).
6. **JavaScript: a `.js` name is not mapped to a `.ts` file.** A TypeScript program names its neighbour with no extension or with `.ts`, and the documentation says so.
7. **Perl: the forms Perl has, and no addition to `@INC`.** `use FindBin; use lib $FindBin::Bin;` means the program's folder, and is the form the documentation shows; it costs three file calls for a `pwd` program that is not there. `-I` and `use lib` with an absolute path, and `PERL5LIB`, name a folder. `use lib '.'`, `-I.`, `require './x.pl'` and `do './x.pl'` mean the working directory. All were run through a mount with `PWD=/work`, the convention `cwd` sets (`p7` and the review, EXECUTED). A bare `use Helper;` with none of them fails, as on any machine. Why the program's folder is not added: Perl has never added it, and removed the working directory from `@INC` in 5.26 on safety grounds.
8. **Perl never loads a `.pmc` file.** The guest is built with `PERL_DISABLE_PMC`, added to `ccflags` in `guests/perl/recipes/config.sh`. Why: Perl looks for `Helper.pmc` before `Helper.pm` and runs it in place of the source, so a planted file runs while every reader of `Helper.pm` sees other code (`p7`, EXECUTED: the program printed `PLANTED`). It is Perl's own build switch, a recipe line and not a patch; the runtime's library holds no `.pmc` (the review, EXECUTED); and it removes one file call from every module lookup. It is a tightening.
9. **jq: the `search` key, and `-L`.** `import "helper" as h {search: "./"};` and `include "inc" {search: "./"};` resolve from the folder of the file that holds them, and `"../"` from its parent, in a module that itself imports too; in a filter given on the command line they resolve from the working directory. `-L <folder>` adds a search folder that every import tries after its `search` key. All were run through a mount (`p7` and the review, EXECUTED). Nothing is added. The documentation states one difference a reader will meet: a path such as `"./helper"` with no `search` key is looked for in the search folders, not beside the importing file.
10. **jq's default search folders are left as they are, and described.** With no `-L`, after an import's `search` key and for a name with none, jq looks in `$HOME/.jq` when `HOME` is set, and otherwise in a folder named `~/.jq` under the working directory; `$ORIGIN` is never expanded, so the provider is also asked for `<cwd>/$ORIGIN` (the review, EXECUTED). Why it is left: the repair is a patch to the upstream loader, and only an import that names a module the program does not have reaches these folders. The documentation says to pass `-L` or the `search` key.
11. **The environment can name code.** `PERL5LIB`, `PERLLIB` and `PERL5OPT` load Perl code, and `HOME` names a jq search folder. `docs/wasiverse/security.md` says that a call's environment is part of its program, so an embedder that forwards a caller's variables forwards these.
12. **The documentation and the manuals show the form.** `docs/wasiverse/guests.md` gains one table: for each interpreter, the line a program writes to load a file beside it. The manuals of `perl`, `jq` and `js` (specification 224) each carry one example that loads a file from the fixture folder, in a form that needs no working directory (`perl -I/examples`, `jq -L /examples`, a JavaScript file that imports `./helper.mjs`).

## Intent

A caller that keeps programs in an embedder's store can split any of them across files, in JavaScript, Perl and jq as in Python, by writing what the language already asks for, and the source a reader sees is the code that runs.

## Design

```
js    /work/main.mjs    import { f } from "./helper.mjs"                -> /work/helper.mjs
                        import "helper.mjs"                             -> Cannot find module
perl  /work/main.pl     use FindBin; use lib $FindBin::Bin; use Helper; -> /work/Helper.pm
                        (no stat of /work/Helper.pmc)
jq    /work/main.jq     import "helper" as h {search: "./"};            -> /work/helper.jq
```

In each case the provider receives absolute paths and no protocol changes. The JavaScript changes are in two functions of `bootstrap.js`, the one that resolves a specifier and the one that makes `require`, and in the loader's `.json` branch. Both rebuilt guests are rebuilt by specification 222 in any case, and the changes may share that rebuild. The checks live with each guest's own verification suite and in `tests_wasiverse`, each with a recording provider mounted at `/`.

## Scope

In scope: `guests/js/c/bootstrap.js` (Decisions 2 to 5) and the `js` digests; `guests/perl/recipes/config.sh` and the Perl digests; checks for the three guests; `docs/wasiverse/guests.md` and `docs/wasiverse/security.md`; one example in each of three manuals.

Out of scope: a switch or a search path for any of the three; a `node_modules` search; adding the program's folder to `@INC`; a patch to jq's loader; the programs that load a file only by a path the program names (`awk -f`, `sed -f`, `sqlite3`'s `.read`), which specification 222 serves.

## Acceptance criteria

1. JavaScript, under `node` and `bun run`: a module that imports `./helper.mjs`, a `.ts` file that itself imports `./shared` with no extension, and `./cfg.json` prints `42 tool+shared cfg`; a CommonJS file that requires `./helper.cjs` and a folder with an `index.js` prints `42 index`. The provider's record names every file by its absolute path under `/work`. `node -e` with a relative `require` works with `cwd="/work"` and fails without it.
2. JavaScript refusals, each with nothing of the refused file run: `import "helper.mjs"` and `require("helper.cjs")` fail with `Cannot find module` and add no file call, with `cwd="/work"` too; `./helper` with both `helper.js` and `helper.ts` stored fails naming both, and `./helper.js` loads the `.js`; a `cfg.json` that holds a statement fails to import with a parse error; `./shared.js` with only `shared.ts` stored fails.
3. Perl, from both modules: `-I/work`, `PERL5LIB`, `use lib` with a path, and `FindBin` with the script named absolutely and relatively each print the expected line; `-I.`, `use lib '.'`, `require "./old.pl"` and `do "./old.pl"` work under `cwd="/work"` and fail without it; a bare `use Helper;` fails and its message lists exactly the runtime's four folders.
4. With `Helper.pmc` planted beside `Helper.pm`, the output is the source's, and across every Perl check the provider's record holds no path that ends in `.pmc`. `perl -V` lists `PERL_DISABLE_PMC`. With `-I/work` and no `cwd`, the memo's four-module layout makes 12 `stat` calls and 4 `read`, down from 17 and 4.
5. jq, under `jq` and `jaq`: a file that imports and includes with `{search: "./"}` prints `41`, as does one whose module itself imports; a file in a sub-folder that imports beside itself and from `"../"` prints `60` and `40`; a filter on the command line resolves the key from `cwd`; `-L /work` with a bare name prints `40`; `"./helper"` with no key and no `-L` fails with `file not found`.
6. Criteria 1, 3 and 5 pass on a read-only mount, a writable mount and a grant, and on the writable mount the record holds no write, `mkdir`, `rename` or `remove`.
7. One check each shows `PERL5LIB`, `PERLLIB`, `PERL5OPT` and jq's `HOME` loading a planted file, as `docs/wasiverse/security.md` says they do. Each row of the new table, and each of the three manual examples, is run by a test and prints what the page says.
8. No guest's patch list grows; the `js` and Perl guests' own suites pass on their rebuilt bytes and `manifests/artifacts.toml` holds their new digests; `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
