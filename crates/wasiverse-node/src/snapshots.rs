#![deny(unsafe_code)]
//! Starting images from Node and Bun: what a session's snapshot returns, saved to a file and
//! loaded again, for a session or a run of the same program to start from.

use crate::convert::lib_err;
use napi::Result;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use wasiverse::Snapshot;

/// A starting image and where it came from.
#[napi]
pub struct NativeSnapshot {
    pub(crate) inner: Arc<Snapshot>,
}

impl NativeSnapshot {
    pub(crate) fn new(snapshot: Snapshot) -> Self {
        Self {
            inner: Arc::new(snapshot),
        }
    }
}

#[napi]
impl NativeSnapshot {
    /// Where the image came from: Python's and Rust's fields, named in camelCase.
    #[napi(getter)]
    pub fn origin(&self) -> Value {
        let o = self.inner.origin();
        json!({
            "program": o.program,
            "kind": o.kind,
            "prelude": o.prelude,
            "preludeSha256": o.prelude_sha256,
            "preludeFuel": o.prelude_fuel,
            "imageBytes": o.image_bytes,
            "imageSha256": o.image_sha256,
            "home": o.home,
            "guestPaths": o.guest_paths,
            "envNames": o.env_names,
            "snapshotSha256": o.snapshot_sha256,
            "stdlibZipSha256": o.stdlib_zip_sha256,
            "engineVersion": o.engine_version,
            "madeAt": o.made_at,
            "parentSha256": o.parent_sha256,
        })
    }

    /// The image's bytes: the program's linear memory when it was taken.
    #[napi(getter)]
    pub fn image(&self) -> Buffer {
        Buffer::from(self.inner.image().to_vec())
    }

    /// Save to `path` with owner-only permissions, replacing any file there in one step.
    #[napi]
    pub fn save(&self, path: String) -> Result<()> {
        self.inner
            .save(Path::new(&path))
            .map_err(|e| lib_err(e.into()))
    }

    /// Load a saved image, checking its header and its digest.
    #[napi(factory)]
    pub fn load(path: String) -> Result<Self> {
        Snapshot::load(Path::new(&path))
            .map(Self::new)
            .map_err(|e| lib_err(e.into()))
    }
}
