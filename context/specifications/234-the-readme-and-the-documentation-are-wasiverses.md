# 234: The README and the documentation are wasiverse's

- **Status:** drafted 2026-12-17 from the owner's words of that day, "Please also make sure you are updating the readme and documenation to be WASIVERSE not WASI-PYTHON. That can be its own spec", and their four answers (`../decisions.md`, its section of 2026-12-17 on the README). Not built.
- **Owner:** Clay Gendron
- **Kind:** the front pages (README, security policy), the site, the wordmark, and every wasiverse file's address. It moves paths wasi-python's judge reads, a judge change made as moves only (Decision 2). No `src/`, `unsafe`, guest, artifact set or build recipe; `scripts/` is untouched. Not structural.
- **Depends on:** 229 (built: the packages and their READMEs); 230 (the first examples); 232 (the install scripts, on `spec/229-install`).
- **Research it stands on:** no memo. The reads below were made on 2026-12-17 in `e7696a8` and in `spec/229-install`; the wordmark's record is `../research/2026-10-22-the-readme-banner.md`.

## Decisions

1. **The README presents wasiverse alone, in this order** (aim: 100 to 140 lines; READ today's: 321).
   - The wordmark: a `<picture>` of Decision 4's files, by relative path (`docs/assets/wasiverse-dark.svg` and so on). The root README is no package's description, so relative paths work on every branch before the rename. Turned down: absolute `raw.githubusercontent.com/…/main/` URLs, which answer only after the merge and the rename.
   - The badge row, now: licence, and the language floors Python 3.11+, Node 22+ and Rust 1.97+ (READ: `python/pyproject.toml`, `crates/wasiverse-node/package.json`, `Cargo.toml`), static shields.io badges that answer today. The version badges (PyPI, npm, crates.io) and `wasiverse-release.yml`'s status join at the first release, as `AGENTS.md`'s row asks; before it they read "not found" or show no run (INFERRED). No coverage badge.
   - One sentence on what wasiverse is, then install lines: `pip install wasiverse`, `npm install wasiverse`, `cargo install wasiverse`, and the `install.sh` line from 232 with the crate's version (no `releases/latest`), then a link to the install page.
   - The first program, the same in four worlds: Python, Node, Rust and the command, each block followed by its `text` output `3`, copied from the package READMEs (230 Decision 5; 229 for Python and the command). If 230 is not built, Python and the command alone; 230's builder adds Node and Rust, and Decision 7's equality check holds whichever exist.
   - The programs: one table, a row per catalogue program (name, what it is, version), from `manifests/artifacts.toml`.
   - The sandbox in two or three sentences (nothing reaches the program unless handed in; every call is limited; every download is checked against its pin), linking the security page.
   - Platforms: the contract's rows (229) in one line each, Android among them with no qualifier.
   - Documentation, security policy, licence, and `AGENTS.md` for contributors.
   - Today's README moves unchanged with wasi-python (Decision 2), and none of its examples carries over: the first program is 230's; a scientific-stack example through `wasiverse.run(..., program="python")` belongs on the Python page, in the later specification *The wasiverse guides*. "Agentic Development" is wasi-python's history and stays with it.
2. **wasi-python's front pages move, unchanged, into one unpublished folder, `wasi-python/`.** `git mv` of `README.md`, `SECURITY.md`, `mkdocs.yml`, the 47 non-wasiverse pages and the six images under `docs/assets/` (three wordmark files, three charts), each keeping its path under `docs/`. Only `wasi-python/mkdocs.yml` is edited: its nav loses the Wasiverse section and its header comment says it is not deployed. The root `pyproject.toml` gets `readme = "wasi-python/README.md"`. `CHANGELOG.md` stays at the root, where `release/version.py` and the news checks read it. The owner takes the folder with the break-off. Turned down: `exclude_docs` in one `docs/`, where `index.md` and the README collide and every public-page check needs exceptions. Every reader re-pointed, each a move of the same bytes, not a weakening:

   | reader | today | after |
   |---|---|---|
   | `tests/harness/paths.py` `README`, and a new `WASI_PYTHON_DOCS` | `README.md` | `wasi-python/README.md`, `wasi-python/docs` |
   | `tests/harness/coverage.py` `README` | root | folder |
   | `tests/harness/scan.py`: `patch_errors`' carried count; `public_pages` | root README; root files and `docs/` | the folder's README; widened to the folder's README, security policy and pages too |
   | `tests/harness/api.py` and `cli_doc.py` `PAGE` (generated pages, also run by `docs.yml`) | `docs/reference/` | `wasi-python/docs/reference/` |
   | `tests/checks/test_rules.py`: `LIMITATIONS`; news links; embedder scan | `docs/` | folder; the embedder scan also reads the folder |
   | `tests/checks/test_v1_3_data_stack.py`: two checks read `limitations.md` | `docs/` | through `paths` |
   | `tests/checks/test_v1_4_public_api.py`: README's spans, the API page | root | through `paths` |
   | `tests/lint/test_writing_conventions.py`: badge, site links, `site_url`, unanswered items, one-line paragraphs | root, `docs/`, root `mkdocs.yml` | the folder's; the last two widened to both READMEs and both page trees |
   | `release/version.py` `PACKAGES` page (written at each wasi-python release) | `docs/reference/packages.md` | folder |
   | `release/ci_plan.py` `docs` class; `release/ci_classifier.py` `DOCS_TOP_DIRS` | `docs/`, root files | add `wasi-python/` to both |

   Each changes the judge's hash; the pull request's review reads the judge-hash line and checks each row is a path, never a rule. `tests/unit/test_scan.py` and `test_ci_plan.py` gain a case for the folder.
3. **The site is wasiverse's.** `mkdocs.yml`: `site_name: wasiverse`, a one-sentence description, `site_url: https://claygendron.github.io/wasiverse/`, `repo_url: https://github.com/ClayGendron/wasiverse`, `repo_name: ClayGendron/wasiverse`. The seven pages move up from `docs/wasiverse/`, names kept. A flat nav: Home (`index.md`, a new page: the README's sentence, install line, first program and links), Install, The command (`cli.md`), Python, Node and Bun, Rust (`rust.md`, once 230 is built), Programs (`guests.md`), Security model, Tool protocol. Pages that hold knowledge wasiverse needs:

   | wasi-python page | now | why |
   |---|---|---|
   | `reference/tool-protocol.md` | rewritten as `docs/tool-protocol.md` | `python/wasiverse/tools.py` and `_tool_schema.py` link to it; a package must not ship a dead link. Names change (`wasiverse.tools`, the Python program); every claim checked against the code |
   | `explanation/security-model.md` | later | it speaks of the Python runner's roots and snapshots; `security.md` covers the core |
   | `explanation/fuel.md` | later | wasiverse always meters and always reports `fuel_used`; the page says otherwise |
   | `explanation/sessions.md`, `reference/guest-filesystem.md` | later | sessions and the Python guest's layout differ in wasiverse and are Python-only (230 Decision 7) |
   | `reference/packages.md`, `reference/limitations.md` | later | wasi-python's release and judge write and read them; the Programs page names the Python program's packages in one line |
   | `explanation/how-it-works.md`, `reference/glossary.md` | later | they describe wasi-python's artifact set |
   | everything else | stays with wasi-python | |

   "Later" is the specification *The wasiverse guides*, written on the owner's request. `docs.yml` keeps its pull-request build, adds a strict build of `wasi-python/mkdocs.yml` into `build/` (built, never uploaded), and deploys from `wasiverse-v*` tags and by hand, no longer from `v*`: a wasi-python tag must not publish wasiverse's site.
