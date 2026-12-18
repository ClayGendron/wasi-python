#![deny(unsafe_code)]
//! Zero-Tokio Node-API v9 binding (`wasiverse-node`) for Node 22 and Bun 1.2.
//!
//! Exposes `NativeEngine`, `NativeStepMachine`, `NativeSession`, `NativeTurnStepMachine`, and
//! `NativeCancelHandle` backed by a dedicated bounded Rust worker thread pool and `JsDeferred`
//! promises (bypassing libuv's small thread pool).

mod convert;
mod process;
pub mod programs;
mod snapshots;
mod worker;

use crate::convert::{
    JsStoreOptions, coded_error, core_err_to_napi, fuel_to_js_value, host_request_to_json,
    json_to_host_reply, parse_engine_options, parse_run_options, parse_session_options,
    parse_store_options, parse_turn_options, run_output_to_json, shutdown_outcome_str,
    turn_output_to_json,
};
use crate::process::{acquire_worker_pool, begin_env_task, install_warning_callback};
use crate::programs::lib_err_to_napi;
use crate::snapshots::NativeSnapshot;
use crate::worker::WorkerPool;
use napi::bindgen_prelude::Buffer;
use napi::{Env, JsFunction, JsObject, Result};
use napi_derive::napi;
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use wasiverse::SnapshotUse;
use wasiverse_catalog::ArtifactStore;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::process::{process as core_process, stats as core_stats};
use wasiverse_core::session::{
    SessionMachine, SessionPhase, TurnStep, TurnStepFinished, TurnStepMachine,
};
use wasiverse_core::snapshot::SnapshotProvenance;
use wasiverse_core::step::{CancelHandle, HostReply, HostRequest, Step, StepMachine};
use wasiverse_manifest::CatalogManifest;

#[napi]
pub struct NativeCancelHandle {
    inner: CancelHandle,
}

#[napi]
impl NativeCancelHandle {
    #[napi]
    pub fn cancel(&self) {
        self.inner.cancel();
    }

    #[napi(getter)]
    pub fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }
}

#[napi]
pub struct NativeStepMachine {
    cancel: CancelHandle,
    closed: Arc<AtomicBool>,
    in_flight: Arc<AtomicBool>,
    inner: Arc<Mutex<Option<StepMachine>>>,
    pool: Arc<WorkerPool>,
}

#[napi]
impl NativeStepMachine {
    #[napi]
    pub fn cancel_handle(&self) -> NativeCancelHandle {
        NativeCancelHandle {
            inner: self.cancel.clone(),
        }
    }

    #[napi]
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    #[napi]
    pub fn set_max_host_request_bytes(&self, cap: Option<f64>) -> Result<()> {
        let parsed = match cap {
            None => None,
            Some(v)
                if v.is_finite() && v >= 0.0 && v.fract() == 0.0 && v <= (usize::MAX as f64) =>
            {
                Some(v as usize)
            }
            Some(_) => {
                return Err(coded_error(
                    "ERR_WASIVERSE_RUNTIME",
                    "maxHostRequestBytes must be a non-negative integer",
                ));
            }
        };
        if let Ok(guard) = self.inner.lock()
            && let Some(ref m) = *guard
        {
            m.set_max_host_request_bytes(parsed);
        }
        Ok(())
    }

    #[napi]
    pub fn step_sync(&self, reply: Option<Value>) -> Result<Value> {
        let parsed = parse_optional_reply(reply)?;
        if self.closed.load(Ordering::Acquire) {
            return Err(coded_error(
                "ERR_WASIVERSE_PROTOCOL",
                "step machine is closed",
            ));
        }
        acquire_in_flight(&self.in_flight)?;
        let res = run_step_once(&self.inner, &self.closed, parsed);
        self.in_flight.store(false, Ordering::Release);
        res
    }

