#![forbid(unsafe_code)]
//! What the crate's own command and bindings need beyond the front door: the store and the
//! engine a front door holds, the folder and cache a download fills, and the parts a front door
//! is built from. Nothing here is the library's API; it may change in any release.

use crate::Error;
use crate::front_door::Wasiverse;

pub use crate::store::{EngineCache, default_store, system_cache_folder};
pub use wasiverse_catalog::ArtifactStore;
pub use wasiverse_core::SandboxEngine;
pub use wasiverse_core::cache::CacheConfig;
pub use wasiverse_core::config::PoolConfig;
pub use wasiverse_core::grants::check_unattested_cache_dir;

/// A catalogue the bindings parsed themselves, from the form they were given.
pub fn catalogue(manifest: wasiverse_manifest::CatalogManifest) -> crate::Catalogue {
    crate::Catalogue::from_manifest(manifest)
}

/// What a store error is, for the bindings that name each kind with an error of their own.
pub fn store_error(e: &crate::StoreError) -> &wasiverse_catalog::CatalogError {
    &e.0
}

/// The package listing over a store, for the command, which reads a store without a front door.
pub mod listing {
    pub use crate::listing::{check_listed, packages};
}

/// Let a catalogue other than the built-in one put the compiled modules it pins into `wv`'s
/// cache, for tests; the cache must be a folder of the caller's own.
#[cfg(feature = "download")]
pub fn allow_unattested_test_manifest(wv: &mut Wasiverse) -> Result<(), Error> {
    wv.allow_unattested_test_manifest()
}

/// A front door over `store`, with an engine made from `pool` and `cache` as the command and the
/// bindings choose them; it protects the store's folder as every front door does.
pub fn from_parts(
    store: ArtifactStore,
    pool: PoolConfig,
    cache: CacheConfig,
) -> Result<Wasiverse, Error> {
    Wasiverse::from_parts(store, pool, cache)
}

/// The store a front door reads.
pub fn store(wv: &Wasiverse) -> &ArtifactStore {
    wv.store()
}

/// The engine that runs a front door's programs when no determinism asks for another.
pub fn engine(wv: &Wasiverse) -> &SandboxEngine {
    wv.engine()
}

/// The cache a download by this front door may install precompiled modules into: the engine's,
/// for the built-in catalogue, or for another one the caller allowed; `None` otherwise.
#[cfg(feature = "download")]
pub fn precompiled_cache(wv: &Wasiverse) -> Option<&wasiverse_core::cache::ModuleCache> {
    wv.installs_precompiled()
        .then(|| wv.engine().module_cache())
}
