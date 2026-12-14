#![forbid(unsafe_code)]
//! WASI-boundary determinism controls for randomness, clocks, directory ordering, and metadata.

use chacha20::ChaCha20;
use chacha20::cipher::{KeyIvInit, StreamCipher};
use serde::{Deserialize, Serialize};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Randomness source exposed through `random_get`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RandomMode {
    /// Draw OS entropy via host randomness.
    #[default]
    Host,
    /// Deterministic ChaCha20 keystream seeded from a 32-byte key.
    Seeded([u8; 32]),
    /// Yield `WasiHostRequest::RandomGet` to the step-machine driver.
    YieldToHost,
}

/// Clock source exposed through `clock_time_get` and `poll_oneoff`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockMode {
    /// Use the host OS realtime and monotonic clocks.
    #[default]
    Host,
    /// Deterministic virtual clocks advancing by fixed ticks and sleeps.
    Virtual {
        realtime_start_ns: u64,
        monotonic_start_ns: u64,
        tick_per_call_ns: u64,
        advance_on_poll_sleep: bool,
    },
    /// Yield `WasiHostRequest::ClockTimeGet` to the step-machine driver.
    YieldToHost,
}

/// Complete WASI-boundary determinism configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeterminismConfig {
    pub random: RandomMode,
    pub clocks: ClockMode,
    pub sort_readdir: bool,
    pub normalize_filestat: bool,
}

impl DeterminismConfig {
    /// Preset for fully deterministic replay runs with a 32-byte seed and fixed virtual clock.
    pub fn deterministic(seed: [u8; 32]) -> Self {
        Self {
            random: RandomMode::Seeded(seed),
            clocks: ClockMode::Virtual {
                realtime_start_ns: 1_767_225_600_000_000_000,
                monotonic_start_ns: 0,
                tick_per_call_ns: 1_000,
                advance_on_poll_sleep: true,
            },
            sort_readdir: true,
            normalize_filestat: true,
        }
    }
}

/// Runtime state implementing `DeterminismConfig` for a single guest store.
pub struct DeterminismState {
    config: DeterminismConfig,
    rng: Option<ChaCha20>,
    host_rng_fallback: ChaCha20,
    monotonic_origin: Instant,
    virtual_realtime_ns: u64,
    virtual_monotonic_ns: u64,
    tick_per_call_ns: u64,
    advance_on_poll_sleep: bool,
}

impl DeterminismState {
    pub fn new(config: DeterminismConfig) -> Self {
        let rng = match config.random {
            RandomMode::Seeded(seed) => Some(ChaCha20::new(&seed.into(), &[0u8; 12].into())),
            _ => None,
        };
        let (virtual_realtime_ns, virtual_monotonic_ns, tick_per_call_ns, advance_on_poll_sleep) =
            match config.clocks {
                ClockMode::Virtual {
                    realtime_start_ns,
                    monotonic_start_ns,
                    tick_per_call_ns,
                    advance_on_poll_sleep,
                } => (
                    realtime_start_ns,
                    monotonic_start_ns,
                    tick_per_call_ns,
                    advance_on_poll_sleep,
                ),
                _ => (0, 0, 0, false),
            };
        let host_seed = host_entropy_seed();
        let host_rng_fallback = ChaCha20::new(&host_seed.into(), &[0u8; 12].into());
        Self {
            config,
            rng,
            host_rng_fallback,
            monotonic_origin: Instant::now(),
            virtual_realtime_ns,
            virtual_monotonic_ns,
            tick_per_call_ns,
            advance_on_poll_sleep,
        }
    }

    pub fn config(&self) -> &DeterminismConfig {
        &self.config
    }

    pub fn sort_readdir(&self) -> bool {
        self.config.sort_readdir
    }

    pub fn normalize_filestat(&self) -> bool {
        self.config.normalize_filestat
    }

