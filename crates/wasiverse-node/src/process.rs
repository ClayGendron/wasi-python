#![deny(unsafe_code)]
//! Single owner for Node-API process and environment state: dedicated worker pool lifecycle,
//! environment cleanup hooks (`worker_threads` and clean exit), and lock-free warning forwarding.
//!
//! Lock order: `NODE_STATE` holds one `Mutex<NodeProcessInner>` covering registered environments,
//! the shared `WorkerPool`, and the active warning-callback environment owner. This mutex is NEVER
//! held while calling Node-API (`env.add_env_cleanup_hook`), `WorkerPool::shutdown`, or
//! `wasiverse_core::process::set_warning_sink`.

use crate::convert::coded_error;
use crate::worker::WorkerPool;
use napi::threadsafe_function::{
    ErrorStrategy, ThreadSafeCallContext, ThreadsafeFunction, ThreadsafeFunctionCallMode,
};
use napi::{Env, JsFunction, Result};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wasiverse_core::process::{Warning, set_warning_sink};
use wasiverse_core::step::CancelHandle;

struct EnvEntry {
    alive: Arc<AtomicBool>,
    in_flight: usize,
    next_task_id: u64,
    cancels: HashMap<u64, CancelHandle>,
}

struct NodeProcessInner {
    pool: Option<Arc<WorkerPool>>,
    envs: HashMap<usize, EnvEntry>,
    warning_env: Option<usize>,
}

static NODE_STATE: OnceLock<Mutex<NodeProcessInner>> = OnceLock::new();
static NODE_CV: OnceLock<Condvar> = OnceLock::new();

fn state() -> &'static Mutex<NodeProcessInner> {
    NODE_STATE.get_or_init(|| {
        Mutex::new(NodeProcessInner {
            pool: None,
            envs: HashMap::new(),
            warning_env: None,
        })
    })
}

fn cv() -> &'static Condvar {
    NODE_CV.get_or_init(Condvar::new)
}

/// RAII guard tying a background worker task to its owning Node-API `Env` so `on_env_cleanup`
/// cancels and drains all tasks for that `Env` before Node destroys `napi_env`.
pub struct EnvTaskGuard {
    env_key: usize,
    task_id: u64,
    alive: Arc<AtomicBool>,
}

impl EnvTaskGuard {
    pub fn is_env_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }
}

impl Drop for EnvTaskGuard {
    fn drop(&mut self) {
        let Ok(mut inner) = state().lock() else {
            return;
        };
        if let Some(entry) = inner.envs.get_mut(&self.env_key) {
            entry.cancels.remove(&self.task_id);
            entry.in_flight = entry.in_flight.saturating_sub(1);
            if entry.in_flight == 0 {
                cv().notify_all();
            }
        }
    }
}

pub fn ensure_env_registered(env: &mut Env) -> Result<usize> {
    let env_key = env.raw() as usize;
    let already_registered = {
        let inner = state()
            .lock()
            .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
        inner.envs.contains_key(&env_key)
    };
    if !already_registered {
        env.add_env_cleanup_hook(env_key, |key| {
            on_env_cleanup(key);
        })?;
        let mut inner = state()
            .lock()
            .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
        inner.envs.entry(env_key).or_insert_with(|| EnvEntry {
            alive: Arc::new(AtomicBool::new(true)),
            in_flight: 0,
            next_task_id: 1,
            cancels: HashMap::new(),
        });
    }
    Ok(env_key)
}

/// Register an in-flight async worker task for `env` so environment teardown cancels and waits for
/// it before returning from the Node-API cleanup hook.
pub fn begin_env_task(env: &mut Env, cancel: CancelHandle) -> Result<EnvTaskGuard> {
    let env_key = ensure_env_registered(env)?;
    let mut inner = state()
        .lock()
        .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
    let Some(entry) = inner.envs.get_mut(&env_key) else {
        return Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            "Node environment is shutting down",
        ));
    };
    if !entry.alive.load(Ordering::Acquire) {
        return Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            "Node environment is shutting down",
        ));
    }
    let task_id = entry.next_task_id;
    entry.next_task_id = entry.next_task_id.wrapping_add(1);
    entry.in_flight += 1;
    entry.cancels.insert(task_id, cancel);
    Ok(EnvTaskGuard {
        env_key,
        task_id,
        alive: Arc::clone(&entry.alive),
    })
}

