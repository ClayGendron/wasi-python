;; A program that speaks the tool protocol by hand. It reads its whole stdin, sends each non-empty
;; line through the host door as one frame, and writes each answer followed by a newline: the
;; answer's bytes, NO_HOST when the door answers -1, or HOST_FAULT otherwise. A line that is
;; exactly BIG sends a frame of 1,048,577 bytes, one over the request cap, whose bytes are never
;; read.
(module
  (import "wasiverse_host" "call"
    (func $host_call (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_read"
    (func $fd_read (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 40)
  ;; 0..8 iovec, 32 count, 48 and 52 the door's out-slots; input from 4096, answers from 131072,
  ;; and the big frame at 1310720.
  (global $heap (mut i32) (i32.const 131072))
  (data (i32.const 64) "\n")
  (data (i32.const 80) "NO_HOST")
  (data (i32.const 96) "HOST_FAULT")
  (func (export "host_alloc") (param $len i32) (result i32)
    (local $ptr i32)
    (local.set $ptr (global.get $heap))
    (global.set $heap (i32.add (local.get $ptr) (local.get $len)))
    (local.get $ptr))
  (func $write (param $ptr i32) (param $len i32)
    (i32.store (i32.const 0) (local.get $ptr))
    (i32.store (i32.const 4) (local.get $len))
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 32))))
  (func $send (param $ptr i32) (param $len i32)
    (local $rc i32)
    (if (i32.and
          (i32.eq (local.get $len) (i32.const 3))
          (i32.and
            (i32.eq (i32.load8_u (local.get $ptr)) (i32.const 66))
            (i32.and
              (i32.eq (i32.load8_u offset=1 (local.get $ptr)) (i32.const 73))
              (i32.eq (i32.load8_u offset=2 (local.get $ptr)) (i32.const 71)))))
      (then
        (local.set $ptr (i32.const 1310720))
        (local.set $len (i32.const 1048577))))
    (local.set $rc
      (call $host_call (local.get $ptr) (local.get $len) (i32.const 48) (i32.const 52)))
    (if (i32.eqz (local.get $rc))
      (then (call $write (i32.load (i32.const 48)) (i32.load (i32.const 52))))
      (else
        (if (i32.eq (local.get $rc) (i32.const -1))
          (then (call $write (i32.const 80) (i32.const 7)))
          (else (call $write (i32.const 96) (i32.const 10))))))
    (call $write (i32.const 64) (i32.const 1)))
  (func (export "_start")
    (local $total i32)
    (local $n i32)
    (local $i i32)
    (local $start i32)
    (local $end i32)
    (block $read_done
      (loop $read
        (i32.store (i32.const 0) (i32.add (i32.const 4096) (local.get $total)))
        (i32.store (i32.const 4) (i32.sub (i32.const 120000) (local.get $total)))
        (br_if $read_done
          (i32.ne (call $fd_read (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 32))
                  (i32.const 0)))
        (local.set $n (i32.load (i32.const 32)))
        (br_if $read_done (i32.eqz (local.get $n)))
        (local.set $total (i32.add (local.get $total) (local.get $n)))
        (br $read)))
    (local.set $start (i32.const 4096))
    (local.set $i (i32.const 4096))
    (local.set $end (i32.add (i32.const 4096) (local.get $total)))
    (block $scan_done
      (loop $scan
        (br_if $scan_done (i32.ge_u (local.get $i) (local.get $end)))
        (if (i32.eq (i32.load8_u (local.get $i)) (i32.const 10))
          (then
            (if (i32.gt_u (local.get $i) (local.get $start))
              (then (call $send (local.get $start) (i32.sub (local.get $i) (local.get $start)))))
            (local.set $start (i32.add (local.get $i) (i32.const 1)))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $scan)))
    (if (i32.gt_u (local.get $end) (local.get $start))
      (then (call $send (local.get $start) (i32.sub (local.get $end) (local.get $start)))))))
