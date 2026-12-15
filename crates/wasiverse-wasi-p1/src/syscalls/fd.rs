#![forbid(unsafe_code)]
//! WASI preview1 descriptor (`fd_*`) syscalls.

use super::mem::{
    check_align, check_bounds, encode_dirent, fd_flags_from_bits, gather_from_iovecs, get_memory,
    parse_time_specs, read_iovecs, scatter_to_iovecs, write_fdstat, write_filestat,
    write_guest_bytes, write_u32, write_u64,
};
use super::{
    READDIR_PAGE_SIZE, WASI_MODULE, dispatch_fs, dispatch_raw, record_mount_rofs, yield_to_host,
};
use crate::fs::{
    AccessMode, FdFlags, FsHandle, FsReply, FsRequest, OpenFlags, OutputStream, WasiHostAccess,
    WasiHostReply, WasiHostRequest, WriteTarget,
};
use crate::state::{DirStreamState, FdEntry, WasiState};
use crate::types::{DirEntry, Errno, FileStat, FileType, PREAD_CHUNK_BYTES, rights, whence};
use wasmtime::{Caller, Linker, Memory, Result as WasmtimeResult};

pub(crate) fn register<T: WasiHostAccess + 'static>(linker: &mut Linker<T>) -> WasmtimeResult<()> {
    register_stat_ops(linker)?;
    register_lifecycle_ops(linker)?;
    register_read_write_ops(linker)?;
    register_seek_dir_ops(linker)?;
    Ok(())
}

fn register_stat_ops<T: WasiHostAccess + 'static>(linker: &mut Linker<T>) -> WasmtimeResult<()> {
    linker.func_wrap(
        WASI_MODULE,
        "fd_prestat_get",
        |mut caller: Caller<'_, T>, fd: i32, buf_ptr: i32| {
            handle_fd_prestat_get(&mut caller, fd as u32, buf_ptr as u32)
        },
    )?;
    linker.func_wrap(
        WASI_MODULE,
        "fd_prestat_dir_name",
        |mut caller: Caller<'_, T>, fd: i32, path_ptr: i32, path_len: i32| {
            handle_fd_prestat_dir_name(
                &mut caller,
                fd as u32,
                path_ptr as u32,
                path_len as u32 as usize,
            )
        },
    )?;
    linker.func_wrap(
        WASI_MODULE,
        "fd_fdstat_get",
        |mut caller: Caller<'_, T>, fd: i32, stat_ptr: i32| {
            handle_fd_fdstat_get(&mut caller, fd as u32, stat_ptr as u32)
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_fdstat_set_flags",
        |mut caller: Caller<'_, T>, (fd, flags): (i32, i32)| {
            Box::new(async move {
                handle_fd_fdstat_set_flags(&mut caller, fd as u32, flags as u16).await
            })
        },
    )?;
    linker.func_wrap(
        WASI_MODULE,
        "fd_fdstat_set_rights",
        |mut caller: Caller<'_, T>, fd: i32, base: i64, inh: i64| {
            handle_fd_fdstat_set_rights(&mut caller, fd as u32, base as u64, inh as u64)
        },
    )?;
    register_filestat_ops(linker)
}

fn register_filestat_ops<T: WasiHostAccess + 'static>(
    linker: &mut Linker<T>,
) -> WasmtimeResult<()> {
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_filestat_get",
        |mut caller: Caller<'_, T>, (fd, buf_ptr): (i32, i32)| {
            Box::new(
                async move { handle_fd_filestat_get(&mut caller, fd as u32, buf_ptr as u32).await },
            )
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_filestat_set_size",
        |mut caller: Caller<'_, T>, (fd, size): (i32, i64)| {
            Box::new(async move {
                handle_fd_filestat_set_size(&mut caller, fd as u32, size as u64).await
            })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_filestat_set_times",
        |mut caller: Caller<'_, T>, (fd, atim, mtim, fst_flags): (i32, i64, i64, i32)| {
            Box::new(async move {
                handle_fd_filestat_set_times(
                    &mut caller,
                    fd as u32,
                    atim as u64,
                    mtim as u64,
                    fst_flags as u16,
                )
                .await
            })
        },
    )?;
    Ok(())
}

fn register_lifecycle_ops<T: WasiHostAccess + 'static>(
    linker: &mut Linker<T>,
) -> WasmtimeResult<()> {
    linker.func_wrap(
        WASI_MODULE,
        "fd_advise",
        |caller: Caller<'_, T>, fd: i32, _offset: i64, _len: i64, advice: i32| -> i32 {
            handle_fd_advise(caller.data().wasi(), fd as u32, advice as u32)
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_allocate",
        |mut caller: Caller<'_, T>, (fd, offset, len): (i32, i64, i64)| {
            Box::new(async move {
                handle_fd_allocate(&mut caller, fd as u32, offset as u64, len as u64).await
            })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_close",
        |mut caller: Caller<'_, T>, (fd,): (i32,)| {
            Box::new(async move { handle_fd_close(&mut caller, fd as u32).await })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_renumber",
        |mut caller: Caller<'_, T>, (from, to): (i32, i32)| {
            Box::new(async move { handle_fd_renumber(&mut caller, from as u32, to as u32).await })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_sync",
        |mut caller: Caller<'_, T>, (fd,): (i32,)| {
            Box::new(async move { handle_sync(&mut caller, fd as u32, false).await })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_datasync",
        |mut caller: Caller<'_, T>, (fd,): (i32,)| {
            Box::new(async move { handle_sync(&mut caller, fd as u32, true).await })
        },
    )?;
    Ok(())
}

