(module
  (import "wasi_snapshot_preview1" "fd_read"
    (func $fd_read (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_close"
    (func $fd_close (param i32) (result i32)))
  (import "wasi_snapshot_preview1" "path_open"
    (func $path_open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 64) "out.txt")
  (data (i32.const 80) "saved")
  (data (i32.const 96) "OK")
  (data (i32.const 104) "ROFS")
  (func (export "_start")
    (local $fd i32)
    (local $rc i32)
    ;; Read 1 mode byte from stdin (offset 200): 'T' => trap before closing to test rollback.
    (i32.store (i32.const 0) (i32.const 200))
    (i32.store (i32.const 4) (i32.const 1))
    (drop (call $fd_read (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 16)))

    ;; Open "out.txt": in trap-rollback mode ('T') open existing file (oflags=0) to prove
    ;; uncommitted writes roll back on trap across all 4 hosts; otherwise O_CREAT|O_TRUNC (9).
    (local.set $rc
      (call $path_open
        (i32.const 3) (i32.const 0) (i32.const 64) (i32.const 7)
        (select (i32.const 0) (i32.const 9)
          (i32.eq (i32.load8_u (i32.const 200)) (i32.const 84)))
        (i64.const 66) (i64.const 0) (i32.const 0) (i32.const 24)))
    (if (i32.ne (local.get $rc) (i32.const 0))
      (then
        (i32.store (i32.const 0) (i32.const 104))
        (i32.store (i32.const 4) (i32.const 4))
        (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 16)))
        (return)
      )
    )
    (local.set $fd (i32.load (i32.const 24)))
    ;; Write "saved"
    (i32.store (i32.const 0) (i32.const 80))
    (i32.store (i32.const 4) (i32.const 5))
    (drop (call $fd_write (local.get $fd) (i32.const 0) (i32.const 1) (i32.const 16)))

    ;; If stdin[0] == 'T' (84), trap while file is open (uncommitted).
    (if (i32.eq (i32.load8_u (i32.const 200)) (i32.const 84))
      (then (unreachable))
    )

    ;; Otherwise close cleanly and emit "OK".
    (drop (call $fd_close (local.get $fd)))
    (i32.store (i32.const 0) (i32.const 96))
    (i32.store (i32.const 4) (i32.const 2))
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 16)))
  )
)
