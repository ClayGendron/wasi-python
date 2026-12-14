#![forbid(unsafe_code)]
//! Universal Host Door (`wasiverse_host::call` and legacy `host::call` alias).
//!
//! Enforces configurable pre-copy request size caps (0 bytes copied on over-cap attacks),
//! re-entrancy refusal, `resp_len <= i32::MAX`, post-`host_alloc.call_async` memory bounds
//! re-validation, and faithful propagation of traps (including `OutOfFuel`) raised inside
//! `host_alloc`.

use crate::imports::{HOST_DOOR_FUNC, HOST_DOOR_MODULE, LEGACY_HOST_DOOR_MODULE};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use wasmtime::{Caller, Linker, Memory};

/// Return code when no host door handler is configured for the call.
pub const DOOR_NO_HOST: i32 = -1;
/// Return code when the door call is refused (over-cap, OOB, re-entrant, or host fault).
pub const DOOR_HOST_FAULT: i32 = -2;
/// Return code on success.
pub const DOOR_OK: i32 = 0;

/// Per-store state tracking host door availability, dynamic pre-copy cap, and re-entrancy depth.
#[derive(Debug, Clone)]
pub struct DoorState {
    pub enabled: bool,
    max_request_bytes: Arc<AtomicUsize>,
    pub yield_oversize: bool,
    pub in_door: bool,
}

impl DoorState {
    pub fn new(enabled: bool, max_request_bytes: Option<usize>) -> Self {
        Self::with_oversize(enabled, max_request_bytes, false)
    }

    pub fn with_oversize(
        enabled: bool,
        max_request_bytes: Option<usize>,
        yield_oversize: bool,
    ) -> Self {
        Self {
            enabled,
            max_request_bytes: Arc::new(AtomicUsize::new(max_request_bytes.unwrap_or(usize::MAX))),
            yield_oversize,
            in_door: false,
        }
    }

    pub fn max_request_bytes_cap(&self) -> Option<usize> {
        let v = self.max_request_bytes.load(Ordering::Acquire);
        if v == usize::MAX { None } else { Some(v) }
    }

    pub fn set_max_request_bytes(&self, cap: Option<usize>) {
        self.max_request_bytes
            .store(cap.unwrap_or(usize::MAX), Ordering::Release);
    }

    pub fn cap_handle(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.max_request_bytes)
    }
}

/// Trait implemented by `Store` data to connect the Host Door to the step machine.
pub trait DoorHostAccess: Send {
    fn door(&self) -> &DoorState;
    fn door_mut(&mut self) -> &mut DoorState;
    /// Record exact remaining store fuel immediately before suspending across a host call.
    fn record_fuel_remaining(&self, _remaining: u64) {}
    /// Yield a raw opaque door frame to the host and await `Some(response)` or `None` on fault.
    fn yield_door(&self, frame: Vec<u8>) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send>>;
    /// Yield an over-cap frame length without copying guest bytes so the host can emit `too_large`.
    fn yield_door_oversize(
        &self,
        _len: usize,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send>> {
        Box::pin(async { None })
    }
    /// Check whether cancellation or deadline fired while the host handled a door request.
    fn check_interrupted(&self) -> wasmtime::Result<()> {
        Ok(())
    }
}

/// Register both `wasiverse_host::call` and legacy `host::call` on `linker`.
pub fn register_host_door<T: DoorHostAccess + 'static>(
    linker: &mut Linker<T>,
) -> wasmtime::Result<()> {
    for module_name in [HOST_DOOR_MODULE, LEGACY_HOST_DOOR_MODULE] {
        linker.func_wrap_async(
            module_name,
            HOST_DOOR_FUNC,
            |mut caller: Caller<'_, T>,
             (req_ptr, req_len, out_ptr_ptr, out_len_ptr): (i32, i32, i32, i32)| {
                Box::new(async move {
                    handle_door_call(&mut caller, req_ptr, req_len, out_ptr_ptr, out_len_ptr).await
                })
            },
        )?;
    }
    Ok(())
}

async fn handle_door_call<T: DoorHostAccess>(
    caller: &mut Caller<'_, T>,
    req_ptr: i32,
    req_len: i32,
    out_ptr_ptr: i32,
    out_len_ptr: i32,
) -> wasmtime::Result<i32> {
    if !caller.data().door().enabled {
        return Ok(DOOR_NO_HOST);
    }
    if caller.data().door().in_door {
        return Ok(DOOR_HOST_FAULT);
    }

    caller.data_mut().door_mut().in_door = true;
    let res = handle_door_inner(caller, req_ptr, req_len, out_ptr_ptr, out_len_ptr).await;
    caller.data_mut().door_mut().in_door = false;
    res
}