fn register_read_write_ops<T: WasiHostAccess + 'static>(
    linker: &mut Linker<T>,
) -> WasmtimeResult<()> {
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_read",
        |mut caller: Caller<'_, T>, (fd, iovs_ptr, iovs_len, nread_ptr): (i32, i32, i32, i32)| {
            Box::new(async move {
                handle_read(
                    &mut caller,
                    fd as u32,
                    iovs_ptr as u32,
                    iovs_len as u32,
                    None,
                    nread_ptr as u32,
                )
                .await
            })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_pread",
        |mut caller: Caller<'_, T>,
         (fd, iovs_ptr, iovs_len, offset, nread_ptr): (i32, i32, i32, i64, i32)| {
            Box::new(async move {
                handle_read(
                    &mut caller,
                    fd as u32,
                    iovs_ptr as u32,
                    iovs_len as u32,
                    Some(offset as u64),
                    nread_ptr as u32,
                )
                .await
            })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_write",
        |mut caller: Caller<'_, T>,
         (fd, iovs_ptr, iovs_len, nwritten_ptr): (i32, i32, i32, i32)| {
            Box::new(async move {
                handle_write(
                    &mut caller,
                    fd as u32,
                    iovs_ptr as u32,
                    iovs_len as u32,
                    None,
                    nwritten_ptr as u32,
                )
                .await
            })
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_pwrite",
        |mut caller: Caller<'_, T>,
         (fd, iovs_ptr, iovs_len, offset, nwritten_ptr): (i32, i32, i32, i64, i32)| {
            Box::new(async move {
                handle_write(
                    &mut caller,
                    fd as u32,
                    iovs_ptr as u32,
                    iovs_len as u32,
                    Some(offset as u64),
                    nwritten_ptr as u32,
                )
                .await
            })
        },
    )?;
    Ok(())
}

fn register_seek_dir_ops<T: WasiHostAccess + 'static>(
    linker: &mut Linker<T>,
) -> WasmtimeResult<()> {
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_seek",
        |mut caller: Caller<'_, T>,
         (fd, offset, whence_raw, newoffset_ptr): (i32, i64, i32, i32)| {
            Box::new(async move {
                handle_fd_seek(
                    &mut caller,
                    fd as u32,
                    offset,
                    whence_raw as u8,
                    newoffset_ptr as u32,
                )
                .await
            })
        },
    )?;
    linker.func_wrap(
        WASI_MODULE,
        "fd_tell",
        |mut caller: Caller<'_, T>, fd: i32, offset_ptr: i32| {
            handle_fd_tell(&mut caller, fd as u32, offset_ptr as u32)
        },
    )?;
    linker.func_wrap_async(
        WASI_MODULE,
        "fd_readdir",
        |mut caller: Caller<'_, T>,
         (fd, buf_ptr, buf_len, cookie, bufused_ptr): (i32, i32, i32, i64, i32)| {
            Box::new(async move {
                handle_readdir(
                    &mut caller,
                    fd as u32,
                    buf_ptr as u32,
                    buf_len as u32 as usize,
                    cookie as u64,
                    bufused_ptr as u32,
                )
                .await
            })
        },
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Prestat, fdstat, and filestat handlers
// ---------------------------------------------------------------------------

fn handle_fd_prestat_get<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    buf_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    check_align(buf_ptr, 4, "prestat")?;
    let name_len = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            Some(FdEntry::Preopen { mount_idx, .. }) => {
                state.mounts[*mount_idx].guest_path.len() as u32
            }
            _ => return Ok(Errno::Badf.as_i32()),
        }
    };
    let mut out = [0u8; 8];
    out[0] = 0; // PREOPENTYPE_DIR
    out[4..8].copy_from_slice(&name_len.to_le_bytes());
    if let Err(e) = write_guest_bytes(caller, mem, buf_ptr, &out) {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

fn handle_fd_prestat_dir_name<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    path_ptr: u32,
    path_len: usize,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    let name = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            Some(FdEntry::Preopen { mount_idx, .. }) => {
                state.mounts[*mount_idx].guest_path.as_bytes().to_vec()
            }
            _ => return Ok(Errno::Badf.as_i32()),
        }
    };
    if path_len < name.len() {
        return Ok(Errno::NameTooLong.as_i32());
    }
    if let Err(e) = write_guest_bytes(caller, mem, path_ptr, &name) {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

fn handle_fd_fdstat_get<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    stat_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    let info = match caller.data().wasi().fds.get(&fd) {
        Some(
            FdEntry::Stdin {
                rights_base,
                rights_inheriting,
                fd_flags,
            }
            | FdEntry::Stdout {
                rights_base,
                rights_inheriting,
                fd_flags,
            }
            | FdEntry::Stderr {
                rights_base,
                rights_inheriting,
                fd_flags,
            },
        ) => (
            // Captured memory/pipe stdio streams are non-TTY pipes (matching wasmtime-wasi).
            FileType::Unknown,
            *fd_flags,
            *rights_base,
            *rights_inheriting,
        ),
        Some(FdEntry::Preopen {
            rights_base,
            rights_inheriting,
            fd_flags,
            ..
        }) => (
            FileType::Directory,
            *fd_flags,
            *rights_base,
            *rights_inheriting,
        ),
        Some(FdEntry::File {
            is_dir,
            rights_base,
            rights_inheriting,
            fd_flags,
            ..
        }) => (
            if *is_dir {
                FileType::Directory
            } else {
                FileType::RegularFile
            },
            *fd_flags,
            *rights_base,
            *rights_inheriting,
        ),
        None => return Ok(Errno::Badf.as_i32()),
    };
    if let Err(e) = write_fdstat(caller, mem, stat_ptr, info.0, info.1, info.2, info.3)? {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

async fn handle_fd_fdstat_set_flags<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    flags: u16,
) -> WasmtimeResult<i32> {
    let parsed = match fd_flags_from_bits(flags) {
        Ok(f) => f,
        Err(e) => return Ok(e.as_i32()),
    };
    let target = match caller.data().wasi().fds.get(&fd) {
        Some(FdEntry::File {
            mount_idx, handle, ..
        }) => {
            let mount_id = caller.data().wasi().mounts[*mount_idx].mount_id;
            Some((*mount_idx, mount_id, *handle))
        }
        Some(_) => None,
        None => return Ok(Errno::Badf.as_i32()),
    };
    if let Some((mount_idx, mount_id, handle)) = target {
        let req = FsRequest::SetFlags {
            mount_id,
            handle,
            fd_flags: parsed,
        };
        if let Err(e) = dispatch_fs(caller, mount_idx, req, vec![], false).await? {
            return Ok(e.as_i32());
        }
    }
    if let Some(entry) = caller.data_mut().wasi_mut().fds.get_mut(&fd) {
        match entry {
            FdEntry::Stdin { fd_flags, .. }
            | FdEntry::Stdout { fd_flags, .. }
            | FdEntry::Stderr { fd_flags, .. }
            | FdEntry::Preopen { fd_flags, .. }
            | FdEntry::File { fd_flags, .. } => *fd_flags = parsed,
        }
    }
    Ok(Errno::Success.as_i32())
}

fn handle_fd_fdstat_set_rights<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    new_base: u64,
    new_inh: u64,
) -> WasmtimeResult<i32> {
    let Some(entry) = caller.data_mut().wasi_mut().fds.get_mut(&fd) else {
        return Ok(Errno::Badf.as_i32());
    };
    let (base, inh) = match entry {
        FdEntry::Stdin {
            rights_base,
            rights_inheriting,
            ..
        }
        | FdEntry::Stdout {
            rights_base,
            rights_inheriting,
            ..
        }
        | FdEntry::Stderr {
            rights_base,
            rights_inheriting,
            ..
        }
        | FdEntry::Preopen {
            rights_base,
            rights_inheriting,
            ..
        }
        | FdEntry::File {
            rights_base,
            rights_inheriting,
            ..
        } => (rights_base, rights_inheriting),
    };
    if (new_base & !*base) != 0 || (new_inh & !*inh) != 0 {
        return Ok(Errno::NotCapable.as_i32());
    }
    *base = new_base;
    *inh = new_inh;
    Ok(Errno::Success.as_i32())
}