4. **The wordmark: IBM Plex Sans Bold, the same lettering.** The banner memo names the typeface and keeps `make_banner.py` (READ). The builder fetches the font once from IBM's release, records its URL, SHA-256 and OFL 1.1 licence in an addendum to the memo, and runs the memo's line with "WASIVERSE" (size 160, tracking 20); failing that, the owner runs it on their machine, where the font is. Files: `docs/assets/wasiverse.svg` and `-light.svg` fill `#1f2328`, `-dark.svg` fills `#f0f6fc`, as today's (READ). No font file is committed.
5. **The addresses.** `https://github.com/ClayGendron/wasiverse` and `https://claygendron.github.io/wasiverse/` replace today's in every wasiverse file. One place where the language allows: the workspace `Cargo.toml` (binstall's `{ repo }` follows, READ), `platform.cjs`'s `SITE`, `package_manifests.py`'s constants, one variable per install script, `base_url` in both `artifacts.toml`. JSON, `pyproject.toml` and docstrings hold literals the check reads. Counted (EXECUTED, `git grep`, outside `context/`):

   | group | files | lines | what happens |
   |---|---|---|---|
   | wasiverse's, in `e7696a8` | 39 | 88 | move (crates, npm packages, `python/`, both `artifacts.toml`, the install page, `mkdocs.yml`) |
   | wasiverse's, added on `spec/229-install` | 11 | 38 | move (install scripts, manifests and their tests) |
   | wasi-python's pages | 13 | 44 | move into the folder unchanged |
   | wasi-python's own | 22 | 207 | stay (Decision 7's allowed list) |
   | `tests_wasiverse/test_ci_python_set.py` | 1 | 2 | stays: it refuses a published wasi-python set; it gains the new address of the same releases |
   | `context/` | 82 | 186 | stay: history |

   `scripts/00_download.sh` names two test sources on the release `test-sources-2026-10-28`; editing `scripts/` changes the build recipe, so it stays. GitHub redirects the old address to the renamed repository until a new repository takes the old name (INFERRED), so at the break-off the owner keeps those two assets reachable. Specifications 229 to 233 keep their text as history; 231's and 233's builders write the new address, which the check holds. The builder edits 233's owner list: a step 0, "rename the repository to `ClayGendron/wasiverse`", and `wasiverse` in steps 2, 3, 5 and 10; the tap keeps its name.

   Before the rename the new links do not answer (INFERRED), and no CI job fetches them: tests serve downloads on loopback, `wasiverse-release.yml` names `${{ github.repository }}`, `wasiverse-ci.yml` fetches only Bun (READ). At the rename the owner adds a `wasiverse-v*` tag rule to the `github-pages` environment if it has tag rules. GitHub Pages does not redirect, so wasi-python's published site links stop until its own repository serves them; wasi-python's PyPI trusted publisher names repository `wasi-python` (both INFERRED). npm provenance wants `repository.url` to match the publishing repository (INFERRED), so the move precedes the first release.
