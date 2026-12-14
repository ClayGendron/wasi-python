#![forbid(unsafe_code)]
//! Capability-confined host directory backend (`HostDirFs`) backed by `cap-std`.

use crate::fs::{
    AccessMode, FdFlags, FsError, FsHandle, HandleFs, OpenFlags, OpenedHandle, TimeSpec,
    WriteTarget,
};
use crate::types::{DirEntry, DirPage, Errno, FileStat, FileType};
use cap_std::ambient_authority;
#[cfg(unix)]
use cap_std::fs::OpenOptionsExt;
use cap_std::fs::{Dir, Metadata, OpenOptions};
use std::collections::BTreeMap;
use std::fs::{File as StdFile, FileTimes};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct HostFileHandle {
    file: Mutex<StdFile>,
    writable: bool,
    append: Mutex<bool>,
}

enum OpenHostHandle {
    File(Arc<HostFileHandle>),
    Dir(Arc<Mutex<Dir>>),
}

struct HostHandleTable {
    next_handle: FsHandle,
    handles: BTreeMap<FsHandle, OpenHostHandle>,
}

/// Capability-confined host directory mount implementing `HandleFs`.
pub struct HostDirFs {
    root: Dir,
    writable: bool,
    handles: Mutex<HostHandleTable>,
}

impl HostDirFs {
    /// Wrap an already-opened capability directory handle.
    pub fn from_dir(dir: Dir, writable: bool) -> Self {
        Self {
            root: dir,
            writable,
            handles: Mutex::new(HostHandleTable {
                next_handle: 1,
                handles: BTreeMap::new(),
            }),
        }
    }

    /// Open a host directory path as a capability-confined root.
    pub fn open_ambient(path: &Path, writable: bool) -> Result<Self, FsError> {
        let dir = Dir::open_ambient_dir(path, ambient_authority()).map_err(io_error_to_fs_error)?;
        Ok(Self::from_dir(dir, writable))
    }

    pub fn into_arc(self) -> Arc<dyn HandleFs> {
        Arc::new(self)
    }

    fn insert_handle(&self, entry: OpenHostHandle) -> FsHandle {
        let mut guard = self.handles.lock().unwrap();
        let handle = guard.next_handle;
        guard.next_handle += 1;
        guard.handles.insert(handle, entry);
        handle
    }

    fn open_directory_handle(
        &self,
        path: &str,
        open_flags: OpenFlags,
        access: AccessMode,
        fd_flags: FdFlags,
    ) -> Result<OpenedHandle, FsError> {
        if open_flags.create && open_flags.exclusive {
            return Err(FsError::errno(Errno::Exist));
        }
        if access.allows_write() || open_flags.truncate || fd_flags.append {
            return Err(FsError::errno(Errno::IsDir));
        }
        let dir = if path.is_empty() {
            self.root.try_clone().map_err(io_error_to_fs_error)?
        } else {
            self.root.open_dir(path).map_err(io_error_to_fs_error)?
        };
        let meta = dir.dir_metadata().map_err(io_error_to_fs_error)?;
        let stat = cap_metadata_to_stat(&meta);
        let handle = self.insert_handle(OpenHostHandle::Dir(Arc::new(Mutex::new(dir))));
        Ok(OpenedHandle { handle, stat })
    }
}

impl HandleFs for HostDirFs {
    fn open(
        &self,
        path: &str,
        folder_only: bool,
        follow_symlinks: bool,
        open_flags: OpenFlags,
        access: AccessMode,
        fd_flags: FdFlags,
    ) -> Result<OpenedHandle, FsError> {
        let needs_write =
            access.allows_write() || open_flags.create || open_flags.truncate || fd_flags.append;
        if needs_write && !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }

        if path.is_empty() {
            return self.open_directory_handle(path, open_flags, access, fd_flags);
        }

