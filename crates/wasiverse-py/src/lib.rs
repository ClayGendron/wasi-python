#![deny(unsafe_code)]
//! PyO3 stable-ABI (`abi3-py311`) native extension module `wasiverse._native`.

mod convert;
mod front;
mod front_session;
mod front_tools;
mod snapshot;

use front::{NativeRun, NativeWasiverse};
use pyo3::create_exception;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use snapshot::NativeSnapshot;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use wasiverse_core::process::{Warning, process, set_warning_sink, stats};

create_exception!(wasiverse._native, NativeArtifactsMissing, PyRuntimeError);
create_exception!(wasiverse._native, NativeSnapshotMismatch, PyValueError);
create_exception!(wasiverse._native, NativeSnapshotFailed, PyRuntimeError);
create_exception!(wasiverse._native, NativeSessionEnded, PyRuntimeError);
create_exception!(wasiverse._native, NativeUnknownProgram, PyValueError);
create_exception!(wasiverse._native, NativeNotSupported, PyValueError);
create_exception!(wasiverse._native, NativePoolExhausted, PyRuntimeError);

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

/// Return the compiled-in manual stored under a manual file name such as `jq.txt`, or `None`.
///
/// It takes the file name, not a program name, and reads only the compiled-in table, so it never
/// parses the manifest; the caller maps a name to its file through the catalogue it already holds.
#[pyfunction]
fn native_manual_text(file: &str) -> Option<&'static str> {
    wasiverse_manifest::manual_text(file)
}

/// The front door's default folder of compiled modules, if the platform has one.
#[pyfunction]
fn native_default_cache_dir() -> Option<String> {
    wasiverse::Wasiverse::default_cache_folder().map(|p| p.to_string_lossy().into_owned())
}

/// The bytes a run's writable mounts may hold together, as the front door decides it from the
/// limits the caller named in `limits`; Python's served mounts count against it.
#[pyfunction]
fn native_staged_bytes_limit(limits: &Bound<'_, PyDict>) -> PyResult<usize> {
    let own = wasiverse::RunOptions::default();
    let options = wasiverse::RunOptions {
        memory_bytes: front::named(limits, "memory_bytes", own.memory_bytes)?,
        ..own
    };
    Ok(options.staged_bytes_limit())
}

/// Download and SHA-256 verify pinned catalog program assets (and matching platform `.cwasm`
/// into the guarded module cache) through the front door's download.
#[pyfunction]
#[pyo3(signature = (programs, store_dir=None, cache_dir=None, disable_cache=false, cpu_profile="portable", base_url=None, manifest_path=None, allow_unattested_test_manifest=false, from_dir=None, catalogue=None))]
#[allow(clippy::too_many_arguments)]
fn native_download_programs(
    py: Python<'_>,
    programs: Vec<String>,
    store_dir: Option<String>,
    cache_dir: Option<String>,
    disable_cache: bool,
    cpu_profile: &str,
    base_url: Option<String>,
    manifest_path: Option<String>,
    allow_unattested_test_manifest: bool,
    from_dir: Option<String>,
    catalogue: Option<String>,
) -> PyResult<Vec<PyObject>> {
    use std::path::PathBuf;
    use wasiverse::internal::{ArtifactStore, CacheConfig, PoolConfig};
    use wasiverse_manifest::CatalogManifest;

    if cpu_profile != "portable" && cpu_profile != "native" {
        return Err(PyValueError::new_err(format!(
            "cpu_profile must be 'portable' or 'native', got {cpu_profile:?}"
        )));
    }
    if programs.is_empty() {
        return Err(PyValueError::new_err("programs must not be empty"));
    }

    if manifest_path.is_some() && catalogue.is_some() {
        return Err(PyValueError::new_err(
            "a catalogue file and a catalogue that stands in cannot be combined",
        ));
    }
    // A catalogue that stands in for the built-in one is the only one this download reads.
    let is_custom_manifest = manifest_path.is_some() || catalogue.is_some();
    let manifest = match manifest_path.as_deref() {
        None if catalogue.is_some() => front::parse_catalogue(catalogue.as_deref().unwrap_or(""))?,
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| {
                PyRuntimeError::new_err(format!("cannot read manifest '{path}': {e}"))
            })?;
            CatalogManifest::from_toml_str(&text)
                .map_err(|e| PyValueError::new_err(format!("invalid manifest '{path}': {e}")))?
        }
        None => CatalogManifest::embedded()
            .map_err(|e| PyRuntimeError::new_err(format!("embedded manifest error: {e}")))?,
    };

    let resolved_store = match store_dir {
        Some(d) => PathBuf::from(d),
        None => wasiverse::Wasiverse::default_store_folder().map_err(front::error_to_py)?,
    };

    let allow_cwasm = if !is_custom_manifest {
        !disable_cache
    } else if !allow_unattested_test_manifest || disable_cache {
        false
    } else {
        let Some(ref explicit_cache) = cache_dir else {
            return Err(PyValueError::new_err(
                "allow_unattested_test_manifest requires an explicit non-default cache_dir",
            ));
        };
        wasiverse_core::grants::check_unattested_cache_dir(std::path::Path::new(explicit_cache))
            .map_err(|e| PyValueError::new_err(format!("allow_unattested_test_manifest: {e}")))?;
        true
    };

    // "all" names every program of the catalogue; the front door resolves and checks the rest.
    let mut selected: Vec<String> = Vec::new();
    for item in &programs {
        let names: Vec<String> = if item == "all" {
            manifest
                .programs_by_tier()
                .into_iter()
                .map(|entry| entry.name.clone())
                .collect()
        } else {
            vec![item.clone()]
        };
        for name in names {
            if !selected.contains(&name) {
                selected.push(name);
            }
        }
    }

    let profile = cpu_profile.to_string();
    let verified = py.allow_threads(move || -> PyResult<Vec<wasiverse::VerifiedFile>> {
        let engine = |e: wasiverse::Error| PyValueError::new_err(e.to_string());
        // A download that may not install compiled modules opens no cache folder at all.
        let cache_cfg = CacheConfig {
            dir: if allow_cwasm {
                cache_dir
                    .map(PathBuf::from)
                    .or_else(wasiverse::Wasiverse::default_cache_folder)
            } else {
                None
            },
            ..CacheConfig::default()
        };
        let mut pool_cfg = PoolConfig::on_demand();
        pool_cfg.cpu_profile = profile;
        let store = ArtifactStore::new(resolved_store, manifest);
        let mut door =
            wasiverse::internal::from_parts(store, pool_cfg, cache_cfg).map_err(engine)?;
        // The front door decides whether a download installs compiled modules, as every
        // download does; a catalogue of the caller's own is let in only where it allowed one.
        if is_custom_manifest && allow_cwasm {
            wasiverse::internal::allow_unattested_test_manifest(&mut door).map_err(engine)?;
        }
        let names: Vec<&str> = selected.iter().map(String::as_str).collect();
        let from = match (from_dir.as_deref(), base_url.as_deref()) {
            (Some(dir), _) => wasiverse::DownloadFrom::Folder(std::path::Path::new(dir)),
            (None, Some(url)) => wasiverse::DownloadFrom::Mirror(url),
            (None, None) => wasiverse::DownloadFrom::Release,
        };
        door.download_with(&names, from, &mut |_, _, _| {})
            .map_err(front::error_to_py)
    })?;

    let mut out = Vec::with_capacity(verified.len());
    for vf in verified {
        let d = PyDict::new(py);
        d.set_item("program", vf.program)?;
        d.set_item("role", vf.role)?;
        d.set_item("path", vf.path.to_string_lossy().into_owned())?;
        d.set_item("sha256", vf.sha256)?;
        d.set_item("size_bytes", vf.size_bytes)?;
        out.push(d.into_any().unbind());
    }
    Ok(out)
}