/// Register an environment cleanup hook once per Node/Bun `Env` and return the shared worker pool.
///
/// Registration and pool acquisition commit atomically under one mutex so a new worker thread
/// cannot observe a pool that an exiting environment is about to shut down.
pub fn acquire_worker_pool(env: &mut Env) -> Result<Arc<WorkerPool>> {
    let env_key = ensure_env_registered(env)?;
    let mut inner = state()
        .lock()
        .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
    inner.envs.entry(env_key).or_insert_with(|| EnvEntry {
        alive: Arc::new(AtomicBool::new(true)),
        in_flight: 0,
        next_task_id: 1,
        cancels: HashMap::new(),
    });
    if let Some(ref existing) = inner.pool {
        return Ok(Arc::clone(existing));
    }
    let created = Arc::new(WorkerPool::new_default());
    inner.pool = Some(Arc::clone(&created));
    Ok(created)
}

fn on_env_cleanup(env_key: usize) {
    let cancels: Vec<CancelHandle> = {
        let Ok(mut inner) = state().lock() else {
            return;
        };
        if let Some(entry) = inner.envs.get_mut(&env_key) {
            entry.alive.store(false, Ordering::Release);
            entry.cancels.values().cloned().collect()
        } else {
            Vec::new()
        }
    };
    for cancel in cancels {
        cancel.cancel();
    }

    let (clear_warning, taken_pool) = {
        let Ok(mut inner) = state().lock() else {
            return;
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while inner.envs.get(&env_key).is_some_and(|e| e.in_flight > 0) {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let wait = deadline.saturating_duration_since(now);
            let Ok((guard, _)) = cv().wait_timeout(inner, wait) else {
                return;
            };
            inner = guard;
        }
        inner.envs.remove(&env_key);
        let mut clear_warning = inner.warning_env == Some(env_key);
        if clear_warning {
            inner.warning_env = None;
        }
        let taken_pool = if inner.envs.is_empty() {
            clear_warning = true;
            inner.warning_env = None;
            inner.pool.take()
        } else {
            None
        };
        (clear_warning, taken_pool)
    };
    if clear_warning {
        set_warning_sink(None);
    }
    if let Some(pool) = taken_pool {
        pool.shutdown();
    }
}

/// Register or clear a JS warning callback via an unref'd `ThreadsafeFunction` so installing a
/// warning listener never keeps the Node or Bun event loop alive and clears cleanly when the
/// owning environment tears down.
pub fn install_warning_callback(env: &mut Env, callback: Option<JsFunction>) -> Result<()> {
    let Some(cb) = callback else {
        {
            let mut inner = state()
                .lock()
                .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
            inner.warning_env = None;
        }
        set_warning_sink(None);
        return Ok(());
    };
    let env_key = ensure_env_registered(env)?;
    let mut tsfn: ThreadsafeFunction<(String, String), ErrorStrategy::Fatal> = cb
        .create_threadsafe_function(0, |ctx: ThreadSafeCallContext<(String, String)>| {
            let (cat, msg) = ctx.value;
            Ok(vec![
                ctx.env.create_string(&cat)?.into_unknown(),
                ctx.env.create_string(&msg)?.into_unknown(),
            ])
        })?;
    tsfn.unref(env)?;
    {
        let mut inner = state()
            .lock()
            .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
        inner.warning_env = Some(env_key);
    }
    set_warning_sink(Some(Arc::new(move |w: Warning| {
        let _ = tsfn.call(
            (w.category.to_string(), w.message),
            ThreadsafeFunctionCallMode::NonBlocking,
        );
    })));
    Ok(())
}
