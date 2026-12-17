# 234: The README and the documentation are wasiverse's

- **Status:** drafted 2026-12-17 from the owner's words of that day, "Please also make sure you are updating the readme and documenation to be WASIVERSE not WASI-PYTHON. That can be its own spec", and their four answers (`../decisions.md`, its section of 2026-12-17 on the README). Reviewed before the build at the request of the coordinating session, which owns this code for the owner (`../reviews/234-the-readme-and-the-documentation-are-wasiverses-spec-2026-12-17.md`) and revised to it and to the coordinating session's rulings (layout B; the badge row; `CHANGELOG.md` stays). Its second round reads "Lands"; its five Lows (16 to 20, all in this text) are answered here: Decision 3's `docs.yml` lines, Decision 4's proof, Decision 5's edit of 233, and the owner's choice below. Not built.
- **Owner:** Clay Gendron
- **Kind:** the front pages (README, security policy), the site, the wordmark, and every wasiverse file's address. It re-points six code files that wasi-python's judge runs, each a path (Decision 2); no data file of the judge and no rule changes. No `src/`, `unsafe`, guest, artifact set or build recipe; `scripts/` is untouched. Not structural.
- **Depends on:** 229 (built: the packages and their READMEs); 230 (the first examples); 232 (the install scripts, on `spec/229-install`).
- **Research it stands on:** no memo. The reads below were made on 2026-12-17 in `e7696a8` and in `spec/229-install`; the review measured both layouts (EXECUTED there); the wordmark's record is `../research/2026-10-22-the-readme-banner.md`.

## Decisions