        // Pre-open type inspection rejects FIFOs, sockets, and device nodes before calling open
        // and routes directories through capability-checked `open_dir`.
        match self.root.symlink_metadata(path) {
            Ok(sym_meta) => {
                if open_flags.create && open_flags.exclusive {
                    return Err(FsError::errno(Errno::Exist));
                }
                if sym_meta.is_symlink() {
                    if !follow_symlinks {
                        return Err(FsError::errno(Errno::Loop));
                    }
                    match self.root.metadata(path) {
                        Ok(target_meta) => {
                            if target_meta.is_dir() {
                                return self
                                    .open_directory_handle(path, open_flags, access, fd_flags);
                            }
                            if !target_meta.is_file() {
                                return Err(FsError::errno(Errno::Nxio));
                            }
                        }
                        Err(e) if e.kind() == ErrorKind::NotFound => {
                            if !open_flags.create || folder_only || open_flags.directory {
                                return Err(FsError::errno(Errno::NoEnt));
                            }
                        }
                        Err(e) => return Err(io_error_to_fs_error(e)),
                    }
                } else if sym_meta.is_dir() {
                    return self.open_directory_handle(path, open_flags, access, fd_flags);
                } else if !sym_meta.is_file() {
                    return Err(FsError::errno(Errno::Nxio));
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if !open_flags.create || folder_only || open_flags.directory {
                    return Err(FsError::errno(Errno::NoEnt));
                }
            }
            Err(e) => return Err(io_error_to_fs_error(e)),
        }

        if folder_only || open_flags.directory {
            return Err(FsError::errno(Errno::NotDir));
        }

        let mut opts = OpenOptions::new();
        let handle_writable = access.allows_write() || fd_flags.append;
        opts.read(access.allows_read() || !handle_writable);
        opts.write(handle_writable || open_flags.create || open_flags.truncate);
        if open_flags.create && open_flags.exclusive {
            opts.create_new(true);
        } else {
            opts.create(open_flags.create);
        }
        opts.truncate(open_flags.truncate);

        #[cfg(unix)]
        {
            // Open non-blocking so a FIFO swapped in after the metadata check cannot hang.
            let mut flags = libc::O_NONBLOCK;
            if !follow_symlinks {
                flags |= libc::O_NOFOLLOW;
            }
            opts.custom_flags(flags);
        }

        let cap_file = self
            .root
            .open_with(path, &opts)
            .map_err(io_error_to_fs_error)?;
        let std_file = cap_file.into_std();

        // Post-open verification closes any TOCTOU window against non-regular files.
        let meta = std_file.metadata().map_err(io_error_to_fs_error)?;
        if meta.is_dir() {
            return Err(FsError::errno(Errno::IsDir));
        }
        if !meta.is_file() {
            return Err(FsError::errno(Errno::Nxio));
        }

        let stat = std_metadata_to_stat(&meta);
        let handle = self.insert_handle(OpenHostHandle::File(Arc::new(HostFileHandle {
            file: Mutex::new(std_file),
            writable: handle_writable,
            append: Mutex::new(fd_flags.append),
        })));
        Ok(OpenedHandle { handle, stat })
    }

