# 212: segno, python-barcode, icalendar and holidays (python-barcode)

## Changelog

### New

- **Barcodes with python-barcode.** python-barcode 0.16.1 is in the zip: EAN, UPC, ISBN, ISSN, Code 39, Code 128, GS1-128, ITF, Codabar and PZN, as SVG with their digits. A PNG comes from that SVG through CairoSVG, or from `ImageWriter` without its text, since Pillow's FreeType module is not in the set. [QR codes and barcodes](https://claygendron.github.io/wasi-python/how-to/qr-codes-and-barcodes/)

### Upgrading

- **Your own python-barcode is no longer reached.** The runtime now carries `barcode`, and its own modules come first, so one shipped through `import_path=` is not imported. Remove yours, or name your module apart. [The import path](https://claygendron.github.io/wasi-python/reference/guest-filesystem/#the-import-path)

### For contributors

- **python-barcode's own tests run in the sandbox.** Its whole suite runs in the guest from its sdist as a smoke group in every merge's run, with four reasoned classes. [Adding a package](https://claygendron.github.io/wasi-python/contributing/adding-a-package/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "212"
new = [
  "tests/checks/test_v1_3_default_profile.py::test_barcodes_job_matches_native",
  "tests/checks/test_v1_3_default_profile.py::test_barcode_names_what_the_set_lacks*",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[python-barcode-smoke]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[python-barcode-smoke-read-only-source]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[python-barcode-smoke-read-only-source-error]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[python-barcode-smoke-pillow-no-freetype]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[python-barcode-smoke-no-dev-null]",
]
grows = ["tests/checks/*"]
growth = "python-barcode 0.16.1 joins the zip without its docs folder and its font, 22 members (about 53 kB deflated by the specification's scratch packing), so every start reads a longer directory and the MANIFEST and notices grow; not measured on a built set here: the pull request's own run records every figure"
[claim.judge]
"tests/upstream/python-barcode.toml" = "python-barcode's own suite from its sdist, whole, as its smoke group, with no wheel tie (the wheel's barcode/version.py names no commit, the sdist's names the tag's), and four classes: read-only-source (19), read-only-source-error (1), pillow-no-freetype (2) and no-dev-null (1); its measured fuel 11.19 G, the pull request's first run's (run 47405860286, linux; 17.89 G before, in a plain-binary session on a set built with the package), its cap the rule's, 17 G"
"tests/upstream/expected/python-barcode-smoke/read-only-source.txt" = "the nineteen tests that write a barcode into tests/test_outputs/ in the read-only test source, found in a plain-binary session of the suite"
"tests/upstream/expected/python-barcode-smoke/read-only-source-error.txt" = "test_manually.py's last case, whose module fixture writes index.html at teardown"
"tests/upstream/expected/python-barcode-smoke/pillow-no-freetype.txt" = "the two ImageWriter tests that draw text, which needs Pillow's FreeType module"
"tests/upstream/expected/python-barcode-smoke/no-dev-null.txt" = "test_ean_checksum_supplied_placeholder, which writes to /dev/null"
"tests/known_gaps.toml" = "python-barcode-smoke's four classes, each computed with scan.digest from its list file: read-only-source 19 finding(s), digest b492da56c6c8; read-only-source-error 1, 472e161c0627; pillow-no-freetype 2, 09a16e6da9d8; no-dev-null 1, 96937868e229"
"tests/upstream/packages.toml" = "python-barcode names its suite"
"tests/release_shards.toml" = "python-barcode's smoke group joins upstream-pure-smoke-c, beside segno's and qrcode-artistic's"
"tests/harness/packages.py" = "SMOKE_TOTAL_BOUND rises with python-barcode's smoke group by 191's rule; with the four families' smoke groups measured in run 47405860286 the head's test-source smoke groups sum to 1,562.9 G, python-barcode's 11.2 G of it, so the bound is 1.58 T"
"tests/harness/upstream.py" = "python-barcode joins PURE_SUITES"
"tests/harness/pins.py" = "python-barcode's sdist is a test source"
"tests/lint/budget.toml" = "python-barcode's cap, twice its smoke group's fuel measured in run 47405860286; qrcode-artistic's line moves into name order"
"tests/checks/test_v1_3_data_stack.py" = "DISTRIBUTIONS gains python-barcode, in name order"
"tests/harness/jobs.py" = "the barcodes job joins JOBS"
"context/release-claims/212-barcode.toml" = "every release group's start reads a longer directory with python-barcode in the zip"
```
