# The README banner

- **Status:** research, 2026-10-22. A record of how `docs/assets/wasi-python*.svg` were made, so they can be remade.
- **Owner:** Clay Gendron
- **Researcher:** an agent (Claude Fable 5.1), at the owner's request for a large central "WASI-PYTHON" in IBM Plex Sans at the top of the README.

## Labels

A claim carries READ (seen in a file or source), EXECUTED (run and observed) or INFERRED (reasoned, not run).

## What was made

Three SVG files under `docs/assets/`, each the text "WASI-PYTHON" in IBM Plex Sans Bold with every glyph converted to an outline path, so nothing loads a font when the page is viewed:

| file | fill |
|---|---|
| `wasi-python.svg` | dark text, the fallback (until 2026-11-05 it followed the viewer's colour scheme through a media query; see below) |
| `wasi-python-light.svg` | dark text for a light page |
| `wasi-python-dark.svg` | light text for a dark page |

The README shows them through a `<picture>` element with one `<source>` per scheme and the first file as the `<img>` fallback. GitHub maps `prefers-color-scheme` sources to its own theme; PyPI's renderer keeps only the `<img>`, whose media query then follows the browser. Every URL is absolute, since the README is also the wheel's description.

## How

`make_banner.py` beside this memo shapes the text with HarfBuzz (kerning on), draws each glyph through fontTools' SVG path pen, flips and scales the outlines to pixels, and writes one `<g>` of paths. It was run as

```
uv run --no-project --with fonttools --with uharfbuzz python -I make_banner.py \
  ~/Library/Fonts/IBMPlexSans-Bold.ttf "WASI-PYTHON" wasi-python.svg 160 20
```

(size 160 px, 20 font units of tracking). The light and dark variants were made from it by editing the one `fill` rule and dropping the media query.

The font files came from the owner's machine (`~/Library/Fonts`). IBM Plex is published under the SIL Open Font License 1.1 (READ: the licence text shipped with the font), which licenses the font software; an outline drawn from it into an image carries no font and is not covered by the Reserved Font Name clause. No font file is in the repository.

## The fallback is dark text (2026-11-05)

The owner asked for the fallback to be dark text, for a white page, when the scheme cannot be read. An SVG shown through `<img>` reads `prefers-color-scheme` from the browser or the system, never from the page behind it, so on PyPI's white page with the system in dark mode the media query drew near-white text on white (EXECUTED: headless Chromium, dark scheme, the image on `#fff`, the opaque pixels' mean red 240). The media query is gone from `wasi-python.svg`, which now fills `#1f2328` alone, as `wasi-python-light.svg` does (EXECUTED: the same render gives a mean red of 31). GitHub still picks `wasi-python-dark.svg` for its dark theme through the `<picture>` source. The README's URLs name `main`, so the change reaches PyPI's pages when `main` next moves, at 0.1.5.

## Checked

EXECUTED: rendered in headless Chrome on a white and a dark background and in Quick Look: the glyph shapes, kerning and the hyphen's weight are IBM Plex Sans Bold's. EXECUTED: the judge's README checks pass with the new README (`tests/checks/test_rules.py`, `tests/checks/test_v1_4_public_api.py`, the default-integer and `-V` checks), and `mkdocs build --strict` copies the assets into the site.

## Addendum: the WASIVERSE wordmark (2026-12-17)

Made for specification 234 (`../specifications/234-the-readme-and-the-documentation-are-wasiverses.md`, Decision 4) by its builder, an agent (Claude Opus 5.5).

### The font's source

Ubuntu 24.04 has no `fonts-ibm-plex` package (EXECUTED: absent from noble, noble-updates and noble-backports universe), and the session could not reach GitHub's release archives. On the code owner's ruling the font came from npm's registry, IBM's own package:

| | |
|---|---|
| package | `@ibm/plex-sans` 1.1.0 (published 2024-11-11) |
| tarball | `https://registry.npmjs.org/@ibm/plex-sans/-/plex-sans-1.1.0.tgz` |
| registry integrity | `sha512-WPgvO6Yfj2w5YbhyAr1tv95RUz4LRJlqN+CmYvBglabXteufP1D1E9BABMde+ZIKdRbFJDoKF5eQzfhpnbgZcQ==`, equal to the SHA-512 computed here (EXECUTED) |
| tarball SHA-256 | `c3818979c2a2c82927ea3e7c485e389a18de0b7462887dd4f7acc9a525568962` (EXECUTED) |
| member | `package/fonts/complete/woff/IBMPlexSans-Bold.woff`, SHA-256 `5c8bcd6be12df67acd529819b92f36febeff4df059a9603c4ecd578f01cf4062` |
| unpacked | from WOFF to TrueType with fontTools alone (`TTFont`, `flavor = None`, `save`): `IBMPlexSans-Bold.ttf`, SHA-256 `5a0be689a99f511661ce8720dd8b51c0ef02f0c2b85d7d509ede06fab167c328` |
| tools | fonttools 4.69.1 and uharfbuzz 0.57.0, the newest on PyPI that day, read once from its index |

The package ships web fonts only, no `.ttf` or `.otf`. A WOFF file is the font's own tables, each compressed, in another wrapper. The registry's hash shows only that these are the bytes npm serves. What ties them to the lettering already published is the proof below. No font file is in the repository; the downloaded and unpacked files were deleted after use.

### The proof of sameness

Run from the folder holding the unpacked font:

```
uv run --no-project --with fonttools==4.69.1 --with uharfbuzz==0.57.0 python -I -c \
  "from fontTools.ttLib import TTFont; f = TTFont('package/fonts/complete/woff/IBMPlexSans-Bold.woff'); f.flavor = None; f.save('IBMPlexSans-Bold.ttf')"
uv run --no-project --with fonttools==4.69.1 --with uharfbuzz==0.57.0 python -I make_banner.py \
  IBMPlexSans-Bold.ttf "WASI-PYTHON" wasi-python-remade.svg 160 20
```

The remade "WASI-PYTHON" was compared with `docs/assets/wasi-python.svg` path by path, command for command: 11 glyph paths, 186 commands, 408 numbers, the same `viewBox` and `translate`. The largest difference is 0 px: every path's data is byte-identical (EXECUTED). The only difference in the file is the media query that `make_banner.py` writes and the 2026-11-05 fix removed.

### The files

```
uv run --no-project --with fonttools==4.69.1 --with uharfbuzz==0.57.0 python -I make_banner.py \
  IBMPlexSans-Bold.ttf "WASIVERSE" wasiverse.svg 160 20
```

It gives 1076 by 224 px, 9 glyphs. As on 2026-11-05, the media query line is dropped: `docs/wasiverse/assets/wasiverse.svg` and `wasiverse-light.svg` fill `#1f2328`, and `wasiverse-dark.svg` fills `#f0f6fc`; the paths are the same in all three. The README shows them through a `<picture>` by relative paths, at width 538, the same scale as the old banner's 640 for 1281 px.
