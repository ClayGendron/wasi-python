# sed (FreeBSD sed 14.2.0)

Reproducibly built for `wasm32-wasip1` from pinned FreeBSD 14.2.0 `sed` sources with `wasi-sdk 34.0` and one minimal recorded patch (`guests/sed/patches/0001-optional-inplace-and-e-refusal.patch`) supporting GNU optional-argument `-i` in-place edits and trap-free refusal of shell `e` / `s///e` commands.
