#![deny(unsafe_code)]
//! The Node-API binding for Node 22 and Bun 1.2, over the `wasiverse` front door alone.
//!
//! `NativeWasiverse` starts runs and opens sessions; `NativeRun` and `NativeSession` step them,
//! on the JavaScript thread or on a dedicated worker thread for a promise, and take the answer
//! to each event the step hands out. The JavaScript layer calls the caller's functions.

mod convert;
mod events;
mod options;
mod process;
mod snapshots;
mod worker;

use crate::convert::{coded_error, invalid, lib_err, text};
use crate::events::{answer_of, next_json};
use crate::process::{acquire_worker_pool, begin_env_task};
use crate::snapshots::NativeSnapshot;
use crate::worker::WorkerPool;
use napi::bindgen_prelude::{AsyncTask, Buffer};
use napi::{Env, JsObject, Result, Task};
use napi_derive::napi;
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use wasiverse::{
    Cache, CancelHandle, Catalogue, Next, Run, Session, SnapshotFrom, VerifiedFile, Wasiverse,
    WasiverseOptions,
};

/// The first warning about the compiled-module cache that JavaScript has not yet taken.
#[napi]
pub fn take_cache_warning() -> Option<String> {
    crate::process::take_cache_warning()
}

/// A store, a catalogue and the engines that run its programs.
#[napi]
pub struct NativeWasiverse {
    inner: Arc<Wasiverse>,
}

fn front_door_options(o: &Value) -> Result<WasiverseOptions> {
    let catalogue = match text(o, "catalogPath") {
        Some(path) => {
            let toml = std::fs::read_to_string(path)
                .map_err(|e| invalid(format!("cannot read the catalogue {path}: {e}")))?;
            Some(Catalogue::from_toml_str(&toml).map_err(|e| invalid(format!("{path}: {e}")))?)
        }
        None => None,
    };
    let cache = if o.get("disableCache").and_then(Value::as_bool) == Some(true) {
        Cache::Off
    } else {
        text(o, "cacheDir").map_or(Cache::Default, |d| Cache::Folder(PathBuf::from(d)))
    };
    Ok(WasiverseOptions {
        store_dir: text(o, "storeDir").map(PathBuf::from),
        catalogue,
        cache,
        pooling: o.get("pooling").and_then(Value::as_bool).unwrap_or(false),
        protected: match o.get("protected") {
            None | Some(Value::Null) => Vec::new(),
            Some(v) => serde_json::from_value::<Vec<String>>(v.clone())
                .map_err(|_| invalid("protected must be an array of folder paths"))?
                .into_iter()
                .map(PathBuf::from)
                .collect(),
        },
    })
}

fn arg_refs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

#[napi]
impl NativeWasiverse {
    #[napi(constructor)]
    pub fn new(options: Option<Value>) -> Result<Self> {
        let o = options.unwrap_or(Value::Null);
        crate::process::listen_for_cache_warnings();
        let door = Wasiverse::with_options(front_door_options(&o)?).map_err(lib_err)?;
        Ok(Self {
            inner: Arc::new(door),
        })
    }

    #[napi]
    pub fn download(&self, names: Vec<String>) -> AsyncTask<DownloadTask> {
        AsyncTask::new(DownloadTask {
            door: Arc::clone(&self.inner),
            names,
        })
    }

    #[napi]
    pub fn start(
        &self,
        program: String,
        args: Vec<String>,
        options: Value,
        snapshot: Option<&NativeSnapshot>,
    ) -> Result<NativeRun> {
        let mut opts = options::run_options(&options)?;
        opts.snapshot = snapshot.map(|s| (*s.inner).clone());
        let run = self
            .inner
            .start(&program, &arg_refs(&args), opts)
            .map_err(lib_err)?;
        Ok(NativeRun::new(run))
    }

    #[napi]
    pub fn start_wasm(&self, wasm: Buffer, args: Vec<String>, options: Value) -> Result<NativeRun> {
        let opts = options::run_options(&options)?;
        let run = self
            .inner
            .start_wasm(&wasm, &arg_refs(&args), opts)
            .map_err(lib_err)?;
        Ok(NativeRun::new(run))
    }

