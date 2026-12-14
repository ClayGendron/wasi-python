#![forbid(unsafe_code)]
//! 18-operation handle-based filesystem protocol, host yield bridge, and simple path adapter.

use crate::types::{DirEntry, DirPage, Errno, FileStat, FileType};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use thiserror::Error;

/// Unique identifier for a mount attached to a guest call.
pub type MountId = u32;

/// Opaque handle identifier allocated by a `HandleFs` backend or host provider.
pub type FsHandle = u64;

/// Access mode requested when opening a handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessMode {
    ReadOnly,
    WriteOnly,
    ReadWrite,
}

impl AccessMode {
    pub const fn allows_read(self) -> bool {
        matches!(self, Self::ReadOnly | Self::ReadWrite)
    }

    pub const fn allows_write(self) -> bool {
        matches!(self, Self::WriteOnly | Self::ReadWrite)
    }
}

/// Open creation and truncation flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFlags {
    pub create: bool,
    pub directory: bool,
    pub exclusive: bool,
    pub truncate: bool,
}

/// Per-descriptor I/O flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FdFlags {
    pub append: bool,
    pub dsync: bool,
    pub nonblock: bool,
    pub rsync: bool,
    pub sync: bool,
}

/// Target position for a handle write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WriteTarget {
    /// Write at an explicit byte offset.
    At(u64),
    /// Append atomically to the current end of the file.
    Append,
}

/// Timestamp specification for `set_times`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeSpec {
    Omit,
    Now,
    TimestampNs(u64),
}

/// Metadata returned when opening a handle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenedHandle {
    pub handle: FsHandle,
    pub stat: FileStat,
}

/// Error returned by a filesystem backend or host mount.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[error("{errno:?}: {message}")]
pub struct FsError {
    pub errno: Errno,
    pub message: String,
    pub is_fault: bool,
}

impl FsError {
    pub fn errno(errno: Errno) -> Self {
        Self {
            errno,
            message: format!("{errno:?}"),
            is_fault: false,
        }
    }

    pub fn fault(errno: Errno, message: impl Into<String>) -> Self {
        Self {
            errno,
            message: message.into(),
            is_fault: true,
        }
    }
}

impl From<Errno> for FsError {
    fn from(errno: Errno) -> Self {
        Self::errno(errno)
    }
}

/// Synchronous 18-operation handle-based filesystem trait for inline Rust mounts.
///
/// Operations split into 9 handle ops, 5 path ops, and 4 optional capability ops whose default
/// implementations return `ENOTSUP`.
pub trait HandleFs: Send + Sync {
    // --- 9 handle operations ---
    #[allow(clippy::too_many_arguments)]
    fn open(
        &self,
        path: &str,
        folder_only: bool,
        follow_symlinks: bool,
        open_flags: OpenFlags,
        access: AccessMode,
        fd_flags: FdFlags,
    ) -> Result<OpenedHandle, FsError>;

    fn read_at(&self, handle: FsHandle, offset: u64, max_bytes: usize) -> Result<Vec<u8>, FsError>;

    fn write(&self, handle: FsHandle, target: WriteTarget, data: &[u8]) -> Result<u64, FsError>;

    fn set_size(&self, handle: FsHandle, size: u64) -> Result<(), FsError>;

    fn set_flags(&self, handle: FsHandle, fd_flags: FdFlags) -> Result<(), FsError>;

    fn stat_handle(&self, handle: FsHandle) -> Result<FileStat, FsError>;

    fn sync(&self, handle: FsHandle, data_only: bool) -> Result<(), FsError>;

    fn close(&self, handle: FsHandle, commit: bool) -> Result<(), FsError>;

    fn readdir_page(
        &self,
        handle: FsHandle,
        cursor: Option<&str>,
        max_entries: usize,
    ) -> Result<DirPage, FsError>;

    // --- 5 path operations ---
    fn stat_path(&self, path: &str, follow_symlinks: bool) -> Result<FileStat, FsError>;

    fn mkdir(&self, path: &str) -> Result<(), FsError>;

    fn unlink(&self, path: &str) -> Result<(), FsError>;

    fn rmdir(&self, path: &str) -> Result<(), FsError>;

    fn rename(&self, old_path: &str, new_path: &str) -> Result<(), FsError>;