    #[napi]
    pub fn step_async(&self, mut env: Env, reply: Option<Value>) -> Result<JsObject> {
        let parsed = parse_optional_reply(reply)?;
        if self.closed.load(Ordering::Acquire) {
            return Err(coded_error(
                "ERR_WASIVERSE_PROTOCOL",
                "step machine is closed",
            ));
        }
        acquire_in_flight(&self.in_flight)?;
        let task_guard = match begin_env_task(&mut env, self.cancel.clone()) {
            Ok(g) => g,
            Err(err) => {
                self.in_flight.store(false, Ordering::Release);
                return Err(err);
            }
        };
        let ticket = match self.pool.reserve() {
            Ok(t) => t,
            Err(reason) => {
                drop(task_guard);
                self.in_flight.store(false, Ordering::Release);
                return Err(coded_error("ERR_WASIVERSE_RUNTIME", reason));
            }
        };
        let (deferred, promise) = match env.create_deferred::<Value, _>() {
            Ok(pair) => pair,
            Err(err) => {
                drop(task_guard);
                self.in_flight.store(false, Ordering::Release);
                return Err(err);
            }
        };
        let inner = Arc::clone(&self.inner);
        let closed = Arc::clone(&self.closed);
        let in_flight = Arc::clone(&self.in_flight);
        ticket.submit(move || {
            let outcome =
                match catch_unwind(AssertUnwindSafe(|| run_step_once(&inner, &closed, parsed))) {
                    Ok(res) => res,
                    Err(_) => Err(coded_error(
                        "ERR_WASIVERSE_RUNTIME",
                        "internal worker panic during step",
                    )),
                };
            in_flight.store(false, Ordering::Release);
            if !task_guard.is_env_alive() {
                deferred.reject(coded_error(
                    "ERR_WASIVERSE_RUNTIME",
                    "Node environment closed during step",
                ));
            } else {
                match outcome {
                    Ok(v) => deferred.resolve(move |_env| Ok(v)),
                    Err(e) => deferred.reject(e),
                }
            }
            drop(task_guard);
        });
        Ok(promise)
    }

    #[napi]
    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.cancel.cancel();
        if let Ok(mut guard) = self.inner.lock() {
            let _ = guard.take();
        }
    }
}

fn parse_optional_reply(reply: Option<Value>) -> Result<Option<HostReply>> {
    match reply {
        None | Some(Value::Null) => Ok(None),
        Some(v) => Ok(Some(json_to_host_reply(v)?)),
    }
}

fn acquire_in_flight(flag: &AtomicBool) -> Result<()> {
    flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map(|_| ())
        .map_err(|_| {
            coded_error(
                "ERR_WASIVERSE_CONCURRENT_STEP",
                "another step() is already in flight on this machine",
            )
        })
}

fn run_step_once(
    inner: &Mutex<Option<StepMachine>>,
    closed: &AtomicBool,
    reply: Option<HostReply>,
) -> Result<Value> {
    let mut machine = {
        let mut guard = inner
            .lock()
            .map_err(|_| coded_error("ERR_WASIVERSE_RUNTIME", "step machine lock poisoned"))?;
        guard
            .take()
            .ok_or_else(|| coded_error("ERR_WASIVERSE_PROTOCOL", "step machine is closed"))?
    };
    let step_res = machine.step(reply);
    let finished = matches!(&step_res, Ok(Step::Done(_)) | Err(_));
    if !finished
        && !closed.load(Ordering::Acquire)
        && let Ok(mut guard) = inner.lock()
    {
        *guard = Some(machine);
    }
    match step_res.map_err(core_err_to_napi)? {
        Step::NeedsHost {
            seq,
            request,
            fuel_used,
            stdout_bytes_written,
            stderr_bytes_written,
        } => Ok(json!({
            "kind": "needs_host",
            "seq": seq,
            "request": host_request_to_json(seq, request),
            "fuelUsed": fuel_to_js_value(Some(fuel_used)),
            "stdoutBytesWritten": stdout_bytes_written,
            "stderrBytesWritten": stderr_bytes_written,
        })),
        Step::Yielded { fuel_used } => Ok(json!({
            "kind": "yielded",
            "fuelUsed": fuel_to_js_value(Some(fuel_used)),
        })),
        Step::Done(out) => Ok(json!({
            "kind": "done",
            "output": run_output_to_json(out),
        })),
    }
}

#[napi]
pub struct NativeTurnStepMachine {
    cancel: CancelHandle,
    closed: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    in_flight: Arc<AtomicBool>,
    inner: Arc<Mutex<Option<TurnStepMachine>>>,
    session: Arc<Mutex<Option<SessionMachine>>>,
    pool: Arc<WorkerPool>,
}

#[napi]
impl NativeTurnStepMachine {
    #[napi]
    pub fn cancel_handle(&self) -> NativeCancelHandle {
        NativeCancelHandle {
            inner: self.cancel.clone(),
        }
    }

