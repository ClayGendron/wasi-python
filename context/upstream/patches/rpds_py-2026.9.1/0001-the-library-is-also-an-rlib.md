- **Project:** rpds-py (https://github.com/crate-py/rpds)
- **Against:** 2026.9.1 (the pinned sdist)
- **Status:** drafted
- **Title:** Declare the library as an rlib as well as a cdylib
- **Files:** Cargo.toml
- **Why we carry it:** a static CPython links rpds-py as a library of its own Rust crate, and cargo builds a dependency only as the crate types the dependency declares; rpds-py declares `cdylib` alone, so no other crate can link it.

The owner chose this patch on 2026-12-04 (`../../../decisions.md`, "0.1.7: the url fix, the runtime's carried items and office packages", under "Asked later the same day": "Approve all three"; specification 209, Decision 3). It is deleted once an rpds-py release declares an `rlib` itself. rpds-py's `PKG-INFO` names https://github.com/crate-py/rpds as its source and issue tracker (READ, 2026.9.1); that it takes pull requests is inferred from its being an open GitHub project. The text below is for the owner to send; no agent sends anything to the project.

## Pull request text

**Declare the library as an `rlib` as well as a `cdylib`**

A program that embeds CPython statically, such as a WebAssembly build of CPython, registers each compiled extension module in CPython's inittab and links the module's code into one binary. A Rust extension then has to be a library that a Rust crate of the embedder depends on, so that one static library carries every Rust module and one copy of Rust's standard library: two Rust static libraries in one binary collide on `rust_eh_personality`.

Cargo compiles a dependency only as the crate types it declares in `[lib] crate-type`, and offers no way to change them from outside. rpds-py declares `crate-type = ["cdylib"]`, so a crate that depends on it by path gets no `rlib` to link.

This changes one line:

```toml
[lib]
name = "rpds"
crate-type = ["cdylib", "rlib"]
```

maturin still builds the wheel from the `cdylib`, so the released wheels do not change. pydantic-core declares the same pair and builds its wheels with maturin too.

## The facts

**What fails.** With `rpds-py = { path = "..." }` in a crate's dependencies, `extern crate rpds` finds no library to link: cargo builds only the `cdylib` rpds-py declares.

**The change.** `crate-type = ["cdylib", "rlib"]`. Nothing else.

**Checked.** With this patch and 0002, cargo resolves rpds-py 2026.9.1 in one graph with orjson 3.13.0, pydantic-core 2.50.4 and PyO3 0.30.1 (EXECUTED, `cargo metadata --locked`, 2026-12-04, nothing compiled there). The pull request's run builds and links it into the interpreter, and rpds-py's own suite runs in the guest.