    // --- 4 optional capability operations (default ENOTSUP) ---
    fn set_times(
        &self,
        _path: Option<&str>,
        _handle: Option<FsHandle>,
        _follow_symlinks: bool,
        _atim: TimeSpec,
        _mtim: TimeSpec,
    ) -> Result<(), FsError> {
        Err(FsError::errno(Errno::NotSup))
    }

    fn readlink(&self, _path: &str) -> Result<String, FsError> {
        Err(FsError::errno(Errno::NotSup))
    }

    fn symlink(&self, _target: &str, _link_path: &str) -> Result<(), FsError> {
        Err(FsError::errno(Errno::NotSup))
    }

    fn link(
        &self,
        _old_path: &str,
        _new_path: &str,
        _follow_symlinks: bool,
    ) -> Result<(), FsError> {
        Err(FsError::errno(Errno::NotSup))
    }
}

/// 1-to-1 isomorphic request enum yielded to host-driven mounts over the step machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FsRequest {
    Open {
        mount_id: MountId,
        path: String,
        folder_only: bool,
        follow_symlinks: bool,
        open_flags: OpenFlags,
        access: AccessMode,
        fd_flags: FdFlags,
    },
    ReadAt {
        mount_id: MountId,
        handle: FsHandle,
        offset: u64,
        max_bytes: usize,
    },
    Write {
        mount_id: MountId,
        handle: FsHandle,
        target: WriteTarget,
        data: Vec<u8>,
    },
    SetSize {
        mount_id: MountId,
        handle: FsHandle,
        size: u64,
    },
    SetFlags {
        mount_id: MountId,
        handle: FsHandle,
        fd_flags: FdFlags,
    },
    StatHandle {
        mount_id: MountId,
        handle: FsHandle,
    },
    Sync {
        mount_id: MountId,
        handle: FsHandle,
        data_only: bool,
    },
    Close {
        mount_id: MountId,
        handle: FsHandle,
        commit: bool,
    },
    ReaddirPage {
        mount_id: MountId,
        handle: FsHandle,
        cursor: Option<String>,
        max_entries: usize,
    },
    StatPath {
        mount_id: MountId,
        path: String,
        follow_symlinks: bool,
    },
    Mkdir {
        mount_id: MountId,
        path: String,
    },
    Unlink {
        mount_id: MountId,
        path: String,
    },
    Rmdir {
        mount_id: MountId,
        path: String,
    },
    Rename {
        mount_id: MountId,
        old_path: String,
        new_path: String,
    },
    SetTimes {
        mount_id: MountId,
        path: Option<String>,
        handle: Option<FsHandle>,
        follow_symlinks: bool,
        atim: TimeSpec,
        mtim: TimeSpec,
    },
    Readlink {
        mount_id: MountId,
        path: String,
    },
    Symlink {
        mount_id: MountId,
        target: String,
        link_path: String,
    },
    Link {
        mount_id: MountId,
        old_path: String,
        new_path: String,
        follow_symlinks: bool,
    },
}

impl FsRequest {
    pub fn method_name(&self) -> &'static str {
        match self {
            Self::Open { .. } => "open",
            Self::ReadAt { .. } => "read_at",
            Self::Write { .. } => "write",
            Self::SetSize { .. } => "set_size",
            Self::SetFlags { .. } => "set_flags",
            Self::StatHandle { .. } => "stat_handle",
            Self::Sync { .. } => "sync",
            Self::Close { .. } => "close",
            Self::ReaddirPage { .. } => "readdir_page",
            Self::StatPath { .. } => "stat_path",
            Self::Mkdir { .. } => "mkdir",
            Self::Unlink { .. } => "unlink",
            Self::Rmdir { .. } => "rmdir",
            Self::Rename { .. } => "rename",
            Self::SetTimes { .. } => "set_times",
            Self::Readlink { .. } => "readlink",
            Self::Symlink { .. } => "symlink",
            Self::Link { .. } => "link",
        }
    }
}

/// Reply returned by a host mount for an `FsRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FsReply {
    Opened(OpenedHandle),
    Bytes(Vec<u8>),
    Written(u64),
    Stat(FileStat),
    DirPage(DirPage),
    LinkTarget(String),
    Unit,
}

/// Output stream identifier for streaming output flushes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputStream {
    Stdout,
    Stderr,
}

