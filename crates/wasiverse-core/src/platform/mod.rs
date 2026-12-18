//! Single audited platform FFI seam isolating OS-specific filesystem identity, cache security
//! checks, atomic private file creation, and process ID queries.
//!
//! All `#[cfg(unix)]` / `#[cfg(windows)]` platform branches and OS FFI `unsafe` calls in the
//! core crate are confined to this module (and the single `Module::deserialize_open_file` call
//! in `cache.rs`).

#[cfg(unix)]
mod posix;
#[cfg(windows)]
mod windows;

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Platform-independent file identity (`(dev, ino)` on POSIX; `(volume_serial, file_index)` on Windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileIdentity {
    pub device: u64,
    pub inode: u64,
}

/// Result of walking a host directory from its root without following untrusted symlinks.
#[derive(Debug, Clone)]
pub struct WalkedPath {
    /// Canonical resolved path of the deepest existing ancestor.
    pub existing_path: PathBuf,
    /// Chain of file identities from the deepest existing ancestor up to the filesystem root.
    pub chain: Vec<FileIdentity>,
    /// Any trailing missing path components beyond `existing_path` (only when `allow_missing` is true).
    pub missing: Vec<String>,
}

/// Current operating system process identifier (used for lock-free post-engine fork detection).
pub fn current_pid() -> u32 {
    #[cfg(unix)]
    {
        posix::current_pid()
    }
    #[cfg(windows)]
    {
        windows::current_pid()
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::process::id()
    }
}

/// Compute the default cache directory for this user, honoring `$WASIVERSE_CACHE` if set.
pub fn default_cache_dir() -> Option<PathBuf> {
    if let Ok(val) = std::env::var("WASIVERSE_CACHE")
        && !val.is_empty()
    {
        return Some(PathBuf::from(val));
    }
    #[cfg(unix)]
    {
        posix::default_cache_dir()
    }
    #[cfg(windows)]
    {
        windows::default_cache_dir()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

/// Return the default system-wide shared cache directory (`/usr/local/share/wasiverse/cache` on
/// Unix, `%ProgramData%\wasiverse\cache` on Windows).
pub fn default_system_cache_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let base = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());
        PathBuf::from(base).join("wasiverse").join("cache")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/usr/local/share/wasiverse/cache")
    }
}

/// Return EVERY cache directory computable by any process running as this user (including
/// `$WASIVERSE_CACHE`, `$XDG_CACHE_HOME`, `$HOME` defaults, and passwd-database homes).
pub fn all_computable_cache_dirs(explicit_cache: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(p) = explicit_cache {
        dirs.push(p.to_path_buf());
    }
    if let Ok(val) = std::env::var("WASIVERSE_CACHE")
        && !val.is_empty()
    {
        dirs.push(PathBuf::from(val));
    }
    #[cfg(unix)]
    {
        dirs.extend(posix::all_default_cache_dirs());
    }
    #[cfg(windows)]
    {
        dirs.extend(windows::all_default_cache_dirs());
    }
    dirs.push(default_system_cache_dir());
    let mut dedup = Vec::new();
    for d in dirs {
        if !dedup.contains(&d) {
            dedup.push(d);
        }
    }
    dedup
}

