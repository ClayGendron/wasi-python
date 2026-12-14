#![forbid(unsafe_code)]
//! Memory and table resource limiter tracking peak usage without overriding caught OOM exits.

use wasmtime::ResourceLimiter;

/// Per-store resource limiter enforcing linear memory and table element bounds.
#[derive(Debug, Clone)]
pub struct WasiverseLimiter {
    max_memory_bytes: Option<usize>,
    max_table_elements: usize,
    peak_memory_bytes: usize,
    memory_limit_hit: bool,
}

impl WasiverseLimiter {
    pub fn new(max_memory_bytes: Option<usize>, max_table_elements: usize) -> Self {
        Self {
            max_memory_bytes,
            max_table_elements,
            peak_memory_bytes: 0,
            memory_limit_hit: false,
        }
    }

    pub fn peak_memory_bytes(&self) -> usize {
        self.peak_memory_bytes
    }

    /// Whether any `memory.grow` request was denied during this store's execution.
    /// Callers must only treat this as `MemoryLimitExceeded` when the guest actually trapped or
    /// failed instantiation, never when the guest handled `memory.grow == -1` and exited normally.
    pub fn memory_limit_hit(&self) -> bool {
        self.memory_limit_hit
    }

    pub fn reset_turn_hit(&mut self) {
        self.memory_limit_hit = false;
    }

    pub fn record_initial_memory(&mut self, bytes: usize) {
        if bytes > self.peak_memory_bytes {
            self.peak_memory_bytes = bytes;
        }
    }
}

impl ResourceLimiter for WasiverseLimiter {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if let Some(max) = maximum
            && desired > max
        {
            self.memory_limit_hit = true;
            return Ok(false);
        }
        if let Some(limit) = self.max_memory_bytes
            && desired > limit
        {
            self.memory_limit_hit = true;
            return Ok(false);
        }
        let observed = current.max(desired);
        if observed > self.peak_memory_bytes {
            self.peak_memory_bytes = observed;
        }
        Ok(true)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if let Some(max) = maximum
            && desired > max
        {
            return Ok(false);
        }
        Ok(desired <= self.max_table_elements)
    }
}
