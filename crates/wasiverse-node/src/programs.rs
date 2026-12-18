#![deny(unsafe_code)]
//! Catalogue programs from Node and Bun: `download` on an `AsyncTask`, `catalog`, `manual`, and the
//! error codes of the library's errors. A run by name starts on `NativeEngine::start_program`.

use crate::convert::{coded_error, core_err_to_napi};
use napi::bindgen_prelude::AsyncTask;
use napi::{Env, Result, Task};
use napi_derive::napi;
use serde_json::{Value, json};
use wasiverse::{Error as LibError, PrepareStep, Wasiverse};
use wasiverse_catalog::{ArtifactStore, VerifiedFile};
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::PoolConfig;
use wasiverse_manifest::ExecModel;

/// Map the library's error to its stable `ERR_WASIVERSE_*` code.
pub fn lib_err_to_napi(err: LibError) -> napi::Error {
    match err {
        LibError::Engine(e) => core_err_to_napi(e.into_core()),
        LibError::NotInstalled { .. } => coded_error("ERR_WASIVERSE_NOT_INSTALLED", err),
        LibError::UnknownProgram { .. } => coded_error("ERR_WASIVERSE_UNKNOWN_PROGRAM", err),
        LibError::NotSupported { .. } => coded_error("ERR_WASIVERSE_NOT_OFFERED", err),
        LibError::SnapshotMismatch { .. } => coded_error("ERR_WASIVERSE_SNAPSHOT_MISMATCH", err),
        LibError::InvalidGrant { .. } => coded_error("ERR_WASIVERSE_INVALID_GRANT", err),
        LibError::SessionEnded { .. } => coded_error("ERR_WASIVERSE_SESSION_ENDED", err),
        LibError::Prepare {
            step: PrepareStep::Reserved,
            ..
        } => coded_error("ERR_WASIVERSE_INVALID_GRANT", err),
        other => coded_error("ERR_WASIVERSE_RUNTIME", other),
    }
}

/// The store a call reads: `$WASIVERSE_ARTIFACTS`, else the platform's folder, read afresh.
pub fn default_store() -> Result<ArtifactStore> {
    wasiverse::store::default_store().map_err(lib_err_to_napi)
}

fn exec_model_str(model: ExecModel) -> &'static str {
    match model {
        ExecModel::Command => "command",
        ExecModel::Reactor => "reactor",
    }
}

/// Every catalogue program with its eleven fields, by tier and then name.
#[napi]
pub fn catalog() -> Result<Value> {
    let store = default_store()?;
    let mut entries: Vec<_> = store.manifest().programs.iter().collect();
    entries.sort_by(|a, b| (a.tier, &a.name).cmp(&(b.tier, &b.name)));
    let programs: Vec<Value> = entries
        .into_iter()
        .map(|p| {
            json!({
                "name": p.name,
                "aliases": p.aliases,
                "tier": p.tier,
                "version": p.version,
                "licence": p.licence,
                "description": p.description,
                "execModel": exec_model_str(p.exec_model),
                "hasHostDoor": p.has_host_door,
                "supportsSessions": p.supports_sessions,
                "supportsSnapshots": p.supports_snapshots,
                "installed": wasiverse::program::installed(&store, p),
            })
        })
        .collect();
    Ok(Value::Array(programs))
}

/// The manual of any name the catalogue answers to, or `null` for an unknown name.
#[napi]
pub fn manual(name: String) -> Option<String> {
    wasiverse_manifest::CatalogManifest::embedded()
        .ok()?
        .manual(&name)
        .map(str::to_string)
}

/// One verified file of a download, as JavaScript sees it.
#[napi(object)]
pub struct DownloadedFile {
    pub program: String,
    pub role: String,
    pub path: String,
    pub sha256: String,
    pub size_bytes: f64,
}

/// Fetch named programs into the store off the JavaScript thread.
pub struct DownloadTask {
    names: Vec<String>,
}

impl Task for DownloadTask {
    type Output = Vec<VerifiedFile>;
    type JsValue = Vec<DownloadedFile>;

    fn compute(&mut self) -> Result<Self::Output> {
        let store = default_store()?;
        let engine = SandboxEngine::new(PoolConfig::on_demand(), CacheConfig::default())
            .map_err(core_err_to_napi)?;
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        Wasiverse::from_parts(store, engine)
            .download(&names)
            .map_err(lib_err_to_napi)
    }

    fn resolve(&mut self, _env: Env, files: Self::Output) -> Result<Self::JsValue> {
        Ok(files
            .into_iter()
            .map(|f| DownloadedFile {
                program: f.program,
                role: f.role,
                path: f.path.to_string_lossy().into_owned(),
                sha256: f.sha256,
                size_bytes: f.size_bytes as f64,
            })
            .collect())
    }
}

/// Download each named program, checking every file against its pin; a promise of the files.
#[napi]
pub fn download(names: Vec<String>) -> AsyncTask<DownloadTask> {
    AsyncTask::new(DownloadTask { names })
}
