#![deny(unsafe_code)]
//! Type conversions between Python objects and `wasiverse-core` / `wasiverse-wasi-p1` types,
//! plus deterministic `CoreError` to typed Python exception mapping.

use pyo3::exceptions::{PyOSError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use wasiverse_core::config::{Entrypoint, HostGrant, OutputConfig, RunConfig, SessionConfig};
use wasiverse_core::error::CoreError;
use wasiverse_core::grants::GrantJudgeContext;
use wasiverse_core::session::{ShutdownOutcome, TurnConfig, TurnOutput};
use wasiverse_core::snapshot::SnapshotOrigin;
use wasiverse_core::step::{HostReply, HostRequest, RunOutput};
use wasiverse_wasi_p1::{
    AccessMode, ClockMode, DEFAULT_MAX_STAGED_BYTES, DeterminismConfig, DirEntry, DirPage, Errno,
    FdFlags, FileRecord, FileStat, FileType, FsError, FsReply, FsRequest, MemFs, MountBackend,
    MountSpec, OpenFlags, OpenedHandle, OutputKeep, OutputStream, RandomMode, StagedByteBudget,
    TimeSpec, WriteTarget, ZipFs,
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
        other => PyRuntimeError::new_err(other.to_string()),
    }
}

pub fn shutdown_outcome_str(outcome: Option<&ShutdownOutcome>) -> Option<String> {
    match outcome {
        None => None,
        Some(ShutdownOutcome::Clean) => Some("finished".to_string()),
        Some(ShutdownOutcome::Skipped) => Some("skipped".to_string()),
        Some(ShutdownOutcome::Trapped(_)) => Some("stopped".to_string()),
    }
}

pub fn parse_grants(obj: &Bound<'_, PyAny>) -> PyResult<Vec<HostGrant>> {
    let mut out = Vec::new();
    for item in obj.try_iter()? {
        let item = item?;
        let (host_path, guest_path, writable): (String, String, bool) = item.extract()?;
        out.push(HostGrant {
            host_path: PathBuf::from(host_path),
            guest_path,
            writable,
        });
    }
    Ok(out)
}

pub fn parse_judge_context(dict: Option<&Bound<'_, PyDict>>) -> PyResult<GrantJudgeContext> {
    let mut ctx = GrantJudgeContext::default();
    let Some(d) = dict else {
        return Ok(ctx);
    };
    if let Some(v) = d.get_item("explicit_cache_dir")?
        && !v.is_none()
    {
        let s: String = v.extract()?;
        ctx.explicit_cache_dir = Some(PathBuf::from(s));
    }
    if let Some(v) = d.get_item("artifacts_dirs")?
        && !v.is_none()
    {
        let dirs: Vec<String> = v.extract()?;
        ctx.artifacts_dirs = dirs.into_iter().map(PathBuf::from).collect();
    }
    if let Some(v) = d.get_item("snapshot_dirs")?
        && !v.is_none()
    {
        let dirs: Vec<String> = v.extract()?;
        ctx.snapshot_dirs = dirs.into_iter().map(PathBuf::from).collect();
    }
    if let Some(v) = d.get_item("extra_protected_dirs")?
        && !v.is_none()
    {
        let pairs: Vec<(String, String)> = v.extract()?;
        ctx.extra_protected_dirs = pairs
            .into_iter()
            .map(|(lbl, p)| (lbl, PathBuf::from(p)))
            .collect();
    }
    Ok(ctx)
}