    fn read_at(&self, handle: FsHandle, offset: u64, max_bytes: usize) -> Result<Vec<u8>, FsError> {
        let fh = {
            let guard = self.handles.lock().unwrap();
            match guard.handles.get(&handle) {
                Some(OpenHostHandle::File(f)) => Arc::clone(f),
                Some(OpenHostHandle::Dir(_)) => return Err(FsError::errno(Errno::IsDir)),
                None => return Err(FsError::errno(Errno::Badf)),
            }
        };
        if max_bytes == 0 {
            return Ok(Vec::new());
        }
        let mut file = fh.file.lock().unwrap();
        file.seek(SeekFrom::Start(offset))
            .map_err(io_error_to_fs_error)?;
        let mut buf = vec![0u8; max_bytes];
        let mut filled = 0usize;
        while filled < max_bytes {
            match file.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(io_error_to_fs_error(e)),
            }
        }
        buf.truncate(filled);
        Ok(buf)
    }

    fn write(&self, handle: FsHandle, target: WriteTarget, data: &[u8]) -> Result<u64, FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        let fh = {
            let guard = self.handles.lock().unwrap();
            match guard.handles.get(&handle) {
                Some(OpenHostHandle::File(f)) => Arc::clone(f),
                Some(OpenHostHandle::Dir(_)) => return Err(FsError::errno(Errno::IsDir)),
                None => return Err(FsError::errno(Errno::Badf)),
            }
        };
        if !fh.writable {
            return Err(FsError::errno(Errno::Badf));
        }
        let append = *fh.append.lock().unwrap();
        let mut file = fh.file.lock().unwrap();
        match target {
            WriteTarget::Append => {
                file.seek(SeekFrom::End(0)).map_err(io_error_to_fs_error)?;
            }
            WriteTarget::At(_) if append => {
                file.seek(SeekFrom::End(0)).map_err(io_error_to_fs_error)?;
            }
            WriteTarget::At(off) => {
                file.seek(SeekFrom::Start(off))
                    .map_err(io_error_to_fs_error)?;
            }
        }
        file.write_all(data).map_err(io_error_to_fs_error)?;
        Ok(data.len() as u64)
    }

    fn set_size(&self, handle: FsHandle, size: u64) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        let fh = {
            let guard = self.handles.lock().unwrap();
            match guard.handles.get(&handle) {
                Some(OpenHostHandle::File(f)) => Arc::clone(f),
                Some(OpenHostHandle::Dir(_)) => return Err(FsError::errno(Errno::IsDir)),
                None => return Err(FsError::errno(Errno::Badf)),
            }
        };
        if !fh.writable {
            return Err(FsError::errno(Errno::Badf));
        }
        let file = fh.file.lock().unwrap();
        file.set_len(size).map_err(io_error_to_fs_error)?;
        Ok(())
    }

    fn set_flags(&self, handle: FsHandle, fd_flags: FdFlags) -> Result<(), FsError> {
        let fh = {
            let guard = self.handles.lock().unwrap();
            match guard.handles.get(&handle) {
                Some(OpenHostHandle::File(f)) => Some(Arc::clone(f)),
                Some(OpenHostHandle::Dir(_)) => None,
                None => return Err(FsError::errno(Errno::Badf)),
            }
        };
        if let Some(f) = fh {
            *f.append.lock().unwrap() = fd_flags.append;
        }
        Ok(())
    }

    fn stat_handle(&self, handle: FsHandle) -> Result<FileStat, FsError> {
        let entry = {
            let guard = self.handles.lock().unwrap();
            match guard.handles.get(&handle) {
                Some(OpenHostHandle::File(f)) => OpenHostHandle::File(Arc::clone(f)),
                Some(OpenHostHandle::Dir(d)) => OpenHostHandle::Dir(Arc::clone(d)),
                None => return Err(FsError::errno(Errno::Badf)),
            }
        };
        match entry {
            OpenHostHandle::File(f) => {
                let file = f.file.lock().unwrap();
                let meta = file.metadata().map_err(io_error_to_fs_error)?;
                Ok(std_metadata_to_stat(&meta))
            }
            OpenHostHandle::Dir(d) => {
                let dir = d.lock().unwrap();
                let meta = dir.dir_metadata().map_err(io_error_to_fs_error)?;
                Ok(cap_metadata_to_stat(&meta))
            }
        }
    }

    fn sync(&self, handle: FsHandle, data_only: bool) -> Result<(), FsError> {
        let fh = {
            let guard = self.handles.lock().unwrap();
            match guard.handles.get(&handle) {
                Some(OpenHostHandle::File(f)) => Some(Arc::clone(f)),
                Some(OpenHostHandle::Dir(_)) => None,
                None => return Err(FsError::errno(Errno::Badf)),
            }
        };
        if let Some(f) = fh {
            let file = f.file.lock().unwrap();
            if data_only {
                file.sync_data().map_err(io_error_to_fs_error)?;
            } else {
                file.sync_all().map_err(io_error_to_fs_error)?;
            }
        }
        Ok(())
    }

    fn close(&self, handle: FsHandle, _commit: bool) -> Result<(), FsError> {
        let mut guard = self.handles.lock().unwrap();
        guard.handles.remove(&handle).ok_or(Errno::Badf)?;
        Ok(())
    }

    fn readdir_page(
        &self,
        handle: FsHandle,
        cursor: Option<&str>,
        max_entries: usize,
    ) -> Result<DirPage, FsError> {
        let dir_arc = {
            let guard = self.handles.lock().unwrap();
            match guard.handles.get(&handle) {
                Some(OpenHostHandle::Dir(d)) => Arc::clone(d),
                Some(OpenHostHandle::File(_)) => return Err(FsError::errno(Errno::NotDir)),
                None => return Err(FsError::errno(Errno::Badf)),
            }
        };
        let dir = dir_arc.lock().unwrap();
        let read_dir = dir.entries().map_err(io_error_to_fs_error)?;
        let mut all: Vec<DirEntry> = Vec::new();
        for item in read_dir {
            let entry = item.map_err(io_error_to_fs_error)?;
            let name_os = entry.file_name();
            let Some(name) = name_os.to_str() else {
                continue;
            };
            let file_type = match entry.file_type() {
                Ok(ft) => cap_file_type_to_wasi(&ft),
                Err(_) => FileType::Unknown,
            };
            let ino = entry
                .metadata()
                .ok()
                .map(|m| cap_metadata_ino(&m))
                .unwrap_or_else(|| fallback_ino(name));
            all.push(DirEntry {
                name: name.to_string(),
                file_type,
                ino,
            });
        }
        all.sort_by(|a, b| a.name.cmp(&b.name));

        let start = match cursor {
            None => 0,
            Some(c) => all
                .iter()
                .position(|e| e.name.as_str() > c)
                .unwrap_or(all.len()),
        };
        let take = max_entries.max(1);
        let end = all.len().min(start + take);
        let next_cursor = if end < all.len() {
            all.get(end - 1).map(|e| e.name.clone())
        } else {
            None
        };
        Ok(DirPage {
            entries: all[start..end].to_vec(),
            next_cursor,
        })
    }

    fn stat_path(&self, path: &str, follow_symlinks: bool) -> Result<FileStat, FsError> {
        let meta = if path.is_empty() {
            self.root.dir_metadata().map_err(io_error_to_fs_error)?
        } else if follow_symlinks {
            self.root.metadata(path).map_err(io_error_to_fs_error)?
        } else {
            self.root
                .symlink_metadata(path)
                .map_err(io_error_to_fs_error)?
        };
        Ok(cap_metadata_to_stat(&meta))
    }

    fn mkdir(&self, path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        if path.is_empty() {
            return Err(FsError::errno(Errno::Exist));
        }
        self.root.create_dir(path).map_err(io_error_to_fs_error)
    }

    fn unlink(&self, path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        if path.is_empty() {
            return Err(FsError::errno(Errno::IsDir));
        }
        match self.root.remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) => {
                if let Ok(meta) = self.root.symlink_metadata(path)
                    && meta.is_dir()
                {
                    return Err(FsError::errno(Errno::IsDir));
                }
                Err(io_error_to_fs_error(e))
            }
        }
    }

    fn rmdir(&self, path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        if path.is_empty() {
            return Err(FsError::errno(Errno::Busy));
        }
        self.root.remove_dir(path).map_err(io_error_to_fs_error)
    }

    fn rename(&self, old_path: &str, new_path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        if old_path.is_empty() || new_path.is_empty() {
            return Err(FsError::errno(Errno::Busy));
        }
        self.root
            .rename(old_path, &self.root, new_path)
            .map_err(io_error_to_fs_error)
    }

    fn set_times(
        &self,
        path: Option<&str>,
        handle: Option<FsHandle>,
        follow_symlinks: bool,
        atim: TimeSpec,
        mtim: TimeSpec,
    ) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        let mut times = FileTimes::new();
        match atim {
            TimeSpec::Omit => {}
            TimeSpec::Now => {
                times = times.set_accessed(SystemTime::now());
            }
            TimeSpec::TimestampNs(ns) => {
                times = times.set_accessed(UNIX_EPOCH + Duration::from_nanos(ns));
            }
        }
        match mtim {
            TimeSpec::Omit => {}
            TimeSpec::Now => {
                times = times.set_modified(SystemTime::now());
            }
            TimeSpec::TimestampNs(ns) => {
                times = times.set_modified(UNIX_EPOCH + Duration::from_nanos(ns));
            }
        }

        if let Some(h) = handle {
            let fh = {
                let guard = self.handles.lock().unwrap();
                match guard.handles.get(&h) {
                    Some(OpenHostHandle::File(f)) => Arc::clone(f),
                    Some(OpenHostHandle::Dir(_)) => return Err(FsError::errno(Errno::NotSup)),
                    None => return Err(FsError::errno(Errno::Badf)),
                }
            };
            let file = fh.file.lock().unwrap();
            return file.set_times(times).map_err(io_error_to_fs_error);
        }

        let Some(p) = path else {
            return Err(FsError::errno(Errno::Inval));
        };
        if p.is_empty() {
            return Err(FsError::errno(Errno::NotSup));
        }
        let mut opts = OpenOptions::new();
        opts.write(true);
        #[cfg(unix)]
        {
            let mut flags = libc::O_NONBLOCK;
            if !follow_symlinks {
                flags |= libc::O_NOFOLLOW;
            }
            opts.custom_flags(flags);
        }
        let cap_file = self
            .root
            .open_with(p, &opts)
            .map_err(io_error_to_fs_error)?;
        let std_file = cap_file.into_std();
        let meta = std_file.metadata().map_err(io_error_to_fs_error)?;
        if !meta.is_file() {
            return Err(FsError::errno(Errno::Nxio));
        }
        std_file.set_times(times).map_err(io_error_to_fs_error)
    }

    fn readlink(&self, path: &str) -> Result<String, FsError> {
        if path.is_empty() {
            return Err(FsError::errno(Errno::Inval));
        }
        let target = self
            .root
            .read_link_contents(path)
            .map_err(io_error_to_fs_error)?;
        target
            .into_os_string()
            .into_string()
            .map_err(|_| FsError::errno(Errno::Ilseq))
    }

    fn symlink(&self, target: &str, link_path: &str) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        if target.starts_with('/') {
            return Err(FsError::errno(Errno::Perm));
        }
        if link_path.is_empty() {
            return Err(FsError::errno(Errno::Exist));
        }
        self.root
            .symlink_contents(target, link_path)
            .map_err(io_error_to_fs_error)
    }

    fn link(&self, old_path: &str, new_path: &str, _follow_symlinks: bool) -> Result<(), FsError> {
        if !self.writable {
            return Err(FsError::errno(Errno::Rofs));
        }
        if old_path.is_empty() || new_path.is_empty() {
            return Err(FsError::errno(Errno::Perm));
        }
        self.root
            .hard_link(old_path, &self.root, new_path)
            .map_err(io_error_to_fs_error)
    }
}

