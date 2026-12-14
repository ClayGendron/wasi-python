(module
  (import "wasi_snapshot_preview1" "fd_read"
    (func $fd_read (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write"
    (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "args_sizes_get"
    (func $args_sizes_get (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "environ_sizes_get"
    (func $environ_sizes_get (param i32 i32) (result i32)))
  (memory (export "memory") 1)
  ;; 0..32 scratch, 64..128 header, 256..1024 stdin buffer
  (data (i32.const 64) "a=0,e=0:")
  (func (export "_start")
    (local $argc i32)
    (local $envc i32)
    (local $nread i32)
    ;; Query argc and envc (single-digit 0..9 for compact conformance output)
    (drop (call $args_sizes_get (i32.const 0) (i32.const 4)))
    (drop (call $environ_sizes_get (i32.const 8) (i32.const 12)))
    (local.set $argc (i32.load (i32.const 0)))
    (local.set $envc (i32.load (i32.const 8)))
    (i32.store8 (i32.const 66) (i32.add (i32.const 48) (local.get $argc)))
    (i32.store8 (i32.const 70) (i32.add (i32.const 48) (local.get $envc)))
    ;; Write header "a=<argc>,e=<envc>:" (8 bytes at 64)
    (i32.store (i32.const 16) (i32.const 64))
    (i32.store (i32.const 20) (i32.const 8))
    (drop (call $fd_write (i32.const 1) (i32.const 16) (i32.const 1) (i32.const 24)))
    ;; Read up to 256 bytes from stdin (fd 0) into 256
    (i32.store (i32.const 16) (i32.const 256))
    (i32.store (i32.const 20) (i32.const 256))
    (drop (call $fd_read (i32.const 0) (i32.const 16) (i32.const 1) (i32.const 24)))
    (local.set $nread (i32.load (i32.const 24)))
    ;; Echo exact stdin bytes to stdout (fd 1)
    (i32.store (i32.const 16) (i32.const 256))
    (i32.store (i32.const 20) (local.get $nread))
    (drop (call $fd_write (i32.const 1) (i32.const 16) (i32.const 1) (i32.const 24)))
  )
)
