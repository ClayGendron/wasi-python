#![deny(unsafe_code)]
//! PyO3 wrapper around `wasiverse_core::snapshot::Snapshot`.

use crate::convert::{core_err_to_py, origin_to_py};
use pyo3::prelude::*;
use std::path::PathBuf;
use wasiverse_core::snapshot::Snapshot;

#[pyclass(name = "NativeSnapshot", module = "wasiverse._native")]
#[derive(Clone)]
pub struct NativeSnapshot {
    pub(crate) inner: Snapshot,
}

impl NativeSnapshot {
    pub fn from_core(inner: Snapshot) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl NativeSnapshot {
    pub fn origin(&self, py: Python<'_>) -> PyResult<PyObject> {
        origin_to_py(py, self.inner.origin())
    }

    pub fn image_bytes(&self) -> usize {
        self.inner.image().len()
    }

    pub fn image_sha256(&self) -> String {
        self.inner.origin().image_sha256.clone()
    }

    pub fn save(&self, py: Python<'_>, path: &str) -> PyResult<()> {
        let target = PathBuf::from(path);
        let snap = self.inner.clone();
        py.allow_threads(move || snap.save(&target))
            .map_err(core_err_to_py)
    }

    #[staticmethod]
    #[pyo3(signature = (path, max_bytes=None))]
    pub fn load(py: Python<'_>, path: &str, max_bytes: Option<usize>) -> PyResult<Self> {
        let target = PathBuf::from(path);
        let snap = py
            .allow_threads(move || Snapshot::load_with_max_bytes(&target, max_bytes))
            .map_err(core_err_to_py)?;
        Ok(Self { inner: snap })
    }

    #[pyo3(signature = (program, snapshot_sha256, stdlib_zip_sha256, memory_limit=None))]
    pub fn check(
        &self,
        program: &str,
        snapshot_sha256: &str,
        stdlib_zip_sha256: &str,
        memory_limit: Option<usize>,
    ) -> PyResult<()> {
        self.inner
            .check(program, snapshot_sha256, stdlib_zip_sha256, memory_limit)
            .map_err(core_err_to_py)
    }
}