fn io_error_to_fs_error(err: std::io::Error) -> FsError {
    #[cfg(unix)]
    if let Some(raw) = err.raw_os_error() {
        let errno = match raw {
            libc::ENXIO => Some(Errno::Nxio),
            libc::ELOOP => Some(Errno::Loop),
            libc::ENOTDIR => Some(Errno::NotDir),
            libc::EISDIR => Some(Errno::IsDir),
            libc::ENOTEMPTY => Some(Errno::NotEmpty),
            libc::EXDEV => Some(Errno::Xdev),
            libc::EROFS => Some(Errno::Rofs),
            libc::ENAMETOOLONG => Some(Errno::NameTooLong),
            libc::EEXIST => Some(Errno::Exist),
            libc::ENOENT => Some(Errno::NoEnt),
            libc::EACCES => Some(Errno::Acces),
            libc::EPERM => Some(Errno::Perm),
            libc::ENOSPC => Some(Errno::NoSpc),
            libc::EFBIG => Some(Errno::Fbig),
            libc::EMFILE => Some(Errno::Mfile),
            libc::EBUSY => Some(Errno::Busy),
            libc::EINVAL => Some(Errno::Inval),
            _ => None,
        };
        if let Some(code) = errno {
            return FsError::errno(code);
        }
    }
    FsError::errno(Errno::from_io_error(&err))
}

