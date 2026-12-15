#![forbid(unsafe_code)]
//! Starting images (`Snapshot`, `SnapshotOrigin`), `.wpsnap` zlib persistence, and reactor
//! `prepare` capture.

use crate::error::CoreError;
use crate::grants::check_snapshot_dir_against_writable_grants;
use crate::platform::{open_verified_private_file, write_atomic_private_file};
use crate::process::process;
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;
use wasiverse_manifest::sha256_hex;

/// File format magic line matching the existing `.wpsnap` wire format.
pub const SNAPSHOT_MAGIC: &[u8] = b"wasi-python snapshot\n";
pub const SNAPSHOT_FORMAT_VERSION: u32 = 1;
pub const SNAPSHOT_PAGE_BYTES: usize = 65536;
pub const MAX_SNAPSHOT_HEADER_BYTES: usize = 17 * 1024 * 1024;
pub const MAX_SNAPSHOT_IMAGE_BYTES: usize = 4 * 1024 * 1024 * 1024;

/// 14-field provenance metadata binding a snapshot image to the exact artifact set that built it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotOrigin {
    pub prelude: String,
    pub prelude_sha256: String,
    pub prelude_fuel: Option<u64>,
    pub image_bytes: usize,
    pub image_sha256: String,
    pub home: String,
    pub guest_paths: Vec<String>,
    pub env_names: Vec<String>,
    pub snapshot_sha256: String,
    pub stdlib_zip_sha256: String,
    pub wasi_python: String,
    pub made_at: String,
    pub kind: String,
    pub parent_sha256: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SnapshotFileHeader {
    format: u32,
    codec: String,
    origin: SnapshotOrigin,
}

/// Immutable captured linear memory image paired with its validated origin metadata.
#[derive(Debug, Clone)]
pub struct Snapshot {
    image: Vec<u8>,
    origin: SnapshotOrigin,
}

impl Snapshot {
    /// Construct a validated snapshot from raw page-aligned linear memory bytes and its origin.
    pub fn from_raw(image: Vec<u8>, mut origin: SnapshotOrigin) -> Result<Self, CoreError> {
        validate_image_bytes(&image)?;
        let digest = sha256_hex(&image);
        if !origin.image_sha256.is_empty() && origin.image_sha256 != digest {
            return Err(CoreError::SnapshotMismatch(format!(
                "snapshot image digest mismatch: header {}, actual {digest}",
                origin.image_sha256
            )));
        }
        origin.image_sha256 = digest;
        origin.image_bytes = image.len();
        process()
            .stats
            .snapshots_made
            .fetch_add(1, Ordering::Relaxed);
        Ok(Self { image, origin })
    }

    pub fn image(&self) -> &[u8] {
        &self.image
    }

    pub fn origin(&self) -> &SnapshotOrigin {
        &self.origin
    }

    /// Verify that this snapshot matches the given binary and stdlib SHA-256 digests and memory cap.
    pub fn check(
        &self,
        snapshot_sha256: &str,
        stdlib_zip_sha256: &str,
        memory_limit: Option<usize>,
    ) -> Result<(), CoreError> {
        if self.origin.snapshot_sha256 != snapshot_sha256 {
            return Err(CoreError::SnapshotMismatch(format!(
                "snapshot was made with binary {}, current binary is {snapshot_sha256}; make it again with this set",
                self.origin.snapshot_sha256
            )));
        }
        if self.origin.stdlib_zip_sha256 != stdlib_zip_sha256 {
            return Err(CoreError::SnapshotMismatch(format!(
                "snapshot was made with stdlib {}, current stdlib is {stdlib_zip_sha256}; make it again with this set",
                self.origin.stdlib_zip_sha256
            )));
        }
        if let Some(limit) = memory_limit
            && self.image.len() > limit
        {
            return Err(CoreError::SnapshotMismatch(format!(
                "snapshot image size {} exceeds memory limit {limit}",
                self.image.len()
            )));
        }
        Ok(())
    }

