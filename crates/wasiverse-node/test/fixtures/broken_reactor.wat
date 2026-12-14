(module
  (memory (export "memory") 1)
  (func (export "_initialize"))
  (func (export "checkpoint") (param $mode i32) (result i32) (i32.const 0))
  (func (export "shutdown") (result i32) (i32.const 0))
  (func (export "turn") (param $ptr i32) (param $len i32) (result i32) (i32.const 0))
)
