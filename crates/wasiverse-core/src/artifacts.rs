#![forbid(unsafe_code)]
//! Persistent artifact store with read-only verification fast-path and feature-gated pinned
//! HTTPS download (`download` feature).

use crate::cache::{ModuleCache, VerifiedCompiledBytes};
use crate::error::CoreError;
use crate::platform::default_artifacts_dir;
use std::fs::File;
#[cfg(feature = "download")]
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(feature = "download")]
use wasiverse_manifest::verify_bytes_sha256;
use wasiverse_manifest::{
    ArtifactFile, CatalogManifest, ProgramEntry, current_host_platform, sha256_reader,
};

/// Verification status for one catalog file on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedFile {
    pub program: String,
    pub role: String,
    pub path: PathBuf,
    pub sha256: String,
    pub size_bytes: u64,
}

/// Manages pinned `.wasm` / `.cwasm` / library files under a versioned local artifact directory.
#[derive(Debug, Clone)]
pub struct ArtifactStore {
    root: PathBuf,
    manifest: CatalogManifest,
}

impl ArtifactStore {
    /// Open an artifact store at `root` using the provided catalog manifest.
    pub fn new(root: PathBuf, manifest: CatalogManifest) -> Self {
        Self { root, manifest }
    }

    /// Open the default user artifact store with the compiled-in catalog manifest.
    pub fn default_embedded() -> Result<Self, CoreError> {
        let root = default_artifacts_dir().ok_or_else(|| {
            CoreError::Artifact(
                "cannot determine default artifacts directory; set $WASIVERSE_ARTIFACTS or pass --dir"
                    .to_string(),
            )
        })?;
        let manifest = CatalogManifest::embedded()?;
        Ok(Self::new(root, manifest))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest(&self) -> &CatalogManifest {
        &self.manifest
    }

    /// Resolve the local storage path for a program file, scoped by `<release_tag>/<local_path>`.
    pub fn local_path_for(&self, program: &ProgramEntry, file: &ArtifactFile) -> PathBuf {
        let tag = program
            .release_tag
            .as_deref()
            .unwrap_or(&self.manifest.release_tag);
        self.root.join(tag).join(&file.local_path)
    }

    /// Read-only verification fast-path: checks whether all non-precompiled files for `program`
    /// already exist on disk with matching pinned SHA-256 digests, without acquiring any write lock.
    pub fn verify_program_readonly(
        &self,
        program_name: &str,
    ) -> Result<Vec<VerifiedFile>, CoreError> {
        let program = self
            .manifest
            .resolve_program(program_name)
            .ok_or_else(|| CoreError::Artifact(format!("unknown program '{program_name}'")))?;
        if program.files.is_empty() {
            return Err(CoreError::Artifact(format!(
                "program '{}' has no pinned files in manifest",
                program.name
            )));
        }
        let mut verified = Vec::new();
        for file in &program.files {
            if file.role == "cwasm" {
                continue;
            }
            let path = self.local_path_for(program, file);
            let f = File::open(&path).map_err(|e| {
                CoreError::Artifact(format!(
                    "missing artifact '{}' at '{}': {e}",
                    file.asset_name,
                    path.display()
                ))
            })?;
            let actual = sha256_reader(f, &file.asset_name)?;
            if actual != file.sha256 {
                return Err(CoreError::Artifact(format!(
                    "SHA-256 mismatch for '{}' at '{}': expected {}, got {actual}",
                    file.asset_name,
                    path.display(),
                    file.sha256
                )));
            }
            verified.push(VerifiedFile {
                program: program.name.clone(),
                role: file.role.clone(),
                path,
                sha256: actual,
                size_bytes: file.size_bytes,
            });
        }
        Ok(verified)
    }

    /// Verify a downloaded or locally staged precompiled `.cwasm` file against the pinned SHA-256
    /// in the manifest and atomically install it into the guarded `ModuleCache`.
    pub fn ingest_verified_cwasm(
        &self,
        program_name: &str,
        cpu_profile: &str,
        cwasm_bytes: Vec<u8>,
        cache: &ModuleCache,
    ) -> Result<PathBuf, CoreError> {
        let program = self
            .manifest
            .resolve_program(program_name)
            .ok_or_else(|| CoreError::Artifact(format!("unknown program '{program_name}'")))?;
        let platform = current_host_platform();
        let cwasm_entry = program
            .precompiled_for(platform, cpu_profile)
            .ok_or_else(|| {
                CoreError::UnverifiedModule(format!(
                    "no pinned precompiled module for program '{}' on '{platform}' ({cpu_profile})",
                    program.name
                ))
            })?;
        if let Some(expected_compat) = cwasm_entry.engine_compat_hash.as_deref()
            && !expected_compat.is_empty()
            && expected_compat != cache.engine_compat_hash()
        {
            return Err(CoreError::UnverifiedModule(format!(
                "precompiled module engine compatibility hash mismatch for '{}': manifest has {}, host engine has {}",
                program.name,
                expected_compat,
                cache.engine_compat_hash()
            )));
        }
        let guest_entry = program
            .file_by_role("snapshot")
            .or_else(|| program.file_by_role("plain"))
            .or_else(|| program.file_by_role("reactor"))
            .or_else(|| program.file_by_role("wasm"))
            .ok_or_else(|| {
                CoreError::Artifact(format!(
                    "program '{}' has no guest wasm digest in manifest",
                    program.name
                ))
            })?;
        let verified = VerifiedCompiledBytes::from_pinned_download(
            cwasm_bytes,
            &cwasm_entry.sha256,
            guest_entry.sha256.clone(),
            cpu_profile.to_string(),
            &cwasm_entry.asset_name,
        )?;
        cache.install_verified_cwasm(&verified)
    }

    /// Download and SHA-256 verify all pinned files for `program_name` (including matching platform
    /// precompiled `.cwasm` into `cache` when present). Runs read-only check first so read-only
    /// filesystems succeed with zero writes and zero HTTP calls when artifacts are already staged.
    #[cfg(feature = "download")]
    pub fn download_program(
        &self,
        program_name: &str,
        base_url_override: Option<&str>,
        cache: Option<&ModuleCache>,
        cpu_profile: &str,
    ) -> Result<Vec<VerifiedFile>, CoreError> {
        let program = self
            .manifest
            .resolve_program(program_name)
            .ok_or_else(|| CoreError::Artifact(format!("unknown program '{program_name}'")))?;
        let guest_sha = program
            .file_by_role("snapshot")
            .or_else(|| program.file_by_role("plain"))
            .or_else(|| program.file_by_role("reactor"))
            .or_else(|| program.file_by_role("wasm"))
            .map(|f| f.sha256.as_str());
        let needs_cwasm = match (cache, guest_sha) {
            (Some(cache_ref), Some(sha)) => {
                program
                    .precompiled_for(current_host_platform(), cpu_profile)
                    .is_some()
                    && !cache_ref.has_cached_for(sha)
            }
            _ => false,
        };

        if let Ok(already_ok) = self.verify_program_readonly(program_name) {
            if needs_cwasm && let Some(cache_ref) = cache {
                self.try_download_precompiled(
                    program_name,
                    base_url_override,
                    cache_ref,
                    cpu_profile,
                )?;
            }
            return Ok(already_ok);
        }

        let mut results = Vec::new();
        for file in &program.files {
            if file.role == "cwasm" {
                continue;
            }
            let dest = self.local_path_for(program, file);
            if let Ok(existing) = File::open(&dest)
                && let Ok(actual) = sha256_reader(existing, &file.asset_name)
                && actual == file.sha256
            {
                results.push(VerifiedFile {
                    program: program.name.clone(),
                    role: file.role.clone(),
                    path: dest,
                    sha256: actual,
                    size_bytes: file.size_bytes,
                });
                continue;
            }
            let url = self.manifest.asset_url(program, file, base_url_override);
            let raw = fetch_and_verify_asset(&url, file)?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let seq = crate::process::process().next_temp_id();
            let file_name = dest
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("artifact");
            let tmp = dest.with_file_name(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));
            let write_res: std::io::Result<()> = (|| {
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&tmp)?;
                f.write_all(&raw)?;
                f.sync_all()?;
                Ok(())
            })();
            if let Err(e) = write_res {
                let _ = std::fs::remove_file(&tmp);
                return Err(CoreError::Io(e));
            }
            if let Err(e) = std::fs::rename(&tmp, &dest) {
                let _ = std::fs::remove_file(&tmp);
                return Err(CoreError::Io(e));
            }
            results.push(VerifiedFile {
                program: program.name.clone(),
                role: file.role.clone(),
                path: dest,
                sha256: file.sha256.clone(),
                size_bytes: raw.len() as u64,
            });
        }

