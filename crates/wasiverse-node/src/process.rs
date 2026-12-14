#![deny(unsafe_code)]
//! Single owner for Node-API process and environment state: dedicated worker pool lifecycle,
//! environment cleanup hooks (`worker_threads` and clean exit), and lock-free warning forwarding.
//!
//! Lock order: `NODE_STATE` holds one `Mutex<NodeProcessInner>` covering registered environments,
//! the shared `WorkerPool`, and the active warning-callback environment owner. This mutex is NEVER
//! held while calling Node-API (`env.add_env_cleanup_hook`), `WorkerPool::shutdown`, or
//! `wasiverse_core::process::set_warning_sink`.

use crate::worker::WorkerPool;
use napi::threadsafe_function::{
    ErrorStrategy, ThreadSafeCallContext, ThreadsafeFunction, ThreadsafeFunctionCallMode,
};
use napi::{Env, JsFunction, Result};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use wasiverse_core::process::{Warning, set_warning_sink};

struct NodeProcessInner {
    pool: Option<Arc<WorkerPool>>,
    registered_envs: HashSet<usize>,
    warning_env: Option<usize>,
}

static NODE_STATE: OnceLock<Mutex<NodeProcessInner>> = OnceLock::new();

fn state() -> &'static Mutex<NodeProcessInner> {
    NODE_STATE.get_or_init(|| {
        Mutex::new(NodeProcessInner {
            pool: None,
            registered_envs: HashSet::new(),
            warning_env: None,
        })
    })
}

fn ensure_env_registered(env: &mut Env) -> Result<usize> {
    let env_key = env.raw() as usize;
    let already_registered = {
        let inner = state()
            .lock()
            .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
        inner.registered_envs.contains(&env_key)
    };
    if !already_registered {
        env.add_env_cleanup_hook(env_key, |key| {
            on_env_cleanup(key);
        })?;
        let mut inner = state()
            .lock()
            .map_err(|_| napi::Error::from_reason("node process state lock poisoned"))?;
        inner.registered_envs.insert(env_key);
    }
    Ok(env_key)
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
    inner.registered_envs.insert(env_key);
    if let Some(ref existing) = inner.pool {
        return Ok(Arc::clone(existing));
    }
    let created = Arc::new(WorkerPool::new_default());
    inner.pool = Some(Arc::clone(&created));
    Ok(created)
}

fn on_env_cleanup(env_key: usize) {
    let (clear_warning, taken_pool) = {
        let Ok(mut inner) = state().lock() else {
            return;
        };
        inner.registered_envs.remove(&env_key);
        let mut clear_warning = inner.warning_env == Some(env_key);
        if clear_warning {
            inner.warning_env = None;
        }
        let taken_pool = if inner.registered_envs.is_empty() {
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