    #[napi]
    pub fn open_session(
        &self,
        program: String,
        options: Value,
        snapshot: Option<&NativeSnapshot>,
    ) -> Result<NativeSession> {
        let mut opts = options::session_options(&options)?;
        opts.snapshot = snapshot.map(|s| (*s.inner).clone());
        let session = self.inner.open_session(&program, opts).map_err(lib_err)?;
        Ok(NativeSession::new(session))
    }

    /// A snapshot of `program` made from `{code}`, `{packages}`, or `{packages: null}` for every
    /// package the program lists.
    #[napi]
    pub fn make_snapshot(
        &self,
        program: String,
        from: Value,
        options: Value,
        snapshot: Option<&NativeSnapshot>,
    ) -> Result<NativeSnapshot> {
        let from = match (from.get("code"), from.get("packages")) {
            (Some(Value::String(code)), None) => SnapshotFrom::Code(code.clone()),
            (None, Some(Value::Null)) => SnapshotFrom::AllPackages,
            (None, Some(list @ Value::Array(_))) => SnapshotFrom::Packages(
                serde_json::from_value(list.clone())
                    .map_err(|_| invalid("packages must be an array of strings"))?,
            ),
            _ => {
                return Err(invalid(
                    "makeSnapshot takes { code } or { packages }, and not both",
                ));
            }
        };
        let mut opts = options::session_options(&options)?;
        opts.snapshot = snapshot.map(|s| (*s.inner).clone());
        self.inner
            .make_snapshot(&program, from, opts)
            .map(NativeSnapshot::new)
            .map_err(lib_err)
    }

    #[napi]
    pub fn check_snapshot(&self, snapshot: &NativeSnapshot) -> Result<()> {
        self.inner.check_snapshot(&snapshot.inner).map_err(lib_err)
    }

    #[napi]
    pub fn packages(&self, program: String) -> Result<Value> {
        let list = self.inner.packages(&program).map_err(lib_err)?;
        Ok(Value::Array(
            list.into_iter()
                .map(|p| {
                    let text = p.to_string();
                    json!({ "name": p.name, "version": p.version, "imports": p.imports, "text": text })
                })
                .collect(),
        ))
    }

    #[napi]
    pub fn catalog(&self) -> Value {
        Value::Array(
            self.inner
                .catalog()
                .into_iter()
                .map(|p| {
                    json!({
                        "name": p.name,
                        "aliases": p.aliases,
                        "version": p.version,
                        "licence": p.licence,
                        "description": p.description,
                        "installed": p.installed,
                        "sessions": p.sessions,
                        "snapshots": p.snapshots,
                        "tools": p.tools,
                        "packages": p.packages,
                    })
                })
                .collect(),
        )
    }

    #[napi]
    pub fn manual(&self, name: String) -> Option<String> {
        self.inner.manual(&name).map(str::to_string)
    }

    #[napi]
    pub fn stats(&self) -> Value {
        let s = self.inner.stats();
        json!({
            "compiled": s.compiled,
            "loaded": s.loaded,
            "written": s.written,
            "snapshotsMade": s.snapshots_made,
            "snapshotsRestored": s.snapshots_restored,
            "sessionsOpen": s.sessions_open,
        })
    }

    #[napi]
    pub fn store_dir(&self) -> String {
        self.inner.store_dir().to_string_lossy().into_owned()
    }
}

/// One file a download checked against its pin, as JavaScript sees it.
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
    door: Arc<Wasiverse>,
    names: Vec<String>,
}

impl Task for DownloadTask {
    type Output = Vec<VerifiedFile>;
    type JsValue = Vec<DownloadedFile>;

    fn compute(&mut self) -> Result<Self::Output> {
        self.door.download(&arg_refs(&self.names)).map_err(lib_err)
    }

    fn resolve(&mut self, _env: Env, files: Self::Output) -> Result<Self::JsValue> {
        Ok(files
            .into_iter()
            .map(|f| DownloadedFile {
                path: f.path.to_string_lossy().into_owned(),
                program: f.program,
                role: f.role,
                sha256: f.sha256,
                size_bytes: f.size_bytes as f64,
            })
            .collect())
    }
}