async fn handle_fd_filestat_get<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    buf_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    check_align(buf_ptr, 8, "filestat")?;
    let stat = match fetch_fd_stat(caller, fd).await? {
        Ok(st) => st,
        Err(e) => return Ok(e.as_i32()),
    };
    let final_stat = if caller.data().wasi().determinism().normalize_filestat() {
        stat.normalized()
    } else {
        stat
    };
    if let Err(e) = write_filestat(caller, mem, buf_ptr, &final_stat)? {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

enum StatTarget {
    Stdio,
    Preopen {
        mount_idx: usize,
        mount_id: u32,
    },
    File {
        mount_idx: usize,
        mount_id: u32,
        handle: FsHandle,
        rel_path: String,
    },
}

async fn fetch_fd_stat<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
) -> WasmtimeResult<Result<FileStat, Errno>> {
    let target = match caller.data().wasi().fds.get(&fd) {
        None => return Ok(Err(Errno::Badf)),
        Some(FdEntry::Stdin { .. } | FdEntry::Stdout { .. } | FdEntry::Stderr { .. }) => {
            StatTarget::Stdio
        }
        Some(FdEntry::Preopen { mount_idx, .. }) => StatTarget::Preopen {
            mount_idx: *mount_idx,
            mount_id: caller.data().wasi().mounts[*mount_idx].mount_id,
        },
        Some(FdEntry::File {
            mount_idx,
            handle,
            rel_path,
            ..
        }) => StatTarget::File {
            mount_idx: *mount_idx,
            mount_id: caller.data().wasi().mounts[*mount_idx].mount_id,
            handle: *handle,
            rel_path: rel_path.clone(),
        },
    };
    match target {
        StatTarget::Stdio => Ok(Ok(FileStat {
            dev: 0,
            ino: 0,
            file_type: FileType::Unknown,
            nlink: 1,
            size: 0,
            atim_ns: 0,
            mtim_ns: 0,
            ctim_ns: 0,
        })),
        StatTarget::Preopen {
            mount_idx,
            mount_id,
        } => {
            let req = FsRequest::StatPath {
                mount_id,
                path: String::new(),
                follow_symlinks: true,
            };
            match dispatch_fs(caller, mount_idx, req, vec![String::new()], false).await? {
                Ok(FsReply::Stat(st)) => Ok(Ok(st)),
                Ok(_) => Ok(Err(Errno::Io)),
                Err(e) => Ok(Err(e)),
            }
        }
        StatTarget::File {
            mount_idx,
            mount_id,
            handle,
            rel_path,
        } => {
            let req = FsRequest::StatHandle { mount_id, handle };
            match dispatch_fs(caller, mount_idx, req, vec![rel_path], false).await? {
                Ok(FsReply::Stat(st)) => Ok(Ok(st)),
                Ok(_) => Ok(Err(Errno::Io)),
                Err(e) => Ok(Err(e)),
            }
        }
    }
}

async fn handle_fd_filestat_set_size<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    size: u64,
) -> WasmtimeResult<i32> {
    let (mount_idx, mount_id, handle, rel_path, writable, has_right) = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            Some(FdEntry::File {
                mount_idx,
                handle,
                rel_path,
                is_dir,
                rights_base,
                ..
            }) => {
                if *is_dir {
                    return Ok(Errno::IsDir.as_i32());
                }
                let m = &state.mounts[*mount_idx];
                (
                    *mount_idx,
                    m.mount_id,
                    *handle,
                    rel_path.clone(),
                    m.writable,
                    (*rights_base & rights::FD_FILESTAT_SET_SIZE) != 0,
                )
            }
            Some(FdEntry::Preopen { .. }) => return Ok(Errno::IsDir.as_i32()),
            Some(_) | None => return Ok(Errno::Badf.as_i32()),
        }
    };
    if !writable {
        let e = record_mount_rofs(
            caller.data_mut().wasi_mut(),
            mount_idx,
            "set_size",
            vec![rel_path],
        );
        return Ok(e.as_i32());
    }
    if !has_right {
        return Ok(Errno::Badf.as_i32());
    }
    let req = FsRequest::SetSize {
        mount_id,
        handle,
        size,
    };
    match dispatch_fs(caller, mount_idx, req, vec![rel_path], true).await? {
        Ok(_) => {
            if let Some(FdEntry::File { dirty, .. }) = caller.data_mut().wasi_mut().fds.get_mut(&fd)
            {
                *dirty = true;
            }
            Ok(Errno::Success.as_i32())
        }
        Err(e) => Ok(e.as_i32()),
    }
}