/// Request yielded from WASI preview1 syscalls to an outer step-machine driver.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WasiHostRequest {
    Fs(FsRequest),
    OutputFlush {
        stream: OutputStream,
        bytes: Vec<u8>,
    },
    Sleep {
        duration_ns: u64,
    },
    ClockTimeGet {
        clock_id: u32,
        precision: u64,
    },
    RandomGet {
        len: usize,
    },
}

/// Reply provided by an outer step-machine driver to resume a suspended WASI call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WasiHostReply {
    Fs(Result<FsReply, FsError>),
    OutputFlushed { broken_pipe: bool },
    Slept,
    ClockTime(Result<u64, Errno>),
    RandomBytes(Result<Vec<u8>, Errno>),
}

/// Trait implemented by the Wasmtime `Store` data to connect `wasiverse-wasi-p1` to any host.
pub trait WasiHostAccess: Send {
    fn wasi(&self) -> &crate::state::WasiState;
    fn wasi_mut(&mut self) -> &mut crate::state::WasiState;
    /// Record the store's remaining fuel immediately before suspending on a host yield.
    fn record_fuel_remaining(&self, _remaining: u64) {}
    fn yield_host(
        &self,
        req: WasiHostRequest,
    ) -> Pin<Box<dyn Future<Output = WasiHostReply> + Send>>;
}

/// Simple 3-method read-only path provider trait for standalone ergonomics.
pub trait SimplePathFs: Send + Sync {
    fn stat(&self, path: &str) -> Result<FileStat, FsError>;
    fn list(&self, path: &str) -> Result<Vec<(String, FileType)>, FsError>;
    fn read(&self, path: &str) -> Result<Vec<u8>, FsError>;

    fn write(&self, _path: &str, _data: &[u8]) -> Result<(), FsError> {
        Err(FsError::errno(Errno::Rofs))
    }
    fn mkdir(&self, _path: &str) -> Result<(), FsError> {
        Err(FsError::errno(Errno::Rofs))
    }
    fn remove(&self, _path: &str) -> Result<(), FsError> {
        Err(FsError::errno(Errno::Rofs))
    }
    fn rmdir(&self, _path: &str) -> Result<(), FsError> {
        Err(FsError::errno(Errno::Rofs))
    }
    fn rename(&self, _src: &str, _dst: &str) -> Result<(), FsError> {
        Err(FsError::errno(Errno::Rofs))
    }
}

#[derive(Debug)]
struct AdaptedHandle {
    path: String,
    is_dir: bool,
    writable: bool,
    append: bool,
    dirty: bool,
    buffer: Vec<u8>,
    stat: FileStat,
}

/// Adapts a simple 3-method RO / 8-method RW `SimplePathFs` onto the 18-op `HandleFs` protocol.
pub struct PathFsAdapter<P: SimplePathFs> {
    provider: P,
    writable: bool,
    max_staged_bytes: usize,
    inner: Mutex<AdapterState>,
}

#[derive(Default)]
struct AdapterState {
    next_handle: FsHandle,
    staged_bytes: usize,
    handles: BTreeMap<FsHandle, AdaptedHandle>,
}

impl<P: SimplePathFs> PathFsAdapter<P> {
    pub fn new(provider: P, writable: bool, max_staged_bytes: usize) -> Self {
        Self {
            provider,
            writable,
            max_staged_bytes,
            inner: Mutex::new(AdapterState {
                next_handle: 1,
                staged_bytes: 0,
                handles: BTreeMap::new(),
            }),
        }
    }

    pub fn into_arc(self) -> Arc<dyn HandleFs>
    where
        P: 'static,
    {
        Arc::new(self)
    }

    fn path_ino(path: &str) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in path.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100000001b3);
        }
        if h == 0 { 1 } else { h }
    }
}

impl<P: SimplePathFs> HandleFs for PathFsAdapter<P> {
    fn open(
        &self,
        path: &str,
        folder_only: bool,
        _follow_symlinks: bool,
        open_flags: OpenFlags,
        access: AccessMode,
        fd_flags: FdFlags,
    ) -> Result<OpenedHandle, FsError> {
        let needs_write =
            access.allows_write() || open_flags.create || open_flags.truncate || fd_flags.append;
        if needs_write && !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }

        let existing = match self.provider.stat(path) {
            Ok(st) => Some(st),
            Err(e) if e.errno == Errno::NoEnt => None,
            Err(e) => return Err(e),
        };