/// Something that steps: a run, or a session with a turn under way.
trait Stepper: Send + 'static {
    fn step_once(&mut self) -> std::result::Result<Next, wasiverse::Error>;
}

impl Stepper for Run {
    fn step_once(&mut self) -> std::result::Result<Next, wasiverse::Error> {
        self.step()
    }
}

impl Stepper for Session {
    fn step_once(&mut self) -> std::result::Result<Next, wasiverse::Error> {
        self.step()
    }
}

fn poisoned() -> napi::Error {
    coded_error("ERR_WASIVERSE_RUNTIME", "a lock was poisoned")
}

/// A stepped run or session, shared with the worker thread that steps it: one step at a time.
struct Stepped<T> {
    inner: Arc<Mutex<Option<T>>>,
    in_flight: Arc<AtomicBool>,
}

impl<T: Stepper> Stepped<T> {
    fn new(value: T) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Some(value))),
            in_flight: Arc::new(AtomicBool::new(false)),
        }
    }

    fn claim(&self) -> Result<()> {
        self.in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|_| invalid("another step is already in flight"))
    }

    fn with<R>(&self, f: impl FnOnce(&mut T) -> Result<R>) -> Result<R> {
        let mut guard = self.inner.lock().map_err(|_| poisoned())?;
        match guard.as_mut() {
            Some(v) => f(v),
            None => Err(coded_error("ERR_WASIVERSE_PROTOCOL", "it has ended")),
        }
    }

    fn take(&self) -> Option<T> {
        self.inner.lock().ok().and_then(|mut g| g.take())
    }

    fn step_sync(&self, done_ends: bool) -> Result<Value> {
        self.claim()?;
        let out = step_locked(&self.inner, done_ends);
        self.in_flight.store(false, Ordering::Release);
        out
    }

    fn step_async(
        &self,
        env: &mut Env,
        pool: &WorkerPool,
        cancel: CancelHandle,
        done_ends: bool,
    ) -> Result<JsObject> {
        self.claim()?;
        let release = |e| {
            self.in_flight.store(false, Ordering::Release);
            e
        };
        let guard = begin_env_task(env, cancel).map_err(release)?;
        let ticket = pool
            .reserve()
            .map_err(|r| release(coded_error("ERR_WASIVERSE_RUNTIME", r)))?;
        let (deferred, promise) = env.create_deferred::<Value, _>().map_err(release)?;
        let inner = Arc::clone(&self.inner);
        let in_flight = Arc::clone(&self.in_flight);
        ticket.submit(move || {
            let outcome = catch_unwind(AssertUnwindSafe(|| step_locked(&inner, done_ends)))
                .unwrap_or_else(|_| {
                    Err(coded_error(
                        "ERR_WASIVERSE_RUNTIME",
                        "a worker panicked mid-step",
                    ))
                });
            in_flight.store(false, Ordering::Release);
            if !guard.is_env_alive() {
                deferred.reject(coded_error(
                    "ERR_WASIVERSE_RUNTIME",
                    "the Node environment closed during a step",
                ));
            } else {
                match outcome {
                    Ok(v) => deferred.resolve(move |_env| Ok(v)),
                    Err(e) => deferred.reject(e),
                }
            }
            drop(guard);
        });
        Ok(promise)
    }
}

fn step_locked<T: Stepper>(inner: &Mutex<Option<T>>, done_ends: bool) -> Result<Value> {
    let mut guard = inner.lock().map_err(|_| poisoned())?;
    let Some(value) = guard.as_mut() else {
        return Err(coded_error("ERR_WASIVERSE_PROTOCOL", "it has ended"));
    };
    let next = value.step_once();
    if done_ends && matches!(&next, Ok(Next::Done(_)) | Err(_)) {
        *guard = None;
    }
    next.map(next_json).map_err(lib_err)
}