async fn handle_fd_filestat_set_times<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    atim: u64,
    mtim: u64,
    fst_flags: u16,
) -> WasmtimeResult<i32> {
    let (a_spec, m_spec) = match parse_time_specs(atim, mtim, fst_flags) {
        Ok(specs) => specs,
        Err(e) => return Ok(e.as_i32()),
    };
    let (mount_idx, mount_id, handle, path_opt, rel_path, writable) = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            Some(FdEntry::File {
                mount_idx,
                handle,
                rel_path,
                ..
            }) => {
                let m = &state.mounts[*mount_idx];
                (
                    *mount_idx,
                    m.mount_id,
                    Some(*handle),
                    None,
                    rel_path.clone(),
                    m.writable,
                )
            }
            Some(FdEntry::Preopen { mount_idx, .. }) => {
                let m = &state.mounts[*mount_idx];
                (
                    *mount_idx,
                    m.mount_id,
                    None,
                    Some(String::new()),
                    String::new(),
                    m.writable,
                )
            }
            Some(_) | None => return Ok(Errno::Badf.as_i32()),
        }
    };
    if !writable {
        let e = record_mount_rofs(
            caller.data_mut().wasi_mut(),
            mount_idx,
            "set_times",
            vec![rel_path],
        );
        return Ok(e.as_i32());
    }
    let req = FsRequest::SetTimes {
        mount_id,
        path: path_opt,
        handle,
        follow_symlinks: true,
        atim: a_spec,
        mtim: m_spec,
    };
    match dispatch_fs(caller, mount_idx, req, vec![rel_path], true).await? {
        Ok(_) => Ok(Errno::Success.as_i32()),
        Err(e) => Ok(e.as_i32()),
    }
}

// ---------------------------------------------------------------------------
// Lifecycle handlers: advise, allocate, close, renumber, sync
// ---------------------------------------------------------------------------

fn handle_fd_advise(state: &WasiState, fd: u32, advice: u32) -> i32 {
    if advice > 5 {
        return Errno::Inval.as_i32();
    }
    match state.fds.get(&fd) {
        Some(FdEntry::File { is_dir: false, .. }) => Errno::Success.as_i32(),
        Some(FdEntry::File { is_dir: true, .. } | FdEntry::Preopen { .. }) => Errno::Badf.as_i32(),
        Some(_) => Errno::SPipe.as_i32(),
        None => Errno::Badf.as_i32(),
    }
}

async fn handle_fd_allocate<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    offset: u64,
    len: u64,
) -> WasmtimeResult<i32> {
    let Some(end) = offset.checked_add(len) else {
        return Ok(Errno::Fbig.as_i32());
    };
    let (mount_idx, mount_id, handle, rel_path, writable, has_write) = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            Some(FdEntry::File {
                mount_idx,
                handle,
                rel_path,
                is_dir,
                rights_base,
                ..
            }) => {
                if *is_dir {
                    return Ok(Errno::IsDir.as_i32());
                }
                let m = &state.mounts[*mount_idx];
                (
                    *mount_idx,
                    m.mount_id,
                    *handle,
                    rel_path.clone(),
                    m.writable,
                    (*rights_base & rights::FD_ALLOCATE) != 0,
                )
            }
            Some(FdEntry::Preopen { .. }) => return Ok(Errno::IsDir.as_i32()),
            Some(_) | None => return Ok(Errno::Badf.as_i32()),
        }
    };
    if !writable {
        let e = record_mount_rofs(
            caller.data_mut().wasi_mut(),
            mount_idx,
            "set_size",
            vec![rel_path],
        );
        return Ok(e.as_i32());
    }
    if !has_write {
        return Ok(Errno::Badf.as_i32());
    }
    let stat_req = FsRequest::StatHandle { mount_id, handle };
    let stat = match dispatch_fs(caller, mount_idx, stat_req, vec![rel_path.clone()], false).await?
    {
        Ok(FsReply::Stat(st)) => st,
        Ok(_) => return Ok(Errno::Io.as_i32()),
        Err(e) => return Ok(e.as_i32()),
    };
    if end > stat.size {
        let req = FsRequest::SetSize {
            mount_id,
            handle,
            size: end,
        };
        if let Err(e) = dispatch_fs(caller, mount_idx, req, vec![rel_path], true).await? {
            return Ok(e.as_i32());
        }
        if let Some(FdEntry::File { dirty, .. }) = caller.data_mut().wasi_mut().fds.get_mut(&fd) {
            *dirty = true;
        }
    }
    Ok(Errno::Success.as_i32())
}

async fn handle_fd_close<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
) -> WasmtimeResult<i32> {
    let removed = caller.data_mut().wasi_mut().fds.remove(&fd);
    match removed {
        None => Ok(Errno::Badf.as_i32()),
        Some(FdEntry::Stdin { .. } | FdEntry::Stdout { .. } | FdEntry::Stderr { .. }) => {
            Ok(Errno::Success.as_i32())
        }
        Some(FdEntry::Preopen {
            mount_idx,
            dir_handle,
            ..
        }) => {
            if let Some(handle) = dir_handle {
                let mount_id = caller.data().wasi().mounts[mount_idx].mount_id;
                let req = FsRequest::Close {
                    mount_id,
                    handle,
                    commit: false,
                    at_exit: false,
                };
                let _ = dispatch_fs(caller, mount_idx, req, vec![], false).await?;
            }
            Ok(Errno::Success.as_i32())
        }
        Some(FdEntry::File {
            mount_idx,
            handle,
            rel_path,
            ..
        }) => {
            let mount_id = caller.data().wasi().mounts[mount_idx].mount_id;
            let req = FsRequest::Close {
                mount_id,
                handle,
                commit: true,
                at_exit: false,
            };
            match dispatch_fs(caller, mount_idx, req, vec![rel_path], false).await? {
                Ok(_) => Ok(Errno::Success.as_i32()),
                Err(e) => Ok(e.as_i32()),
            }
        }
    }
}

async fn handle_fd_renumber<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    from_fd: u32,
    to_fd: u32,
) -> WasmtimeResult<i32> {
    if !caller.data().wasi().fds.contains_key(&from_fd) {
        return Ok(Errno::Badf.as_i32());
    }
    if from_fd == to_fd {
        return Ok(Errno::Success.as_i32());
    }
    if let Some(existing_to) = caller.data_mut().wasi_mut().fds.remove(&to_fd) {
        close_displaced_entry(caller, existing_to).await?;
    }
    if let Some(entry) = caller.data_mut().wasi_mut().fds.remove(&from_fd) {
        caller.data_mut().wasi_mut().fds.insert(to_fd, entry);
    }
    Ok(Errno::Success.as_i32())
}