1. **The README presents wasiverse alone, in this order** (aim: 100 to 140 lines; READ today's: 321).
   - The wordmark: a `<picture>` of Decision 4's files by relative path (`docs/wasiverse/assets/wasiverse-dark.svg` and so on). The root README is no package's description, so relative paths work before the new address exists; absolute `…/main/` URLs, turned down, answer only after the merge.
   - The badge row before the first release: the licence and the Python versions, both static shields.io badges that answer today, as `AGENTS.md`'s row allows. The version badges (PyPI, npm, crates.io) and `wasiverse-release.yml`'s status join at the first release. No coverage badge; `AGENTS.md` does not change.
   - One sentence on what wasiverse is, then the install section: `pip install wasiverse`, `npm install wasiverse`, `cargo install wasiverse`, and the `install.sh` line from 232 with the crate's version (no `releases/latest`). Node 22 or later and Rust 1.97 or later are said there in words (READ), then a link to the install page.
   - The first program, the same in four worlds: Python, Node, Rust and the command, each block followed by its `text` output `3`, copied from the package READMEs (230 Decision 5; 229 for Python and the command). If 230 is not built, Python and the command alone; 230's builder adds the other two, and Decision 7's equality check holds whichever exist.
   - The programs: one table, a row per catalogue program (name, what it is, version), from `manifests/artifacts.toml`.
   - The sandbox in two or three sentences, linking the security page.
   - Platforms: the contract's rows (229), one line each, Android among them with no qualifier.
   - Links to the documentation, the security policy and the licence. No link to `AGENTS.md`: it describes wasi-python until the break-off.
   - Today's README moves unchanged with wasi-python (Decision 2); none of its examples carries over (a scientific-stack example through `wasiverse.run(..., program="python")` belongs on the Python page, in the later specification *The wasiverse guides*).
2. **What a reader meets moves; wasi-python's files stay where its judge reads them (layout B).** The owner's ruling is about what a reader meets: the README, the site, the package pages and the security policy. The 47 wasi-python pages and six images left in `docs/` are wasi-python's files, as `src/` and `tests/` are, until the owner breaks it off; then `docs/wasiverse/` moves up with no judge left to re-point. So `wasi-python/` holds three files, by `git mv`: `README.md`, `SECURITY.md`, and a `mkdocs.yml` with `docs_dir: ../docs` and `exclude_docs: wasiverse/`, built strictly from the root and never deployed. The root `pyproject.toml` gets `readme = "wasi-python/README.md"`. `CHANGELOG.md` stays at the root until the break-off, where the news checks and `release/version.py` read it. The readers re-pointed, each a path (READ):

   | file | reads today | after |
   |---|---|---|
   | `tests/harness/paths.py` `README` | `README.md` | `wasi-python/README.md` |
   | `tests/harness/coverage.py` `README` | `README.md` | `wasi-python/README.md` |
   | `tests/harness/scan.py`: `patch_errors`' carried count; `PUBLIC_FILES` | root README; root README and policy | the folder's README; widened to the folder's two files |
   | `tests/lint/test_writing_conventions.py`: `site_url`, the site-link check's policy, one-line paragraphs | root `mkdocs.yml`, root `SECURITY.md`, root `*.md` | the folder's; paragraphs widened to `wasi-python/*.md` |
   | `tests/unit/test_news.py` `test_the_site_is_the_documentations_own_address` | root `mkdocs.yml` | `wasi-python/mkdocs.yml` |
   | `release/ci_plan.py` `DOCS_FILES` | root front pages | adds the folder's three files |

   `release/ci_classifier.py` (wasiverse's, not the judge) adds `wasi-python` to `DOCS_TOP_DIRS`, so a change to the folder runs no full CI (READ: an unknown path marks every track). Each edit changes the judge's hash; criterion 3 proves no pass moves. Turned down: layout A (wasi-python's pages into `wasi-python/docs/`, wasiverse's up into `docs/`), measured by the review at 12 checks failing against 6, about 14 code files against 6, 706 `closes_with` strings in `tests/known_gaps.toml` and 56 `tests/upstream/*.toml` plus the closer rule, and 27 manuals with 54 pinned hashes.
3. **The site is wasiverse's, built from `docs/wasiverse/`.** The root `mkdocs.yml`: `site_name: wasiverse`, a one-sentence description, `docs_dir: docs/wasiverse`, `site_url: https://claygendron.github.io/wasiverse/`, `repo_url: https://github.com/ClayGendron/wasiverse`, `repo_name: ClayGendron/wasiverse`. No page moves, so the 27 manuals that name `docs/wasiverse/guests.md` and their pins stay valid. A flat nav: Home (`index.md`, edited, not replaced), Install, The command, Python, Node and Bun, Rust (`rust.md`, once 230 is built), Programs (`guests.md`), Security model, Tool protocol. Pages now sit at the site's root, so every link written as `…/wasiverse/<page>/` loses `/wasiverse` (Decision 5). Pages that hold knowledge wasiverse needs:

   | wasi-python page | now | why |
   |---|---|---|
   | `reference/tool-protocol.md` | rewritten as `docs/wasiverse/tool-protocol.md` | wasiverse's `tools.py` and `_tool_schema.py` link to it; claims checked against the code |
   | `explanation/security-model.md` | later | about the Python runner's roots and snapshots |
   | `explanation/fuel.md` | later | wasiverse always meters and always reports `fuel_used`; the page says otherwise |
   | `explanation/sessions.md`, `reference/guest-filesystem.md` | later | they differ in wasiverse and are Python-only (230 Decision 7) |
   | `reference/packages.md`, `reference/limitations.md` | later | wasi-python's release and judge use them; the Programs page names the packages in one line |
   | `explanation/how-it-works.md`, `reference/glossary.md` | later | they describe wasi-python's artifact set |

   "Later" is *The wasiverse guides*, written on the owner's request. `python.txt` names wasi-python's own pages and is a pinned artifact, so it is left for that specification too. The `WASI_PYTHON_*` variables and the snapshot's `wasi_python` field that wasiverse still reads stay undocumented on these pages; renaming them is a later specification. `docs.yml` triggers on pull requests, `wasiverse-v*` tags and by hand, builds both sites strictly (wasi-python's never uploaded) and keeps the generated-page checks. Its deploy job runs only when `github.repository == 'ClayGendron/wasiverse'`, so nothing deploys under the present name, and a hand run before then deploys nothing (the build job still uploads its artifact, which nothing serves). `main`'s own `docs.yml` keeps serving wasi-python's `v*` tags until this branch is merged, since a tag runs the workflow file of its own commit (INFERRED). That file has no guard: on the rename route, a wasi-python `v*` tag pushed from `main` after the rename and before the merge would publish wasi-python's site at the new address, so the owner pushes no such tag in between.
4. **The wordmark: IBM Plex Sans Bold, the same lettering, proven so.** The banner memo names the typeface and keeps `make_banner.py` (READ). It runs as `uv run --no-project --with fonttools==<v> --with uharfbuzz==<v> python -I make_banner.py …`, the newest of each read once from the lock or the index and written in an addendum to the memo. The font comes from a source whose bytes are verified: first the distribution's signed package (`apt-get download fonts-ibm-plex`, unpacked with `dpkg-deb -x` under `build/`, nothing installed into the system); second IBM's release archive at an exact tag, its URL and SHA-256 recorded in the addendum, `downloads/SHA256SUMS` style, before use. Proof of sameness: the builder first remakes "WASI-PYTHON" (size 160, tracking 20) and its path data equals today's file's, command for command, with every number within 0.01 px (the tools' versions change the last digits, the font changes the shapes); only then makes "WASIVERSE". If no source remakes today's file, the builder stops and the owner runs the line on their machine. Files: `docs/wasiverse/assets/wasiverse.svg` and `-light.svg` fill `#1f2328`, `-dark.svg` `#f0f6fc` (READ: today's); the same paths, one `fill` rule, no `@media`, as the memo's fix of 2026-11-05. No font is committed.
5. **The addresses.** Every wasiverse file names the repository `https://github.com/ClayGendron/wasiverse` and the site `https://claygendron.github.io/wasiverse/`: the repository `ClayGendron/wasiverse`, by rename or as a new repository, the owner's choice and act. One place where the language allows: the workspace `Cargo.toml` (`repository`, `homepage`; binstall's `{ repo }` follows, READ), `platform.cjs`'s `SITE` (and `INSTALL_PAGE`, which becomes `${SITE}/install/`), `package_manifests.py`'s `REPOSITORY` and `HOMEPAGE`, one variable per install script, `base_url` in both `artifacts.toml`. Site links lose `/wasiverse`: `platform.cjs` and its test, the package READMEs, `python/pyproject.toml`, each `package.json`'s `homepage`, `Cargo.toml`'s `homepage`. Counted (EXECUTED, `git grep`, outside `context/`):

   | group | files | lines | what happens |
   |---|---|---|---|
   | wasiverse's, in `e7696a8` | 39 | 88 | move (crates, npm packages, `python/`, both `artifacts.toml`, the install page, `mkdocs.yml`) |
   | wasiverse's, added on `spec/229-install` | 11 | 38 | move (install scripts, manifests and their tests) |
   | wasi-python's README and policy | 2 | 23 | into `wasi-python/`, unchanged |
   | wasi-python's pages | 11 | 21 | stay in `docs/`, unchanged |
   | wasi-python's own | 22 | 207 | stay (Decision 7's allowed list) |
   | `tests_wasiverse/test_ci_python_set.py` | 1 | 2 | stays (it refuses a published wasi-python set); gains the new address too |
   | `context/` | 82 | 186 | stay: history |

   `scripts/00_download.sh` names two test sources on the release `test-sources-2026-10-28`; editing `scripts/` changes the build recipe, so it stays. Specifications 229 to 232 keep their text as history; 232's built scripts and manifests move with the other files. 231's and 233's builders, after this lands, write the new address, which the check holds. 233 is not built when this is, so 234's builder edits its text on this branch: 233's owner list gains a step 0 worded as above, and `wasiverse` in steps 2, 3, 5 and 10 and in Decision 4's federated-credential subject (`repo:ClayGendron/wasiverse:environment:signing`); the tap keeps its name. No CI job fetches the new address before it exists: tests serve downloads on loopback, `wasiverse-release.yml` names `${{ github.repository }}`, `wasiverse-ci.yml` fetches only Bun (READ).
6. **Security policy.** GitHub shows `SECURITY.md` to every reporter, so a short wasiverse one replaces it: reporting, the newest release supported, the scope. Advisories wait for *The wasiverse guides*.
7. **Checks**, in `tests_wasiverse/test_front_pages.py`, run by `lint-and-hygiene`, the job of `wasiverse-ci.yml` that has no condition, beside its `tests/lint` line. It imports only the standard library and `pytest`, never `wasiverse`, so it needs no built wheel.
   - No public page names wasi-python: `README.md`, `SECURITY.md`, every file under `docs/wasiverse/`, the root `mkdocs.yml`, the package READMEs; `wasi[-_]python` refused in any case.
   - The README: its headings in Decision 1's order, at most 150 lines, each example byte-equal to its package README's first example, its programs table equal to the catalogue's names and versions, and its install line's version equal to the workspace `Cargo.toml`'s.
   - The wordmark: three files, `<title>` and `aria-label` "WASIVERSE", the three fills, one `fill` rule each, identical paths, no `<text>`, `@media`, `@font-face`, `@import` or `href`.
   - The addresses: no tracked file outside the allowed list names the old repository or site (`ClayGendron/wasi-python(?![\w-])`, `claygendron.github.io/wasi-python(?![\w-])`, any case). Allowed: `wasi-python/`, `docs/` outside `docs/wasiverse/`, `src/`, `tests/`, `context/`, `CHANGELOG.md`, the root `pyproject.toml`, `release.yml`, `release/version.py`, `release/pypi_readback.py`, `scripts/00_download.sh`, `test_ci_python_set.py` and this check.
   - The fields, against constants `REPO` and `SITE`: `Cargo.toml` `repository` = `REPO`, `homepage` = `SITE`; each `package.json` `homepage` = `SITE`, `repository.url` = `REPO.git`, `bugs.url` = `REPO/issues`; `python/pyproject.toml`'s five URLs (`SITE`, `SITE` + `python/`, `SITE` + `install/`, `REPO`, `REPO/issues`); both `base_url` = `REPO/releases/download`; `platform.cjs`'s `SITE` and built `INSTALL_PAGE`; `package_manifests.py`'s two constants.
   - Every site link in a wasiverse file, `INSTALL_PAGE` included, names a page under `docs/wasiverse/`; a unit case plants a dead link in a made-up tree and sees it refused.
8. **Reviewed before the build, at the coordinating session's request** (the review cited in Status), since it moves what wasi-python's judge reads on a branch where `release.yml` does not run. Not structural by `AGENTS.md`, and no guest, artifact set or build recipe changes (READ).

## Intent

A reader who opens the repository, the site or a package's page meets wasiverse, at its own address. wasi-python keeps its pages and judge, set aside, until the owner breaks it off.

## Design

```
README.md, SECURITY.md, mkdocs.yml (docs_dir: docs/wasiverse)   wasiverse's
docs/wasiverse/assets/wasiverse{,-light,-dark}.svg               the wordmark
wasi-python/{README.md,SECURITY.md,mkdocs.yml}                   wasi-python's, never deployed
docs/ outside docs/wasiverse/                                    wasi-python's pages, unmoved
tests_wasiverse/test_front_pages.py                              Decision 7
```

## Scope

In: Decisions 1 to 8. Out: *The wasiverse guides*; the new repository, the break-off and every grant (the owner's); the version and status badges (the first release).

## Build order

After 230 and 232 land in `wasiverse-build`, and before 231 and 233, whose builders then write the new addresses and paths. One builder. 1: the checks, seen failing. 2: the fast tier recorded, then the `git mv` and the six re-pointings, in one commit. 3: the site, `docs.yml`, the tool-protocol page. 4: the addresses. 5: the wordmark. 6: README, Home, `SECURITY.md`. 7: 233's text.

## Acceptance criteria

1. Each part of Decision 7 is seen failing on `e7696a8`: the name check on today's README, which names wasi-python; the README checks on its headings; the wordmark check on the missing files; the address check listing at least 41 files (the 39 and the root README and policy); the fields check on `Cargo.toml`'s `repository`; the link check on its planted dead link.
2. `git diff -M100% --name-status` shows `wasi-python/README.md` and `wasi-python/SECURITY.md` as `R100`; `uv build --sdist` puts that README in `PKG-INFO`.
3. `uv run --no-sync pytest -m "not slow"` here before the move and after the re-pointing: the same counts, no lost pass (`WASI_PYTHON_ARTIFACTS` set if a set exists). Between them the six readers' checks fail naming the old paths: `test_the_site_is_the_documentations_own_address`, the Codecov badge, the carried-patch count, the public API's README read among them. Both judge-hash lines go in the landing notes.
4. `UV_PROJECT_ENVIRONMENT=build/docs-venv uv run --group docs mkdocs build --strict` passes from the root, with no wasi-python page in the site; so does `-f wasi-python/mkdocs.yml`. `docs.yml` triggers on `wasiverse-v*`, not `v*`, and its deploy job carries the repository guard.
5. The root README's examples equal the package READMEs' first examples, whose own checks (229, 230) print `3` with built jq, else skip naming jq.
6. `cargo test --workspace`, the Node and Bun tests, `uv run --no-sync pytest tests_wasiverse -q` and the lint tier pass.

## The owner's choices

1. **How `ClayGendron/wasiverse` comes to be, and what that does to wasi-python's published proofs** (put to the owner by the coordinating session with AskUserQuestion; the addresses above are the same either way). READ on 2026-12-17: PyPI's page for wasi-python 0.1.8 links "Repository" to `github.com/ClayGendron/wasi-python`, names it as the "Publishing repository" under Provenance with `release.yml`, and links the site's "Verify a download" page; GitHub's page on renaming says everything but a project site's address redirects to the new name, and that a new repository given the old name ends those redirects; PyPI's page on trusted publishers says the repository name must match on both sides; this project's own verify page says an attestation names the repository it was signed in. So by rename, wasi-python's site stops at once; and when the break-off makes a new `ClayGendron/wasi-python`, PyPI's two links and the verify line lead to a repository that holds none of the releases 0.1.1 to 0.1.8, their assets or their attestations, and the two test sources' addresses end (the last sentence INFERRED from those pages). The other route, a new repository for wasiverse, moves nothing of wasi-python's.

## Landing notes

Not landed.
