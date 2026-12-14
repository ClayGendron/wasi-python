//! Windows platform implementation isolating Win32 FFI for file identity, reparse-point checks,
//! `FILE_SHARE_READ` cache verification, and atomic temp-file publish.

use crate::platform::{FileIdentity, WalkedPath};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Component, Path, PathBuf};
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_SHARE_READ, GetFileInformationByHandle,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;

#[allow(unsafe_code)]
pub fn current_pid() -> u32 {
    // SAFETY: `GetCurrentProcessId` takes no parameters and never fails.
    unsafe { GetCurrentProcessId() }
}

pub fn default_cache_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(|base| PathBuf::from(base).join("wasiverse").join("cache"))
}

pub fn all_default_cache_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(base) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(&base).join("wasiverse").join("cache"));
        dirs.push(PathBuf::from(&base).join("wasi_python").join("cache"));
    }
    if let Some(legacy) = std::env::var_os("WASI_PYTHON_CACHE").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(legacy));
    }
    dirs
}

pub fn default_artifacts_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(|base| PathBuf::from(base).join("wasiverse").join("artifacts"))
}

fn wide_null(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

#[allow(unsafe_code)]
fn query_handle_info(handle: HANDLE) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::zeroed();
    // SAFETY: `handle` is an open Win32 file handle and `info` is a valid out-pointer.
    let ok = unsafe { GetFileInformationByHandle(handle, info.as_mut_ptr()) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `GetFileInformationByHandle` succeeded and initialized `info`.
    Ok(unsafe { info.assume_init() })
}

fn info_identity(info: &BY_HANDLE_FILE_INFORMATION) -> FileIdentity {
    let inode = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    FileIdentity {
        device: u64::from(info.dwVolumeSerialNumber),
        inode,
    }
}

#[allow(unsafe_code)]
pub fn path_identity(path: &Path) -> io::Result<FileIdentity> {
    let wide = wide_null(path);
    // SAFETY: `wide` is NUL-terminated UTF-16; returned handle is validated before wrapping.
    let raw = unsafe {
        CreateFileW(
            wide.as_ptr(),
            0,
            FILE_SHARE_READ,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is a newly opened valid handle.
    let owned = unsafe { OwnedHandle::from_raw_handle(raw as _) };
    let info = query_handle_info(owned.as_raw_handle() as HANDLE)?;
    Ok(info_identity(&info))
}

fn is_reparse_point(meta: &std::fs::Metadata) -> bool {
    (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

pub fn walk_host_path(
    path: &Path,
    refuse_writable_symlinks: bool,
    allow_missing: bool,
) -> io::Result<WalkedPath> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut cur = PathBuf::new();
    let mut chain = Vec::new();
    let mut missing = Vec::new();
    let mut hit_missing = false;

    for comp in abs.components() {
        match comp {
            Component::Prefix(p) => cur.push(p.as_os_str()),
            Component::RootDir => cur.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if hit_missing {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "parent traversal inside missing tail",
                    ));
                }
                cur.pop();
            }
            Component::Normal(seg) => {
                if hit_missing {
                    missing.push(seg.to_string_lossy().into_owned());
                    continue;
                }
                let next = cur.join(seg);
                match std::fs::symlink_metadata(&next) {
                    Ok(meta) => {
                        if refuse_writable_symlinks
                            && (is_reparse_point(&meta) || meta.file_type().is_symlink())
                        {
                            return Err(io::Error::new(
                                io::ErrorKind::PermissionDenied,
                                format!("reparse point '{}' refused", next.display()),
                            ));
                        }
                        cur = next;
                        chain.push(path_identity(&cur)?);
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound && allow_missing => {
                        hit_missing = true;
                        missing.push(seg.to_string_lossy().into_owned());
                    }
                    Err(e) => return Err(e),
                }
            }
        }
    }
    chain.reverse();
    Ok(WalkedPath {
        existing_path: cur,
        chain,
        missing,
    })
}

fn check_no_reparse_ancestors(path: &Path) -> io::Result<()> {
    let walked = walk_host_path(path, true, true)?;
    if walked.existing_path.exists() {
        let meta = std::fs::symlink_metadata(&walked.existing_path)?;
        if is_reparse_point(&meta) || !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "cache ancestor must be a real directory, not a reparse point",
            ));
        }
    }
    Ok(())
}