    #[napi]
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    #[napi]
    pub fn step_sync(&self, reply: Option<Value>) -> Result<Value> {
        let parsed = parse_optional_reply(reply)?;
        if self.closed.load(Ordering::Acquire) {
            return Err(coded_error(
                "ERR_WASIVERSE_PROTOCOL",
                "turn step machine is closed",
            ));
        }
        acquire_in_flight(&self.in_flight)?;
        let res = run_turn_step_once(
            &self.inner,
            &self.session,
            &self.closed,
            &self.finished,
            parsed,
        );
        self.in_flight.store(false, Ordering::Release);
        res
    }

    #[napi]
    pub fn step_async(&self, mut env: Env, reply: Option<Value>) -> Result<JsObject> {
        let parsed = parse_optional_reply(reply)?;
        if self.closed.load(Ordering::Acquire) {
            return Err(coded_error(
                "ERR_WASIVERSE_PROTOCOL",
                "turn step machine is closed",
            ));
        }
        acquire_in_flight(&self.in_flight)?;
        let task_guard = match begin_env_task(&mut env, self.cancel.clone()) {
            Ok(g) => g,
            Err(err) => {
                self.in_flight.store(false, Ordering::Release);
                return Err(err);
            }
        };
        let ticket = match self.pool.reserve() {
            Ok(t) => t,
            Err(reason) => {
                drop(task_guard);
                self.in_flight.store(false, Ordering::Release);
                return Err(coded_error("ERR_WASIVERSE_RUNTIME", reason));
            }
        };
        let (deferred, promise) = match env.create_deferred::<Value, _>() {
            Ok(pair) => pair,
            Err(err) => {
                drop(task_guard);
                self.in_flight.store(false, Ordering::Release);
                return Err(err);
            }
        };
        let inner = Arc::clone(&self.inner);
        let session = Arc::clone(&self.session);
        let closed = Arc::clone(&self.closed);
        let finished = Arc::clone(&self.finished);
        let in_flight = Arc::clone(&self.in_flight);
        ticket.submit(move || {
            let outcome = match catch_unwind(AssertUnwindSafe(|| {
                run_turn_step_once(&inner, &session, &closed, &finished, parsed)
            })) {
                Ok(res) => res,
                Err(_) => {
                    abort_session_turn(&session, "internal worker panic during turn step");
                    finished.store(true, Ordering::Release);
                    Err(coded_error(
                        "ERR_WASIVERSE_RUNTIME",
                        "internal worker panic during turn step",
                    ))
                }
            };
            in_flight.store(false, Ordering::Release);
            if !task_guard.is_env_alive() {
                deferred.reject(coded_error(
                    "ERR_WASIVERSE_RUNTIME",
                    "Node environment closed during turn step",
                ));
            } else {
                match outcome {
                    Ok(v) => deferred.resolve(move |_env| Ok(v)),
                    Err(e) => deferred.reject(e),
                }
            }
            drop(task_guard);
        });
        Ok(promise)
    }

    #[napi]
    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        if !self.finished.load(Ordering::Acquire) {
            self.cancel.cancel();
            abort_session_turn(&self.session, "turn closed before completion");
        }
        if let Ok(mut guard) = self.inner.lock() {
            let _ = guard.take();
        }
    }
}

fn abort_session_turn(session: &Mutex<Option<SessionMachine>>, reason: &str) {
    if let Ok(mut guard) = session.lock()
        && let Some(ref mut sess) = *guard
    {
        sess.abort_in_flight_turn(reason);
    }
}

fn finish_turn_into_session(
    session: &Mutex<Option<SessionMachine>>,
    done: TurnStepFinished,
) -> Result<Value> {
    let mut guard = session
        .lock()
        .map_err(|_| coded_error("ERR_WASIVERSE_RUNTIME", "session lock poisoned"))?;
    let Some(ref mut sess) = *guard else {
        return Err(coded_error(
            "ERR_WASIVERSE_SESSION_ENDED",
            "session is closed",
        ));
    };
    let out = sess.finish_turn_step(done);
    Ok(json!({
        "kind": "done",
        "output": turn_output_to_json(out),
    }))
}