async fn close_displaced_entry<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    entry: FdEntry,
) -> WasmtimeResult<()> {
    match entry {
        FdEntry::File {
            mount_idx,
            handle,
            rel_path,
            ..
        } => {
            let mount_id = caller.data().wasi().mounts[mount_idx].mount_id;
            let req = FsRequest::Close {
                mount_id,
                handle,
                commit: true,
                at_exit: false,
            };
            let _ = dispatch_fs(caller, mount_idx, req, vec![rel_path], false).await?;
        }
        FdEntry::Preopen {
            mount_idx,
            dir_handle: Some(handle),
            ..
        } => {
            let mount_id = caller.data().wasi().mounts[mount_idx].mount_id;
            let req = FsRequest::Close {
                mount_id,
                handle,
                commit: false,
                at_exit: false,
            };
            let _ = dispatch_fs(caller, mount_idx, req, vec![], false).await?;
        }
        _ => {}
    }
    Ok(())
}

async fn handle_sync<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    data_only: bool,
) -> WasmtimeResult<i32> {
    let (mount_idx, mount_id, handle, rel_path, writable) = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            None => return Ok(Errno::Badf.as_i32()),
            Some(FdEntry::Stdin { .. } | FdEntry::Stdout { .. } | FdEntry::Stderr { .. }) => {
                return Ok(Errno::Inval.as_i32());
            }
            Some(FdEntry::Preopen { .. }) => return Ok(Errno::Success.as_i32()),
            Some(FdEntry::File {
                mount_idx,
                handle,
                rel_path,
                ..
            }) => {
                let m = &state.mounts[*mount_idx];
                (
                    *mount_idx,
                    m.mount_id,
                    *handle,
                    rel_path.clone(),
                    m.writable,
                )
            }
        }
    };
    if !writable {
        let e = record_mount_rofs(
            caller.data_mut().wasi_mut(),
            mount_idx,
            "sync",
            vec![rel_path],
        );
        return Ok(e.as_i32());
    }
    let req = FsRequest::Sync {
        mount_id,
        handle,
        data_only,
    };
    match dispatch_fs(caller, mount_idx, req, vec![rel_path], false).await? {
        Ok(_) => {
            if let Some(FdEntry::File { dirty, .. }) = caller.data_mut().wasi_mut().fds.get_mut(&fd)
            {
                *dirty = false;
            }
            Ok(Errno::Success.as_i32())
        }
        Err(e) => Ok(e.as_i32()),
    }
}

// ---------------------------------------------------------------------------
// I/O handlers: read, write, seek, tell, readdir
// ---------------------------------------------------------------------------

enum ReadSource {
    Stdin,
    File {
        mount_idx: usize,
        mount_id: u32,
        handle: FsHandle,
        read_off: u64,
        rel_path: String,
    },
}

fn resolve_read_source(
    state: &WasiState,
    fd: u32,
    explicit_offset: Option<u64>,
) -> Result<ReadSource, Errno> {
    match state.fds.get(&fd) {
        None => Err(Errno::Badf),
        Some(FdEntry::Stdin { rights_base, .. }) => {
            if explicit_offset.is_some() {
                return Err(Errno::SPipe);
            }
            if (*rights_base & rights::FD_READ) == 0 {
                return Err(Errno::Badf);
            }
            Ok(ReadSource::Stdin)
        }
        Some(FdEntry::Stdout { .. } | FdEntry::Stderr { .. }) => Err(Errno::Badf),
        Some(FdEntry::Preopen { .. }) => Err(Errno::IsDir),
        Some(FdEntry::File {
            mount_idx,
            handle,
            rel_path,
            is_dir,
            offset,
            rights_base,
            ..
        }) => {
            if *is_dir {
                return Err(Errno::IsDir);
            }
            if (*rights_base & rights::FD_READ) == 0 {
                return Err(Errno::Badf);
            }
            Ok(ReadSource::File {
                mount_idx: *mount_idx,
                mount_id: state.mounts[*mount_idx].mount_id,
                handle: *handle,
                read_off: explicit_offset.unwrap_or(*offset),
                rel_path: rel_path.clone(),
            })
        }
    }
}

async fn handle_read<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    iovs_ptr: u32,
    iovs_len: u32,
    explicit_offset: Option<u64>,
    nread_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    check_align(nread_ptr, 4, "nread")?;
    let iovecs = match read_iovecs(caller, mem, iovs_ptr, iovs_len)? {
        Ok(v) => v,
        Err(e) => return Ok(e.as_i32()),
    };
    let source = match resolve_read_source(caller.data().wasi(), fd, explicit_offset) {
        Ok(src) => src,
        Err(e) => return Ok(e.as_i32()),
    };
    let capped = iovecs
        .iter()
        .fold(0usize, |acc, &(_, l)| acc.saturating_add(l))
        .min(PREAD_CHUNK_BYTES);

    match source {
        ReadSource::Stdin => {
            let chunk = caller.data_mut().wasi_mut().read_stdin(capped).to_vec();
            let written = scatter_to_iovecs(caller, mem, &iovecs, &chunk);
            if let Err(e) = write_u32(caller, mem, nread_ptr, written as u32, "nread")? {
                return Ok(e.as_i32());
            }
            Ok(Errno::Success.as_i32())
        }
        ReadSource::File {
            mount_idx,
            mount_id,
            handle,
            read_off,
            rel_path,
        } => {
            if capped == 0 {
                if let Err(e) = write_u32(caller, mem, nread_ptr, 0, "nread")? {
                    return Ok(e.as_i32());
                }
                return Ok(Errno::Success.as_i32());
            }
            let req = FsRequest::ReadAt {
                mount_id,
                handle,
                offset: read_off,
                max_bytes: capped,
            };
            let bytes = match dispatch_fs(caller, mount_idx, req, vec![rel_path], false).await? {
                Ok(FsReply::Bytes(b)) => b,
                Ok(_) => return Ok(Errno::Io.as_i32()),
                Err(e) => return Ok(e.as_i32()),
            };
            let nread = scatter_to_iovecs(caller, mem, &iovecs, &bytes);
            if explicit_offset.is_none()
                && let Some(FdEntry::File { offset, .. }) =
                    caller.data_mut().wasi_mut().fds.get_mut(&fd)
            {
                *offset = offset.saturating_add(nread as u64);
            }
            if let Err(e) = write_u32(caller, mem, nread_ptr, nread as u32, "nread")? {
                return Ok(e.as_i32());
            }
            Ok(Errno::Success.as_i32())
        }
    }
}