/// Reset process-wide observability counters (for test isolation only).
/// The core's working-directory rule, called by the Python host before it compiles or loads a
/// module, so a refused `cwd` costs no work: the spelling, `PWD` among `env_keys`, then whether
/// one of `served` (the guest paths of the call's root, grants and mounts) serves it.
#[pyfunction]
#[pyo3(signature = (cwd, env_keys, served))]
fn native_check_cwd(
    cwd: Option<String>,
    env_keys: Vec<String>,
    served: Vec<String>,
) -> PyResult<()> {
    let env = env_keys.into_iter().map(|k| (k, String::new())).collect();
    wasiverse_core::cwd::check_cwd(cwd.as_deref(), &env, served.iter().map(String::as_str))
        .map_err(convert::core_err_to_py)
}

#[pyfunction]
fn native_reset_stats_for_test() {
    process().stats.reset();
}

#[pymodule]
fn _native(py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<NativeWasiverse>()?;
    m.add_class::<NativeRun>()?;
    m.add_class::<front_tools::NativeRunningCalls>()?;
    m.add_class::<front_session::NativeDoorSession>()?;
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
    m.add(
        "NativeUnknownProgram",
        py.get_type::<NativeUnknownProgram>(),
    )?;
    m.add("NativeNotSupported", py.get_type::<NativeNotSupported>())?;
    m.add("NativePoolExhausted", py.get_type::<NativePoolExhausted>())?;
    m.add_function(wrap_pyfunction!(native_stats, m)?)?;
    m.add_function(wrap_pyfunction!(front_session::native_settled_limits, m)?)?;
    m.add_function(wrap_pyfunction!(front::deterministic_preset, m)?)?;
    m.add_function(wrap_pyfunction!(native_set_tool_threads_delta, m)?)?;
    m.add_function(wrap_pyfunction!(native_set_warning_callback, m)?)?;
    m.add_function(wrap_pyfunction!(native_catalog_manifest_toml, m)?)?;
    m.add_function(wrap_pyfunction!(native_manual_text, m)?)?;
    m.add_function(wrap_pyfunction!(native_default_cache_dir, m)?)?;
    m.add_function(wrap_pyfunction!(native_staged_bytes_limit, m)?)?;
    m.add_function(wrap_pyfunction!(native_download_programs, m)?)?;
    m.add_function(wrap_pyfunction!(native_check_cwd, m)?)?;
    m.add_function(wrap_pyfunction!(native_reset_stats_for_test, m)?)?;
    Ok(())
}