fn run_turn_step_once(
    inner: &Mutex<Option<TurnStepMachine>>,
    session: &Mutex<Option<SessionMachine>>,
    closed: &AtomicBool,
    finished: &AtomicBool,
    reply: Option<HostReply>,
) -> Result<Value> {
    let mut machine = {
        let mut guard = inner
            .lock()
            .map_err(|_| coded_error("ERR_WASIVERSE_RUNTIME", "turn machine lock poisoned"))?;
        guard
            .take()
            .ok_or_else(|| coded_error("ERR_WASIVERSE_PROTOCOL", "turn step machine is closed"))?
    };
    let step_res = machine.step(reply);
    match step_res {
        Ok(TurnStep::Done(done)) => {
            finished.store(true, Ordering::Release);
            finish_turn_into_session(session, done)
        }
        Ok(TurnStep::NeedsHost {
            seq,
            request,
            stdout_bytes_written,
            stderr_bytes_written,
        }) => {
            if !closed.load(Ordering::Acquire)
                && let Ok(mut guard) = inner.lock()
            {
                *guard = Some(machine);
            }
            Ok(json!({
                "kind": "needs_host",
                "seq": seq,
                "request": host_request_to_json(seq, request),
                "stdoutBytesWritten": stdout_bytes_written,
                "stderrBytesWritten": stderr_bytes_written,
            }))
        }
        Ok(TurnStep::Yielded) => {
            if !closed.load(Ordering::Acquire)
                && let Ok(mut guard) = inner.lock()
            {
                *guard = Some(machine);
            }
            Ok(json!({ "kind": "yielded" }))
        }
        Err(err) => {
            drop(machine);
            abort_session_turn(session, &err.to_string());
            finished.store(true, Ordering::Release);
            Err(core_err_to_napi(err))
        }
    }
}

#[napi]
pub struct NativeSession {
    inner: Arc<Mutex<Option<SessionMachine>>>,
    pool: Arc<WorkerPool>,
    program: Option<SessionProgram>,
}

/// What a session opened by a program's name knows of it: the name as given, the catalogue that
/// says whether it has snapshots, and what a checkpoint records about where it came from.
struct SessionProgram {
    name: String,
    manifest: CatalogManifest,
    provenance: SnapshotProvenance,
}

#[napi]
impl NativeSession {
    #[napi(getter)]
    pub fn phase(&self) -> String {
        let Ok(guard) = self.inner.lock() else {
            return "ended".to_string();
        };
        match guard.as_ref().map(SessionMachine::phase) {
            Some(SessionPhase::Open) => "open".to_string(),
            Some(SessionPhase::InTurn) => "in_turn".to_string(),
            Some(SessionPhase::Stopping) => "stopping".to_string(),
            Some(SessionPhase::Ended) | None => "ended".to_string(),
        }
    }

    #[napi(getter)]
    pub fn ended_reason(&self) -> Option<String> {
        let guard = self.inner.lock().ok()?;
        guard.as_ref().and_then(|s| s.ended().map(str::to_string))
    }

    #[napi(getter)]
    pub fn shutdown_outcome(&self) -> Option<String> {
        let guard = self.inner.lock().ok()?;
        guard
            .as_ref()
            .and_then(|s| shutdown_outcome_str(s.shutdown_outcome()).map(str::to_string))
    }

