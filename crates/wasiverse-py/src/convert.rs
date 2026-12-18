#![deny(unsafe_code)]
//! Type conversions between Python objects and `wasiverse-core` / `wasiverse-wasi-p1` types,
//! plus deterministic `CoreError` to typed Python exception mapping.

use pyo3::exceptions::{PyOSError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};
use wasiverse_core::error::CoreError;
use wasiverse_core::snapshot::SnapshotOrigin;
use wasiverse_core::step::{HostRequest, RunOutput};
use wasiverse_wasi_p1::{
    AccessMode, DirEntry, DirPage, Errno, FdFlags, FileRecord, FileStat, FileType, FsError,
    FsReply, FsRequest, OpenFlags, OpenedHandle, OutputStream, TimeSpec, WriteTarget,
};

use crate::{
    NativeArtifactsMissing, NativeSessionEnded, NativeSnapshotFailed, NativeSnapshotMismatch,
};

/// Map every `CoreError` variant deterministically to its promised Python exception type.
pub fn core_err_to_py(err: CoreError) -> PyErr {
    match err {
        CoreError::InvalidGrant(msg) => PyValueError::new_err(msg),
        CoreError::InvalidCwd(msg) => PyValueError::new_err(msg),
        CoreError::SnapshotMismatch(msg) => NativeSnapshotMismatch::new_err(msg),
        CoreError::SnapshotFailed {
            reason,
            message,
            output,
        } => {
            if let Some(out) = output {
                Python::with_gil(|py| match run_output_to_py(py, *out) {
                    Ok(d) => NativeSnapshotFailed::new_err((message, reason, d)),
                    Err(_) => NativeSnapshotFailed::new_err((message, reason)),
                })
            } else {
                NativeSnapshotFailed::new_err((message, reason))
            }
        }
        CoreError::SessionEnded { reason } => NativeSessionEnded::new_err(reason),
        CoreError::Artifact(msg) => NativeArtifactsMissing::new_err(msg),
        CoreError::Io(e) => PyOSError::new_err(e.to_string()),
        CoreError::EngineConfig(msg) => PyValueError::new_err(msg),
        CoreError::PoolExhausted => {
            crate::NativePoolExhausted::new_err(CoreError::PoolExhausted.to_string())
        }
        other => PyRuntimeError::new_err(other.to_string()),
    }
}

pub fn host_request_to_py(py: Python<'_>, req: HostRequest) -> PyResult<PyObject> {
    let d = PyDict::new(py);
    match req {
        HostRequest::ToolCall { frame } => {
            d.set_item("kind", "tool_call")?;
            d.set_item("frame", PyBytes::new(py, &frame))?;
        }
        HostRequest::ToolCallOversize { len } => {
            d.set_item("kind", "tool_call_oversize")?;
            d.set_item("length", len)?;
        }
        HostRequest::OutputFlush { stream, bytes } => {
            d.set_item("kind", "output_flush")?;
            let s = match stream {
                OutputStream::Stdout => "stdout",
                OutputStream::Stderr => "stderr",
            };
            d.set_item("stream", s)?;
            d.set_item("data", PyBytes::new(py, &bytes))?;
        }
        HostRequest::Sleep { duration_ns } => {
            d.set_item("kind", "sleep")?;
            d.set_item("duration_ns", duration_ns)?;
        }
        HostRequest::ClockTimeGet {
            clock_id,
            precision,
        } => {
            d.set_item("kind", "clock_time_get")?;
            d.set_item("clock_id", clock_id)?;
            d.set_item("precision", precision)?;
        }
        HostRequest::RandomGet { len } => {
            d.set_item("kind", "random_get")?;
            d.set_item("length", len)?;
        }
        HostRequest::Fs(fs_req) => {
            d.set_item("kind", "fs")?;
            populate_fs_request(py, &d, fs_req)?;
        }
    }
    Ok(d.into_any().unbind())
}

