- **Project:** fpdf2 (https://github.com/py-pdf/fpdf2)
- **Against:** 2.9.0 (the pinned sdist, `fpdf2-2.9.0.tar.gz`)
- **Status:** drafted
- **Title:** Define the HTTPS handler only where Python has ssl, so fpdf imports without it
- **Files:** fpdf/image_parsing.py
- **Why we carry it:** the guest's CPython is built without `ssl`, so `urllib.request` has no `HTTPSHandler`, and `fpdf/image_parsing.py` imports it by name at its top, so `import fpdf` fails with `ImportError` though only an image loaded from an `https:` URL needs it.

The patch is `recipes/patches/fpdf2-2.9.0/0001-import-the-https-handler-only-where-python-has-ssl.patch`, written by specification 211's build (2026-12-04). The owner sends this, or not; nothing has been posted, and no agent will post anything to fpdf2.

## What the project asks of a contributor

Read 2026-12-04 from the sdist's `CONTRIBUTING.md`: it points to the project's development page and says the issue and pull request templates give guidelines. Neither was read: this session's network reaches only the pinned files. Before sending, read the development page (it names the linter, the formatter and how the suite runs) and the pull request template, and add the CHANGELOG line it asks for. Whether the project says anything about AI tools is not known; the pull request below says that an AI tool wrote the change, the honest default.

## Related reports

Not searched: this session's GitHub access does not reach the repository. Before sending, search the issues for `HTTPSHandler`, `ssl` and "pyodide" or "WebAssembly", and cite any that asks the same.

## The pull request

**Title:** Define the HTTPS handler only where Python has ssl

`fpdf/image_parsing.py` imports `HTTPSHandler` from `urllib.request` at module level, and `urllib.request` defines it only when Python has the `ssl` module. On a Python built without `ssl` (some WebAssembly builds, some minimal embedded builds), `import fpdf` fails with `ImportError: cannot import name 'HTTPSHandler' from 'urllib.request'`, though every document that loads no image over HTTPS needs nothing from it.

The change imports `HTTPSHandler` in a `try`, falling back to `None`, as `urllib.request` itself guards its own definition. `_PinnedRemoteHTTPSConnection` and `_ResourceAccessPolicyHTTPSHandler` are defined only when it is present, and `_build_remote_resource_opener` adds the HTTPS handler to its list only then. With `ssl`, the opener holds the same three handlers in the same order as before, so nothing changes for anyone today. Without it, fpdf imports, documents are written, and an image given an `https:` URL fails when it is fetched, with the error `urllib` gives for an unknown scheme, instead of every import failing.

**Tested** natively on CPython 3.15.2 (Linux x86_64), the unpatched and the patched package side by side. With `ssl`, both import and both build an opener with `_ResourceAccessPolicyHTTPHandler`, `_ResourceAccessPolicyHTTPSHandler` and `_ResourceAccessPolicyRedirectHandler`. With `ssl` blocked before the import, the unpatched package fails with the `ImportError` above, and the patched one imports and builds an opener with the HTTP and redirect handlers. The project's own suite was not run: its tests are in the repository, not in the sdist, and this session could not fetch the release tag's tree. The change was written with an AI tool (Claude Code, Claude Opus 5.5), and every line was read and run as described here.

## The evidence

EXECUTED on 2026-12-04 in specification 211's build (`context/specifications/211-altair-and-fpdf2.md`, landing notes): the native run above, its output kept under the build's `build/211/`. In this project's guest (CPython for `wasm32-wasip1`, fpdf2 in its stdlib zip, no `ssl`), the unpatched wheel failed `import fpdf` with the same `ImportError`; with the patch, `test_fpdf2_names_what_the_set_lacks`, `test_fpdf2_can_be_replaced` and the `pdf_documents` golden job pass on the plain binary of a local set, and on the snapshot once the pull request's set is built.
