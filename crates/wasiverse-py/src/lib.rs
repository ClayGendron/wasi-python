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

/// A store failure as the engine's error, so Python sees the same exception and message as when
/// the store was part of the engine.
fn catalog_err_to_core(e: wasiverse_catalog::CatalogError) -> wasiverse_core::error::CoreError {
    use wasiverse_catalog::CatalogError;
    use wasiverse_core::error::CoreError;
    match e {
        CatalogError::Artifact(m) => CoreError::Artifact(m),
        CatalogError::Precompiled(m) => CoreError::UnverifiedModule(m),
        CatalogError::Manifest(m) => CoreError::Manifest(m),
        CatalogError::Io(io) => CoreError::Io(io),
        other => CoreError::Artifact(other.to_string()),
    }
}

/// Return the host-platform default persistent artifacts directory, if computable.
#[pyfunction]
fn native_default_artifacts_dir() -> Option<String> {
    wasiverse_core::platform::default_artifacts_dir().map(|p| p.to_string_lossy().into_owned())
}

/// Return the host-platform default folder of compiled modules, if computable.
#[pyfunction]
fn native_default_cache_dir() -> Option<String> {
    wasiverse_core::platform::default_cache_dir().map(|p| p.to_string_lossy().into_owned())
}

/// The bytes a run's writable mounts may hold together, as the front door decides it from the
/// caller's `max_staged_bytes` and memory limit; Python's served mounts count against it.
#[pyfunction]
#[pyo3(signature = (max_staged_bytes=None, memory_bytes=None))]
fn native_staged_bytes_limit(
    max_staged_bytes: Option<usize>,
    memory_bytes: Option<usize>,
) -> usize {
    let options = wasiverse::RunOptions {
        max_staged_bytes,
        memory_bytes,
        ..wasiverse::RunOptions::default()
    };
    options.staged_bytes_limit()
}

/// Download and SHA-256 verify pinned catalog program assets (and matching platform `.cwasm`
/// into the guarded module cache) using `wasiverse_catalog::ArtifactStore`.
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
    use wasiverse_catalog::download::DownloadSource;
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
        None => wasiverse_core::platform::default_artifacts_dir().ok_or_else(|| {
            NativeArtifactsMissing::new_err(
                "cannot find the default store folder; pass store= or set $WASIVERSE_ARTIFACTS",
            )
        })?,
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

    let mut selected: Vec<String> = Vec::new();
    for item in &programs {
        if item == "all" {
            for entry in manifest.programs_by_tier() {
                if !selected.contains(&entry.name) {
                    selected.push(entry.name.clone());
                }
            }
        } else {
            let Some(entry) = manifest.resolve_program(item) else {
                // The words and the class a run gives an unknown name.
                let mut known: Vec<String> =
                    manifest.programs.iter().map(|p| p.name.clone()).collect();
                known.sort();
                return Err(front::error_to_py(wasiverse::Error::UnknownProgram {
                    name: item.clone(),
                    known,
                    listed: wasiverse::KnownNames::Programs,
                }));
            };
            if !selected.contains(&entry.name) {
                selected.push(entry.name.clone());
            }
        }
    }

    let profile = cpu_profile.to_string();
    let verified = py
        .allow_threads(move || -> Result<Vec<wasiverse_catalog::VerifiedFile>, wasiverse_core::error::CoreError> {
            // A download that may not install compiled modules opens no cache folder at all.
            let cache_cfg = CacheConfig {
                dir: if allow_cwasm {
                    cache_dir
                        .map(PathBuf::from)
                        .or_else(wasiverse_core::platform::default_cache_dir)
                } else {
                    None
                },
                ..CacheConfig::default()
            };
            let mut pool_cfg = PoolConfig::on_demand();
            pool_cfg.cpu_profile = profile.clone();
            let store = ArtifactStore::new(resolved_store, manifest);
            let mut door = wasiverse::internal::from_parts(store, pool_cfg, cache_cfg)
                .map_err(|e| wasiverse_core::error::CoreError::EngineConfig(e.to_string()))?;
            // The front door decides whether a download installs compiled modules, as every
            // download does; a catalogue of the caller's own is let in only where it allowed one.
            if is_custom_manifest && allow_cwasm {
                wasiverse::internal::allow_unattested_test_manifest(&mut door)
                    .map_err(|e| wasiverse_core::error::CoreError::EngineConfig(e.to_string()))?;
            }
            let store = wasiverse::internal::store(&door);
            let mut all_files = Vec::new();
            let engine_cache = wasiverse::internal::precompiled_cache(&door)
                .map(wasiverse::internal::EngineCache);
            for prog in &selected {
                let cache_ref = engine_cache
                    .as_ref()
                    .map(|c| c as &dyn wasiverse_catalog::PrecompiledCache);
                let source = match from_dir.as_deref() {
                    Some(dir) => DownloadSource::Folder(std::path::Path::new(dir)),
                    None => DownloadSource::Url(base_url.as_deref()),
                };
                let files = store
                    .download_program_from(prog, source, cache_ref, &profile, &mut |_, _| {})
                    .map_err(catalog_err_to_core)?;
                all_files.extend(files);
            }
            Ok(all_files)
        })
        .map_err(convert::core_err_to_py)?;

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
    m.add_function(wrap_pyfunction!(front::deterministic_preset, m)?)?;
    m.add_function(wrap_pyfunction!(native_set_tool_threads_delta, m)?)?;
    m.add_function(wrap_pyfunction!(native_set_warning_callback, m)?)?;
    m.add_function(wrap_pyfunction!(native_catalog_manifest_toml, m)?)?;
    m.add_function(wrap_pyfunction!(native_manual_text, m)?)?;
    m.add_function(wrap_pyfunction!(native_default_artifacts_dir, m)?)?;
    m.add_function(wrap_pyfunction!(native_default_cache_dir, m)?)?;
    m.add_function(wrap_pyfunction!(native_staged_bytes_limit, m)?)?;
    m.add_function(wrap_pyfunction!(native_download_programs, m)?)?;
    m.add_function(wrap_pyfunction!(native_check_cwd, m)?)?;
    m.add_function(wrap_pyfunction!(native_reset_stats_for_test, m)?)?;
    Ok(())
}