fn std_metadata_to_stat(meta: &std::fs::Metadata) -> FileStat {
    let file_type = std_file_type_to_wasi(&meta.file_type());
    let atim_ns = system_time_to_ns(meta.accessed().ok());
    let mtim_ns = system_time_to_ns(meta.modified().ok());
    let ctim_ns = system_time_to_ns(meta.created().ok()).max(mtim_ns);

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        FileStat {
            dev: meta.dev(),
            ino: meta.ino(),
            file_type,
            nlink: meta.nlink(),
            size: meta.len(),
            atim_ns,
            mtim_ns,
            ctim_ns,
        }
    }
    #[cfg(not(unix))]
    {
        FileStat {
            dev: 1,
            ino: 1,
            file_type,
            nlink: 1,
            size: meta.len(),
            atim_ns,
            mtim_ns,
            ctim_ns,
        }
    }
}

fn cap_metadata_to_stat(meta: &Metadata) -> FileStat {
    let file_type = cap_file_type_to_wasi(&meta.file_type());
    let atim_ns = meta
        .accessed()
        .ok()
        .map(|t| system_time_to_ns(Some(t.into_std())))
        .unwrap_or(0);
    let mtim_ns = meta
        .modified()
        .ok()
        .map(|t| system_time_to_ns(Some(t.into_std())))
        .unwrap_or(0);
    let ctim_ns = meta
        .created()
        .ok()
        .map(|t| system_time_to_ns(Some(t.into_std())))
        .unwrap_or(mtim_ns);

    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        FileStat {
            dev: meta.dev(),
            ino: meta.ino(),
            file_type,
            nlink: meta.nlink(),
            size: meta.len(),
            atim_ns,
            mtim_ns,
            ctim_ns,
        }
    }
    #[cfg(not(unix))]
    {
        FileStat {
            dev: 1,
            ino: 1,
            file_type,
            nlink: 1,
            size: meta.len(),
            atim_ns,
            mtim_ns,
            ctim_ns,
        }
    }
}

fn cap_metadata_ino(meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        meta.ino()
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        1
    }
}

fn std_file_type_to_wasi(ft: &std::fs::FileType) -> FileType {
    if ft.is_file() {
        FileType::RegularFile
    } else if ft.is_dir() {
        FileType::Directory
    } else if ft.is_symlink() {
        FileType::SymbolicLink
    } else {
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            if ft.is_block_device() {
                return FileType::BlockDevice;
            }
            if ft.is_char_device() {
                return FileType::CharacterDevice;
            }
            if ft.is_socket() {
                return FileType::SocketStream;
            }
        }
        FileType::Unknown
    }
}

fn cap_file_type_to_wasi(ft: &cap_std::fs::FileType) -> FileType {
    if ft.is_file() {
        FileType::RegularFile
    } else if ft.is_dir() {
        FileType::Directory
    } else if ft.is_symlink() {
        FileType::SymbolicLink
    } else {
        FileType::Unknown
    }
}

fn system_time_to_ns(t: Option<SystemTime>) -> u64 {
    t.and_then(|st| st.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

fn fallback_ino(name: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in name.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    if h == 0 { 1 } else { h }
}
