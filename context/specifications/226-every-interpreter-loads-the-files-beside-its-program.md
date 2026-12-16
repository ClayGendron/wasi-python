# 226: Every interpreter loads the files beside its program

- **Status:** drafted 2026-12-16 on `wasiverse-build`. Not reviewed, not built. It needs a review before build: it changes the Perl guest's recipe and so its bytes.
- **Owner:** Clay Gendron
- **Kind:** build-class (one compiler definition in the Perl guest's recipe), checks for the JavaScript, Perl and jq guests, documentation. No change to the public API. Not structural.
- **Depends on:** Specification 222 (the working directory, which the relative forms below resolve against), 223 (the Python program), 224 (the manuals, which gain one example each).
- **Research it stands on:** `context/research/2026-12-16-what-a-shell-embedder-needs-in-the-code.md`, section 8, and its evidence (`p7_other_interpreters_import`, EXECUTED on `923fbb2` for Perl and jq; READ for JavaScript). The owner's ruling of 2026-12-16 in `context/decisions.md`: imports work for every code interpreter, not Python alone.

## Decisions

1. **Each language's own rule, made to work on stored files.** An interpreter finds the code beside a program by the rule its language already has. Wasiverse makes that rule work through any grant or mount, proves it with checks, and adds no search path of its own. Why: a program written here then runs unchanged on any other machine, and a program from elsewhere runs unchanged here. A search path only wasiverse has would produce programs that fail everywhere else. The Python program is the one exception, and specification 223 holds it: CPython itself puts the program's folder on the path, the isolated runtime here removes it, and the switch puts it back.
2. **JavaScript: a relative name resolves against the importing file.** `import "./b.js"` and `require("./c")` are resolved from the folder of the file that holds them, trying the name as given, then `.ts`, `.tsx`, `.js`, `.mjs`, `.cjs`, `.json`, then `/index.ts` and `/index.js`. Code given with `-e` resolves from the working directory. Nothing is added. These rules are READ in `guests/js/c/bootstrap.js` and were not run for the memo, where the guest's sources could not be fetched; criterion 1 is their first execution. A rule that fails it is repaired in that file, which is this repository's own code, inside this specification.
3. **JavaScript: a bare name resolves to nothing, as today.** `import "leftpad"` does not search a `node_modules` folder. Why it stays so: that search belongs with a package layout (a package's own entry file and export map), which is a larger piece of work than one file loading another. The documentation says that a stored program names its neighbours by a relative path.
4. **Perl: the forms Perl has, and no addition to `@INC`.** A program reaches a module beside it with `use FindBin; use lib $FindBin::Bin;`, with `use lib` and a path, with `-I` on the command line, or with `PERL5LIB`; it loads a file with `require "./file.pl"` from the working directory. All were run through a mount and work, with the script named absolutely and relatively (`p7`, EXECUTED). A bare `use Helper;` with none of them fails, as on any machine. Why the program's folder is not added: Perl has never added it, and removed the working directory from `@INC` in 5.26 on safety grounds.
5. **Perl never loads a `.pmc` file.** The guest is built with `PERL_DISABLE_PMC`, added to `ccflags` in `guests/perl/recipes/config.sh`. Why: Perl looks for `Helper.pmc` before `Helper.pm` and runs it in place of the source, so a planted file runs while every reader of `Helper.pm` sees other code (`p7`, EXECUTED: the program printed `PLANTED`). This is the rule specification 223 sets for Python: stored code runs from the source a reader sees. It is Perl's own build switch, a recipe line and not a patch, and it also removes one file call from every module lookup. It is a tightening.
6. **jq: the `search` key, and `-L`.** `import "helper" as h {search: "./"};` and `include "inc" {search: "./"};` resolve from the folder of the file that holds them, and `"../"` from its parent; in a filter given on the command line they resolve from the working directory. `-L <folder>` adds a search folder for names with no `search` key. All were run through a mount and work (`p7`, EXECUTED). Nothing is added. The documentation states one difference a reader will meet: a path such as `"./helper"` with no `search` key is looked for in the search folders, not beside the importing file.
7. **jq's default search folders are left as they are.** With no `-L`, an import that is not found by its `search` key asks the provider for two names that mean nothing here, `/~` and `/$ORIGIN` (`p7`, EXECUTED). Why it is left: the import fails either way, the cost is two calls on a failing run, and the repair is a patch to the upstream loader.
8. **The environment can name code.** `PERL5LIB` and `PERL5OPT` in `env=` load Perl code. The security page says that a call's environment is part of its program, so an embedder that forwards a caller's variables forwards these.
9. **The documentation and the manuals show the form.** `docs/wasiverse/guests.md` gains one table: for each interpreter, the line a program writes to load a file beside it. The manuals of `perl`, `jq` and `js` (specification 224) each carry one example that loads a file from the fixture folder, in a form that needs no working directory (`perl -I/examples`, `jq -L /examples`, a JavaScript file that imports `./helper.mjs`).

## Intent

A caller that keeps programs in an embedder's store can split any of them across files, in JavaScript, Perl and jq as in Python, by writing what the language already asks for, and the source a reader sees is the code that runs.

## Design

```
js    /work/main.mjs    import { f } from "./helper.mjs"            -> /work/helper.mjs
perl  /work/main.pl     use FindBin; use lib $FindBin::Bin; use Helper; -> /work/Helper.pm
                        (no stat of /work/Helper.pmc)
jq    /work/main.jq     import "helper" as h {search: "./"};        -> /work/helper.jq
```

In each case the provider receives absolute paths and no protocol changes. The Perl guest's bytes change with the one definition; specification 222 rebuilds it in any case, and the two changes may share a rebuild. The checks live with each guest's own verification suite and in `tests_wasiverse`, each with a recording provider mounted at `/`.

## Scope

In scope: `guests/perl/recipes/config.sh` and the Perl digests in `manifests/artifacts.toml`; checks for the three guests; `guests/js/c/bootstrap.js` only where criterion 1 fails; `docs/wasiverse/guests.md` and the security page; one example in each of three manuals.

Out of scope: a switch or a search path for any of the three; a `node_modules` search; adding the program's folder to `@INC`; a patch to jq's loader; the programs that load a file only by a path the program names (`awk -f`, `sed -f`, `sqlite3`'s `.read`), which specification 222 serves.

## Acceptance criteria

1. JavaScript, under `node` and `bun run`: a module that imports `./helper.mjs`, a `.ts` file that itself imports `./shared` with no extension, and `./cfg.json` prints `42 tool+shared cfg`; a CommonJS file that requires `./helper.cjs` and a folder with an `index.js` prints `42 index`. The provider's record names every file by its absolute path under `/work`. `node -e` with a relative `require` works with `cwd="/work"` and fails without it. A bare name fails with an error that names it.
2. Perl, from both modules: `-I/work`, `-I.` under `cwd`, `PERL5LIB`, `use lib` with a path, and `FindBin` with the script named absolutely and relatively each print the expected line; `require "./old.pl"` works under `cwd` and fails without it; a bare `use Helper;` fails and its message lists exactly the runtime's four folders.
3. With `Helper.pmc` planted beside `Helper.pm`, the output is the source's, and across every Perl check the provider's record holds no path that ends in `.pmc`. `perl -V` lists `PERL_DISABLE_PMC`. The memo's four-module layout under `-I/work` costs fewer than the 17 `stat` calls it costs today, and the test pins the new count.
4. jq, under `jq` and `jaq`: a file that imports and includes with `{search: "./"}` prints `41`; a file in a sub-folder that imports beside itself and from `"../"` prints `60` and `40`; a filter on the command line resolves the key from `cwd`; `-L /work` with a bare name prints `40`; `"./helper"` with no key and no `-L` fails with `file not found`.
5. Criteria 1, 2 and 4 pass on a read-only mount, a writable mount and a grant, and on the writable mount the record holds no write, `mkdir`, `rename` or `remove`.
6. Each row of the new table, and each of the three manual examples, is run by a test and prints what the page says.
7. No guest's patch list grows, the Perl guest's own suite passes on the rebuilt bytes, `manifests/artifacts.toml` holds its new digests, and `uv run pytest tests/lint` passes. No test asserts on elapsed time.

## Landing notes

Not landed.