/// Default persistent artifact directory (`$WASIVERSE_ARTIFACTS`, `$XDG_DATA_HOME`, etc.).
pub fn default_artifacts_dir() -> Option<PathBuf> {
    if let Ok(val) = std::env::var("WASIVERSE_ARTIFACTS")
        && !val.is_empty()
    {
        return Some(PathBuf::from(val));
    }
    #[cfg(unix)]
    {
        posix::default_artifacts_dir()
    }
    #[cfg(windows)]
    {
        windows::default_artifacts_dir()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

/// Walk `path` resolving OS file identities for every existing ancestor and refusing symlinks
/// inside user-writable directories when `refuse_writable_symlinks` is true.
pub fn walk_host_path(
    path: &Path,
    refuse_writable_symlinks: bool,
    allow_missing: bool,
) -> io::Result<WalkedPath> {
    #[cfg(unix)]
    {
        posix::walk_host_path(path, refuse_writable_symlinks, allow_missing)
    }
    #[cfg(windows)]
    {
        windows::walk_host_path(path, refuse_writable_symlinks, allow_missing)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, refuse_writable_symlinks, allow_missing);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Read the OS file identity of an existing file or directory path without following the final link.
pub fn path_identity(path: &Path) -> io::Result<FileIdentity> {
    #[cfg(unix)]
    {
        posix::path_identity(path)
    }
    #[cfg(windows)]
    {
        windows::path_identity(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Ensure `cache_dir` exists with guarded private ownership and permissions (mode `0700` on POSIX,
/// or root-owned `0755` when `allow_system_cache` is true) and verify every ancestor directory on
/// the way to it cannot be modified by another user.
pub fn verify_or_create_cache_dir(
    cache_dir: &Path,
    allow_system_cache: bool,
) -> io::Result<PathBuf> {
    #[cfg(unix)]
    {
        posix::verify_or_create_cache_dir(cache_dir, allow_system_cache)
    }
    #[cfg(windows)]
    {
        windows::verify_or_create_cache_dir(cache_dir, allow_system_cache)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (cache_dir, allow_system_cache);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Verify an existing cache directory without creating missing directories (read-only safe).
pub fn verify_existing_cache_dir(
    cache_dir: &Path,
    allow_system_cache: bool,
) -> io::Result<PathBuf> {
    #[cfg(unix)]
    {
        posix::verify_existing_cache_dir(cache_dir, allow_system_cache)
    }
    #[cfg(windows)]
    {
        windows::verify_existing_cache_dir(cache_dir, allow_system_cache)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (cache_dir, allow_system_cache);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Open a `.cwasm` file inside an already-verified cache directory without check-to-open TOCTOU,
/// verifying regular file type, `nlink == 1`, private ownership/mode, and no unexpected ACLs.
pub fn open_verified_cache_file(
    cache_dir: &Path,
    file_name: &str,
    allow_system_cache: bool,
) -> io::Result<File> {
    #[cfg(unix)]
    {
        posix::open_verified_cache_file(cache_dir, file_name, allow_system_cache)
    }
    #[cfg(windows)]
    {
        windows::open_verified_cache_file(cache_dir, file_name, allow_system_cache)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (cache_dir, file_name, allow_system_cache);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Atomically write `bytes` into `cache_dir / file_name` with restrictive permissions (`0600`, or
/// `0644` for system caches), calling `sync_all` before rename so active `MAP_PRIVATE` readers
/// never observe `SIGBUS` or partial contents.
pub fn write_atomic_cache_file(
    cache_dir: &Path,
    file_name: &str,
    bytes: &[u8],
    allow_system_cache: bool,
) -> io::Result<()> {
    #[cfg(unix)]
    {
        posix::write_atomic_cache_file(cache_dir, file_name, bytes, allow_system_cache)
    }
    #[cfg(windows)]
    {
        windows::write_atomic_cache_file(cache_dir, file_name, bytes, allow_system_cache)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (cache_dir, file_name, bytes, allow_system_cache);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Verify a saved snapshot file is owned by the current user, regular, single-link, and not
/// writable by group/others, without creating nonexistent parent directories or rejecting
/// ordinary `0755` parent directories.
pub fn open_verified_private_file(path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        posix::open_verified_private_file(path)
    }
    #[cfg(windows)]
    {
        windows::open_verified_private_file(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Atomically write a private file (`0600` on POSIX) into an existing or newly created user
/// directory without requiring the parent directory itself to be `0700`.
pub fn write_atomic_private_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    #[cfg(unix)]
    {
        posix::write_atomic_private_file(path, bytes)
    }
    #[cfg(windows)]
    {
        windows::write_atomic_private_file(path, bytes)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, bytes);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported host platform",
        ))
    }
}

/// Create one new folder that only the current user may read, write or enter (`0700` on POSIX;
/// on Windows a folder under the user's own temporary folder inherits its owner-only access).
/// An existing folder at `path` is an error.
pub fn create_private_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir(path)
    }
}
