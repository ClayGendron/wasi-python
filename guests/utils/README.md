# wasiverse-utils (16-command multicall)

Pure-Rust `#![forbid(unsafe_code)]` multicall binary for `wasm32-wasip1` dispatching by `argv[0]` across 16 POSIX text and file utilities: `comm`, `paste`, `readlink`, `realpath`, `ln`, `du` (hardlink deduplication via `rustix::fs::lstat`), `df` (reporting `WASIVERSE_FS_QUOTA_BYTES`), `yes`, `md5sum`, `sha256sum`, `base64`, `diff` (`imara-diff`), `cmp`, `rev`, `column`, and `less`.