async fn handle_door_inner<T: DoorHostAccess>(
    caller: &mut Caller<'_, T>,
    req_ptr: i32,
    req_len: i32,
    out_ptr_ptr: i32,
    out_len_ptr: i32,
) -> wasmtime::Result<i32> {
    let ptr = req_ptr as u32 as u64;
    let len = req_len as u32 as u64;
    let out_p_addr = out_ptr_ptr as u32 as u64;
    let out_l_addr = out_len_ptr as u32 as u64;

    let Some(mem) = caller.get_export("memory").and_then(|e| e.into_memory()) else {
        return Ok(DOOR_HOST_FAULT);
    };

    // Validate output pointer slots and request slice BEFORE copying any request bytes.
    let mem_len = mem.data_size(&*caller) as u64;
    if !slot_in_bounds(out_p_addr, 4, mem_len) || !slot_in_bounds(out_l_addr, 4, mem_len) {
        return Ok(DOOR_HOST_FAULT);
    }
    if !slot_in_bounds(ptr, len, mem_len) {
        return Ok(DOOR_HOST_FAULT);
    }

    let cap_opt = caller.data().door().max_request_bytes_cap();
    let resp = if let Some(cap) = cap_opt
        && len > cap as u64
    {
        if !caller.data().door().yield_oversize {
            return Ok(DOOR_HOST_FAULT);
        }
        if let Ok(rem) = caller.get_fuel() {
            caller.data().record_fuel_remaining(rem);
        }
        let fut = caller.data().yield_door_oversize(len as usize);
        let resp_opt = fut.await;
        caller.data().check_interrupted()?;
        let Some(resp) = resp_opt else {
            return Ok(DOOR_HOST_FAULT);
        };
        resp
    } else {
        let frame = mem.data(&*caller)[ptr as usize..(ptr + len) as usize].to_vec();
        if let Ok(rem) = caller.get_fuel() {
            caller.data().record_fuel_remaining(rem);
        }
        let fut = caller.data().yield_door(frame);
        let resp_opt = fut.await;
        caller.data().check_interrupted()?;
        let Some(resp) = resp_opt else {
            return Ok(DOOR_HOST_FAULT);
        };
        resp
    };

    if resp.len() > i32::MAX as usize {
        return Ok(DOOR_HOST_FAULT);
    }

    let guest_out_ptr: u32 = if resp.is_empty() {
        0
    } else {
        let Some(alloc_func) = caller.get_export("host_alloc").and_then(|e| e.into_func()) else {
            return Ok(DOOR_HOST_FAULT);
        };
        let Ok(typed_alloc) = alloc_func.typed::<i32, i32>(&*caller) else {
            return Ok(DOOR_HOST_FAULT);
        };
        // Propagate traps (including OutOfFuel and stack overflow) raised inside host_alloc.
        let raw_ptr = typed_alloc
            .call_async(&mut *caller, resp.len() as i32)
            .await?;
        if raw_ptr == 0 {
            return Ok(DOOR_HOST_FAULT);
        }
        raw_ptr as u32
    };

    // Re-fetch and re-validate ALL output pointers against post-host_alloc memory size because
    // host_alloc may have executed memory.grow.
    let mem: Memory = match caller.get_export("memory").and_then(|e| e.into_memory()) {
        Some(m) => m,
        None => return Ok(DOOR_HOST_FAULT),
    };
    let post_mem_len = mem.data_size(&*caller) as u64;
    if !slot_in_bounds(out_p_addr, 4, post_mem_len) || !slot_in_bounds(out_l_addr, 4, post_mem_len)
    {
        return Ok(DOOR_HOST_FAULT);
    }
    if !resp.is_empty()
        && !slot_in_bounds(u64::from(guest_out_ptr), resp.len() as u64, post_mem_len)
    {
        return Ok(DOOR_HOST_FAULT);
    }

    let data = mem.data_mut(&mut *caller);
    if !resp.is_empty() {
        let start = guest_out_ptr as usize;
        data[start..start + resp.len()].copy_from_slice(&resp);
    }
    data[out_p_addr as usize..out_p_addr as usize + 4]
        .copy_from_slice(&guest_out_ptr.to_le_bytes());
    data[out_l_addr as usize..out_l_addr as usize + 4]
        .copy_from_slice(&(resp.len() as u32).to_le_bytes());

    Ok(DOOR_OK)
}

#[inline]
fn slot_in_bounds(addr: u64, len: u64, mem_len: u64) -> bool {
    addr.checked_add(len).is_some_and(|end| end <= mem_len)
}