        let (is_dir, stat, buffer, dirty) = match existing {
            Some(st) => {
                if open_flags.create && open_flags.exclusive {
                    return Err(FsError::errno(Errno::Exist));
                }
                if st.file_type == FileType::Directory {
                    if needs_write {
                        return Err(FsError::errno(Errno::IsDir));
                    }
                    (true, st, Vec::new(), false)
                } else {
                    if folder_only || open_flags.directory {
                        return Err(FsError::errno(Errno::NotDir));
                    }
                    if open_flags.truncate {
                        let mut new_st = st;
                        new_st.size = 0;
                        (false, new_st, Vec::new(), true)
                    } else if access.allows_read() || needs_write {
                        let data = self.provider.read(path)?;
                        let mut new_st = st;
                        new_st.size = data.len() as u64;
                        (false, new_st, data, false)
                    } else {
                        (false, st, Vec::new(), false)
                    }
                }
            }
            None => {
                if !open_flags.create || folder_only || open_flags.directory {
                    return Err(FsError::errno(Errno::NoEnt));
                }
                let st = FileStat::regular(Self::path_ino(path), 0, 0);
                // Persist empty file immediately on exclusive create so O_CREAT|O_EXCL is observable.
                if open_flags.exclusive {
                    self.provider.write(path, &[])?;
                }
                (false, st, Vec::new(), true)
            }
        };