    /// Save this snapshot atomically to `path` with mode `0600` after verifying its directory does
    /// not overlap any active writable guest grant.
    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        let parent = path.parent().ok_or_else(|| {
            CoreError::SnapshotMismatch("snapshot save path has no parent directory".to_string())
        })?;
        let _ = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| CoreError::SnapshotMismatch("invalid snapshot filename".to_string()))?;
        let _guard = check_snapshot_dir_against_writable_grants(parent)?;

        let header = SnapshotFileHeader {
            format: SNAPSHOT_FORMAT_VERSION,
            codec: "zlib".to_string(),
            origin: self.origin.clone(),
        };
        let header_json = serde_json::to_vec(&header).map_err(|e| {
            CoreError::SnapshotMismatch(format!("failed serializing snapshot header: {e}"))
        })?;
        if header_json.len() > MAX_SNAPSHOT_HEADER_BYTES {
            return Err(CoreError::SnapshotMismatch(format!(
                "snapshot header {} exceeds max {} bytes",
                header_json.len(),
                MAX_SNAPSHOT_HEADER_BYTES
            )));
        }

        let mut payload =
            Vec::with_capacity(SNAPSHOT_MAGIC.len() + header_json.len() + 1 + self.image.len() / 3);
        payload.extend_from_slice(SNAPSHOT_MAGIC);
        payload.extend_from_slice(&header_json);
        payload.push(b'\n');
        {
            let mut encoder = ZlibEncoder::new(&mut payload, Compression::fast());
            encoder.write_all(&self.image)?;
            encoder.finish()?;
        }

        write_atomic_private_file(path, &payload)?;
        Ok(())
    }

    /// Load and verify a saved `.wpsnap` file after enforcing private file permissions (`0600`),
    /// non-overlap with active writable grants, bounded header/image decompression, and SHA-256.
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        Self::load_with_max_bytes(path, None)
    }

    /// Load and verify a saved `.wpsnap` file while rejecting any declared uncompressed image size
    /// exceeding `max_image_bytes` BEFORE inflating the compressed payload.
    pub fn load_with_max_bytes(
        path: &Path,
        max_image_bytes: Option<usize>,
    ) -> Result<Self, CoreError> {
        let parent = path.parent().ok_or_else(|| {
            CoreError::SnapshotMismatch("snapshot load path has no parent directory".to_string())
        })?;
        let _guard = check_snapshot_dir_against_writable_grants(parent)?;
        let file = open_verified_private_file(path).map_err(|e| {
            CoreError::SnapshotMismatch(format!("refusing snapshot file '{}': {e}", path.display()))
        })?;
        let mut reader = BufReader::new(file);

        let mut magic = Vec::new();
        read_bounded_line(&mut reader, 64, &mut magic)?;
        if magic != SNAPSHOT_MAGIC {
            return Err(CoreError::SnapshotMismatch(
                "file is not a valid snapshot (bad magic header)".to_string(),
            ));
        }

        let mut header_line = Vec::new();
        read_bounded_line(&mut reader, MAX_SNAPSHOT_HEADER_BYTES + 1, &mut header_line)?;
        if header_line.len() > MAX_SNAPSHOT_HEADER_BYTES {
            return Err(CoreError::SnapshotMismatch(
                "snapshot header exceeds maximum allowed size".to_string(),
            ));
        }
        let header: SnapshotFileHeader = serde_json::from_slice(&header_line).map_err(|e| {
            CoreError::SnapshotMismatch(format!("corrupt snapshot header JSON: {e}"))
        })?;
        if header.format != SNAPSHOT_FORMAT_VERSION {
            return Err(CoreError::SnapshotMismatch(format!(
                "unsupported snapshot format version {}",
                header.format
            )));
        }
        if header.codec != "zlib" {
            return Err(CoreError::SnapshotMismatch(format!(
                "unsupported snapshot codec '{}'",
                header.codec
            )));
        }
        let cap = max_image_bytes
            .unwrap_or(MAX_SNAPSHOT_IMAGE_BYTES)
            .min(MAX_SNAPSHOT_IMAGE_BYTES);
        if header.origin.image_bytes == 0
            || header.origin.image_bytes > cap
            || !header
                .origin
                .image_bytes
                .is_multiple_of(SNAPSHOT_PAGE_BYTES)
        {
            return Err(CoreError::SnapshotMismatch(format!(
                "invalid snapshot declared image size {} (limit {cap})",
                header.origin.image_bytes
            )));
        }

        let max_read = (header.origin.image_bytes as u64).saturating_add(1);
        let mut decoder = ZlibDecoder::new(reader).take(max_read);
        let mut image = Vec::with_capacity(header.origin.image_bytes.min(64 * 1024 * 1024));
        decoder.read_to_end(&mut image).map_err(|e| {
            CoreError::SnapshotMismatch(format!("failed decompressing snapshot image: {e}"))
        })?;
        if image.len() != header.origin.image_bytes {
            return Err(CoreError::SnapshotMismatch(format!(
                "decompressed snapshot length {} does not match header {}",
                image.len(),
                header.origin.image_bytes
            )));
        }
        validate_image_bytes(&image)?;
        let actual_sha = sha256_hex(&image);
        if actual_sha != header.origin.image_sha256 {
            return Err(CoreError::SnapshotMismatch(format!(
                "snapshot image SHA-256 mismatch: expected {}, got {actual_sha}",
                header.origin.image_sha256
            )));
        }
        Ok(Self {
            image,
            origin: header.origin,
        })
    }
}

fn validate_image_bytes(image: &[u8]) -> Result<(), CoreError> {
    if image.is_empty()
        || image.len() > MAX_SNAPSHOT_IMAGE_BYTES
        || !image.len().is_multiple_of(SNAPSHOT_PAGE_BYTES)
    {
        return Err(CoreError::SnapshotMismatch(format!(
            "snapshot image size {} must be non-empty, <= 4 GiB, and a multiple of 64 KiB",
            image.len()
        )));
    }
    Ok(())
}

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    max_len: usize,
    out: &mut Vec<u8>,
) -> Result<(), CoreError> {
    out.clear();
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        if let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if out.len().saturating_add(take) > max_len {
                return Err(CoreError::SnapshotMismatch(
                    "snapshot header line exceeded size bound".to_string(),
                ));
            }
            out.extend_from_slice(&buf[..take]);
            reader.consume(take);
            break;
        }
        let len = buf.len();
        if out.len().saturating_add(len) > max_len {
            return Err(CoreError::SnapshotMismatch(
                "snapshot header line exceeded size bound".to_string(),
            ));
        }
        out.extend_from_slice(buf);
        reader.consume(len);
    }
    Ok(())
}