pub fn parse_mounts(obj: &Bound<'_, PyAny>) -> PyResult<Vec<MountSpec>> {
    let items: Vec<Bound<'_, PyDict>> = obj
        .try_iter()?
        .map(|it| it.and_then(|v| v.downcast_into::<PyDict>().map_err(Into::into)))
        .collect::<PyResult<Vec<_>>>()?;
    let mut run_limit = DEFAULT_MAX_STAGED_BYTES;
    for d in &items {
        let writable: bool = get_opt(d, "writable")?.unwrap_or(false);
        if writable && let Some(cap) = get_opt::<usize>(d, "max_bytes")? {
            run_limit = run_limit.min(cap);
        }
    }
    let shared_budget = StagedByteBudget::new(run_limit);
    let mut out = Vec::with_capacity(items.len());
    for d in &items {
        let kind: String = req_str(d, "kind")?;
        let guest: String = req_str(d, "guest")?;
        let count_calls_opt: Option<bool> = get_opt(d, "count_calls")?;
        match kind.as_str() {
            "mem" => {
                let writable: bool = get_opt(d, "writable")?.unwrap_or(false);
                let mem = MemFs::with_budget(writable, shared_budget.clone());
                if let Some(dirs_obj) = d.get_item("dirs")?
                    && !dirs_obj.is_none()
                {
                    let dirs: Vec<String> = dirs_obj.extract()?;
                    for dir in dirs {
                        mem.add_dir(&dir);
                    }
                }
                if let Some(files_obj) = d.get_item("files")?
                    && !files_obj.is_none()
                {
                    let files: Vec<(String, Vec<u8>)> = files_obj.extract()?;
                    for (rel, data) in files {
                        mem.add_file_bytes(&rel, data);
                    }
                }
                out.push(MountSpec {
                    guest_path: guest,
                    writable,
                    backend: MountBackend::Inline(mem.into_arc()),
                    count_calls: count_calls_opt.unwrap_or(true),
                });
            }
            "stdlib_lib" => {
                let zip_name: String = req_str(d, "zip_name")?;
                let host_zip: String = req_str(d, "host_zip_path")?;
                let mem = MemFs::with_budget(false, shared_budget.clone());
                mem.add_readonly_host_file(&zip_name, PathBuf::from(host_zip))
                    .map_err(|e| PyValueError::new_err(e.to_string()))?;
                out.push(MountSpec {
                    guest_path: guest,
                    writable: false,
                    backend: MountBackend::Inline(mem.into_arc()),
                    count_calls: count_calls_opt.unwrap_or(false),
                });
            }
            "zip" => {
                let host_zip: String = req_str(d, "host_zip_path")?;
                let bytes = std::fs::read(&host_zip)
                    .map_err(|e| PyOSError::new_err(format!("{host_zip}: {e}")))?;
                let zfs = ZipFs::from_bytes_with_budget(bytes, shared_budget.clone())
                    .map_err(|e| PyValueError::new_err(e.to_string()))?;
                out.push(MountSpec {
                    guest_path: guest,
                    writable: false,
                    backend: MountBackend::Inline(zfs.into_arc()),
                    count_calls: count_calls_opt.unwrap_or(true),
                });
            }
            "zip_inner" => {
                let host_zip: String = req_str(d, "host_zip_path")?;
                let member: String = req_str(d, "inner_member")?;
                let optional: bool = get_opt(d, "optional")?.unwrap_or(true);
                match ZipFs::from_inner_member_with_budget(
                    &PathBuf::from(host_zip),
                    &member,
                    shared_budget.clone(),
                ) {
                    Ok(zfs) => out.push(MountSpec {
                        guest_path: guest,
                        writable: false,
                        backend: MountBackend::Inline(zfs.into_arc()),
                        count_calls: count_calls_opt.unwrap_or(false),
                    }),
                    Err(_) if optional => {}
                    Err(e) => return Err(PyValueError::new_err(e.to_string())),
                }
            }
            "host" => {
                let mount_id: u32 = req_val(d, "mount_id")?;
                let writable: bool = get_opt(d, "writable")?.unwrap_or(false);
                out.push(MountSpec {
                    guest_path: guest,
                    writable,
                    backend: MountBackend::Host { mount_id },
                    count_calls: count_calls_opt.unwrap_or(true),
                });
            }
            other => {
                return Err(PyValueError::new_err(format!(
                    "unknown mount kind '{other}'"
                )));
            }
        }
    }
    Ok(out)
}

