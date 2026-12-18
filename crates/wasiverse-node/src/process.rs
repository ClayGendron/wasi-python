#![deny(unsafe_code)]
//! Single owner for Node-API process and environment state: the dedicated worker pool's lifecycle
//! and the environment cleanup hooks (`worker_threads` and a clean exit), and the first warning
//! about the compiled-module cache, kept for JavaScript to take.
//!
//! Lock order: `NODE_STATE` holds one `Mutex<NodeProcessInner>` covering registered environments
//! and the shared `WorkerPool`. This mutex is NEVER held while calling Node-API
//! (`env.add_env_cleanup_hook`) or `WorkerPool::shutdown`.

use crate::convert::coded_error;
use crate::worker::WorkerPool;
use napi::{Env, Result};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wasiverse::CancelHandle;

struct EnvEntry {
    alive: Arc<AtomicBool>,
    in_flight: usize,
    next_task_id: u64,
    cancels: HashMap<u64, CancelHandle>,
}

struct NodeProcessInner {
    pool: Option<Arc<WorkerPool>>,
    envs: HashMap<usize, EnvEntry>,
}

static NODE_STATE: OnceLock<Mutex<NodeProcessInner>> = OnceLock::new();
static NODE_CV: OnceLock<Condvar> = OnceLock::new();

fn state() -> &'static Mutex<NodeProcessInner> {
    NODE_STATE.get_or_init(|| {
        Mutex::new(NodeProcessInner {
            pool: None,
            envs: HashMap::new(),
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

    let taken_pool = {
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
        if inner.envs.is_empty() {
            inner.pool.take()
        } else {
            None
        }
    };
    if let Some(pool) = taken_pool {
        pool.shutdown();
    }
}

/// The first warning about the compiled-module cache in this process, kept until JavaScript
/// takes it. A cache folder that others may open is not used and each module is compiled again
/// in memory; this is how a Node program learns why, once.
struct CacheWarning {
    said: bool,
    pending: Option<String>,
}

static CACHE_WARNING: Mutex<CacheWarning> = Mutex::new(CacheWarning {
    said: false,
    pending: None,
});
static CACHE_WARNING_SINK: std::sync::Once = std::sync::Once::new();

/// Keep the engine's first cache warning for JavaScript to take; the first call installs it.
pub fn listen_for_cache_warnings() {
    CACHE_WARNING_SINK.call_once(|| {
        wasiverse_core::process::set_warning_sink(Some(Arc::new(
            |warning: wasiverse_core::process::Warning| {
                if warning.category != "cache" {
                    return;
                }
                if let Ok(mut kept) = CACHE_WARNING.lock()
                    && !kept.said
                {
                    kept.said = true;
                    kept.pending = Some(warning.message);
                }
            },
        )));
    });
}

/// The cache warning not yet taken, if any.
pub fn take_cache_warning() -> Option<String> {
    CACHE_WARNING.lock().ok()?.pending.take()
}
