#![forbid(unsafe_code)]
//! The store as the front door uses it: the default folder, and the engine's compile cache as the
//! place a download puts a program's precompiled module.

use crate::error::Error;
use std::path::{Path, PathBuf};
use wasiverse_catalog::{ArtifactStore, PrecompiledCache, ProgramEntry};
use wasiverse_core::cache::{ModuleCache, PinnedPrecompiled};

/// The default store: `$WASIVERSE_ARTIFACTS`, else the platform's folder, with the built-in
/// catalogue.
pub fn default_store() -> Result<ArtifactStore, Error> {
    let root = wasiverse_core::platform::default_artifacts_dir().ok_or_else(|| {
        Error::Store(wasiverse_catalog::CatalogError::Artifact(
            "cannot find the default store folder; set $WASIVERSE_ARTIFACTS or pass --dir"
                .to_string(),
        ))
    })?;
    Ok(ArtifactStore::embedded_at(root)?)
}

/// The engine's compile cache, where a download installs a program's precompiled module.
pub struct EngineCache<'a>(pub &'a ModuleCache);

impl PrecompiledCache for EngineCache<'_> {
    fn has_precompiled(&self, wasm_sha256: &str) -> bool {
        self.0.has_cached_for(wasm_sha256)
    }

    fn install_precompiled(
        &self,
        program: &ProgramEntry,
        cpu_profile: &str,
        guest_path: Option<&Path>,
        bytes: Vec<u8>,
    ) -> Result<PathBuf, String> {
        let platform = wasiverse_manifest::current_host_platform();
        let cwasm = program
            .precompiled_for(platform, cpu_profile)
            .ok_or_else(|| {
                format!(
                    "no pinned precompiled module for program '{}' on '{platform}' ({cpu_profile})",
                    program.name
                )
            })?;
        let guest = program.primary_guest_file().ok_or_else(|| {
            format!(
                "program '{}' has no program file's digest in the catalogue",
                program.name
            )
        })?;
        let pin = PinnedPrecompiled {
            program: &program.name,
            sha256: &cwasm.sha256,
            asset_name: &cwasm.asset_name,
            guest_sha256: &guest.sha256,
            cpu_profile,
            engine_compat_hash: cwasm.engine_compat_hash.as_deref(),
        };
        self.0
            .install_pinned_precompiled(&pin, guest_path, bytes)
            .map_err(|e| e.to_string())
    }
}