    #[napi]
    pub fn start_turn(
        &self,
        code: String,
        options: Option<Value>,
    ) -> Result<NativeTurnStepMachine> {
        let turn_cfg = parse_turn_options(code, options)?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| coded_error("ERR_WASIVERSE_RUNTIME", "session lock poisoned"))?;
        let Some(ref mut sess) = *guard else {
            return Err(coded_error(
                "ERR_WASIVERSE_SESSION_ENDED",
                "session is closed",
            ));
        };
        let machine = sess.start_turn_step(turn_cfg).map_err(core_err_to_napi)?;
        let cancel = machine.cancel_handle();
        Ok(NativeTurnStepMachine {
            cancel,
            closed: Arc::new(AtomicBool::new(false)),
            finished: Arc::new(AtomicBool::new(false)),
            in_flight: Arc::new(AtomicBool::new(false)),
            inner: Arc::new(Mutex::new(Some(machine))),
            session: Arc::clone(&self.inner),
            pool: Arc::clone(&self.pool),
        })
    }

    /// The program's name as the session was opened with it, or `null` for a session of bytes.
    #[napi(getter)]
    pub fn program(&self) -> Option<String> {
        self.program.as_ref().map(|p| p.name.clone())
    }

    /// Capture a session opened by name as a starting image of its program. A program whose
    /// catalogue entry has no snapshots is refused by name.
    #[napi]
    pub fn checkpoint_snapshot(&self) -> Result<NativeSnapshot> {
        let Some(program) = &self.program else {
            return Err(coded_error(
                "ERR_WASIVERSE_RUNTIME",
                "a session opened from bytes has no program to record; use checkpoint()",
            ));
        };
        if let Some(refused) = wasiverse::program::snapshot_refusal(
            &program.manifest,
            &program.name,
            SnapshotUse::Snapshot,
        ) {
            return Err(lib_err_to_napi(refused));
        }
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| coded_error("ERR_WASIVERSE_RUNTIME", "session lock poisoned"))?;
        let Some(ref mut sess) = *guard else {
            return Err(coded_error(
                "ERR_WASIVERSE_SESSION_ENDED",
                "session is closed",
            ));
        };
        let provenance = SnapshotProvenance {
            made_at: wasiverse::program::utc_now(),
            ..program.provenance.clone()
        };
        let snap = sess.checkpoint(provenance).map_err(core_err_to_napi)?;
        Ok(NativeSnapshot::new(snap))
    }

    #[napi]
    pub fn checkpoint(&self) -> Result<Buffer> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| coded_error("ERR_WASIVERSE_RUNTIME", "session lock poisoned"))?;
        let Some(ref mut sess) = *guard else {
            return Err(coded_error(
                "ERR_WASIVERSE_SESSION_ENDED",
                "session is closed",
            ));
        };
        let snap = sess
            .checkpoint(SnapshotProvenance {
                home: "/".to_string(),
                ..SnapshotProvenance::default()
            })
            .map_err(core_err_to_napi)?;
        Ok(Buffer::from(snap.image().to_vec()))
    }

    /// End the session. The machine, its instance dropped, stays to answer why it ended.
    #[napi]
    pub fn close(&self) {
        if let Ok(mut guard) = self.inner.lock()
            && let Some(sess) = guard.as_mut()
        {
            sess.close();
        }
    }
}

#[napi]
pub struct NativeEngine {
    engine: Mutex<Option<Arc<SandboxEngine>>>,
    pool: Arc<WorkerPool>,
    store: JsStoreOptions,
}

impl NativeEngine {
    /// The store a by-name call reads, afresh: the engine's folder and catalogue file when it was
    /// given them, else `$WASIVERSE_ARTIFACTS` or the platform's folder and the built-in catalogue.
    fn artifact_store(&self) -> Result<ArtifactStore> {
        let dir = match &self.store.store_dir {
            Some(dir) => dir.clone(),
            None => wasiverse_core::platform::default_artifacts_dir().ok_or_else(|| {
                coded_error(
                    "ERR_WASIVERSE_RUNTIME",
                    "cannot determine the store's folder; set $WASIVERSE_ARTIFACTS or storeDir",
                )
            })?,
        };
        let manifest = match &self.store.manifest_path {
            None => CatalogManifest::embedded().map_err(|e| {
                coded_error(
                    "ERR_WASIVERSE_RUNTIME",
                    format!("the built-in catalogue: {e}"),
                )
            })?,
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|e| {
                    coded_error(
                        "ERR_WASIVERSE_RUNTIME",
                        format!("cannot read the catalogue '{}': {e}", path.display()),
                    )
                })?;
                CatalogManifest::from_toml_str(&text).map_err(|e| {
                    coded_error(
                        "ERR_WASIVERSE_RUNTIME",
                        format!("invalid catalogue '{}': {e}", path.display()),
                    )
                })?
            }
        };
        Ok(ArtifactStore::new(dir, manifest))
    }

    fn active_engine(&self) -> Result<Arc<SandboxEngine>> {
        let guard = self
            .engine
            .lock()
            .map_err(|_| coded_error("ERR_WASIVERSE_RUNTIME", "engine lock poisoned"))?;
        guard
            .as_ref()
            .map(Arc::clone)
            .ok_or_else(|| coded_error("ERR_WASIVERSE_RUNTIME", "engine is closed"))
    }
}

