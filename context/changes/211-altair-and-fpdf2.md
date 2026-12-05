# 211: altair and fpdf2

## Changelog

### New

- **Interactive charts with altair.** altair 6.3.0 is in the zip: a chart's Vega-Lite JSON and an HTML page that loads Vega from its CDN when a browser opens it, with native altair's output. PNG, SVG and PDF need vl-convert-python, which is not carried, and raise naming it. [Packages](https://claygendron.github.io/wasi-python/reference/packages/)
- **PDFs with fpdf2.** fpdf2 2.9.0 is in the zip, with its source beside its bytecode under LGPL-3.0: text, tables, images, SVG and simple HTML, written in memory. Text shaping and AES encryption need packages the set does not carry, and raise naming them. [Write PDFs with fpdf2](https://claygendron.github.io/wasi-python/how-to/excel-pdf-xml/#write-pdfs-with-fpdf2)

### Upgrading

- **Your own altair or fpdf2 now comes second.** A program that brought altair or fpdf2 through `import_path=` now imports the runtime's copy, unless it moves its folder ahead of the zip on `sys.path` before the first import. [Adding a package of your own](https://claygendron.github.io/wasi-python/reference/packages/#adding-a-package-of-your-own)

### For contributors

- **fpdf2 carries one patch.** `recipes/patches/fpdf2-2.9.0/0001-import-the-https-handler-only-where-python-has-ssl.patch` defines fpdf2's HTTPS handler only where Python has `ssl`, so `import fpdf` works in a guest without it; with `ssl`, nothing changes. It goes once upstream releases the fix. [Pinned releases and patches](https://claygendron.github.io/wasi-python/explanation/pinned-releases-and-patches/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "211"
new = [
  "tests/checks/test_v1_3_default_profile.py::test_vega_charts_job_matches_native",
  "tests/checks/test_v1_3_default_profile.py::test_pdf_documents_job_matches_native",
  "tests/checks/test_v1_3_default_profile.py::test_altair_names_what_the_set_lacks*",
  "tests/checks/test_v1_3_default_profile.py::test_fpdf2_names_what_the_set_lacks*",
  "tests/checks/test_v1_3_default_profile.py::test_fpdf2_can_be_replaced*",
  "tests/checks/test_v1_5_rebuild_from_pins.py::test_fpdf2s_source_in_the_zip_is_its_tree",
  "tests/checks/test_v1_5_rebuild_from_pins.py::test_source_tree_matches_its_tarball[fpdf2]",
]
grows = ["tests/checks/*"]
growth = "altair 6.3.0 and fpdf2 2.9.0 join the zip, 144 members with fpdf2's 37 sources beside their bytecode, about 2.25 MB by a local packing under 3.15.2, so every start reads a longer directory (a plain start 0.3% more fuel on the local set), the MANIFEST and notices grow, and the source-tree checks read one more tree; not measured on a built set here: the pull request's own run records every figure"
units = 1
[claim.judge]
"tests/upstream/packages.toml" = "altair and fpdf2 are later rows: each suite comes from its release tag's archive, which joins the tiers once it is pinned, closed by the reserved 213"
"tests/checks/test_v1_3_default_profile.py" = "the two golden jobs' checks, and three guest checks: what altair and fpdf2 lack raises by name, RC4 works, and a granted fpdf2 replaces the zip's; altair's run with a HOME, as the runner gives every call"
"tests/checks/test_v1_4_prepare.py" = "the everything prelude runs with a HOME, as the runner gives every call: altair reads it while it is imported, and the judge's driver sets none"
"tests/checks/test_v1_5_rebuild_from_pins.py" = "fpdf2's sources in the zip equal its patched tree, byte for byte"
"tests/checks/test_v1_3_data_stack.py" = "DISTRIBUTIONS gains altair and fpdf2, in name order"
"tests/harness/artifacts.py" = "tree_source_errors compares a zip's sources under a folder with a tree's"
"tests/harness/jobs.py" = "the vega_charts and pdf_documents jobs join JOBS"
"tests/harness/paths.py" = "altair and fpdf2 join the packages and the licence components"
"tests/harness/pins.py" = "fpdf2's sdist is a source tree"
"tests/harness/needs.py" = "fpdf2 joins the source components, as a patched tree"
"tests/unit/test_artifact_rules.py" = "the good set's fixture pins and ships altair and fpdf2; a row for the tree source rule"
"tests/jobs/vega_charts.py" = "a golden job: altair's charts as sorted JSON, to_json, to_html and save, a linked selection, a facet, transforms, a from_dict round trip and a validation error"
"tests/jobs/pdf_documents.py" = "a golden job: one core-font document's whole bytes, and every other read back through pypdf, its decoded streams digested"
"tests/jobs/oracle/pyproject.toml" = "the oracle pins altair 6.3.0 and fpdf2 2.9.0 for the golden jobs' expected files"
"context/release-claims/211-altair-and-fpdf2.toml" = "every release group's start reads a longer directory with altair and fpdf2 in the zip"
```
