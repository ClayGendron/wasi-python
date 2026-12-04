- **Project:** holidays (https://github.com/vacanza/holidays)
- **Against:** 0.109 (the pinned sdist, `holidays-0.109.tar.gz`)
- **Status:** drafted
- **Title:** Read the translations through the package's loader when the locale folder is not on disk
- **Files:** holidays/holiday_base.py
- **Why we carry it:** the guest imports holidays from its stdlib zip. `_init_translation` hands `gettext.translation` a `localedir` built from `__file__`, and `gettext.find` keeps a catalogue only if `os.path.exists` finds it, which a path inside a zip never is. So `holidays.DE(years=2026, language="en_US")` raises `FileNotFoundError`, as does every entity that is given a supported language, and with no language and `LANGUAGE` set the names stay in the entity's own language.

The patch is `recipes/patches/holidays-0.109/0001-read-translations-through-the-package-loader.patch`, written by specification 212's build (2026-12-04). The owner sends this, or not; nothing has been posted, and no agent will post anything to holidays.

## What the project asks of a contributor

The sdist carries no contribution guide (read 2026-12-04: its files are `CONTRIBUTORS`, `LICENSE`, `MANIFEST.in`, `Makefile`, `PKG-INFO`, `README.md`, `VERSION`, `pyproject.toml`, `setup.cfg` and the package), and this session's GitHub access does not reach the repository, so its `CONTRIBUTING.md` was not read. Before sending, read it: the branch a pull request targets, the changelog entry it asks for, the tests and the pre-commit hooks it runs, and anything it says about AI tools. Nothing read here says anything about AI tools, so the pull request below says that an AI tool wrote the change, the honest default.

## Related reports

Not searched: this session's GitHub access does not reach the repository. Before sending, search the issues for "zip", "zipimport", "importlib.resources" and "FileNotFoundError translation" and cite any that asks the same.

## The pull request

**Title:** Read the translations through the package's loader when the locale folder is not on disk

`HolidayBase._init_translation` calls `gettext.translation(..., localedir=Path(__file__).with_name("locale"))`. `gettext.find` builds each catalogue's path under `localedir` and keeps it only if `os.path.exists` says it is there. When holidays is imported from a zip (zipapps, frozen and embedded interpreters, WebAssembly runtimes), the path points inside the archive and never exists, so an entity given a supported `language` raises `FileNotFoundError`, and one given none ignores `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`.

The change keeps `gettext.translation` whenever the locale folder is a folder on disk, so an installed holidays behaves exactly as before. Otherwise a new helper, `_package_translation`, does what `gettext.translation` does, reading each catalogue through `importlib.resources.files("holidays")`:

- it tries the languages given, or the environment's, in gettext's order, and stops at `C`;
- each language expands as `gettext.find` expands it (`uk` to `uk_UA.KOI8-U`, `uk_UA`, `uk.KOI8-U`, `uk`), reimplemented on the public `locale.normalize` rather than on gettext's private `_expand_lang`;
- every catalogue found is chained with `add_fallback`, the first being the result;
- each parsed catalogue is cached by its resource path and returned as a `copy.copy`, as `translation` caches and copies, so the parent entity's fallback that `_init_translation` adds never reaches the cache;
- with nothing found it returns `NullTranslations` when `fallback` is true and raises `FileNotFoundError` when it is false, as `translation` does.

**Tested** natively on CPython 3.14.2 (Linux x86_64):

- For every entity holidays translates (its country and financial registries) and every language it supports, and for `"invalid"` and `""`, the catalogues `gettext.find(code, localedir, [language], all=True)` finds on disk are exactly those the helper's expansion names, in the same order: 1,338 pairs, none different. The same run checks that the expansion equals gettext's own for each.
- With holidays imported from a zip and from a folder, `holidays.DE(years=2026, language=...)` names 1 January 2026 alike in `en_US`, `uk` and `th`, and with no language alike under no locale variable, `LANGUAGE=uk`, `LANGUAGE=fr:th` and `LANG=de_DE.UTF-8`.

The project's own suite was not run: its tests are in the repository, not in the sdist, and this session could not fetch the release tag's tree. A test for the suite would import holidays from a zip built from the package, as above, and compare its localized names with the folder's. The change was written with an AI tool (Claude Code, Claude Opus 5.5), and every line was read and run as described here.

## The evidence

EXECUTED on 2026-12-04 in specification 212's build (`context/specifications/212-segno-python-barcode-icalendar-and-holidays.md`, landing notes): the two native runs above. In this project's guest, on a set built with the patched tree, `test_holidays_reads_its_translations_from_the_zip` names New Year's Day as natively in three languages and under `LANGUAGE=uk` on the plain binary, and the `public_holidays` golden job matches native (the snapshot binary is judged on the pull request's own set); on a set built from the unpatched tree the named-language call raises `FileNotFoundError`.
