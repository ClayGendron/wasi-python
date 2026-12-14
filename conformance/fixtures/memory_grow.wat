(module
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 64) "DENIED")
  (data (i32.const 80) "ALLOWED")
  (func (export "_start")
    (local $prev i32)
    ;; Attempt to grow by 512 pages (32 MiB) under a 2 MiB memory cap.
    (local.set $prev (memory.grow (i32.const 512)))
    (if (i32.eq (local.get $prev) (i32.const -1))
      (then
        (i32.store (i32.const 0) (i32.const 64))
        (i32.store (i32.const 4) (i32.const 6))
      )
      (else
        (i32.store (i32.const 0) (i32.const 80))
        (i32.store (i32.const 4) (i32.const 7))
      )
    )
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 16)))
  )
)
