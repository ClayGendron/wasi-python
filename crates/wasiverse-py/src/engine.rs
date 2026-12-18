#![deny(unsafe_code)]
//! PyO3 wrappers around `SandboxEngine` and pre-linked `InstancePre<StoreState>`.

use crate::convert::{
    call_py_host_handler, core_err_to_py, parse_grants, parse_judge_context, parse_run_config,
    parse_session_config,
};
use crate::session::NativeSession;
use crate::snapshot::NativeSnapshot;
use crate::step::NativeStepMachine;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::path::PathBuf;
use std::sync::Arc;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::PoolConfig;
use wasiverse_core::snapshot::SnapshotProvenance;
use wasiverse_core::step::StoreState;
use wasiverse_core::wasmtime::InstancePre;

#[pyclass(name = "NativePreModule", module = "wasiverse._native")]
#[derive(Clone)]
pub struct NativePreModule {
    pub(crate) pre: InstancePre<StoreState>,
    pub(crate) sha256: String,
}

#[pymethods]
impl NativePreModule {
    #[getter]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

#[pyclass(name = "NativeEngine", module = "wasiverse._native")]
pub struct NativeEngine {
    inner: Arc<SandboxEngine>,
}

#[pymethods]
impl NativeEngine {
    #[new]
    #[pyo3(signature = (
        pooling=true,
        max_instances=16,
        max_memory_bytes=1073741824,
        cache_dir=None,
        disable_cache=false,
        canonicalize_nans=false
    ))]
    pub fn new(
        pooling: bool,
        max_instances: u32,
        max_memory_bytes: usize,
        cache_dir: Option<String>,
        disable_cache: bool,
        canonicalize_nans: bool,
    ) -> PyResult<Self> {
        let mut pool = if pooling {
            PoolConfig::default()
        } else {
            PoolConfig::on_demand()
        };
        pool.total_core_instances = max_instances.max(1);
        pool.max_memory_size = max_memory_bytes;
        pool.canonicalize_nans = canonicalize_nans;
        let default_cache = CacheConfig::default();
        let cache = CacheConfig {
            dir: if disable_cache {
                None
            } else {
                cache_dir.map(PathBuf::from).or(default_cache.dir)
            },
            allow_system_cache: !disable_cache,
            ..default_cache
        };
        let engine = SandboxEngine::new(pool, cache).map_err(core_err_to_py)?;
        Ok(Self {
            inner: Arc::new(engine),
        })
    }

    pub fn cache_dir(&self) -> Option<String> {
        self.inner
            .module_cache()
            .cache_dir()
            .map(|p| p.to_string_lossy().into_owned())
    }

    #[pyo3(signature = (guest_sha256, snapshot_sha256=None))]
    pub fn module_fingerprint(&self, guest_sha256: &str, snapshot_sha256: Option<&str>) -> String {
        self.inner.module_fingerprint(guest_sha256, snapshot_sha256)
    }

    #[pyo3(signature = (wasm_path, expected_sha256=None, allow_host_door=true))]
    pub fn load_or_compile_file(
        &self,
        py: Python<'_>,
        wasm_path: &str,
        expected_sha256: Option<String>,
        allow_host_door: bool,
    ) -> PyResult<NativePreModule> {
        let engine = Arc::clone(&self.inner);
        let path = PathBuf::from(wasm_path);
        let (pre, sha256) = py
            .allow_threads(move || {
                let (module, sha) =
                    engine.load_or_compile_wasm_file(&path, expected_sha256.as_deref())?;
                let pre = engine.prepare_module(&module, allow_host_door)?;
                Ok((pre, sha))
            })
            .map_err(core_err_to_py)?;
        Ok(NativePreModule { pre, sha256 })
    }

    #[pyo3(signature = (wasm_bytes, allow_host_door=false))]
    pub fn prepare_arbitrary_wasm(
        &self,
        py: Python<'_>,
        wasm_bytes: Vec<u8>,
        allow_host_door: bool,
    ) -> PyResult<NativePreModule> {
        let engine = Arc::clone(&self.inner);
        let sha256 = wasiverse_manifest::sha256_hex(&wasm_bytes);
        let pre = py
            .allow_threads(move || engine.prepare_arbitrary_wasm(&wasm_bytes, allow_host_door))
            .map_err(core_err_to_py)?;
        Ok(NativePreModule { pre, sha256 })
    }

    #[pyo3(signature = (pre, config, grants=None, judge_context=None, snapshot=None))]
    pub fn start_step_machine(
        &self,
        py: Python<'_>,
        pre: &NativePreModule,
        config: &Bound<'_, PyDict>,
        grants: Option<&Bound<'_, PyAny>>,
        judge_context: Option<&Bound<'_, PyDict>>,
        snapshot: Option<&NativeSnapshot>,
    ) -> PyResult<NativeStepMachine> {
        let parsed_grants = match grants {
            Some(g) if !g.is_none() => parse_grants(g)?,
            _ => Vec::new(),
        };
        let ctx = parse_judge_context(judge_context)?;
        let snap_img = snapshot.map(|s| s.inner.image().to_vec());
        let mut run_cfg = parse_run_config(config, Vec::new(), snap_img)?;
        let engine = Arc::clone(&self.inner);
        let pre_owned = pre.pre.clone();
        let machine = py
            .allow_threads(move || {
                let (grant_mounts, guard) = engine.prepare_host_grants(&parsed_grants, &ctx)?;
                run_cfg.mounts.extend(grant_mounts);
                let m = engine.start_step_machine(pre_owned, run_cfg)?;
                Ok(m.with_grant_guard(guard))
            })
            .map_err(core_err_to_py)?;
        Ok(NativeStepMachine::new(machine))
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (pre, config, grants=None, judge_context=None, snapshot=None, host_callback=None))]
    pub fn open_session(
        &self,
        py: Python<'_>,
        pre: &NativePreModule,
        config: &Bound<'_, PyDict>,
        grants: Option<&Bound<'_, PyAny>>,
        judge_context: Option<&Bound<'_, PyDict>>,
        snapshot: Option<&NativeSnapshot>,
        host_callback: Option<Py<PyAny>>,
    ) -> PyResult<NativeSession> {
        let parsed_grants = match grants {
            Some(g) if !g.is_none() => parse_grants(g)?,
            _ => Vec::new(),
        };
        let ctx = parse_judge_context(judge_context)?;
        let snap_img = snapshot.map(|s| s.inner.image().to_vec());
        let mut session_cfg = parse_session_config(config, Vec::new(), snap_img)?;
        let engine = Arc::clone(&self.inner);
        let pre_owned = pre.pre.clone();
        let session = py
            .allow_threads(move || {
                let (grant_mounts, guard) = engine.prepare_host_grants(&parsed_grants, &ctx)?;
                session_cfg.mounts.extend(grant_mounts);
                let s = engine.open_session(pre_owned, session_cfg, |seq, req| {
                    call_py_host_handler(host_callback.as_ref(), seq, req)
                })?;
                Ok(s.with_grant_guard(guard))
            })
            .map_err(core_err_to_py)?;
        Ok(NativeSession::new(session))
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        pre,
        config,
        prelude_code,
        program,
        snapshot_sha256,
        stdlib_zip_sha256,
        home,
        guest_paths,
        env_names,
        made_at,
        grants=None,
        judge_context=None,
        host_callback=None
    ))]
    pub fn prepare_snapshot(
        &self,
        py: Python<'_>,
        pre: &NativePreModule,
        config: &Bound<'_, PyDict>,
        prelude_code: String,
        program: String,
        snapshot_sha256: String,
        stdlib_zip_sha256: String,
        home: String,
        guest_paths: Vec<String>,
        env_names: Vec<String>,
        made_at: String,
        grants: Option<&Bound<'_, PyAny>>,
        judge_context: Option<&Bound<'_, PyDict>>,
        host_callback: Option<Py<PyAny>>,
    ) -> PyResult<NativeSnapshot> {
        let parsed_grants = match grants {
            Some(g) if !g.is_none() => parse_grants(g)?,
            _ => Vec::new(),
        };
        let ctx = parse_judge_context(judge_context)?;
        let mut session_cfg = parse_session_config(config, Vec::new(), None)?;
        let engine = Arc::clone(&self.inner);
        let pre_owned = pre.pre.clone();
        let snap = py
            .allow_threads(move || {
                let (grant_mounts, _hold_guard) =
                    engine.prepare_host_grants(&parsed_grants, &ctx)?;
                session_cfg.mounts.extend(grant_mounts);
                engine.prepare_snapshot(
                    pre_owned,
                    session_cfg,
                    &prelude_code,
                    SnapshotProvenance {
                        program,
                        binary_sha256: snapshot_sha256,
                        library_sha256: stdlib_zip_sha256,
                        home,
                        guest_paths,
                        env_names,
                        parent_sha256: None,
                        made_at,
                    },
                    |seq, req| call_py_host_handler(host_callback.as_ref(), seq, req),
                )
            })
            .map_err(core_err_to_py)?;
        Ok(NativeSnapshot::from_core(snap))
    }
}
