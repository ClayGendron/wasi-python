#![forbid(unsafe_code)]
//! The store of wasiverse's programs: the catalogue of programs and their pins, the folder their
//! files are kept in, downloading those files, and checking each against its pin.
//!
//! This is the one crate of wasiverse that opens a network connection, and only with its
//! `download` feature. The engine, which runs a program, links no network client.

#[cfg(feature = "download")]
pub mod download;
pub mod store;

pub use store::{ArtifactStore, BUILT_PROGRAMS_ENV, PrecompiledCache, VerifiedFile};
pub use wasiverse_manifest::*;

/// Why the store could not find, fetch or check a program's files.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CatalogError {
    /// A file is missing, does not match its pin, or could not be fetched.
    #[error("artifact download or verification failed: {0}")]
    Artifact(String),
    /// A precompiled module was refused by the cache it was to be installed in.
    #[error("unverified compiled module rejected: {0}")]
    Precompiled(String),
    /// The catalogue could not be read, or a file could not be hashed.
    #[error("manifest error: {0}")]
    Manifest(#[from] ManifestError),
    /// Reading or writing the store's folder failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