    /// Fill `buf` synchronously if `RandomMode` is `Host` or `Seeded`; return `false` if `YieldToHost`.
    pub fn try_fill_random(&mut self, buf: &mut [u8]) -> bool {
        match self.config.random {
            RandomMode::YieldToHost => false,
            RandomMode::Seeded(_) => {
                buf.fill(0);
                if let Some(ref mut cipher) = self.rng {
                    cipher.apply_keystream(buf);
                }
                true
            }
            RandomMode::Host => {
                if fill_os_random(buf) {
                    true
                } else {
                    buf.fill(0);
                    self.host_rng_fallback.apply_keystream(buf);
                    true
                }
            }
        }
    }

    /// Read realtime clock in nanoseconds if not `YieldToHost`.
    pub fn try_realtime_ns(&mut self) -> Option<u64> {
        match self.config.clocks {
            ClockMode::YieldToHost => None,
            ClockMode::Virtual { .. } => {
                let now = self.virtual_realtime_ns;
                self.virtual_realtime_ns = self
                    .virtual_realtime_ns
                    .saturating_add(self.tick_per_call_ns);
                Some(now)
            }
            ClockMode::Host => {
                let dur = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default();
                Some(dur.as_nanos().min(u128::from(u64::MAX)) as u64)
            }
        }
    }

    /// Read monotonic clock in nanoseconds if not `YieldToHost`.
    pub fn try_monotonic_ns(&mut self) -> Option<u64> {
        match self.config.clocks {
            ClockMode::YieldToHost => None,
            ClockMode::Virtual { .. } => {
                let now = self.virtual_monotonic_ns;
                self.virtual_monotonic_ns = self
                    .virtual_monotonic_ns
                    .saturating_add(self.tick_per_call_ns);
                Some(now)
            }
            ClockMode::Host => {
                let elapsed = self.monotonic_origin.elapsed();
                Some(elapsed.as_nanos().min(u128::from(u64::MAX)) as u64)
            }
        }
    }

    /// Peek virtual monotonic clock without ticking.
    pub fn peek_monotonic_ns(&self) -> Option<u64> {
        match self.config.clocks {
            ClockMode::YieldToHost => None,
            ClockMode::Virtual { .. } => Some(self.virtual_monotonic_ns),
            ClockMode::Host => {
                let elapsed = self.monotonic_origin.elapsed();
                Some(elapsed.as_nanos().min(u128::from(u64::MAX)) as u64)
            }
        }
    }

    /// Peek virtual realtime clock without ticking.
    pub fn peek_realtime_ns(&self) -> Option<u64> {
        match self.config.clocks {
            ClockMode::YieldToHost => None,
            ClockMode::Virtual { .. } => Some(self.virtual_realtime_ns),
            ClockMode::Host => {
                let dur = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default();
                Some(dur.as_nanos().min(u128::from(u64::MAX)) as u64)
            }
        }
    }

    /// Advance virtual clocks on a `poll_oneoff` sleep without yielding to the OS clock.
    /// Returns `true` if handled virtually (no host sleep needed).
    pub fn handle_virtual_sleep(&mut self, duration_ns: u64) -> bool {
        if matches!(self.config.clocks, ClockMode::Virtual { .. }) {
            if self.advance_on_poll_sleep {
                self.virtual_monotonic_ns = self.virtual_monotonic_ns.saturating_add(duration_ns);
                self.virtual_realtime_ns = self.virtual_realtime_ns.saturating_add(duration_ns);
            }
            true
        } else {
            false
        }
    }
}

fn fill_os_random(buf: &mut [u8]) -> bool {
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom")
            && f.read_exact(buf).is_ok()
        {
            return true;
        }
        false
    }
    #[cfg(not(unix))]
    {
        let _ = buf;
        false
    }
}

fn host_entropy_seed() -> [u8; 32] {
    let mut seed = [0u8; 32];
    if fill_os_random(&mut seed) {
        return seed;
    }
    // Pure-Rust fallback seed mixing RandomState hashers and clock nanoseconds.
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for chunk in seed.as_chunks_mut::<8>().0 {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(now);
        let val = h.finish().to_le_bytes();
        chunk.copy_from_slice(&val);
    }
    seed
}