struct FileWriteTarget {
    mount_idx: usize,
    mount_id: u32,
    handle: FsHandle,
    rel_path: String,
    target: WriteTarget,
}

enum WriteDest {
    Stdio(OutputStream),
    File(FileWriteTarget),
}

enum WriteLookup {
    Stdio(OutputStream),
    MountRofs(usize, String),
    File(FileWriteTarget),
}

fn resolve_write_dest(
    state: &mut WasiState,
    fd: u32,
    explicit_offset: Option<u64>,
) -> Result<WriteDest, Errno> {
    let lookup = match state.fds.get(&fd) {
        None => return Err(Errno::Badf),
        Some(FdEntry::Stdin { .. }) => {
            return Err(if explicit_offset.is_some() {
                Errno::SPipe
            } else {
                Errno::Badf
            });
        }
        Some(
            entry @ (FdEntry::Stdout { rights_base, .. } | FdEntry::Stderr { rights_base, .. }),
        ) => {
            if explicit_offset.is_some() {
                return Err(Errno::SPipe);
            }
            if (*rights_base & rights::FD_WRITE) == 0 {
                return Err(Errno::Badf);
            }
            let stream = match entry {
                FdEntry::Stdout { .. } => OutputStream::Stdout,
                _ => OutputStream::Stderr,
            };
            WriteLookup::Stdio(stream)
        }
        Some(FdEntry::Preopen { .. }) => return Err(Errno::IsDir),
        Some(FdEntry::File {
            mount_idx,
            handle,
            rel_path,
            is_dir,
            offset,
            rights_base,
            fd_flags,
            ..
        }) => {
            if *is_dir {
                return Err(Errno::IsDir);
            }
            let m = &state.mounts[*mount_idx];
            if (*rights_base & rights::FD_WRITE) == 0 {
                return Err(Errno::Badf);
            } else if !m.writable {
                WriteLookup::MountRofs(*mount_idx, rel_path.clone())
            } else {
                let target = match explicit_offset {
                    Some(off) => WriteTarget::At(off),
                    None if fd_flags.append => WriteTarget::Append,
                    None => WriteTarget::At(*offset),
                };
                WriteLookup::File(FileWriteTarget {
                    mount_idx: *mount_idx,
                    mount_id: m.mount_id,
                    handle: *handle,
                    rel_path: rel_path.clone(),
                    target,
                })
            }
        }
    };

    match lookup {
        WriteLookup::Stdio(s) => Ok(WriteDest::Stdio(s)),
        WriteLookup::MountRofs(idx, rel_path) => {
            Err(record_mount_rofs(state, idx, "write", vec![rel_path]))
        }
        WriteLookup::File(f) => Ok(WriteDest::File(f)),
    }
}

async fn handle_write<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    iovs_ptr: u32,
    iovs_len: u32,
    explicit_offset: Option<u64>,
    nwritten_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    check_align(nwritten_ptr, 4, "nwritten")?;
    let iovecs = match read_iovecs(caller, mem, iovs_ptr, iovs_len)? {
        Ok(v) => v,
        Err(e) => return Ok(e.as_i32()),
    };
    let dest = match resolve_write_dest(caller.data_mut().wasi_mut(), fd, explicit_offset) {
        Ok(d) => d,
        Err(e) => return Ok(e.as_i32()),
    };
    // Copy only after validating descriptor and writability, capped to a single bounded chunk.
    let payload = gather_from_iovecs(caller, mem, &iovecs, PREAD_CHUNK_BYTES);
    match dest {
        WriteDest::Stdio(stream) => write_stdio(caller, mem, stream, payload, nwritten_ptr).await,
        WriteDest::File(file) => {
            write_file(
                caller,
                mem,
                fd,
                file,
                payload,
                explicit_offset,
                nwritten_ptr,
            )
            .await
        }
    }
}

