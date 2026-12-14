# rg (ripgrep 16.0.0)

Reproducibly built for `wasm32-wasip1` from pinned upstream `ripgrep 16.0.0` with one minimal recorded patch (`guests/rg/patches/0001-wasi-single-thread-and-subprocess-refusal.patch`) clamping parallel directory walks to a single thread on WASI and refusing `--pre` and `-z`/`--search-zip` cleanly without trapping.