pub fn verify_existing_cache_dir(
    cache_dir: &Path,
    _allow_system_cache: bool,
) -> io::Result<PathBuf> {
    let abs = if cache_dir.is_absolute() {
        cache_dir.to_path_buf()
    } else {
        std::env::current_dir()?.join(cache_dir)
    };
    let walked = walk_host_path(&abs, true, false)?;
    let meta = std::fs::symlink_metadata(&walked.existing_path)?;
    if is_reparse_point(&meta) || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cache directory must be a real directory, not a reparse point",
        ));
    }
    std::fs::canonicalize(&walked.existing_path)
}

pub fn verify_or_create_cache_dir(
    cache_dir: &Path,
    allow_system_cache: bool,
) -> io::Result<PathBuf> {
    let abs = if cache_dir.is_absolute() {
        cache_dir.to_path_buf()
    } else {
        std::env::current_dir()?.join(cache_dir)
    };
    check_no_reparse_ancestors(&abs)?;
    if !abs.exists() {
        std::fs::create_dir_all(&abs)?;
    }
    verify_existing_cache_dir(&abs, allow_system_cache)
}

#[allow(unsafe_code)]
fn open_verified_file_path(full: &Path, for_execute: bool) -> io::Result<File> {
    let wide = wide_null(full);
    let access = if for_execute {
        FILE_GENERIC_READ | FILE_GENERIC_EXECUTE
    } else {
        FILE_GENERIC_READ
    };
    // SAFETY: `wide` is NUL-terminated UTF-16; returned handle is validated before wrapping.
    let raw = unsafe {
        CreateFileW(
            wide.as_ptr(),
            access,
            FILE_SHARE_READ,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is a newly opened valid handle owned by us.
    let file = unsafe { File::from_raw_handle(raw as _) };
    let info = query_handle_info(file.as_raw_handle() as HANDLE)?;
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "file entry is a reparse point",
        ));
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "file entry is a directory",
        ));
    }
    if info.nNumberOfLinks != 1 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "file entry must have exactly one link",
        ));
    }
    Ok(file)
}

pub fn open_verified_cache_file(
    cache_dir: &Path,
    file_name: &str,
    allow_system_cache: bool,
) -> io::Result<File> {
    if file_name.is_empty() || file_name.contains('/') || file_name.contains('\\') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid cache filename",
        ));
    }
    let dir = verify_existing_cache_dir(cache_dir, allow_system_cache)?;
    open_verified_file_path(&dir.join(file_name), true)
}

pub fn open_verified_private_file(path: &Path) -> io::Result<File> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "file path has no parent"))?;
    let _ = walk_host_path(parent, true, false)?;
    open_verified_file_path(path, false)
}

pub fn write_atomic_cache_file(
    cache_dir: &Path,
    file_name: &str,
    bytes: &[u8],
    allow_system_cache: bool,
) -> io::Result<()> {
    let dir = verify_or_create_cache_dir(cache_dir, allow_system_cache)?;
    let seq = crate::process::process().next_temp_id();
    let tmp_path = dir.join(format!(".{file_name}.tmp.{}.{seq}", current_pid()));
    let final_path = dir.join(file_name);
    let write_res = (|| -> io::Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        match std::fs::rename(&tmp_path, &final_path) {
            Ok(()) => Ok(()),
            // Concurrent immutable publish: another process already mapped/wrote the identical file.
            Err(e) if matches!(e.raw_os_error(), Some(32) | Some(183)) => {
                let _ = std::fs::remove_file(&tmp_path);
                Ok(())
            }
            Err(e) => Err(e),
        }
    })();
    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    write_res
}

pub fn write_atomic_private_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "file path has no parent"))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid UTF-8 file name"))?;
    write_atomic_cache_file(parent, file_name, bytes, false)
}
