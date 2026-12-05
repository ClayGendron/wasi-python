# 212: segno, python-barcode, icalendar and holidays (segno with qrcode-artistic)

## Changelog

### New

- **QR codes with segno.** segno 1.6.6 is in the zip: QR and Micro QR codes as SVG, PNG, EPS, PDF and text, and Wi-Fi, vCard, MeCard, geo, e-mail and SEPA payment codes. qrcode-artistic 3.0.2 adds Pillow images and codes over a picture, and a logo pastes over a code made at error correction H. [QR codes and barcodes](https://claygendron.github.io/wasi-python/how-to/qr-codes-and-barcodes/)

### Upgrading

- **Your own segno or qrcode-artistic is no longer reached.** The runtime now carries them, and its own modules come first, so one shipped through `import_path=` is not imported. Remove yours, or name your module apart. [The import path](https://claygendron.github.io/wasi-python/reference/guest-filesystem/#the-import-path)

### For contributors

- **segno's and qrcode-artistic's own tests run in the sandbox.** Each suite runs in the guest from its sdist: a smoke group of each in every merge's run, and segno's two largest test files in the release tier. pypng joins the test-only wheels. [Adding a package](https://claygendron.github.io/wasi-python/contributing/adding-a-package/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "212"
new = [
  "tests/checks/test_v1_3_default_profile.py::test_qr_codes_job_matches_native",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[segno-smoke]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_suite[qrcode-artistic-smoke]",
  "tests/checks/test_v1_3_upstream_suites.py::test_upstream_class[qrcode-artistic-smoke-sdist-lacks-data]",
]
grows = ["tests/checks/*"]
growth = "segno 1.6.6 and qrcode-artistic 3.0.2 join the zip, 15 members (segno's 11, qrcode-artistic's 4, about 125 kB deflated by the specification's scratch packing), so every start reads a longer directory and the MANIFEST and notices grow; not measured on a built set here: the pull request's own run records every figure"
[claim.judge]
"tests/upstream/segno.toml" = "segno's own suite from its sdist: every test file but test_qrcode.py and test_structured_append.py as the smoke group, those two in the release tier, and the two pyzbar decoding files not selected (they skip without pyzbar natively and fail to collect in the guest, on platform.libc_ver()); the smoke group's measured fuel 61.54 G, the pull request's first run's (run 47405860286, linux; 65.97 G before), and the release group's 171.91 G from a plain-binary session on a set built with the package, provisional until a release-shape run, each cap the rule's"
"tests/upstream/qrcode-artistic.toml" = "qrcode-artistic's own suite from its sdist, whole, as its smoke group, with an sdist-lacks-data class for the nine background tests whose pictures the sdist leaves out; its measured fuel 23.89 G, the pull request's first run's (run 47405860286, linux; 30.96 G before, in a plain-binary session), its cap the rule's, 36 G"
"tests/upstream/expected/qrcode-artistic-smoke/sdist-lacks-data.txt" = "the nine to_artistic tests that open tests/artistic/, which the sdist does not carry, found in a plain-binary session of the suite on a set built with the package"
"tests/known_gaps.toml" = "qrcode-artistic-smoke-sdist-lacks-data: 9 finding(s), digest a5e4ea5b33bf, computed with scan.digest from its list file"
"tests/upstream/packages.toml" = "segno and qrcode-artistic name their suites"
"tests/release_shards.toml" = "segno's and qrcode-artistic's smoke groups open upstream-pure-smoke-c, a third Linux shard, since upstream-pure-smoke-b with 209's groups measures 687.3 G, and 687.3 G + 85.4 G (61.5 G + 23.9 G) = 772.7 G would pass the 725 G a shard; segno's release group is upstream-release-072, beside jsonschema's 071, its minutes estimated from its fuel at upstream-release-070's rate"
"tests/harness/packages.py" = "SMOKE_TOTAL_BOUND rises from 1.43 T to 1.58 T by 191's rule: with the four families' smoke groups measured in run 47405860286 (segno's 61.5 G, qrcode-artistic's 23.9 G, python-barcode's 11.2 G, icalendar's 62.2 G, 158.9 G) the head's test-source smoke groups sum to 1,562.9 G (209's 1,404.0 G + 158.9 G), plus 17 G, 1,579.9 G, rounded up to 10 G"
"tests/unit/test_pure_suites.py" = "the smoke total's row moves with the bound: thirteen groups of 120 G are past 1.5 T, twelve are not"
"tests/harness/upstream.py" = "segno and qrcode-artistic join PURE_SUITES"
"tests/harness/pins.py" = "segno's and qrcode-artistic's sdists are test sources"
"tests/upstream/kit-extra.txt" = "pypng, which segno's PNG tests read codes back with"
"tests/lint/budget.toml" = "segno's and qrcode-artistic's caps, each twice its smoke group's fuel measured in run 47405860286"
"tests/checks/test_v1_3_data_stack.py" = "DISTRIBUTIONS gains qrcode-artistic and segno, in name order"
"tests/harness/jobs.py" = "the qr_codes job joins JOBS"
"context/release-claims/212-segno.toml" = "every release group's start reads a longer directory with segno and qrcode-artistic in the zip; segno's release group and its suite check are new release-tier checks"
```