pub fn parse_determinism(dict: Option<&Bound<'_, PyDict>>) -> PyResult<DeterminismConfig> {
    let Some(d) = dict else {
        return Ok(DeterminismConfig::default());
    };
    let random = match get_opt::<String>(d, "random_mode")?.as_deref() {
        None | Some("host") => RandomMode::Host,
        Some("yield") => RandomMode::YieldToHost,
        Some("seeded") => {
            let seed_bytes: Vec<u8> = req_val(d, "seed")?;
            let seed: [u8; 32] = seed_bytes
                .try_into()
                .map_err(|_| PyValueError::new_err("determinism seed must be 32 bytes"))?;
            RandomMode::Seeded(seed)
        }
        Some(other) => {
            return Err(PyValueError::new_err(format!(
                "unknown random_mode '{other}'"
            )));
        }
    };
    let clocks = match get_opt::<String>(d, "clock_mode")?.as_deref() {
        None | Some("host") => ClockMode::Host,
        Some("yield") => ClockMode::YieldToHost,
        Some("virtual") => ClockMode::Virtual {
            realtime_start_ns: get_opt(d, "realtime_start_ns")?.unwrap_or(0),
            monotonic_start_ns: get_opt(d, "monotonic_start_ns")?.unwrap_or(0),
            tick_per_call_ns: get_opt(d, "tick_per_call_ns")?.unwrap_or(0),
            advance_on_poll_sleep: get_opt(d, "advance_on_poll_sleep")?.unwrap_or(true),
        },
        Some(other) => {
            return Err(PyValueError::new_err(format!(
                "unknown clock_mode '{other}'"
            )));
        }
    };
    Ok(DeterminismConfig {
        random,
        clocks,
        sort_readdir: get_opt(d, "sort_readdir")?.unwrap_or(false),
        normalize_filestat: get_opt(d, "normalize_filestat")?.unwrap_or(false),
    })
}

pub fn parse_output_config(d: &Bound<'_, PyDict>) -> PyResult<OutputConfig> {
    let limit_bytes: Option<usize> = get_opt(d, "output_bytes")?;
    let keep = match get_opt::<String>(d, "output_keep")?.as_deref() {
        None | Some("head") => OutputKeep::Head,
        Some("tail") => OutputKeep::Tail,
        Some(other) => {
            return Err(PyValueError::new_err(format!(
                "invalid output_keep '{other}'"
            )));
        }
    };
    let stream_to_host: bool = get_opt(d, "stream_output")?.unwrap_or(false);
    Ok(OutputConfig {
        limit_bytes,
        keep,
        stream_to_host,
    })
}

pub fn parse_run_config(
    d: &Bound<'_, PyDict>,
    extra_mounts: Vec<MountSpec>,
    snapshot_image: Option<Vec<u8>>,
) -> PyResult<RunConfig> {
    let entrypoint = match get_opt::<String>(d, "entrypoint")?.as_deref() {
        None | Some("command") => Entrypoint::Command,
        Some("reactor") => Entrypoint::ReactorRun,
        Some(name) => Entrypoint::NamedExport(name.to_string()),
    };
    let args: Vec<String> = get_opt(d, "args")?.unwrap_or_default();
    let env: BTreeMap<String, String> = get_opt(d, "env")?.unwrap_or_default();
    let stdin: Vec<u8> = get_opt(d, "stdin")?.unwrap_or_default();
    let mut mounts = if let Some(m) = d.get_item("mounts")?
        && !m.is_none()
    {
        parse_mounts(&m)?
    } else {
        Vec::new()
    };
    mounts.extend(extra_mounts);
    let det_dict = d
        .get_item("determinism")?
        .filter(|v| !v.is_none())
        .map(|v| v.downcast_into::<PyDict>())
        .transpose()?;
    let determinism = parse_determinism(det_dict.as_ref())?;
    let deadline_s: Option<f64> = get_opt(d, "deadline_s")?;
    Ok(RunConfig {
        entrypoint,
        args,
        env,
        stdin,
        mounts,
        memory_bytes: get_opt(d, "memory_bytes")?,
        fuel_limit: get_opt(d, "fuel_limit")?,
        fuel_slice: get_opt(d, "fuel_slice")?.unwrap_or(wasiverse_core::config::DEFAULT_FUEL_SLICE),
        deadline: deadline_s.map(Duration::from_secs_f64),
        output: parse_output_config(d)?,
        max_file_calls: get_opt(d, "max_file_calls")?,
        max_open_files: get_opt(d, "max_open_files")?,
        host_door_enabled: get_opt(d, "host_door_enabled")?.unwrap_or(false),
        max_host_request_bytes: get_opt(d, "max_host_request_bytes")?,
        yield_oversize_door: get_opt(d, "yield_oversize_door")?.unwrap_or(false),
        determinism,
        snapshot_image,
        cwd: get_opt(d, "cwd")?,
    })
}

