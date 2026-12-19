;; A session program with snapshots and the host door, written for the checks of a session's life
;; in Rust and Node. Its turn reads the first byte of its code: `d` sends the rest of the code
;; through the host door and writes nothing, `s` writes its code and then sleeps for an hour
;; unless the turn is cancelled, `q` quits, and any other code is written back. Its `shutdown`
;; sends `bye` through the host door, so a close's shutdown calls the caller's host function.
(module
  (import "wasiverse_host" "call" (func $call (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write" (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "poll_oneoff" (func $poll (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (global $heap (mut i32) (i32.const 4096))
  (data (i32.const 200) "bye")
  (func (export "host_alloc") (param $len i32) (result i32)
    (local $ptr i32)
    (local.set $ptr (global.get $heap))
    (global.set $heap (i32.add (local.get $ptr) (local.get $len)))
    (local.get $ptr))
  (func $write (param $ptr i32) (param $len i32)
    (i32.store (i32.const 0) (local.get $ptr))
    (i32.store (i32.const 4) (local.get $len))
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8))))
  (func (export "checkpoint") (param i32) (result i32) (i32.const 0))
  (func (export "shutdown") (result i32)
    (drop (call $call (i32.const 200) (i32.const 3) (i32.const 16) (i32.const 20)))
    (i32.const 0))
  (func (export "turn") (param $ptr i32) (param $len i32) (result i32)
    (local $ch i32)
    (if (i32.eqz (local.get $len)) (then (return (i32.const 0))))
    (local.set $ch (i32.load8_u (local.get $ptr)))
    (if (i32.eq (local.get $ch) (i32.const 100))
      (then
        (drop (call $call
          (i32.add (local.get $ptr) (i32.const 1)) (i32.sub (local.get $len) (i32.const 1))
          (i32.const 16) (i32.const 20)))
        (return (i32.const 0))))
    (if (i32.eq (local.get $ch) (i32.const 113)) (then (return (i32.const 263))))
    (call $write (local.get $ptr) (local.get $len))
    (if (i32.eq (local.get $ch) (i32.const 115))
      (then
        ;; One clock subscription at 512: monotonic, an hour, relative.
        (i64.store (i32.const 512) (i64.const 0))
        (i32.store8 (i32.const 520) (i32.const 0))
        (i32.store (i32.const 528) (i32.const 1))
        (i64.store (i32.const 536) (i64.const 3600000000000))
        (i64.store (i32.const 544) (i64.const 0))
        (i32.store16 (i32.const 552) (i32.const 0))
        (drop (call $poll (i32.const 512) (i32.const 600) (i32.const 1) (i32.const 700)))))
    (i32.const 0)))
