;; A program with sessions, written for the checks of every library. Its reactor's `turn` reads the
;; first byte of its code: `a` writes the program's argv and `e` its environment, each as NUL-ended
;; strings; `x` ends the turn with status 3 and `q` the session with status 7 (256 + 7). Any other
;; code is kept, after what earlier turns kept, and the turn writes its stdin and then everything
;; kept. What it keeps, and its length, live in linear memory, so a checkpoint carries them;
;; `checkpoint` agrees to every capture, and `run`, which a run from a checkpoint calls, writes
;; what was kept.
(module
  (import "wasi_snapshot_preview1" "fd_write" (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "args_sizes_get" (func $args_sizes (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "args_get" (func $args_get (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "environ_sizes_get"
    (func $env_sizes (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "environ_get" (func $env_get (param i32 i32) (result i32)))
  (memory (export "memory") 2)
  (global $heap (mut i32) (i32.const 65536))
  (global $in_ptr (mut i32) (i32.const 0))
  (global $in_len (mut i32) (i32.const 0))
  (func $write (param $ptr i32) (param $len i32)
    (i32.store (i32.const 0) (local.get $ptr))
    (i32.store (i32.const 4) (local.get $len))
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8))))
  (func (export "host_alloc") (param $len i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $heap))
    (global.set $heap (i32.add (local.get $p) (local.get $len)))
    (local.get $p))
  (func (export "turn_input") (param $ptr i32) (param $len i32) (result i32)
    (global.set $in_ptr (local.get $ptr))
    (global.set $in_len (local.get $len))
    (i32.const 0))
  (func (export "shutdown") (result i32) (i32.const 0))
  (func (export "checkpoint") (param i32) (result i32) (i32.const 0))
  (func (export "run") (result i32)
    (call $write (i32.const 4096) (i32.load (i32.const 3072)))
    (i32.const 0))
  (func (export "turn") (param $ptr i32) (param $len i32) (result i32)
    (local $ch i32)
    (if (i32.gt_s (local.get $len) (i32.const 0))
      (then (local.set $ch (i32.load8_u (local.get $ptr)))))
    (if (i32.eq (local.get $ch) (i32.const 97))
      (then
        (drop (call $args_sizes (i32.const 16) (i32.const 20)))
        (drop (call $args_get (i32.const 1024) (i32.const 2048)))
        (call $write (i32.const 2048) (i32.load (i32.const 20)))
        (return (i32.const 0))))
    (if (i32.eq (local.get $ch) (i32.const 101))
      (then
        (drop (call $env_sizes (i32.const 16) (i32.const 20)))
        (drop (call $env_get (i32.const 1024) (i32.const 2048)))
        (call $write (i32.const 2048) (i32.load (i32.const 20)))
        (return (i32.const 0))))
    (if (i32.eq (local.get $ch) (i32.const 120)) (then (return (i32.const 3))))
    (if (i32.eq (local.get $ch) (i32.const 113)) (then (return (i32.const 263))))
    (if (i32.gt_s (global.get $in_len) (i32.const 0))
      (then (call $write (global.get $in_ptr) (global.get $in_len))))
    (global.set $in_len (i32.const 0))
    (memory.copy
      (i32.add (i32.const 4096) (i32.load (i32.const 3072))) (local.get $ptr) (local.get $len))
    (i32.store (i32.const 3072) (i32.add (i32.load (i32.const 3072)) (local.get $len)))
    (call $write (i32.const 4096) (i32.load (i32.const 3072)))
    (i32.const 0))
)