#[napi]
impl NativeEngine {
    #[napi(constructor)]
    pub fn new(mut env: Env, options: Option<Value>) -> Result<Self> {
        let pool = acquire_worker_pool(&mut env)?;
        let store = parse_store_options(options.as_ref())?;
        let (pool_cfg, cache_dir, disable_cache, allow_system_cache) =
            parse_engine_options(options)?;
        let cache_cfg = CacheConfig {
            dir: if disable_cache { None } else { cache_dir },
            allow_system_cache,
            ..CacheConfig::default()
        };
        let engine = SandboxEngine::new(pool_cfg, cache_cfg).map_err(core_err_to_napi)?;
        Ok(Self {
            engine: Mutex::new(Some(Arc::new(engine))),
            pool,
            store,
        })
    }

    #[napi]
    pub fn start_wasm(
        &self,
        wasm_bytes: Buffer,
        options: Option<Value>,
    ) -> Result<NativeStepMachine> {
        let engine = self.active_engine()?;
        let (mut cfg, grants, judge_ctx) = parse_run_options(options)?;
        let pre = engine
            .prepare_arbitrary_wasm(wasm_bytes.as_ref(), cfg.host_door_enabled)
            .map_err(core_err_to_napi)?;
        let grant_guard = if !grants.is_empty() {
            let (mounts, guard) = engine
                .prepare_host_grants(&grants, &judge_ctx)
                .map_err(core_err_to_napi)?;
            cfg.mounts.extend(mounts);
            Some(guard)
        } else {
            None
        };
        let mut machine = engine
            .start_step_machine(pre, cfg)
            .map_err(core_err_to_napi)?;
        if let Some(guard) = grant_guard {
            machine = machine.with_grant_guard(guard);
        }
        let cancel = machine.cancel_handle();
        Ok(NativeStepMachine {
            cancel,
            closed: Arc::new(AtomicBool::new(false)),
            in_flight: Arc::new(AtomicBool::new(false)),
            inner: Arc::new(Mutex::new(Some(machine))),
            pool: Arc::clone(&self.pool),
        })
    }

    /// Start a catalogue program by name (or alias) from the store, never downloading: the same
    /// step machine `start_wasm` returns, with the program's entry point, first argument and
    /// library set. `options.args` are the words after the program's name. With `snapshot`, the
    /// run starts from that image, which must be this program's.
    #[napi]
    pub fn start_program(
        &self,
        name: String,
        options: Option<Value>,
        snapshot: Option<&NativeSnapshot>,
    ) -> Result<NativeStepMachine> {
        let engine = self.active_engine()?;
        let (mut cfg, grants, judge_ctx) = parse_run_options(options)?;
        let store = self.artifact_store()?;
        let prepared = wasiverse::program::prepare_run_judged(
            &engine,
            &store,
            &name,
            &grants,
            &judge_ctx,
            &mut cfg,
            snapshot.map(|s| s.inner.as_ref()),
            false,
        )
        .map_err(lib_err_to_napi)?;
        let machine = engine
            .start_step_machine(prepared.pre, cfg)
            .map_err(core_err_to_napi)?
            .with_grant_guard(prepared.grant_guard);
        let cancel = machine.cancel_handle();
        Ok(NativeStepMachine {
            cancel,
            closed: Arc::new(AtomicBool::new(false)),
            in_flight: Arc::new(AtomicBool::new(false)),
            inner: Arc::new(Mutex::new(Some(machine))),
            pool: Arc::clone(&self.pool),
        })
    }

    #[napi]
    pub fn open_session(
        &self,
        wasm_bytes: Buffer,
        options: Option<Value>,
    ) -> Result<NativeSession> {
        let engine = self.active_engine()?;
        let (mut cfg, grants, judge_ctx) = parse_session_options(options)?;
        let pre = engine
            .prepare_arbitrary_wasm(wasm_bytes.as_ref(), cfg.host_door_enabled)
            .map_err(core_err_to_napi)?;
        let grant_guard = if !grants.is_empty() {
            let (mounts, guard) = engine
                .prepare_host_grants(&grants, &judge_ctx)
                .map_err(core_err_to_napi)?;
            cfg.mounts.extend(mounts);
            Some(guard)
        } else {
            None
        };
        let mut sess = engine
            .open_session(pre, cfg, default_init_reply)
            .map_err(core_err_to_napi)?;
        if let Some(guard) = grant_guard {
            sess = sess.with_grant_guard(guard);
        }
        Ok(NativeSession {
            inner: Arc::new(Mutex::new(Some(sess))),
            pool: Arc::clone(&self.pool),
            program: None,
        })
    }

