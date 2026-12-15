(module
  (import "wasi_snapshot_preview1" "path_open"
    (func $path_open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_filestat_set_size"
    (func $set_size (param i32 i64) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 100) "a.bin")
  (data (i32.const 120) "b.bin")
  (func (export "_start")
    ;; Open a.bin (O_CREAT=1, rights=FD_WRITE|FD_FILESTAT_SET_SIZE) -> fd at 200
    (drop (call $path_open (i32.const 3) (i32.const 0) (i32.const 100) (i32.const 5)
      (i32.const 1) (i64.const 4194368) (i64.const 0) (i32.const 0) (i32.const 200)))
    ;; Open b.bin -> fd at 204
    (drop (call $path_open (i32.const 3) (i32.const 0) (i32.const 120) (i32.const 5)
      (i32.const 1) (i64.const 4194368) (i64.const 0) (i32.const 0) (i32.const 204)))
    ;; Grow a.bin to 40 KiB -> store errno at 300 (expect 0)
    (i32.store (i32.const 300) (call $set_size (i32.load (i32.const 200)) (i64.const 40960)))
    ;; Grow b.bin to 40 KiB -> store errno at 304 (expect EFBIG = 22 under 64 KiB run-wide cap)
    (i32.store (i32.const 304) (call $set_size (i32.load (i32.const 204)) (i64.const 40960)))
    ;; Write the two 4-byte errnos (8 bytes at offset 300) to stdout (fd 1)
    (i32.store (i32.const 400) (i32.const 300))
    (i32.store (i32.const 404) (i32.const 8))
    (drop (call $fd_write (i32.const 1) (i32.const 400) (i32.const 1) (i32.const 408)))
  )
)
