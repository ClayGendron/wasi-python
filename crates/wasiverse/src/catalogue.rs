#![forbid(unsafe_code)]
//! A catalogue of the caller's own: the programs, versions, and pinned files a front door reads
//! in place of the built-in catalogue. What it holds is read by the front door alone.

use std::path::Path;

use wasiverse_catalog::CatalogError;
use wasiverse_manifest::CatalogManifest;

use crate::Error;
use crate::error::StoreError;

/// A catalogue read from TOML, in the shape of the built-in one and checked as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalogue(CatalogManifest);

impl Catalogue {
    /// The catalogue `text` writes, checked as the built-in one is.
    pub fn from_toml_str(text: &str) -> Result<Self, Error> {
        CatalogManifest::from_toml_str(text)
            .map(Self)
            .map_err(|e| Error::Store(StoreError(CatalogError::Manifest(e))))
    }

    /// The catalogue in the file at `path`.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, Error> {
        Self::from_toml_str(&std::fs::read_to_string(path)?)
    }

    pub(crate) fn from_manifest(manifest: CatalogManifest) -> Self {
        Self(manifest)
    }

    pub(crate) fn into_manifest(self) -> CatalogManifest {
        self.0
    }
}
