- **Project:** python-calamine (https://github.com/dimastbk/python-calamine)
- **Against:** 0.10.0 (the pinned sdist)
- **Status:** drafted
- **Title:** Declare the library as an rlib as well as a cdylib
- **Files:** Cargo.toml
- **Why we carry it:** a static CPython links python-calamine as a library of its own Rust crate, and cargo builds a dependency only as the crate types the dependency declares; python-calamine declares `cdylib` alone, so no other crate can link it.

**This is a draft for the owner to send, not a pull request yet.** The project's `PKG-INFO` names its source as the GitHub repository above (READ, 0.10.0). That it takes pull requests is inferred from its being an open GitHub project; nothing has been checked on the site, nothing has been sent, and no agent will send anything to the project. The owner approved carrying the patch on 2026-12-04 (`../../../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", "Approve all three"; specification 210, Decision 3). It is deleted once a python-calamine release declares an `rlib` itself.

## The facts

**What fails.** A program that embeds CPython statically, as a WebAssembly build or an embedded interpreter does, registers each compiled extension module in CPython's inittab and links the module's code into the one binary. A Rust extension then has to be a library that a Rust crate of the embedder depends on, so that one static library carries every Rust module and one copy of Rust's standard library (two Rust static libraries in one binary collide on `rust_eh_personality`). Cargo compiles a dependency only as the crate types it declares in `[lib] crate-type`, and has no way to change them from outside. python-calamine 0.10.0 declares `crate-type = ["cdylib"]` (READ, the sdist's `Cargo.toml`, and the default branch's on 2026-12-04), so a crate that writes `python-calamine = { path = ... }` gets no `rlib` to link.

**The change.** `crate-type = ["cdylib", "rlib"]`. Nothing else. The wheels are still built from the `cdylib` (maturin builds the `cdylib` target), so the released binaries do not change. orjson and pydantic-core are linked the same way in the same build; pydantic-core already declares both crate types.

## The pull request text

> **Declare the library as an rlib as well as a cdylib**
>
> This adds `"rlib"` beside `"cdylib"` in `[lib] crate-type`. maturin still builds the wheels from the `cdylib`, so they do not change.
>
> It lets another Rust crate depend on python-calamine. We build a statically linked CPython for WebAssembly (`wasm32-wasip1`) in which every Rust extension module is compiled into one static library with one copy of Rust's standard library. That library is a Rust crate that depends on each module's crate, and cargo builds a dependency only as the crate types it declares, so a `cdylib` alone cannot be linked. pydantic-core declares both types for the same reason.
>