pub fn parse_session_config(
    d: &Bound<'_, PyDict>,
    extra_mounts: Vec<MountSpec>,
    snapshot_image: Option<Vec<u8>>,
) -> PyResult<SessionConfig> {
    let args: Vec<String> = get_opt(d, "args")?.unwrap_or_default();
    let env: BTreeMap<String, String> = get_opt(d, "env")?.unwrap_or_default();
    let mut mounts = if let Some(m) = d.get_item("mounts")?
        && !m.is_none()
    {
        parse_mounts(&m)?
    } else {
        Vec::new()
    };
    mounts.extend(extra_mounts);
    let det_dict = d
        .get_item("determinism")?
        .filter(|v| !v.is_none())
        .map(|v| v.downcast_into::<PyDict>())
        .transpose()?;
    let determinism = parse_determinism(det_dict.as_ref())?;
    let deadline_s: Option<f64> = get_opt(d, "deadline_s")?;
    let idle_s: Option<f64> = get_opt(d, "idle_s")?;
    let lifetime_s: Option<f64> = get_opt(d, "lifetime_s")?;
    let shutdown_s: f64 = get_opt(d, "shutdown_s")?.unwrap_or(5.0);
    Ok(SessionConfig {
        args,
        env,
        mounts,
        memory_bytes: get_opt(d, "memory_bytes")?,
        default_fuel_limit: get_opt(d, "fuel_limit")?,
        fuel_slice: get_opt(d, "fuel_slice")?.unwrap_or(wasiverse_core::config::DEFAULT_FUEL_SLICE),
        default_deadline: deadline_s.map(Duration::from_secs_f64),
        default_output: parse_output_config(d)?,
        max_file_calls: get_opt(d, "max_file_calls")?,
        max_open_files: get_opt(d, "max_open_files")?,
        host_door_enabled: get_opt(d, "host_door_enabled")?.unwrap_or(false),
        max_host_request_bytes: get_opt(d, "max_host_request_bytes")?,
        yield_oversize_door: get_opt(d, "yield_oversize_door")?.unwrap_or(false),
        determinism,
        snapshot_image,
        idle_timeout: idle_s.map(Duration::from_secs_f64),
        lifetime: lifetime_s.map(Duration::from_secs_f64),
        shutdown_timeout: Duration::from_secs_f64(shutdown_s),
        cwd: get_opt(d, "cwd")?,
    })
}

