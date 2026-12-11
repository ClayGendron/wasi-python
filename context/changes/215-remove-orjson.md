# 215: Remove orjson

## Changelog

### Security

- **orjson removed for five unpatched vulnerabilities.** Trail of Bits and OpenAI disclosed CVE-2026-111182, CVE-2026-111186, CVE-2026-111189, CVE-2026-120505 and CVE-2026-120506 in orjson 3.13.0 with no upstream fix, covering JSON key-cache poisoning across calls and serializer heap overflows. orjson is no longer built into the runtime. [Security model](https://claygendron.github.io/wasi-python/explanation/security-model/)

### Upgrading

- **Guest code can no longer `import orjson`.** Replace `orjson` imports with Python's standard library `json` module or `pydantic_core` (`from_json` and `to_json`), both built into the runtime. [Packages](https://claygendron.github.io/wasi-python/reference/packages/)

### For contributors

- **orjson's three carried patches and eight exclusive crates are dropped.** Removed `recipes/patches/orjson-3.13.0/0001-the-library-is-also-an-rlib.patch`, `recipes/patches/orjson-3.13.0/0002-pyo3-0-30.patch` and `recipes/patches/orjson-3.13.0/0003-no-global-allocator.patch`, dropped eight crates, returned `zmij` to 1.0.6, and put step 52's counts before its package names. [Building from source](https://claygendron.github.io/wasi-python/contributing/building/)

## Package rows

None.

## Claims

```toml
[[claim]]
spec = "215"
new = [
  "tests/checks/test_v1_3_rust.py::test_orjson_is_absent[plain]",
  "tests/checks/test_v1_3_rust.py::test_orjson_is_absent[snapshot]",
]
retired = [
  "tests/checks/test_rules.py::test_orjson_carries_the_patches_the_owner_chose",
  "tests/checks/test_v1_3_rust.py::test_orjson_is_built_in[plain]",
  "tests/checks/test_v1_3_rust.py::test_orjson_is_built_in[snapshot]",
  "tests/checks/test_v1_3_rust.py::test_orjson_json_job_matches_native",
  "tests/checks/test_v1_5_rebuild_from_pins.py::test_source_tree_matches_its_tarball[orjson]",
]
units = 0
[claim.judge]
"tests/upstream/packages.toml" = "removed [package.orjson] and pointed [package.rust-std] via pydantic-core after dropping orjson 3.13.0"
```