6. **Security policy.** GitHub shows `SECURITY.md` to every reporter, so a short wasiverse one replaces it: reporting through the Security tab, the newest release supported, the scope (sandbox, limits, download checks, supply chain). Advisories wait for *The wasiverse guides*.
7. **Checks**, in `tests_wasiverse/test_front_pages.py`, so `wasiverse-ci.yml` runs them:
   - no public page names wasi-python: `README.md`, `SECURITY.md`, every file under `docs/`, `mkdocs.yml`, the package READMEs, refusing `wasi[-_]python` in any case;
   - the README's headings in Decision 1's order, at most 150 lines, each example byte-equal to its package README's first example, and its programs table equal to the catalogue's names and versions;
   - the wordmark: three files, `<title>` and `aria-label` "WASIVERSE", the three fills, no `<text>`, `@font-face`, `@import` or `href`;
   - the addresses: no tracked file outside the allowed list names the old repository or site (`ClayGendron/wasi-python(?![\w-])`, `claygendron.github.io/wasi-python(?![\w-])`, any case); allowed are `wasi-python/`, `src/`, `tests/`, `context/`, `CHANGELOG.md`, the root `pyproject.toml`, `release.yml`, `release/version.py`, `release/pypi_readback.py`, `scripts/00_download.sh`, `test_ci_python_set.py` and this check; every metadata field equals the constants; every link to the new site names a page under `docs/`.
8. **No review before the build.** §5.6 asks one for a guest's imports or exports, the artifact set or the build recipe, and `AGENTS.md` for a structural change; this is neither (READ). The judge moves are reviewed in the pull request.

## Intent

A reader who opens the repository, the site or a package's page meets wasiverse, at its own address. wasi-python keeps its files and judge, set aside, until the owner breaks it off.

## Design

```
README.md, SECURITY.md, mkdocs.yml, docs/   wasiverse's
docs/assets/wasiverse{,-light,-dark}.svg    the wordmark
wasi-python/{README.md,SECURITY.md,mkdocs.yml,docs/}   wasi-python's, unpublished
tests_wasiverse/test_front_pages.py         Decision 7
```

## Scope

In: Decisions 1 to 8. Out: the guides (*The wasiverse guides*); the break-off, the rename and every grant (the owner's); `CHANGELOG.md`'s place; the version and status badges (the first release).

## Build order

After 229, 230 and 232 land in `wasiverse-build`; one builder. 1: the checks, seen failing. 2: the wasi-python move and the judge's re-pointing, in one commit. 3: the site's moves, `mkdocs.yml`, `docs.yml`, the tool-protocol page. 4: the addresses. 5: the wordmark. 6: README, home page, `SECURITY.md`.

## Acceptance criteria

1. Each part of Decision 7 is seen failing on `e7696a8`: the name check on today's README, the README checks on its headings, the wordmark check on the missing files, the address check listing at least the 39 files.
2. `git diff -M100% --name-status` shows every moved wasi-python file as `R100`, `wasi-python/mkdocs.yml` excepted; `uv build --sdist` puts `wasi-python/README.md` in the sdist's `PKG-INFO`.
3. After the `git mv` and before the re-pointing, `uv run pytest tests/lint tests/checks/test_rules.py tests/checks/test_v1_4_public_api.py` fails naming the old paths; after it these, `tests/unit/test_scan.py`, `test_ci_plan.py`, `test_coverage.py` and the two `limitations.md` checks pass (guest checks with `WASI_PYTHON_ARTIFACTS` set, else skipping by name).
4. `UV_PROJECT_ENVIRONMENT=build/docs-venv uv run --group docs mkdocs build --strict` passes; the built site has no `wasiverse/` folder and no wasi-python page; the same with `-f wasi-python/mkdocs.yml`; `docs.yml`'s deploy condition names `refs/tags/wasiverse-v`.
5. The root README's examples equal the package READMEs' first examples, whose own checks (229, 230) print `3` with built jq, else skip naming jq.
6. `cargo test --workspace`, the Node and Bun tests, `uv run --no-sync pytest tests_wasiverse -q` and the lint tier pass.

## The owner's choices

1. **`CHANGELOG.md`, wasi-python's history, at the repository's root until the break-off.** (a) Leave it (recommended: `release/version.py`, the news checks and the release notes read it there, and the break-off takes it); (b) move it into `wasi-python/` now, re-pointing those readers too.

## Landing notes

Not landed.