fn populate_fs_request(py: Python<'_>, d: &Bound<'_, PyDict>, req: FsRequest) -> PyResult<()> {
    d.set_item("op", req.method_name())?;
    match req {
        FsRequest::Open {
            mount_id,
            path,
            folder_only,
            follow_symlinks,
            open_flags,
            access,
            fd_flags,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("path", path)?;
            d.set_item("folder_only", folder_only)?;
            d.set_item("follow_symlinks", follow_symlinks)?;
            d.set_item("create", open_flags.create)?;
            d.set_item("directory", open_flags.directory)?;
            d.set_item("exclusive", open_flags.exclusive)?;
            d.set_item("truncate", open_flags.truncate)?;
            d.set_item(
                "access",
                match access {
                    AccessMode::ReadOnly => "ro",
                    AccessMode::WriteOnly => "wo",
                    AccessMode::ReadWrite => "rw",
                },
            )?;
            d.set_item("append", fd_flags.append)?;
        }
        FsRequest::ReadAt { .. }
        | FsRequest::Write { .. }
        | FsRequest::SetSize { .. }
        | FsRequest::SetFlags { .. } => populate_fs_handle_io_request(py, d, req)?,
        FsRequest::StatHandle { .. }
        | FsRequest::Sync { .. }
        | FsRequest::Close { .. }
        | FsRequest::ReaddirPage { .. } => populate_fs_handle_meta_request(d, req)?,
        other => populate_fs_path_request(d, other)?,
    }
    Ok(())
}

fn populate_fs_handle_io_request(
    py: Python<'_>,
    d: &Bound<'_, PyDict>,
    req: FsRequest,
) -> PyResult<()> {
    match req {
        FsRequest::ReadAt {
            mount_id,
            handle,
            offset,
            max_bytes,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
            d.set_item("offset", offset)?;
            d.set_item("max_bytes", max_bytes)?;
        }
        FsRequest::Write {
            mount_id,
            handle,
            target,
            data,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
            match target {
                WriteTarget::At(off) => {
                    d.set_item("append", false)?;
                    d.set_item("offset", off)?;
                }
                WriteTarget::Append => {
                    d.set_item("append", true)?;
                    d.set_item("offset", py.None())?;
                }
            }
            d.set_item("data", PyBytes::new(py, &data))?;
        }
        FsRequest::SetSize {
            mount_id,
            handle,
            size,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
            d.set_item("size", size)?;
        }
        FsRequest::SetFlags {
            mount_id,
            handle,
            fd_flags,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
            d.set_item("append", fd_flags.append)?;
            d.set_item("nonblock", fd_flags.nonblock)?;
        }
        _ => {}
    }
    Ok(())
}

fn populate_fs_handle_meta_request(d: &Bound<'_, PyDict>, req: FsRequest) -> PyResult<()> {
    match req {
        FsRequest::StatHandle { mount_id, handle } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
        }
        FsRequest::Sync {
            mount_id,
            handle,
            data_only,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
            d.set_item("data_only", data_only)?;
        }
        FsRequest::Close {
            mount_id,
            handle,
            commit,
            at_exit,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
            d.set_item("commit", commit)?;
            d.set_item("at_exit", at_exit)?;
        }
        FsRequest::ReaddirPage {
            mount_id,
            handle,
            cursor,
            max_entries,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("handle", handle)?;
            d.set_item("cursor", cursor)?;
            d.set_item("max_entries", max_entries)?;
        }
        _ => {}
    }
    Ok(())
}

fn populate_fs_path_request(d: &Bound<'_, PyDict>, req: FsRequest) -> PyResult<()> {
    match req {
        FsRequest::StatPath {
            mount_id,
            path,
            follow_symlinks,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("path", path)?;
            d.set_item("follow_symlinks", follow_symlinks)?;
        }
        FsRequest::Mkdir { mount_id, path }
        | FsRequest::Unlink { mount_id, path }
        | FsRequest::Rmdir { mount_id, path }
        | FsRequest::Readlink { mount_id, path } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("path", path)?;
        }
        FsRequest::Rename {
            mount_id,
            old_path,
            new_path,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("old_path", old_path)?;
            d.set_item("new_path", new_path)?;
        }
        FsRequest::SetTimes {
            mount_id,
            path,
            handle,
            follow_symlinks,
            atim,
            mtim,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("path", path)?;
            d.set_item("handle", handle)?;
            d.set_item("follow_symlinks", follow_symlinks)?;
            d.set_item("atim", timespec_to_tuple(atim))?;
            d.set_item("mtim", timespec_to_tuple(mtim))?;
        }
        FsRequest::Symlink {
            mount_id,
            target,
            link_path,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("target", target)?;
            d.set_item("link_path", link_path)?;
        }
        FsRequest::Link {
            mount_id,
            old_path,
            new_path,
            follow_symlinks,
        } => {
            d.set_item("mount_id", mount_id)?;
            d.set_item("old_path", old_path)?;
            d.set_item("new_path", new_path)?;
            d.set_item("follow_symlinks", follow_symlinks)?;
        }
        _ => {}
    }
    Ok(())
}

