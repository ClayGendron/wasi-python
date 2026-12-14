(module
  (import "wasi_snapshot_preview1" "clock_time_get"
    (func $clock (param i32 i64 i32) (result i32)))
  (import "wasi_snapshot_preview1" "poll_oneoff"
    (func $poll (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (func (export "_start")
    ;; t0 at 104
    (drop (call $clock (i32.const 1) (i64.const 0) (i32.const 104)))
    ;; Clock subscription at 256 (48 bytes): userdata=1, tag=0, clock_id=1, timeout=5_000_000ns
    (i64.store (i32.const 256) (i64.const 1))
    (i32.store8 (i32.const 264) (i32.const 0))
    (i32.store (i32.const 272) (i32.const 1))
    (i64.store (i32.const 280) (i64.const 5000000))
    (drop (call $poll (i32.const 256) (i32.const 320) (i32.const 1) (i32.const 384)))
    ;; t1 at 112
    (drop (call $clock (i32.const 1) (i64.const 0) (i32.const 112)))
    ;; delta = t1 - t0 at 120
    (i64.store (i32.const 120)
      (i64.sub (i64.load (i32.const 112)) (i64.load (i32.const 104))))
    (i32.store (i32.const 0) (i32.const 120))
    (i32.store (i32.const 4) (i32.const 8))
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 16)))
  )
)
