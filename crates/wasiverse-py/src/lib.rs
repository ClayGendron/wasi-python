#![deny(unsafe_code)]
//! PyO3 stable-ABI (`abi3-py311`) native extension module `wasiverse._native`.

mod convert;
mod engine;
mod session;
mod snapshot;
mod step;

use engine::{NativeEngine, NativePreModule};
use pyo3::create_exception;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use session::{NativeSession, NativeTurnFinished, NativeTurnStepMachine};
use snapshot::NativeSnapshot;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use step::{NativeCancelHandle, NativeStepMachine};
use wasiverse_core::process::{Warning, process, set_warning_sink, stats};

create_exception!(wasiverse._native, NativeArtifactsMissing, PyRuntimeError);
create_exception!(wasiverse._native, NativeSnapshotMismatch, PyValueError);
create_exception!(wasiverse._native, NativeSnapshotFailed, PyRuntimeError);
create_exception!(wasiverse._native, NativeSessionEnded, PyRuntimeError);

/// Return a snapshot of all 7 process-wide observability counters.
#[pyfunction]
fn native_stats(py: Python<'_>) -> PyResult<PyObject> {
    let snap = stats();
    let d = PyDict::new(py);
    d.set_item("compiled", snap.compiled)?;
    d.set_item("loaded", snap.loaded)?;
    d.set_item("written", snap.written)?;
    d.set_item("snapshots_made", snap.snapshots_made)?;
    d.set_item("snapshots_restored", snap.snapshots_restored)?;
    d.set_item("sessions_open", snap.sessions_open)?;
    d.set_item("tool_threads_running", snap.tool_threads_running)?;
    Ok(d.into_any().unbind())
}

/// Atomically adjust `tool_threads_running` in `wasiverse-core` process stats.
#[pyfunction]
fn native_set_tool_threads_delta(delta: i64) -> u64 {
    let counter = &process().stats.tool_threads_running;
    if delta >= 0 {
        counter.fetch_add(delta as u64, Ordering::Relaxed) + delta as u64
    } else {
        let dec = delta.unsigned_abs();
        let mut cur = counter.load(Ordering::Relaxed);
        loop {
            let next = cur.saturating_sub(dec);
            match counter.compare_exchange_weak(cur, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return next,
                Err(actual) => cur = actual,
            }
        }
    }
}

/// Register or clear the lock-free warning callback bridging core warnings into Python.
#[pyfunction]
#[pyo3(signature = (callback=None))]
fn native_set_warning_callback(callback: Option<Py<PyAny>>) {
    match callback {
        None => set_warning_sink(None),
        Some(cb) => {
            set_warning_sink(Some(Arc::new(move |warning: Warning| {
                Python::with_gil(|py| {
                    let _ = cb.bind(py).call1((warning.category, warning.message));
                });
            })));
        }
    }
}

/// Return the compiled-in catalog manifest TOML embedded in `wasiverse-manifest`.
#[pyfunction]
fn native_catalog_manifest_toml() -> &'static str {
    wasiverse_manifest::EMBEDDED_MANIFEST_TOML
}

/// Return the host-platform default persistent artifacts directory, if computable.
#[pyfunction]
fn native_default_artifacts_dir() -> Option<String> {
    wasiverse_core::platform::default_artifacts_dir().map(|p| p.to_string_lossy().into_owned())
}

/// Reset process-wide observability counters (for test isolation only).
#[pyfunction]
fn native_reset_stats_for_test() {
    process().stats.reset();
}

#[pymodule]
fn _native(py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<NativeEngine>()?;
    m.add_class::<NativePreModule>()?;
    m.add_class::<NativeCancelHandle>()?;
    m.add_class::<NativeStepMachine>()?;
    m.add_class::<NativeSession>()?;
    m.add_class::<NativeTurnStepMachine>()?;
    m.add_class::<NativeTurnFinished>()?;
    m.add_class::<NativeSnapshot>()?;
    m.add(
        "NativeArtifactsMissing",
        py.get_type::<NativeArtifactsMissing>(),
    )?;
    m.add(
        "NativeSnapshotMismatch",
        py.get_type::<NativeSnapshotMismatch>(),
    )?;
    m.add(
        "NativeSnapshotFailed",
        py.get_type::<NativeSnapshotFailed>(),
    )?;
    m.add("NativeSessionEnded", py.get_type::<NativeSessionEnded>())?;
    m.add_function(wrap_pyfunction!(native_stats, m)?)?;
    m.add_function(wrap_pyfunction!(native_set_tool_threads_delta, m)?)?;
    m.add_function(wrap_pyfunction!(native_set_warning_callback, m)?)?;
    m.add_function(wrap_pyfunction!(native_catalog_manifest_toml, m)?)?;
    m.add_function(wrap_pyfunction!(native_default_artifacts_dir, m)?)?;
    m.add_function(wrap_pyfunction!(native_reset_stats_for_test, m)?)?;
    Ok(())
}