fn timespec_to_tuple(ts: TimeSpec) -> (&'static str, Option<u64>) {
    match ts {
        TimeSpec::Omit => ("omit", None),
        TimeSpec::Now => ("now", None),
        TimeSpec::TimestampNs(ns) => ("ns", Some(ns)),
    }
}

pub(crate) fn parse_fs_reply(d: &Bound<'_, PyDict>) -> PyResult<Result<FsReply, FsError>> {
    if let Some(err_no) = get_opt::<u16>(d, "errno")? {
        let errno = Errno::from_u16(err_no).unwrap_or(Errno::Io);
        let is_fault: bool = get_opt(d, "is_fault")?.unwrap_or(false);
        let message: String = get_opt(d, "message")?.unwrap_or_else(|| format!("{errno:?}"));
        let mut error = FsError::errno(errno);
        error.message = message;
        error.is_fault = is_fault;
        return Ok(Err(error));
    }
    let reply_kind: String = get_opt(d, "reply")?.unwrap_or_else(|| "unit".to_string());
    let rep = match reply_kind.as_str() {
        "unit" => FsReply::Unit,
        "bytes" => FsReply::Bytes(get_opt(d, "data")?.unwrap_or_default()),
        "written" => FsReply::Written(req_val(d, "written")?),
        "link_target" => FsReply::LinkTarget(req_str(d, "target")?),
        "stat" => {
            let st_obj = d
                .get_item("stat")?
                .ok_or_else(|| PyValueError::new_err("missing 'stat' in fs reply"))?;
            FsReply::Stat(parse_file_stat(st_obj.downcast::<PyDict>()?)?)
        }
        "opened" => {
            let handle: u64 = req_val(d, "handle")?;
            let st_obj = d
                .get_item("stat")?
                .ok_or_else(|| PyValueError::new_err("missing 'stat' in opened fs reply"))?;
            let stat = parse_file_stat(st_obj.downcast::<PyDict>()?)?;
            FsReply::Opened(OpenedHandle { handle, stat })
        }
        "dir_page" => {
            let raw_entries = d
                .get_item("entries")?
                .ok_or_else(|| PyValueError::new_err("missing 'entries' in dir_page"))?;
            let mut entries = Vec::new();
            for item in raw_entries.try_iter()? {
                let item = item?;
                let (name, kind, ino): (String, String, u64) = item.extract()?;
                entries.push(DirEntry {
                    name,
                    file_type: str_to_file_type(&kind),
                    ino,
                });
            }
            let next_cursor: Option<String> = get_opt(d, "next_cursor")?;
            FsReply::DirPage(DirPage {
                entries,
                next_cursor,
            })
        }
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown fs reply variant '{other}'"
            )));
        }
    };
    Ok(Ok(rep))
}

fn parse_file_stat(d: &Bound<'_, PyDict>) -> PyResult<FileStat> {
    let kind: String = req_str(d, "kind")?;
    let size: u64 = get_opt(d, "size")?.unwrap_or(0);
    let mtim_ns: u64 = get_opt(d, "mtime_ns")?.unwrap_or(0);
    let ino: u64 = get_opt(d, "ino")?.unwrap_or(1);
    let dev: u64 = get_opt(d, "dev")?.unwrap_or(1);
    Ok(FileStat {
        dev,
        ino,
        file_type: str_to_file_type(&kind),
        nlink: 1,
        size,
        atim_ns: mtim_ns,
        mtim_ns,
        ctim_ns: mtim_ns,
    })
}

