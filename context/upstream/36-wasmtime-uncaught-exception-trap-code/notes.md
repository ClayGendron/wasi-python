# Upstream 36: a core module's uncaught exception has no trap code in the C API

Status: **issue text drafted, not posted.** The owner reads it and posts it, in the owner's words if they prefer; the Bytecode Alliance AI Tool Use Policy keeps agents from posting. Found while drafting spec 205 (`../../specifications/205-an-uncaught-exception-is-named.md`). Nothing here waits on it: spec 205 names the trap from its cause line, `thrown Wasm exception`, as `"uncaught exception"`, the plain name of `TrapCode.UNCAUGHT_EXCEPTION`. If a release reports that code for a core module, the runner's existing path gives the same name and the cause-line branch may go.

## Where

Wasmtime's C API (`wasmtime_trap_code`), seen through wasmtime-py 51.0.0, whose `Trap.trap_code` reads it.

## The facts (EXECUTED, 2026-12-04, wasmtime-py 51.0.0 on Linux x86-64)

- A core module whose export throws a tag nothing catches, `(module (tag $t) (func (export "thrower") (throw $t)))`, called from Python, raises `wasmtime.Trap` with `trap_code` `None`.
- Its message is the shared heading, a backtrace, then the cause:

  ```
  error while executing at wasm backtrace:
      0:     0x29 - <unknown>!<wasm function 0>

  Caused by:
      thrown Wasm exception
  ```

- `wasmtime.TrapCode` has `UNCAUGHT_EXCEPTION`. In the shipped `_libwasmtime.so` that code's message is "uncaught exception propagated out of component", and "thrown Wasm exception" is a separate string (`strings`). So the code belongs to the component model's trap, and a core module's escaped exception is reported as an error without a code (INFERRED).
- The store still holds the exception after the call: `wasmtime_context_has_exception` answers true after the throw and false after `unreachable` (spec 205's probe, through wasmtime-py's private binding).
- Every other trap the runner meets (`unreachable`, stack overflow, out of fuel, an interrupt) has its code.

## The issue text

> **Title:** C API: an uncaught exception from a core module has no trap code
>
> With the exception-handling proposal on, a core module export that throws a tag nothing catches fails the call with a trap whose `wasmtime_trap_code` reports no code. The message's cause line is `thrown Wasm exception`. `wasmtime_trap_code_t` already has `WASMTIME_TRAP_CODE_UNCAUGHT_EXCEPTION`, but it appears to be used only for the component model's "uncaught exception propagated out of component".
>
> So an embedder in C, or in a binding such as wasmtime-py, can tell this failure from other errors only by matching the message's words, which are not a stable interface. A guest meets this in practice when a C++ exception (`std::bad_alloc` at a memory limit, say) escapes every handler.
>
> Would it make sense for `wasmtime_trap_code` to report `WASMTIME_TRAP_CODE_UNCAUGHT_EXCEPTION` for a core module's escaped exception too, or a separate code if the two should stay apart?
>
> Reproduce with wasmtime-py 51.0.0:
>
> ```python
> import wasmtime as wt
> engine = wt.Engine(); store = wt.Store(engine)
> m = wt.Module(engine, '(module (tag $t) (func (export "f") (throw $t)))')
> try:
>     wt.Instance(store, m, []).exports(store)["f"](store)
> except wt.Trap as e:
>     print(e.trap_code)   # None
>     print(e.message)     # ... Caused by: thrown Wasm exception
> ```
