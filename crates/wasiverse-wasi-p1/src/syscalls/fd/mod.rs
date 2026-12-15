#![forbid(unsafe_code)]
//! WASI preview1 descriptor (`fd_*`) syscalls.

mod dir;
mod io;
mod lifecycle;
mod stat;

use crate::fs::WasiHostAccess;
use wasmtime::{Linker, Result as WasmtimeResult};

pub(crate) fn register<T: WasiHostAccess + 'static>(linker: &mut Linker<T>) -> WasmtimeResult<()> {
    stat::register(linker)?;
    lifecycle::register(linker)?;
    io::register(linker)?;
    dir::register(linker)?;
    Ok(())
}