async fn write_stdio<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    mem: Memory,
    stream: OutputStream,
    payload: Vec<u8>,
    nwritten_ptr: u32,
) -> WasmtimeResult<i32> {
    let total_len = payload.len() as u32;
    let should_stream = match stream {
        OutputStream::Stdout => caller.data_mut().wasi_mut().push_stdout(&payload),
        OutputStream::Stderr => caller.data_mut().wasi_mut().push_stderr(&payload),
    };
    if should_stream && !payload.is_empty() {
        let req = WasiHostRequest::OutputFlush {
            stream,
            bytes: payload,
        };
        let reply = yield_to_host(caller, req).await;
        caller.data().check_interrupted()?;
        if let WasiHostReply::OutputFlushed { broken_pipe: true } = reply {
            return Ok(Errno::Pipe.as_i32());
        }
    }
    if let Err(e) = write_u32(caller, mem, nwritten_ptr, total_len, "nwritten")? {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

async fn write_file<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    mem: Memory,
    fd: u32,
    file: FileWriteTarget,
    payload: Vec<u8>,
    explicit_offset: Option<u64>,
    nwritten_ptr: u32,
) -> WasmtimeResult<i32> {
    let req = FsRequest::Write {
        mount_id: file.mount_id,
        handle: file.handle,
        target: file.target,
        data: payload,
    };
    let written = match dispatch_fs(caller, file.mount_idx, req, vec![file.rel_path], true).await? {
        Ok(FsReply::Written(n)) => n,
        Ok(_) => return Ok(Errno::Io.as_i32()),
        Err(e) => return Ok(e.as_i32()),
    };
    if explicit_offset.is_none() {
        let append_end = if matches!(file.target, WriteTarget::Append) {
            match dispatch_raw(
                caller,
                file.mount_idx,
                FsRequest::StatHandle {
                    mount_id: file.mount_id,
                    handle: file.handle,
                },
            )
            .await
            {
                Ok(FsReply::Stat(st)) => Some(st.size),
                _ => None,
            }
        } else {
            None
        };
        if let Some(FdEntry::File { offset, dirty, .. }) =
            caller.data_mut().wasi_mut().fds.get_mut(&fd)
        {
            *offset = append_end.unwrap_or_else(|| offset.saturating_add(written));
            *dirty = true;
        }
    } else if let Some(FdEntry::File { dirty, .. }) = caller.data_mut().wasi_mut().fds.get_mut(&fd)
    {
        *dirty = true;
    }
    if let Err(e) = write_u32(caller, mem, nwritten_ptr, written as u32, "nwritten")? {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

async fn handle_fd_seek<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    offset: i64,
    whence_raw: u8,
    newoffset_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    check_align(newoffset_ptr, 8, "newoffset")?;
    let (mount_idx, mount_id, handle, cur_off, rel_path) = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            None => return Ok(Errno::Badf.as_i32()),
            Some(FdEntry::Stdin { .. } | FdEntry::Stdout { .. } | FdEntry::Stderr { .. }) => {
                return Ok(Errno::SPipe.as_i32());
            }
            Some(FdEntry::Preopen { .. }) => return Ok(Errno::Badf.as_i32()),
            Some(FdEntry::File {
                mount_idx,
                handle,
                rel_path,
                is_dir,
                offset: off,
                rights_base,
                ..
            }) => {
                if *is_dir || (*rights_base & rights::FD_SEEK) == 0 {
                    return Ok(Errno::Badf.as_i32());
                }
                let mount_id = state.mounts[*mount_idx].mount_id;
                (*mount_idx, mount_id, *handle, *off, rel_path.clone())
            }
        }
    };
    let new_off = match whence_raw {
        whence::SET => match u64::try_from(offset) {
            Ok(v) => v,
            Err(_) => return Ok(Errno::Inval.as_i32()),
        },
        whence::CUR => match cur_off.checked_add_signed(offset) {
            Some(v) => v,
            None => return Ok(Errno::Inval.as_i32()),
        },
        whence::END => {
            let req = FsRequest::StatHandle { mount_id, handle };
            let stat = match dispatch_fs(caller, mount_idx, req, vec![rel_path], false).await? {
                Ok(FsReply::Stat(st)) => st,
                Ok(_) => return Ok(Errno::Io.as_i32()),
                Err(e) => return Ok(e.as_i32()),
            };
            match stat.size.checked_add_signed(offset) {
                Some(v) => v,
                None => return Ok(Errno::Inval.as_i32()),
            }
        }
        _ => return Ok(Errno::Inval.as_i32()),
    };
    if let Some(FdEntry::File { offset: off, .. }) = caller.data_mut().wasi_mut().fds.get_mut(&fd) {
        *off = new_off;
    }
    if let Err(e) = write_u64(caller, mem, newoffset_ptr, new_off, "newoffset")? {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

fn handle_fd_tell<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    offset_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    check_align(offset_ptr, 8, "offset")?;
    let off = match caller.data().wasi().fds.get(&fd) {
        None => return Ok(Errno::Badf.as_i32()),
        Some(FdEntry::Stdin { .. } | FdEntry::Stdout { .. } | FdEntry::Stderr { .. }) => {
            return Ok(Errno::SPipe.as_i32());
        }
        Some(FdEntry::Preopen { .. }) => return Ok(Errno::Badf.as_i32()),
        Some(FdEntry::File {
            is_dir,
            offset,
            rights_base,
            ..
        }) => {
            if *is_dir || (*rights_base & rights::FD_TELL) == 0 {
                return Ok(Errno::Badf.as_i32());
            }
            *offset
        }
    };
    if let Err(e) = write_u64(caller, mem, offset_ptr, off, "offset")? {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

struct ReaddirHandle {
    mount_idx: usize,
    mount_id: u32,
    handle: FsHandle,
    dir_ino: u64,
    rel_path: String,
}

async fn ensure_readdir_handle<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
) -> WasmtimeResult<Result<ReaddirHandle, Errno>> {
    let preopen_open = {
        let state = caller.data().wasi();
        match state.fds.get(&fd) {
            None => return Ok(Err(Errno::Badf)),
            Some(FdEntry::Stdin { .. } | FdEntry::Stdout { .. } | FdEntry::Stderr { .. }) => {
                return Ok(Err(Errno::NotDir));
            }
            Some(FdEntry::File {
                mount_idx,
                handle,
                ino,
                rel_path,
                is_dir,
                rights_base,
                ..
            }) => {
                if !*is_dir {
                    return Ok(Err(Errno::NotDir));
                }
                if (*rights_base & rights::FD_READDIR) == 0 {
                    return Ok(Err(Errno::NotCapable));
                }
                return Ok(Ok(ReaddirHandle {
                    mount_idx: *mount_idx,
                    mount_id: state.mounts[*mount_idx].mount_id,
                    handle: *handle,
                    dir_ino: *ino,
                    rel_path: rel_path.clone(),
                }));
            }
            Some(FdEntry::Preopen {
                mount_idx,
                rights_base,
                dir_handle,
                ..
            }) => {
                if (*rights_base & rights::FD_READDIR) == 0 {
                    return Ok(Err(Errno::NotCapable));
                }
                let mount_id = state.mounts[*mount_idx].mount_id;
                if let Some(h) = *dir_handle {
                    return Ok(Ok(ReaddirHandle {
                        mount_idx: *mount_idx,
                        mount_id,
                        handle: h,
                        dir_ino: 1,
                        rel_path: String::new(),
                    }));
                }
                (*mount_idx, mount_id)
            }
        }
    };
    open_preopen_dir_handle(caller, fd, preopen_open.0, preopen_open.1).await
}

async fn open_preopen_dir_handle<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    mount_idx: usize,
    mount_id: u32,
) -> WasmtimeResult<Result<ReaddirHandle, Errno>> {
    let req = FsRequest::Open {
        mount_id,
        path: String::new(),
        folder_only: true,
        follow_symlinks: true,
        open_flags: OpenFlags {
            directory: true,
            ..OpenFlags::default()
        },
        access: AccessMode::ReadOnly,
        fd_flags: FdFlags::default(),
    };
    let opened = match dispatch_fs(caller, mount_idx, req, vec![String::new()], false).await? {
        Ok(FsReply::Opened(o)) => o,
        Ok(_) => return Ok(Err(Errno::Io)),
        Err(e) => return Ok(Err(e)),
    };
    if let Some(FdEntry::Preopen { dir_handle, .. }) = caller.data_mut().wasi_mut().fds.get_mut(&fd)
    {
        *dir_handle = Some(opened.handle);
    }
    Ok(Ok(ReaddirHandle {
        mount_idx,
        mount_id,
        handle: opened.handle,
        dir_ino: opened.stat.ino,
        rel_path: String::new(),
    }))
}

async fn next_readdir_entry<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    dir: &ReaddirHandle,
    cookie: u64,
    sort_readdir: bool,
) -> WasmtimeResult<Result<Option<DirEntry>, Errno>> {
    let cached = dir_stream_ref(caller.data().wasi(), fd).and_then(|s| {
        if s.is_eof(cookie) {
            Some(None)
        } else {
            s.cached_entry(cookie).cloned().map(Some)
        }
    });
    if let Some(entry_opt) = cached {
        return Ok(Ok(entry_opt));
    }
    if sort_readdir {
        let mut all_entries: Vec<DirEntry> = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let req = FsRequest::ReaddirPage {
                mount_id: dir.mount_id,
                handle: dir.handle,
                cursor: cursor.clone(),
                max_entries: READDIR_PAGE_SIZE,
            };
            let page = match dispatch_fs(
                caller,
                dir.mount_idx,
                req,
                vec![dir.rel_path.clone()],
                false,
            )
            .await?
            {
                Ok(FsReply::DirPage(p)) => p,
                Ok(_) => return Ok(Err(Errno::Io)),
                Err(e) => return Ok(Err(e)),
            };
            let page_empty = page.entries.is_empty();
            all_entries.extend(page.entries);
            match page.next_cursor {
                Some(next) if !page_empty => cursor = Some(next),
                _ => break,
            }
        }
        all_entries.sort_by(|a, b| a.name.cmp(&b.name));
        if let Some(stream) = dir_stream_mut(caller.data_mut().wasi_mut(), fd) {
            stream.store_complete_listing(all_entries);
        }
        return Ok(Ok(
            dir_stream_ref(caller.data().wasi(), fd).and_then(|s| s.cached_entry(cookie).cloned())
        ));
    }
    let fetch_plan =
        dir_stream_ref(caller.data().wasi(), fd).and_then(|s| s.cursor_for_fetch(cookie));
    let Some((start_cookie, cursor)) = fetch_plan else {
        return Ok(Ok(None));
    };
    let req = FsRequest::ReaddirPage {
        mount_id: dir.mount_id,
        handle: dir.handle,
        cursor,
        max_entries: READDIR_PAGE_SIZE,
    };
    let page = match dispatch_fs(
        caller,
        dir.mount_idx,
        req,
        vec![dir.rel_path.clone()],
        false,
    )
    .await?
    {
        Ok(FsReply::DirPage(p)) => p,
        Ok(_) => return Ok(Err(Errno::Io)),
        Err(e) => return Ok(Err(e)),
    };
    if let Some(stream) = dir_stream_mut(caller.data_mut().wasi_mut(), fd) {
        stream.store_page(start_cookie, page.entries, page.next_cursor);
    }
    Ok(Ok(
        dir_stream_ref(caller.data().wasi(), fd).and_then(|s| s.cached_entry(cookie).cloned())
    ))
}

