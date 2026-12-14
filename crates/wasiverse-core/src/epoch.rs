#![forbid(unsafe_code)]
//! Fork-safe shared epoch ticker with weak RAII engine registration and manual test mode.

use crate::config::DEFAULT_EPOCH_TICK_MS;
use crate::platform::current_pid;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use wasmtime::Engine;

struct TrackedEngine {
    id: u64,
    engine: Weak<Engine>,
}

struct TickerInner {
    next_id: AtomicU64,
    tick_count: AtomicU64,
    tick_interval_ms: u64,
    manual: bool,
    thread_pid: AtomicU32,
    stop: AtomicBool,
    engines: Mutex<Vec<TrackedEngine>>,
}

/// RAII handle that unregisters an engine from its `EpochTicker` on drop.
pub struct TickerRegistration {
    inner: Arc<TickerInner>,
    id: u64,
    _strong_engine: Arc<Engine>,
}

impl TickerRegistration {
    pub fn engine(&self) -> &Arc<Engine> {
        &self._strong_engine
    }

    pub fn current_tick(&self) -> u64 {
        self.inner.tick_count.load(Ordering::Acquire)
    }
}

impl Drop for TickerRegistration {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.engines.lock() {
            guard.retain(|entry| entry.id != self.id && entry.engine.strong_count() > 0);
        }
    }
}

/// Shared epoch ticker advancing registered Wasmtime engines without retaining strong references.
#[derive(Clone)]
pub struct EpochTicker {
    inner: Arc<TickerInner>,
}

impl EpochTicker {
    /// Create a real background-thread ticker advancing every `interval` milliseconds.
    pub fn new(interval: Duration) -> Self {
        let ms = interval.as_millis().clamp(1, u128::from(u64::MAX)) as u64;
        Self {
            inner: Arc::new(TickerInner {
                next_id: AtomicU64::new(1),
                tick_count: AtomicU64::new(0),
                tick_interval_ms: ms,
                manual: false,
                thread_pid: AtomicU32::new(0),
                stop: AtomicBool::new(false),
                engines: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Create a deterministic manual ticker that never spawns a background thread.
    /// Tests call [`EpochTicker::tick`] directly to count ticks without wall-clock sleeps.
    pub fn manual() -> Self {
        Self {
            inner: Arc::new(TickerInner {
                next_id: AtomicU64::new(1),
                tick_count: AtomicU64::new(0),
                tick_interval_ms: DEFAULT_EPOCH_TICK_MS,
                manual: true,
                thread_pid: AtomicU32::new(0),
                stop: AtomicBool::new(false),
                engines: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Return the default shared ticker interval in milliseconds.
    pub fn interval_ms(&self) -> u64 {
        self.inner.tick_interval_ms
    }

    /// Return whether this ticker runs in manual mode.
    pub fn is_manual(&self) -> bool {
        self.inner.manual
    }

    /// Compute how many ticks correspond to `duration`, rounding up to at least 1 tick.
    pub fn ticks_for_duration(&self, duration: Duration) -> u64 {
        let ms = duration.as_millis();
        let step = u128::from(self.inner.tick_interval_ms.max(1));
        let ticks = ms.div_ceil(step).max(1);
        ticks.min(u128::from(u64::MAX / 4)) as u64
    }

    /// Register an `Arc<Engine>` weakly. Dropping the returned [`TickerRegistration`] removes it.
    pub fn register(&self, engine: Arc<Engine>) -> TickerRegistration {
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let weak = Arc::downgrade(&engine);
        {
            let mut guard = self.inner.engines.lock().unwrap();
            guard.retain(|entry| entry.engine.strong_count() > 0);
            guard.push(TrackedEngine { id, engine: weak });
        }
        if !self.inner.manual {
            self.ensure_thread_running();
        }
        TickerRegistration {
            inner: Arc::clone(&self.inner),
            id,
            _strong_engine: engine,
        }
    }

    /// Advance every live registered engine by one epoch tick and prune dropped entries.
    pub fn tick(&self) -> u64 {
        let engines: Vec<Arc<Engine>> = {
            let mut guard = self.inner.engines.lock().unwrap();
            let mut live = Vec::with_capacity(guard.len());
            guard.retain(|entry| {
                if let Some(eng) = entry.engine.upgrade() {
                    live.push(eng);
                    true
                } else {
                    false
                }
            });
            live
        };
        for eng in engines {
            eng.increment_epoch();
        }
        self.inner.tick_count.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Advance by `n` ticks deterministically.
    pub fn advance(&self, n: u64) -> u64 {
        let mut last = self.current_tick();
        for _ in 0..n {
            last = self.tick();
        }
        last
    }

    /// Current global tick count observed on this ticker.
    pub fn current_tick(&self) -> u64 {
        self.inner.tick_count.load(Ordering::Acquire)
    }

    /// Number of currently live weak registrations (for leak-freedom tests).
    pub fn registered_count(&self) -> usize {
        let mut guard = self.inner.engines.lock().unwrap();
        guard.retain(|entry| entry.engine.strong_count() > 0);
        guard.len()
    }

    pub(crate) fn ensure_thread_running(&self) {
        let pid = current_pid();
        let prev = self.inner.thread_pid.load(Ordering::Acquire);
        if prev == pid {
            return;
        }
        if self
            .inner
            .thread_pid
            .compare_exchange(prev, pid, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let weak_inner = Arc::downgrade(&self.inner);
        let interval = Duration::from_millis(self.inner.tick_interval_ms);
        let _ = std::thread::Builder::new()
            .name("wasiverse-epoch-ticker".to_string())
            .spawn(move || {
                while let Some(inner) = weak_inner.upgrade() {
                    if inner.stop.load(Ordering::Acquire) {
                        break;
                    }
                    std::thread::sleep(interval);
                    let ticker = EpochTicker { inner };
                    ticker.tick();
                }
            });
    }
}

impl Default for EpochTicker {
    fn default() -> Self {
        Self::new(Duration::from_millis(DEFAULT_EPOCH_TICK_MS))
    }
}
