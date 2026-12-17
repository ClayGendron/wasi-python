#![forbid(unsafe_code)]
//! Where a download reads a release's files from, and how one file is streamed to disk: hashed as
//! it is written to a uniquely named temporary file beside its destination, and renamed into place
//! only once its pin matches, so two downloads of one program at once never see a partial file.

use crate::error::CoreError;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use wasiverse_manifest::ArtifactFile;

/// The environment variable that names a mirror for every download.
pub const BASE_URL_ENV: &str = "WASIVERSE_BASE_URL";

/// Where a download reads the release's files from.
#[derive(Debug, Clone, Copy)]
pub enum DownloadSource<'a> {
    /// A base URL: the given one, else `$WASIVERSE_BASE_URL`, else the manifest's. It must be
    /// `https://` or a loopback address.
    Url(Option<&'a str>),
    /// A folder holding the release's files by their asset names. No socket is opened.
    Folder(&'a Path),
}

/// The base URL a download from `explicit` uses: `explicit`, else `$WASIVERSE_BASE_URL` when it is
/// set and not empty, else `manifest_base`; the second value says whether it came from the
/// environment, so a refusal can name the variable.
pub fn effective_base_url(explicit: Option<&str>, manifest_base: &str) -> (String, bool) {
    if let Some(url) = explicit {
        return (url.to_string(), false);
    }
    match std::env::var(BASE_URL_ENV) {
        Ok(url) if !url.trim().is_empty() => (url.trim().to_string(), true),
        _ => (manifest_base.to_string(), false),
    }
}

/// The host (with its port) a base URL names, as a person reads it.
pub fn url_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest)
}

/// Refuse any URL that is neither `https://` nor plain HTTP to a loopback address.
pub fn validate_download_url(url: &str) -> Result<(), CoreError> {
    if url.starts_with("https://") {
        return Ok(());
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let authority = rest.split('/').next().unwrap_or("");
        let is_loopback = !authority.contains('@')
            && (authority.starts_with("127.0.0.1:")
                || authority == "127.0.0.1"
                || authority.starts_with("localhost:")
                || authority == "localhost"
                || authority.starts_with("[::1]:")
                || authority == "[::1]");
        if is_loopback {
            return Ok(());
        }
    }
    Err(CoreError::Artifact(format!(
        "refusing non-HTTPS artifact URL '{url}'"
    )))
}

/// Counts the bytes a download has read off the wire, for a progress display.
pub struct Progress<'a> {
    done: u64,
    total: u64,
    report: &'a mut dyn FnMut(u64, u64),
}

impl<'a> Progress<'a> {
    pub fn new(total: u64, report: &'a mut dyn FnMut(u64, u64)) -> Self {
        Self {
            done: 0,
            total,
            report,
        }
    }

    fn advance(&mut self, n: usize) {
        self.done = self.done.saturating_add(n as u64);
        (self.report)(self.done.min(self.total), self.total);
    }
}

/// A reader that hashes and counts what passes through it.
struct Hashing<'p, 'r, R> {
    inner: R,
    hasher: Sha256,
    len: u64,
    progress: &'p mut Progress<'r>,
}

impl<R: Read> Read for Hashing<'_, '_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hasher.update(&buf[..n]);
        self.len += n as u64;
        self.progress.advance(n);
        Ok(n)
    }
}