async fn handle_readdir<T: WasiHostAccess>(
    caller: &mut Caller<'_, T>,
    fd: u32,
    buf_ptr: u32,
    buf_len: usize,
    cookie: u64,
    bufused_ptr: u32,
) -> WasmtimeResult<i32> {
    let mem = get_memory(caller)?;
    check_align(bufused_ptr, 4, "bufused")?;
    let buf_range = match check_bounds(mem.data(&*caller).len(), buf_ptr, buf_len) {
        Ok(r) => r,
        Err(e) => return Ok(e.as_i32()),
    };
    let dir = match ensure_readdir_handle(caller, fd).await? {
        Ok(h) => h,
        Err(e) => return Ok(e.as_i32()),
    };
    if cookie == 0
        && let Some(stream) = dir_stream_mut(caller.data_mut().wasi_mut(), fd)
    {
        stream.reset();
    }

    let sort_readdir = caller.data().wasi().determinism().sort_readdir();
    let mut out = Vec::with_capacity(buf_len.min(4096));
    let mut cur_cookie = cookie;

    while out.len() < buf_len {
        let encoded = if cur_cookie == 0 {
            encode_dirent(1, dir.dir_ino, FileType::Directory, ".")
        } else if cur_cookie == 1 {
            encode_dirent(2, dir.dir_ino, FileType::Directory, "..")
        } else {
            let entry = match next_readdir_entry(caller, fd, &dir, cur_cookie, sort_readdir).await?
            {
                Ok(Some(e)) => e,
                Ok(None) => break,
                Err(e) => return Ok(e.as_i32()),
            };
            encode_dirent(cur_cookie + 1, entry.ino, entry.file_type, &entry.name)
        };
        let room = buf_len - out.len();
        if encoded.len() <= room {
            out.extend_from_slice(&encoded);
            cur_cookie += 1;
        } else {
            // Write partial trailing entry up to `buf_len` so `bufused == buf_len` signals
            // more directory entries to libc callers.
            out.extend_from_slice(&encoded[..room]);
            break;
        }
    }

    let used = out.len();
    mem.data_mut(&mut *caller)[buf_range.start..buf_range.start + used].copy_from_slice(&out);
    if let Err(e) = write_u32(caller, mem, bufused_ptr, used as u32, "bufused")? {
        return Ok(e.as_i32());
    }
    Ok(Errno::Success.as_i32())
}

fn dir_stream_ref(state: &WasiState, fd: u32) -> Option<&DirStreamState> {
    match state.fds.get(&fd) {
        Some(FdEntry::File { dir_stream, .. }) | Some(FdEntry::Preopen { dir_stream, .. }) => {
            Some(dir_stream)
        }
        _ => None,
    }
}

fn dir_stream_mut(state: &mut WasiState, fd: u32) -> Option<&mut DirStreamState> {
    match state.fds.get_mut(&fd) {
        Some(FdEntry::File { dir_stream, .. }) | Some(FdEntry::Preopen { dir_stream, .. }) => {
            Some(dir_stream)
        }
        _ => None,
    }
}