    /// Open a session of the catalogue program `name` (a name or an alias) from the store, never
    /// downloading. Its catalogue entry must say it has sessions. With `snapshot`, the session
    /// starts from that image, which must be this program's.
    #[napi]
    pub fn open_program_session(
        &self,
        name: String,
        options: Option<Value>,
        snapshot: Option<&NativeSnapshot>,
    ) -> Result<NativeSession> {
        let engine = self.active_engine()?;
        let (mut cfg, grants, judge_ctx) = parse_session_options(options)?;
        cfg.args.clear();
        let store = self.artifact_store()?;
        let prepared = wasiverse::program::prepare_session_judged(
            &engine,
            &store,
            &name,
            &grants,
            &judge_ctx,
            &mut cfg,
            snapshot.map(|s| s.inner.as_ref()),
            false,
        )
        .map_err(lib_err_to_napi)?;
        let sess = engine
            .open_session(prepared.program.pre, cfg, wasiverse::program::command_reply)
            .map_err(core_err_to_napi)?
            .with_grant_guard(prepared.program.grant_guard);
        Ok(NativeSession {
            inner: Arc::new(Mutex::new(Some(sess))),
            pool: Arc::clone(&self.pool),
            program: Some(SessionProgram {
                name,
                manifest: store.manifest().clone(),
                provenance: prepared.provenance,
            }),
        })
    }

    /// Check that `snapshot` can start a session or a run here: the program it names is in the
    /// store with the files that made it.
    #[napi]
    pub fn check_snapshot(&self, snapshot: &NativeSnapshot) -> Result<()> {
        let store = self.artifact_store()?;
        wasiverse::program::check_snapshot(&store, &snapshot.inner, None).map_err(lib_err_to_napi)
    }

    /// The packages `name` carries, each with its name, version and import names. Only Python
    /// has a listing.
    #[napi]
    pub fn packages(&self, name: String) -> Result<Value> {
        let store = self.artifact_store()?;
        let found = wasiverse::listing::packages(&store, &name).map_err(lib_err_to_napi)?;
        Ok(Value::Array(
            found
                .into_iter()
                .map(|p| json!({"name": p.name, "version": p.version, "imports": p.imports}))
                .collect(),
        ))
    }

    #[napi]
    pub fn close(&self) {
        if let Ok(mut guard) = self.engine.lock() {
            let _ = guard.take();
        }
    }
}

fn default_init_reply(seq: u64, req: HostRequest) -> HostReply {
    match req {
        HostRequest::OutputFlush { .. } => HostReply::OutputFlushed {
            seq,
            broken_pipe: false,
        },
        HostRequest::ToolCall { .. } | HostRequest::ToolCallOversize { .. } => {
            HostReply::ToolCall {
                seq,
                response: None,
            }
        }
        HostRequest::Sleep { .. } => HostReply::Slept { seq },
        HostRequest::ClockTimeGet { .. } => HostReply::ClockTime {
            seq,
            result: Err(wasiverse_wasi_p1::Errno::NoSys),
        },
        HostRequest::RandomGet { .. } => HostReply::RandomBytes {
            seq,
            result: Err(wasiverse_wasi_p1::Errno::NoSys),
        },
        HostRequest::Fs(_) => HostReply::Fs {
            seq,
            result: Err(wasiverse_wasi_p1::FsError::errno(
                wasiverse_wasi_p1::Errno::NoSys,
            )),
        },
    }
}

#[napi]
pub fn native_stats() -> Value {
    let s = core_stats();
    json!({
        "compiled": s.compiled,
        "loaded": s.loaded,
        "written": s.written,
        "snapshotsMade": s.snapshots_made,
        "snapshotsRestored": s.snapshots_restored,
        "sessionsOpen": s.sessions_open,
        "toolThreadsRunning": s.tool_threads_running,
    })
}

#[napi]
pub fn native_reset_stats_for_test() {
    core_process().stats.reset();
}

#[napi]
pub fn native_set_warning_callback(mut env: Env, callback: Option<JsFunction>) -> Result<()> {
    install_warning_callback(&mut env, callback)
}
