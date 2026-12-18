;; What the deterministic preset fixes, printed as bytes: the bits of a NaN that a division makes,
;; the realtime clock, and the names in the folder granted at fd 3, in the order listed, each
;; ended by a newline. A host's inode numbers are not printed: no preset fixes them.
(module
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "clock_time_get"
    (func $clock_time_get (param i32 i64 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_readdir"
    (func $fd_readdir (param i32 i32 i32 i64 i32) (result i32)))
  (memory (export "memory") 1)
  (func (export "_start")
    (local $pos i32)
    (local $end i32)
    (local $out i32)
    (local $len i32)
    ;; 0/0 read from memory, so the division happens when the program runs.
    (i32.store (i32.const 1024)
      (i32.reinterpret_f32
        (f32.div (f32.load (i32.const 2000)) (f32.load (i32.const 2004)))))
    (drop (call $clock_time_get (i32.const 0) (i64.const 1) (i32.const 1032)))
    (drop (call $fd_readdir (i32.const 3) (i32.const 4096) (i32.const 4096) (i64.const 0)
      (i32.const 1040)))
    ;; Each entry: next (8), inode (8), name length (4), type (1), padding (3), then the name.
    (local.set $pos (i32.const 4096))
    (local.set $end (i32.add (i32.const 4096) (i32.load (i32.const 1040))))
    (local.set $out (i32.const 1040))
    (block $done
      (loop $next
        (br_if $done (i32.gt_u (i32.add (local.get $pos) (i32.const 24)) (local.get $end)))
        (local.set $len (i32.load (i32.add (local.get $pos) (i32.const 16))))
        (memory.copy (local.get $out) (i32.add (local.get $pos) (i32.const 24)) (local.get $len))
        (local.set $out (i32.add (local.get $out) (local.get $len)))
        (i32.store8 (local.get $out) (i32.const 10))
        (local.set $out (i32.add (local.get $out) (i32.const 1)))
        (local.set $pos (i32.add (local.get $pos) (i32.add (i32.const 24) (local.get $len))))
        (br $next)))
    (i32.store (i32.const 0) (i32.const 1024))
    (i32.store (i32.const 4) (i32.sub (local.get $out) (i32.const 1024)))
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8)))))