        if needs_cwasm && let Some(cache_ref) = cache {
            self.try_download_precompiled(program_name, base_url_override, cache_ref, cpu_profile)?;
        }
        Ok(results)
    }

    #[cfg(feature = "download")]
    fn try_download_precompiled(
        &self,
        program_name: &str,
        base_url_override: Option<&str>,
        cache: &ModuleCache,
        cpu_profile: &str,
    ) -> Result<Option<PathBuf>, CoreError> {
        let program = self
            .manifest
            .resolve_program(program_name)
            .ok_or_else(|| CoreError::Artifact(format!("unknown program '{program_name}'")))?;
        let platform = current_host_platform();
        let Some(cwasm_file) = program.precompiled_for(platform, cpu_profile) else {
            return Ok(None);
        };
        let url = self
            .manifest
            .asset_url(program, cwasm_file, base_url_override);
        let raw = fetch_and_verify_asset(&url, cwasm_file)?;
        let installed = self.ingest_verified_cwasm(&program.name, cpu_profile, raw, cache)?;
        Ok(Some(installed))
    }
}

#[cfg(feature = "download")]
fn validate_download_url(url: &str) -> Result<(), CoreError> {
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

#[cfg(feature = "download")]
fn fetch_and_verify_asset(url: &str, file: &ArtifactFile) -> Result<Vec<u8>, CoreError> {
    validate_download_url(url)?;
    let mut resp = ureq::get(url)
        .call()
        .map_err(|e| CoreError::Artifact(format!("HTTP fetch failed for '{url}': {e}")))?;
    let wire_limit = file
        .compressed_size_bytes
        .unwrap_or(file.size_bytes)
        .saturating_add(1024 * 1024)
        .min(512 * 1024 * 1024);
    let wire_bytes = resp
        .body_mut()
        .with_config()
        .limit(wire_limit)
        .read_to_vec()
        .map_err(|e| CoreError::Artifact(format!("failed reading body for '{url}': {e}")))?;

    if let Some(expected_compressed) = file.compressed_sha256.as_deref() {
        verify_bytes_sha256(&wire_bytes, expected_compressed, &file.asset_name)?;
    }

    let unpacked = if file.asset_name.ends_with(".zst") {
        use std::io::Read;
        let decoder = zstd::stream::read::Decoder::new(wire_bytes.as_slice()).map_err(|e| {
            CoreError::Artifact(format!(
                "zstd decoder init failed for '{}': {e}",
                file.asset_name
            ))
        })?;
        let cap = file.size_bytes.saturating_add(1);
        let mut out = Vec::with_capacity(file.size_bytes.min(64 * 1024 * 1024) as usize);
        decoder.take(cap).read_to_end(&mut out).map_err(|e| {
            CoreError::Artifact(format!(
                "zstd decompression failed for '{}': {e}",
                file.asset_name
            ))
        })?;
        if out.len() as u64 != file.size_bytes {
            return Err(CoreError::Artifact(format!(
                "decompressed size mismatch for '{}': expected {} bytes, got {}",
                file.asset_name,
                file.size_bytes,
                out.len()
            )));
        }
        out
    } else {
        wire_bytes
    };

    verify_bytes_sha256(&unpacked, &file.sha256, &file.asset_name)?;
    Ok(unpacked)
}