        let mut guard = self.inner.lock().unwrap();
        if guard.staged_bytes.saturating_add(buffer.len()) > self.max_staged_bytes {
            return Err(FsError::errno(Errno::Fbig));
        }
        guard.staged_bytes += buffer.len();
        let handle = guard.next_handle;
        guard.next_handle += 1;
        guard.handles.insert(
            handle,
            AdaptedHandle {
                path: path.to_string(),
                is_dir,
                writable: needs_write,
                append: fd_flags.append,
                dirty,
                buffer,
                stat: stat.clone(),
            },
        );
        Ok(OpenedHandle { handle, stat })
    }

    fn read_at(&self, handle: FsHandle, offset: u64, max_bytes: usize) -> Result<Vec<u8>, FsError> {
        let guard = self.inner.lock().unwrap();
        let entry = guard.handles.get(&handle).ok_or(Errno::Badf)?;
        if entry.is_dir {
            return Err(FsError::errno(Errno::IsDir));
        }
        let Ok(off) = usize::try_from(offset) else {
            return Ok(Vec::new());
        };
        if off >= entry.buffer.len() {
            return Ok(Vec::new());
        }
        let end = off.saturating_add(max_bytes).min(entry.buffer.len());
        Ok(entry.buffer[off..end].to_vec())
    }

    fn write(&self, handle: FsHandle, target: WriteTarget, data: &[u8]) -> Result<u64, FsError> {
        let mut guard = self.inner.lock().unwrap();
        let (old_len, new_len, start) = {
            let entry = guard.handles.get(&handle).ok_or(Errno::Badf)?;
            if entry.is_dir {
                return Err(FsError::errno(Errno::IsDir));
            }
            if !entry.writable {
                return Err(FsError::errno(Errno::Badf));
            }
            let pos = match target {
                WriteTarget::Append => entry.buffer.len(),
                WriteTarget::At(off) if entry.append => {
                    let _ = off;
                    entry.buffer.len()
                }
                WriteTarget::At(off) => usize::try_from(off).map_err(|_| Errno::Fbig)?,
            };
            let end = pos.checked_add(data.len()).ok_or(Errno::Fbig)?;
            (entry.buffer.len(), end.max(entry.buffer.len()), pos)
        };
        let growth = new_len.saturating_sub(old_len);
        if guard.staged_bytes.saturating_add(growth) > self.max_staged_bytes {
            return Err(FsError::errno(Errno::Fbig));
        }
        guard.staged_bytes += growth;
        let entry = guard.handles.get_mut(&handle).ok_or(Errno::Badf)?;
        if new_len > entry.buffer.len() {
            entry.buffer.resize(new_len, 0);
        }
        entry.buffer[start..start + data.len()].copy_from_slice(data);
        entry.stat.size = entry.buffer.len() as u64;
        entry.dirty = true;
        Ok(data.len() as u64)
    }

    fn set_size(&self, handle: FsHandle, size: u64) -> Result<(), FsError> {
        let new_len = usize::try_from(size).map_err(|_| Errno::Fbig)?;
        let mut guard = self.inner.lock().unwrap();
        let old_len = {
            let entry = guard.handles.get(&handle).ok_or(Errno::Badf)?;
            if entry.is_dir {
                return Err(FsError::errno(Errno::IsDir));
            }
            if !entry.writable {
                return Err(FsError::errno(Errno::Badf));
            }
            entry.buffer.len()
        };
        if new_len > old_len {
            let growth = new_len - old_len;
            if guard.staged_bytes.saturating_add(growth) > self.max_staged_bytes {
                return Err(FsError::errno(Errno::Fbig));
            }
            guard.staged_bytes += growth;
        } else {
            guard.staged_bytes = guard.staged_bytes.saturating_sub(old_len - new_len);
        }
        let entry = guard.handles.get_mut(&handle).ok_or(Errno::Badf)?;
        entry.buffer.resize(new_len, 0);
        entry.stat.size = size;
        entry.dirty = true;
        Ok(())
    }

    fn set_flags(&self, handle: FsHandle, fd_flags: FdFlags) -> Result<(), FsError> {
        let mut guard = self.inner.lock().unwrap();
        let entry = guard.handles.get_mut(&handle).ok_or(Errno::Badf)?;
        entry.append = fd_flags.append;
        Ok(())
    }

    fn stat_handle(&self, handle: FsHandle) -> Result<FileStat, FsError> {
        let guard = self.inner.lock().unwrap();
        let entry = guard.handles.get(&handle).ok_or(Errno::Badf)?;
        Ok(entry.stat.clone())
    }

    fn sync(&self, handle: FsHandle, _data_only: bool) -> Result<(), FsError> {
        let flush = {
            let guard = self.inner.lock().unwrap();
            let entry = guard.handles.get(&handle).ok_or(Errno::Badf)?;
            if entry.dirty && entry.writable {
                Some((entry.path.clone(), entry.buffer.clone()))
            } else {
                None
            }
        };
        if let Some((path, bytes)) = flush {
            self.provider.write(&path, &bytes)?;
            let mut guard = self.inner.lock().unwrap();
            if let Some(entry) = guard.handles.get_mut(&handle) {
                entry.dirty = false;
            }
        }
        Ok(())
    }

    fn close(&self, handle: FsHandle, commit: bool) -> Result<(), FsError> {
        let removed = {
            let mut guard = self.inner.lock().unwrap();
            let entry = guard.handles.remove(&handle).ok_or(Errno::Badf)?;
            guard.staged_bytes = guard.staged_bytes.saturating_sub(entry.buffer.len());
            entry
        };
        if commit && removed.dirty && removed.writable {
            self.provider.write(&removed.path, &removed.buffer)?;
        }
        Ok(())
    }

    fn readdir_page(
        &self,
        handle: FsHandle,
        cursor: Option<&str>,
        max_entries: usize,
    ) -> Result<DirPage, FsError> {
        let path = {
            let guard = self.inner.lock().unwrap();
            let entry = guard.handles.get(&handle).ok_or(Errno::Badf)?;
            if !entry.is_dir {
                return Err(FsError::errno(Errno::NotDir));
            }
            entry.path.clone()
        };
        let mut listed = self.provider.list(&path)?;
        listed.sort_by(|a, b| a.0.cmp(&b.0));
        let start_idx = match cursor {
            None => 0,
            Some(c) => listed
                .iter()
                .position(|(name, _)| name.as_str() > c)
                .unwrap_or(listed.len()),
        };
        let take = max_entries.max(1);
        let slice = &listed[start_idx..listed.len().min(start_idx + take)];
        let next_cursor = if start_idx + slice.len() < listed.len() {
            slice.last().map(|(n, _)| n.clone())
        } else {
            None
        };
        let entries = slice
            .iter()
            .map(|(name, file_type)| {
                let full = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}/{name}")
                };
                DirEntry {
                    name: name.clone(),
                    file_type: *file_type,
                    ino: Self::path_ino(&full),
                }
            })
            .collect();
        Ok(DirPage {
            entries,
            next_cursor,
        })
    }

    fn stat_path(&self, path: &str, _follow_symlinks: bool) -> Result<FileStat, FsError> {
        self.provider.stat(path)
    }

    fn mkdir(&self, path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        self.provider.mkdir(path)
    }

    fn unlink(&self, path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        self.provider.remove(path)
    }

    fn rmdir(&self, path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        self.provider.rmdir(path)
    }

    fn rename(&self, old_path: &str, new_path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        self.provider.rename(old_path, new_path)
    }
}