/// A run started by name or from a module, stepped from JavaScript.
#[napi]
pub struct NativeRun {
    stepped: Stepped<Run>,
    cancel: CancelHandle,
}

impl NativeRun {
    fn new(run: Run) -> Self {
        let cancel = run.cancel_handle();
        Self {
            stepped: Stepped::new(run),
            cancel,
        }
    }
}

#[napi]
impl NativeRun {
    #[napi]
    pub fn step_sync(&self) -> Result<Value> {
        self.stepped.step_sync(true)
    }

    #[napi]
    pub fn step_async(&self, mut env: Env) -> Result<JsObject> {
        let pool = acquire_worker_pool(&mut env)?;
        self.stepped
            .step_async(&mut env, &pool, self.cancel.clone(), true)
    }

    #[napi]
    pub fn answer(&self, answer: Value) -> Result<()> {
        let answer = answer_of(&answer)?;
        self.stepped.with(|run| run.answer(answer).map_err(lib_err))
    }

    #[napi]
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    #[napi]
    pub fn close(&self) {
        self.cancel.cancel();
        if self.stepped.in_flight.load(Ordering::Acquire) {
            return;
        }
        drop(self.stepped.take());
    }
}

/// A session of a catalogue program, its turns stepped from JavaScript.
#[napi]
pub struct NativeSession {
    stepped: Stepped<Session>,
    program: String,
    turn_cancel: Mutex<CancelHandle>,
}

impl NativeSession {
    fn new(session: Session) -> Self {
        Self {
            program: session.program().to_string(),
            stepped: Stepped::new(session),
            turn_cancel: Mutex::new(CancelHandle::new()),
        }
    }

    fn cancel_handle(&self) -> CancelHandle {
        self.turn_cancel
            .lock()
            .map(|c| c.clone())
            .unwrap_or_default()
    }
}

#[napi]
impl NativeSession {
    #[napi(getter)]
    pub fn program(&self) -> String {
        self.program.clone()
    }

    /// Why the session ended, or `null` while it lives.
    #[napi(getter)]
    pub fn ended_reason(&self) -> Option<String> {
        self.stepped
            .with(|s| Ok(s.ended().map(str::to_string)))
            .unwrap_or_else(|_| Some("closed".to_string()))
    }

    /// How the program's own shutdown went at a close, or `null` before one.
    #[napi(getter)]
    pub fn shutdown_outcome(&self) -> Option<String> {
        self.stepped
            .with(|s| Ok(s.shutdown_outcome().map(str::to_string)))
            .unwrap_or(None)
    }

    #[napi]
    pub fn start_turn(&self, code: String, options: Value) -> Result<()> {
        let mut opts = options::turn_options(&options)?;
        let cancel = CancelHandle::new();
        opts.cancel = Some(cancel.clone());
        if let Ok(mut slot) = self.turn_cancel.lock() {
            *slot = cancel;
        }
        self.stepped.with(|s| s.start(&code, opts).map_err(lib_err))
    }

    #[napi]
    pub fn step_sync(&self) -> Result<Value> {
        self.stepped.step_sync(false)
    }

    #[napi]
    pub fn step_async(&self, mut env: Env) -> Result<JsObject> {
        let pool = acquire_worker_pool(&mut env)?;
        self.stepped
            .step_async(&mut env, &pool, self.cancel_handle(), false)
    }

    #[napi]
    pub fn answer(&self, answer: Value) -> Result<()> {
        let answer = answer_of(&answer)?;
        self.stepped.with(|s| s.answer(answer).map_err(lib_err))
    }

    #[napi]
    pub fn cancel_turn(&self) {
        self.cancel_handle().cancel();
    }

    #[napi]
    pub fn snapshot(&self) -> Result<NativeSnapshot> {
        self.stepped
            .with(|s| s.snapshot().map(NativeSnapshot::new).map_err(lib_err))
    }

    #[napi]
    pub fn close(&self) {
        self.cancel_handle().cancel();
        if self.stepped.in_flight.load(Ordering::Acquire) {
            return;
        }
        let _ = self.stepped.with(|s| {
            s.close();
            Ok(())
        });
    }
}