fn str_to_file_type(s: &str) -> FileType {
    match s {
        "dir" => FileType::Directory,
        "symlink" => FileType::SymbolicLink,
        _ => FileType::RegularFile,
    }
}

pub fn run_output_to_py(py: Python<'_>, out: RunOutput) -> PyResult<PyObject> {
    let d = PyDict::new(py);
    d.set_item("exit_code", out.termination.exit_code())?;
    d.set_item("trapped", out.termination.trapped_string())?;
    d.set_item("stdout", PyBytes::new(py, &out.stdout))?;
    d.set_item("stderr", PyBytes::new(py, &out.stderr))?;
    d.set_item("stdout_truncated", out.stdout_truncated)?;
    d.set_item("stderr_truncated", out.stderr_truncated)?;
    d.set_item("stdout_dropped_bytes", out.stdout_dropped_bytes)?;
    d.set_item("stderr_dropped_bytes", out.stderr_dropped_bytes)?;
    d.set_item("fuel_used", out.fuel_used)?;
    d.set_item("peak_memory_bytes", out.peak_memory_bytes)?;
    d.set_item("file_record", file_record_to_py(py, out.file_record)?)?;
    Ok(d.into_any().unbind())
}

pub fn file_record_to_py(py: Python<'_>, rec: FileRecord) -> PyResult<PyObject> {
    let d = PyDict::new(py);
    let calls = PyDict::new(py);
    for (k, v) in rec.calls {
        calls.set_item(k, v)?;
    }
    let faults = PyList::empty(py);
    for f in rec.faults {
        faults.append((f.method, f.path, f.error))?;
    }
    let refused = PyList::empty(py);
    for r in rec.refused {
        refused.append((r.mount, r.method, r.paths, r.errno.as_u16(), r.at, r.cause))?;
    }
    d.set_item("calls", calls)?;
    d.set_item("faults", faults)?;
    d.set_item("refused", refused)?;
    d.set_item("refused_total", rec.refused_total)?;
    Ok(d.into_any().unbind())
}

pub fn origin_to_py(py: Python<'_>, o: &SnapshotOrigin) -> PyResult<PyObject> {
    let d = PyDict::new(py);
    d.set_item("program", &o.program)?;
    d.set_item("prelude", &o.prelude)?;
    d.set_item("prelude_sha256", &o.prelude_sha256)?;
    d.set_item("prelude_fuel", o.prelude_fuel)?;
    d.set_item("image_bytes", o.image_bytes)?;
    d.set_item("image_sha256", &o.image_sha256)?;
    d.set_item("home", &o.home)?;
    d.set_item("guest_paths", &o.guest_paths)?;
    d.set_item("env_names", &o.env_names)?;
    d.set_item("snapshot_sha256", &o.snapshot_sha256)?;
    d.set_item("stdlib_zip_sha256", &o.stdlib_zip_sha256)?;
    d.set_item("engine_version", &o.engine_version)?;
    d.set_item("made_at", &o.made_at)?;
    d.set_item("kind", &o.kind)?;
    d.set_item("parent_sha256", &o.parent_sha256)?;
    Ok(d.into_any().unbind())
}

fn get_opt<'py, T: FromPyObject<'py>>(d: &Bound<'py, PyDict>, key: &str) -> PyResult<Option<T>> {
    match d.get_item(key)? {
        None => Ok(None),
        Some(v) if v.is_none() => Ok(None),
        Some(v) => v.extract::<T>().map(Some),
    }
}

fn req_val<'py, T: FromPyObject<'py>>(d: &Bound<'py, PyDict>, key: &str) -> PyResult<T> {
    d.get_item(key)?
        .ok_or_else(|| PyValueError::new_err(format!("missing required key '{key}'")))?
        .extract::<T>()
}

fn req_str(d: &Bound<'_, PyDict>, key: &str) -> PyResult<String> {
    req_val::<String>(d, key)
}

#[allow(dead_code)]
fn _keep_types_in_scope(_: OpenFlags, _: FdFlags) {}