pub fn parse_turn_config(d: &Bound<'_, PyDict>) -> PyResult<TurnConfig> {
    let code: Vec<u8> = req_val(d, "code")?;
    let stdin: Vec<u8> = get_opt(d, "stdin")?.unwrap_or_default();
    let deadline_s: Option<f64> = get_opt(d, "deadline_s")?;
    Ok(TurnConfig {
        code,
        stdin,
        fuel_limit: get_opt(d, "fuel_limit")?,
        fuel_slice: get_opt(d, "fuel_slice")?.unwrap_or(wasiverse_core::config::DEFAULT_FUEL_SLICE),
        deadline: deadline_s.map(Duration::from_secs_f64),
        output: parse_output_config(d)?,
        override_fuel: get_opt(d, "override_fuel")?.unwrap_or(false),
        override_deadline: get_opt(d, "override_deadline")?.unwrap_or(false),
        override_output: get_opt(d, "override_output")?.unwrap_or(false),
    })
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

pub fn py_to_host_reply(obj: &Bound<'_, PyAny>) -> PyResult<HostReply> {
    let d = obj
        .downcast::<PyDict>()
        .map_err(|_| PyTypeError::new_err("host reply must be a dict"))?;
    let seq: u64 = req_val(d, "seq")?;
    let kind: String = req_str(d, "kind")?;
    match kind.as_str() {
        "tool_call" => {
            let response: Option<Vec<u8>> = get_opt(d, "response")?;
            Ok(HostReply::ToolCall { seq, response })
        }
        "output_flushed" => {
            let broken_pipe: bool = get_opt(d, "broken_pipe")?.unwrap_or(false);
            Ok(HostReply::OutputFlushed { seq, broken_pipe })
        }
        "slept" => Ok(HostReply::Slept { seq }),
        "clock_time" => {
            if let Some(err_no) = get_opt::<u16>(d, "errno")? {
                let errno = Errno::from_u16(err_no).unwrap_or(Errno::Io);
                Ok(HostReply::ClockTime {
                    seq,
                    result: Err(errno),
                })
            } else {
                let ns: u64 = req_val(d, "ns")?;
                Ok(HostReply::ClockTime {
                    seq,
                    result: Ok(ns),
                })
            }
        }
        "random_bytes" => {
            if let Some(err_no) = get_opt::<u16>(d, "errno")? {
                let errno = Errno::from_u16(err_no).unwrap_or(Errno::Io);
                Ok(HostReply::RandomBytes {
                    seq,
                    result: Err(errno),
                })
            } else {
                let data: Vec<u8> = req_val(d, "data")?;
                Ok(HostReply::RandomBytes {
                    seq,
                    result: Ok(data),
                })
            }
        }
        "fs" => Ok(HostReply::Fs {
            seq,
            result: parse_fs_reply(d)?,
        }),
        other => Err(PyValueError::new_err(format!(
            "unknown host reply kind '{other}'"
        ))),
    }
}

pub(crate) fn parse_fs_reply(d: &Bound<'_, PyDict>) -> PyResult<Result<FsReply, FsError>> {
    if let Some(err_no) = get_opt::<u16>(d, "errno")? {
        let errno = Errno::from_u16(err_no).unwrap_or(Errno::Io);
        let is_fault: bool = get_opt(d, "is_fault")?.unwrap_or(false);
        let message: String = get_opt(d, "message")?.unwrap_or_else(|| format!("{errno:?}"));
        return Ok(Err(FsError {
            errno,
            message,
            is_fault,
        }));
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

pub fn turn_output_to_py(py: Python<'_>, out: TurnOutput) -> PyResult<PyObject> {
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
    d.set_item("ended_session", out.ended_session)?;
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
    d.set_item("wasi_python", &o.wasi_python)?;
    d.set_item("made_at", &o.made_at)?;
    d.set_item("kind", &o.kind)?;
    d.set_item("parent_sha256", &o.parent_sha256)?;
    Ok(d.into_any().unbind())
}

/// Invoke an optional Python host callback from Rust while temporarily acquiring the GIL.
pub fn call_py_host_handler(cb: Option<&Py<PyAny>>, seq: u64, req: HostRequest) -> HostReply {
    let Some(handler) = cb else {
        return fallback_noop_reply(seq, req);
    };
    Python::with_gil(|py| {
        let Ok(py_req) = host_request_to_py(py, req.clone()) else {
            return fallback_noop_reply(seq, req);
        };
        match handler.bind(py).call1((seq, py_req)) {
            Ok(val) => py_to_host_reply(&val).unwrap_or_else(|_| fallback_noop_reply(seq, req)),
            Err(_) => fallback_noop_reply(seq, req),
        }
    })
}

fn fallback_noop_reply(seq: u64, req: HostRequest) -> HostReply {
    match req {
        HostRequest::Fs(_) => HostReply::Fs {
            seq,
            result: Err(FsError::errno(Errno::NoSys)),
        },
        HostRequest::ToolCall { .. } | HostRequest::ToolCallOversize { .. } => {
            HostReply::ToolCall {
                seq,
                response: None,
            }
        }
        HostRequest::OutputFlush { .. } => HostReply::OutputFlushed {
            seq,
            broken_pipe: false,
        },
        HostRequest::Sleep { .. } => HostReply::Slept { seq },
        HostRequest::ClockTimeGet { .. } => HostReply::ClockTime {
            seq,
            result: Err(Errno::NoSys),
        },
        HostRequest::RandomGet { .. } => HostReply::RandomBytes {
            seq,
            result: Err(Errno::NoSys),
        },
    }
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