/// A writer that hashes and counts what passes through it.
struct HashingWriter<W> {
    inner: W,
    hasher: Sha256,
    len: u64,
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        self.len += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn mismatch(asset: &str, expected: &str, actual: &str) -> CoreError {
    CoreError::Artifact(format!(
        "SHA-256 mismatch for '{asset}': expected {expected}, got {actual}"
    ))
}

/// Open one asset at its source, with the most bytes the wire may carry for it.
fn open_asset(
    source_base: &Source<'_>,
    asset_url: &str,
    file: &ArtifactFile,
) -> Result<Box<dyn Read>, CoreError> {
    let wire_limit = file
        .compressed_size_bytes
        .unwrap_or(file.size_bytes)
        .saturating_add(1024 * 1024);
    match source_base {
        Source::Folder(dir) => {
            let path = dir.join(&file.asset_name);
            let f = File::open(&path).map_err(|e| {
                CoreError::Artifact(format!(
                    "cannot read '{}' from '{}': {e}",
                    file.asset_name,
                    dir.display()
                ))
            })?;
            Ok(Box::new(f.take(wire_limit)))
        }
        Source::Url => {
            validate_download_url(asset_url)?;
            let resp = ureq::get(asset_url).call().map_err(|e| {
                CoreError::Artifact(format!("HTTP fetch failed for '{asset_url}': {e}"))
            })?;
            Ok(Box::new(
                resp.into_body()
                    .into_with_config()
                    .limit(wire_limit)
                    .reader(),
            ))
        }
    }
}

/// The resolved source of one program's download.
pub(crate) enum Source<'a> {
    Url,
    Folder(&'a Path),
}

/// Stream one asset into `sink`, decompressing a `.zst` asset, and check both pins. Returns the
/// number of unpacked bytes written.
fn stream_asset(
    reader: Box<dyn Read>,
    file: &ArtifactFile,
    sink: &mut dyn Write,
    progress: &mut Progress<'_>,
) -> Result<u64, CoreError> {
    let what = |e: std::io::Error| {
        CoreError::Artifact(format!("failed reading '{}': {e}", file.asset_name))
    };
    let mut wire = Hashing {
        inner: reader,
        hasher: Sha256::new(),
        len: 0,
        progress,
    };
    let mut out = HashingWriter {
        inner: sink,
        hasher: Sha256::new(),
        len: 0,
    };
    if file.asset_name.ends_with(".zst") {
        let decoded = (|| -> std::io::Result<()> {
            let decoder = zstd::stream::read::Decoder::new(&mut wire)?;
            let mut capped = decoder.take(file.size_bytes.saturating_add(1));
            std::io::copy(&mut capped, &mut out)?;
            // The compressed pin covers every byte on the wire, so read what the decoder left.
            let mut rest = capped.into_inner().finish();
            std::io::copy(&mut rest, &mut std::io::sink())?;
            Ok(())
        })();
        if let Err(e) = decoded {
            // A changed byte usually breaks the stream before the end: read the rest, so the
            // refusal names both digests when the compressed pin is what failed.
            std::io::copy(&mut wire, &mut std::io::sink()).map_err(what)?;
            check_wire(&wire.hasher, file)?;
            return Err(CoreError::Artifact(format!(
                "zstd decompression failed for '{}': {e}",
                file.asset_name
            )));
        }
    } else {
        std::io::copy(&mut wire, &mut out).map_err(what)?;
    }
    out.flush().map_err(what)?;
    check_wire(&wire.hasher, file)?;
    if out.len != file.size_bytes {
        return Err(CoreError::Artifact(format!(
            "size mismatch for '{}': expected {} bytes, got {}",
            file.asset_name, file.size_bytes, out.len
        )));
    }
    let actual = hex(&out.hasher.clone().finalize());
    if actual != file.sha256 {
        return Err(mismatch(&file.asset_name, &file.sha256, &actual));
    }
    Ok(out.len)
}

/// Check the bytes read off the wire against the compressed pin, when there is one.
fn check_wire(hasher: &Sha256, file: &ArtifactFile) -> Result<(), CoreError> {
    if let Some(expected) = file.compressed_sha256.as_deref() {
        let actual = hex(&hasher.clone().finalize());
        if actual != expected {
            return Err(mismatch(&file.asset_name, expected, &actual));
        }
    }
    Ok(())
}

/// Read one asset whole into memory, checked against its pins.
pub(crate) fn fetch_to_vec(
    source: &Source<'_>,
    asset_url: &str,
    file: &ArtifactFile,
    progress: &mut Progress<'_>,
) -> Result<Vec<u8>, CoreError> {
    let reader = open_asset(source, asset_url, file)?;
    let mut buf = Vec::with_capacity(file.size_bytes.min(64 * 1024 * 1024) as usize);
    stream_asset(reader, file, &mut buf, progress)?;
    Ok(buf)
}

/// Stream one asset to `dest`: into a uniquely named temporary file in the same folder, renamed
/// into place once its pins match. A failed or refused download leaves no file behind.
pub(crate) fn fetch_to_path(
    source: &Source<'_>,
    asset_url: &str,
    file: &ArtifactFile,
    dest: &Path,
    progress: &mut Progress<'_>,
) -> Result<u64, CoreError> {
    let reader = open_asset(source, asset_url, file)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = temp_path_beside(dest);
    let result: Result<u64, CoreError> = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let n = stream_asset(reader, file, &mut f, progress)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, dest)?;
        Ok(n)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn temp_path_beside(dest: &Path) -> PathBuf {
    let seq = crate::process::process().next_temp_id();
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("artifact");
    dest.with_file_name(format!(".{name}.tmp.{}.{seq}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_of_a_base_url_keeps_its_port() {
        assert_eq!(url_host("http://127.0.0.1:8080/base"), "127.0.0.1:8080");
        assert_eq!(
            url_host("https://github.com/ClayGendron/wasi-python/releases/download"),
            "github.com"
        );
    }

    #[test]
    fn plain_http_is_refused_unless_it_is_loopback() {
        assert!(validate_download_url("http://127.0.0.1:9/x").is_ok());
        assert!(validate_download_url("https://example.com/x").is_ok());
        assert!(validate_download_url("http://example.com/x").is_err());
        assert!(validate_download_url("http://127.0.0.1@example.com/x").is_err());
    }
}
