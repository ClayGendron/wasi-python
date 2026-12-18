#![forbid(unsafe_code)]
//! The store as the front door uses it: the default folder, and the engine's compile cache as the
//! place a download puts a program's precompiled module.

use crate::error::Error;
use std::path::{Path, PathBuf};
use wasiverse_catalog::{ArtifactStore, PrecompiledCache, ProgramEntry};
use wasiverse_core::cache::ModuleCache;

/// The default store: `$WASIVERSE_ARTIFACTS`, else the platform's folder, with the built-in
/// catalogue.
///
/// Serves the crate's own command and bindings; it may change in any release.
#[doc(hidden)]
pub fn default_store() -> Result<ArtifactStore, Error> {
    let root = wasiverse_core::platform::default_artifacts_dir().ok_or_else(|| {
        Error::Store(wasiverse_catalog::CatalogError::Artifact(
            "cannot determine default artifacts directory; set $WASIVERSE_ARTIFACTS or pass --dir"
                .to_string(),
        ))
    })?;
    Ok(ArtifactStore::embedded_at(root)?)
}

/// The engine's compile cache, where a download installs a program's precompiled module.
///
/// Serves the crate's own command and bindings; it may change in any release.
#[doc(hidden)]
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
        self.0
            .install_pinned_precompiled(program, cpu_profile, guest_path, bytes)
            .map_err(|e| e.to_string())
    }
}
