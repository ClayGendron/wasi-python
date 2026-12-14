(module
  (import "wasi_snapshot_preview1" "path_filestat_get"
    (func $stat (param i32 i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 64) "hello.txt")
  (func (export "_start")
    (local $i i32)
    (local.set $i (i32.const 0))
    (loop $again
      (drop (call $stat (i32.const 3) (i32.const 0) (i32.const 64) (i32.const 9) (i32.const 256)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $again (i32.lt_u (local.get $i) (i32.const 8)))
    )
  )
)
