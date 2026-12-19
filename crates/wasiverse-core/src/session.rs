#![forbid(unsafe_code)]
//! Persistent reactor `SessionMachine` with an explicit lifecycle table, zero idle fiber stacks,
//! per-turn fuel/output/stdin isolation, `0..=511` `quit` exit decoding, and guarded `checkpoint()`.
//!
//! # The contract a program keeps to have sessions
//!
//! Nothing in a session's opening, turns or close names a language: any reactor module that keeps
//! this contract is driven the same way.
//!
//! - It exports `memory`, `host_alloc(len) -> ptr` and `turn(ptr, len) -> status`. A session
//!   refuses to open without `turn`; a turn fails without `host_alloc`.
//! - `_initialize`, if exported, runs once at the opening.
//! - Each turn's code is copied into a buffer from `host_alloc`, which `turn` owns and frees. A
//!   null pointer with a length above zero means the host had no memory for the bytes: the guest
//!   reports it as its own out-of-memory error.
//! - The turn's standard input is descriptor 0 for that turn alone, read from its start. A guest
//!   whose own reader buffers across turns may export `turn_input(ptr, len) -> i32`, which takes
//!   the same bytes the way `turn` takes its code, just before `turn`.
//! - `turn` returns the turn's exit status, `0..=255`, and the session stays open; or 256 plus
//!   the status (`QUIT_STATUSES`), and the session ends as `quit` and runs `shutdown`. Any other
//!   value is read by its low byte, so a guest's refusal, `-1`, reads as 255. A trap, a limit, or
//!   a `proc_exit` ends the session at once, without `shutdown`.
//! - The first turn enters the working directory the call names. A guest that cannot enter it
//!   quits with status 125 and one line on standard error, and the session ends with that line.
//! - `shutdown() -> i32` (or `shutdown()`), if exported, runs once at a clean close or a quit,
//!   bounded by the session's shutdown timeout.
//! - `checkpoint(i32) -> i32`, and `prepare(ptr, len) -> i32` in [`prepare_snapshot`], make
//!   starting images. The `SnapshotOrigin` they record names the program, its module, and its
//!   library, and a start from the image is refused for any other. Only a program whose catalog
//!   entry says it has snapshots calls them.

use crate::config::{OutputConfig, SessionConfig};
use crate::door::DoorState;
use crate::epoch::{EpochTicker, TickerRegistration};
use crate::error::{CoreError, Termination};
use crate::expiry::Expiry;
use crate::grants::ActiveGrantGuard;
use crate::limiter::WasiverseLimiter;
use crate::process::process;
use crate::snapshot::{Snapshot, SnapshotProvenance};
use crate::step::{
    AwaitStepReply, CancelHandle, HostReply, HostRequest, RunOutput, SETUP_FUEL_BUDGET,
    SharedStepSlot, StepPhase, StoreState, arm_guest_fuel, arm_store_epoch, classify_error,
    finish_open_handles, flush_dirty_host_handles, is_pool_exhausted_error, restore_memory_image,
};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};
use wasiverse_wasi_p1::{FileRecord, WasiConfig, WasiState};
use wasmtime::{Engine, Instance, InstancePre, Store};

/// The statuses of a turn that ends its session as `quit`: 256 plus the exit status, `0..=255`.
pub const QUIT_STATUSES: std::ops::RangeInclusive<i32> = 256..=511;

/// Explicit session lifecycle phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Open,
    InTurn,
    Stopping,
    Ended,
}

/// Configuration for a single session turn.
#[derive(Debug, Clone)]
pub struct TurnConfig {
    pub code: Vec<u8>,
    pub stdin: Vec<u8>,
    pub max_fuel: Option<u64>,
    pub fuel_slice: u64,
    pub deadline: Option<Duration>,
    pub output: OutputConfig,
    /// When true, `max_fuel == None` explicitly disables the fuel limit for this turn instead of
    /// inheriting the session's `default_fuel_limit`.
    pub override_fuel: bool,
    /// When true, `deadline == None` explicitly disables the per-turn deadline (still bounded by
    /// session `lifetime`) instead of inheriting `default_deadline`.
    pub override_deadline: bool,
    /// When true, `output.limit_bytes == None` explicitly disables output truncation for this turn
    /// instead of inheriting `default_output.limit_bytes`.
    pub override_output: bool,
}

impl Default for TurnConfig {
    fn default() -> Self {
        Self {
            code: Vec::new(),
            stdin: Vec::new(),
            max_fuel: None,
            fuel_slice: crate::config::DEFAULT_FUEL_SLICE,
            deadline: None,
            output: OutputConfig::default(),
            override_fuel: false,
            override_deadline: false,
            override_output: false,
        }
    }
}

/// Output of one completed session turn.
#[derive(Debug, Clone)]
pub struct TurnOutput {
    pub termination: Termination,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub stdout_dropped_bytes: u64,
    pub stderr_dropped_bytes: u64,
    pub fuel_used: Option<u64>,
    pub peak_memory_bytes: usize,
    pub file_record: FileRecord,
    /// True if the turn called `quit`/`exit` (`turn()` returned `256..=511`), ending the session.
    pub ended_session: bool,
    /// True if the program could not enter its working directory at its first turn: no code
    /// ran, and the session ended with the program's one line as its reason.
    pub cwd_not_entered: bool,
}

/// Outcome of running a session's guest `shutdown` export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShutdownOutcome {
    Clean,
    Trapped(String),
    Skipped,
}

struct LiveInstance {
    store: Store<StoreState>,
    instance: Instance,
}

/// Persistent reactor session keeping one interpreter alive across turns while returning
/// `(Store, Instance)` between turns so an idle session holds **zero** fiber stacks.
pub struct SessionMachine {
    phase: SessionPhase,
    ended_reason: Option<String>,
    shutdown_outcome: Option<ShutdownOutcome>,
    engine: Arc<Engine>,
    ticker_reg: Arc<TickerRegistration>,
    slot: SharedStepSlot,
    cancel: CancelHandle,
    door_max_request_bytes: Arc<AtomicUsize>,
    live: Option<LiveInstance>,
    memory_limit: Option<usize>,
    default_fuel_limit: Option<u64>,
    fuel_slice: u64,
    default_deadline: Option<Duration>,
    default_output: OutputConfig,
    idle_timeout: Option<Duration>,
    lifetime: Option<Duration>,
    shutdown_timeout: Duration,
    opened_at: Instant,
    last_activity: Instant,
    counted_open: bool,
    close_requested: bool,
    /// The session has an entry in its timer's queue, or the timer holds it to look at.
    queued: bool,
    grant_guard: Option<ActiveGrantGuard>,
    /// The directory the session names, until its first turn finishes: that turn's setup enters
    /// it, and a failure there ends the session with the guest's line.
    entering_cwd: Option<String>,
}

impl SessionMachine {
    /// Instantiate a reactor module and open a persistent session.
    #[allow(clippy::too_many_arguments)]
    pub fn open<F>(
        engine: Arc<Engine>,
        pre: InstancePre<StoreState>,
        ticker: EpochTicker,
        ticker_reg: Arc<TickerRegistration>,
        max_table_elements: usize,
        is_start_free: bool,
        mut config: SessionConfig,
        mut host_handler: F,
    ) -> Result<Self, CoreError>
    where
        F: FnMut(u64, HostRequest) -> HostReply,
    {
        crate::cwd::apply_cwd(config.cwd.as_deref(), &mut config.env, &config.mounts)?;
        let entering_cwd = config.cwd.clone();
        let cancel = CancelHandle::new(Arc::clone(&engine));
        let slot: SharedStepSlot = Arc::default();
        let max_staged = config.max_memory_bytes.unwrap_or(4 * 1024 * 1024 * 1024);

        let wasi_cfg = WasiConfig {
            args: config.args,
            env: config.env,
            stdin: Vec::new(),
            stdout_limit: config.default_output.limit_bytes,
            stderr_limit: config.default_output.limit_bytes,
            output_keep: config.default_output.keep,
            stream_output: config.default_output.stream_to_host,
            max_open_files: config.max_open_files,
            max_file_calls: config.max_file_calls,
            max_staged_bytes: max_staged,
            determinism: config.determinism,
            mounts: config.mounts,
        };
        let wasi = WasiState::new(wasi_cfg).map_err(CoreError::WasiSetup)?;
        let door = DoorState::with_oversize(
            config.host_door_enabled,
            config.max_host_call_bytes,
            config.yield_oversize_door,
        );
        let door_max_request_bytes = door.cap_handle();
        let limiter = WasiverseLimiter::new(config.max_memory_bytes, max_table_elements);
        let state = StoreState::new(
            wasi,
            door,
            limiter,
            Arc::clone(&slot),
            cancel.flag(),
            ticker.clone(),
        );
        let mut store = Store::new(&engine, state);
        store.limiter(|s| &mut s.limiter);
        arm_store_epoch(&mut store, config.default_deadline);

        let memory_limit = config.max_memory_bytes;
        let snapshot_image = config.snapshot_image;
        let init_fuel_limit = config.default_fuel_limit;
        let init_fuel_slice = config.fuel_slice;
        let slot_for_poll = Arc::clone(&slot);

        let live = poll_sync_future(
            &slot_for_poll,
            Box::pin(async move {
                if is_start_free {
                    store.set_fuel(SETUP_FUEL_BUDGET).map_err(|e| {
                        CoreError::Wasmtime(format!("set_fuel(setup) failed: {e:#}"))
                    })?;
                } else {
                    let _ = arm_guest_fuel(&mut store, init_fuel_limit, init_fuel_slice)?;
                }
                let instance = pre.instantiate_async(&mut store).await.map_err(|e| {
                    if is_pool_exhausted_error(&e) {
                        CoreError::PoolExhausted
                    } else {
                        CoreError::Wasmtime(format!("session instantiate failed: {e:#}"))
                    }
                })?;
                if let Some(mem) = instance.get_memory(&mut store, "memory") {
                    let sz = mem.data_size(&store);
                    store.data_mut().limiter.record_initial_memory(sz);
                }
                if let Some(ref img) = snapshot_image {
                    restore_memory_image(&mut store, &instance, img, memory_limit)?;
                    process()
                        .stats
                        .snapshot_starts
                        .fetch_add(1, Ordering::Relaxed);
                }
                if is_start_free {
                    let _ = arm_guest_fuel(&mut store, init_fuel_limit, init_fuel_slice)?;
                }
                if let Ok(init) = instance.get_typed_func::<(), ()>(&mut store, "_initialize") {
                    init.call_async(&mut store, ()).await.map_err(|e| {
                        CoreError::Wasmtime(format!("session _initialize failed: {e:#}"))
                    })?;
                }
                // Verify required `turn` export exists before opening.
                let _ = instance
                    .get_typed_func::<(i32, i32), i32>(&mut store, "turn")
                    .map_err(|_| CoreError::MissingExport("turn".to_string()))?;
                Ok(LiveInstance { store, instance })
            }),
            &mut host_handler,
        )?;

        process()
            .stats
            .sessions_open
            .fetch_add(1, Ordering::Relaxed);
        let now = Instant::now();
        Ok(Self {
            phase: SessionPhase::Open,
            ended_reason: None,
            shutdown_outcome: None,
            engine,
            ticker_reg,
            slot,
            cancel,
            door_max_request_bytes,
            live: Some(live),
            memory_limit,
            default_fuel_limit: config.default_fuel_limit,
            fuel_slice: config.fuel_slice,
            default_deadline: config.default_deadline,
            default_output: config.default_output,
            idle_timeout: config.idle_timeout,
            lifetime: config.lifetime,
            shutdown_timeout: config.shutdown_timeout,
            opened_at: now,
            last_activity: now,
            counted_open: true,
            entering_cwd,
            close_requested: false,
            queued: false,
            grant_guard: None,
        })
    }

    pub fn phase(&self) -> SessionPhase {
        self.phase
    }

    pub fn is_open(&self) -> bool {
        self.phase == SessionPhase::Open
    }

    pub fn ended(&self) -> Option<&str> {
        self.ended_reason.as_deref()
    }

    pub fn shutdown_outcome(&self) -> Option<&ShutdownOutcome> {
        self.shutdown_outcome.as_ref()
    }

    pub fn cancel_handle(&self) -> CancelHandle {
        self.cancel.clone()
    }

    /// When the session's lifetime runs out, or `None` with no lifetime. A turn's deadline is cut
    /// to this, so whoever waits on the host's side for a turn can stop at the same moment.
    pub fn lifetime_ends_at(&self) -> Option<Instant> {
        self.lifetime
            .and_then(|life| self.opened_at.checked_add(life))
    }

    /// When the session is due to end by its lifetime or its idle time, whichever is first, or
    /// `None` once it has ended or when it has neither. A turn's end and a snapshot move the
    /// idle time later.
    pub fn due_at(&self) -> Option<Instant> {
        if self.phase == SessionPhase::Ended {
            return None;
        }
        let idle_ends = self
            .idle_timeout
            .and_then(|idle| self.last_activity.checked_add(idle));
        match (self.lifetime_ends_at(), idle_ends) {
            (Some(life), Some(idle)) => Some(life.min(idle)),
            (life, idle) => life.or(idle),
        }
    }

    /// End the session at `now` if its lifetime or its idle time has run out by then, the
    /// lifetime first, with its program's shutdown skipped, and hand back what it held so the
    /// caller frees it once it has let the session's lock go. A session in a turn is never
    /// ended here, a turn waiting on the host included: its lifetime ends the turn instead.
    pub fn expire_if_due(&mut self, now: Instant) -> Expired {
        self.queued = false;
        if self.phase != SessionPhase::Open {
            return Expired::Off;
        }
        let Some(due) = self.due_at() else {
            return Expired::Off;
        };
        if now < due {
            self.queued = true;
            return Expired::NotYet(due);
        }
        let lifetime_over = self.lifetime_ends_at().is_some_and(|end| now >= end);
        let reason = if lifetime_over { "lifetime" } else { "idle" };
        Expired::Ended(self.mark_ended(reason, ShutdownOutcome::Skipped))
    }

    /// Check idle and lifetime bounds before starting a turn or checkpoint.
    pub fn check_bounds(&mut self) -> Result<(), CoreError> {
        if let Some(ref reason) = self.ended_reason {
            return Err(CoreError::SessionEnded {
                reason: reason.clone(),
            });
        }
        let now = Instant::now();
        if let Some(life) = self.lifetime
            && now.duration_since(self.opened_at) >= life
        {
            self.mark_ended_and_drop("lifetime", ShutdownOutcome::Skipped);
            return Err(CoreError::SessionEnded {
                reason: "lifetime".to_string(),
            });
        }
        if let Some(idle) = self.idle_timeout
            && now.duration_since(self.last_activity) >= idle
        {
            self.mark_ended_and_drop("idle", ShutdownOutcome::Skipped);
            return Err(CoreError::SessionEnded {
                reason: "idle".to_string(),
            });
        }
        Ok(())
    }

    /// Execute one turn synchronously by driving `TurnStepMachine` and re-attaching
    /// `(Store, Instance)` before returning so the idle session holds zero fiber stacks.
    pub fn run_turn<F>(
        &mut self,
        turn: TurnConfig,
        mut host_handler: F,
    ) -> Result<TurnOutput, CoreError>
    where
        F: FnMut(u64, HostRequest) -> HostReply,
    {
        let mut step_machine = self.start_turn_step(turn)?;
        let mut reply: Option<HostReply> = None;
        let finished = loop {
            match step_machine.step(reply.take()) {
                Ok(TurnStep::NeedsHost { seq, request, .. }) => {
                    reply = Some(host_handler(seq, request));
                }
                Ok(TurnStep::Yielded) => {}
                Ok(TurnStep::Done(fin)) => break fin,
                Err(e) => {
                    drop(step_machine);
                    self.abort_in_flight_turn("error");
                    return Err(e);
                }
            }
        };
        Ok(self.finish_turn_step_with_handler(finished, &mut host_handler))
    }

    /// Capture a checkpoint `Snapshot` of this live session's memory.
    ///
    /// Refuses if any guest file or directory descriptor remains open (`SnapshotFailed { reason: "open file" }`),
    /// keeps the session open if the module lacks a `checkpoint` export, re-arms a fresh epoch
    /// deadline for the checkpoint call, and guarantees `checkpoint(0)` runs even if capture fails.
    pub fn checkpoint(&mut self, provenance: SnapshotProvenance) -> Result<Snapshot, CoreError> {
        process().check_not_forked()?;
        self.check_bounds()?;
        if self.phase != SessionPhase::Open {
            return Err(CoreError::SessionEnded {
                reason: "session is not open".to_string(),
            });
        }
        let live = self.live.as_mut().ok_or_else(|| CoreError::SessionEnded {
            reason: "closed".to_string(),
        })?;

        let open_fds = live.store.data().wasi.open_guest_fds();
        if open_fds > 0 {
            let noun = if open_fds == 1 { "file" } else { "files" };
            return Err(CoreError::SnapshotFailed {
                reason: "open file".to_string(),
                message: format!(
                    "cannot snapshot the session: left {open_fds} {noun} open; close them first"
                ),
                output: None,
            });
        }

        // Verify the `checkpoint` export exists BEFORE taking `self.live` so a missing export
        // leaves the session open and usable.
        let _ = live
            .instance
            .get_typed_func::<i32, i32>(&mut live.store, "checkpoint")
            .map_err(|_| CoreError::MissingExport("checkpoint".to_string()))?;

        // Re-arm a fresh epoch deadline and clear any stale between-turn cancel before calling into
        // guest `checkpoint(1)` / `checkpoint(0)` so checkpoints work after arbitrarily long idle gaps.
        self.cancel.clear();
        let checkpoint_deadline = self.default_deadline;
        let checkpoint_fuel = self.default_fuel_limit;
        let checkpoint_slice = self.fuel_slice;

        let slot = Arc::clone(&self.slot);
        let mut live_owned = self.live.take().unwrap();
        arm_store_epoch(&mut live_owned.store, checkpoint_deadline);
        let mut noop_host = |seq: u64, req: HostRequest| default_noop_reply(seq, req);

        let poll_res = poll_sync_future(
            &slot,
            Box::pin(async move {
                let _ = arm_guest_fuel(&mut live_owned.store, checkpoint_fuel, checkpoint_slice)?;
                let checkpoint_fn = live_owned
                    .instance
                    .get_typed_func::<i32, i32>(&mut live_owned.store, "checkpoint")
                    .map_err(|_| CoreError::MissingExport("checkpoint".to_string()))?;

                let rc = match checkpoint_fn.call_async(&mut live_owned.store, 1).await {
                    Ok(code) => code,
                    Err(e) => {
                        return Err(CoreError::SnapshotFailed {
                            reason: "stopped".to_string(),
                            message: format!(
                                "cannot snapshot the session: the program was stopped as it got ready: {e:#}"
                            ),
                            output: None,
                        });
                    }
                };
                if rc != 0 {
                    // Restore checkpoint mode before returning error so the session stays usable.
                    let _ = checkpoint_fn.call_async(&mut live_owned.store, 0).await;
                    return Ok((
                        live_owned,
                        Err(CoreError::SnapshotFailed {
                            reason: "exit".to_string(),
                            message: format!(
                                "cannot snapshot the session: the program could not get ready (status {rc})"
                            ),
                            output: None,
                        }),
                    ));
                }

                // Capture linear memory and ALWAYS call checkpoint(0) afterwards (matching RAII restore).
                let captured = live_owned
                    .instance
                    .get_memory(&mut live_owned.store, "memory")
                    .ok_or_else(|| CoreError::MissingExport("memory".to_string()))
                    .map(|mem| mem.data(&live_owned.store).to_vec());

                // Refresh fuel/epoch briefly if needed so checkpoint(0) always completes cleanup.
                let restore_rc = checkpoint_fn.call_async(&mut live_owned.store, 0).await;
                if let Err(e) = restore_rc {
                    return Err(CoreError::SnapshotFailed {
                        reason: "stopped".to_string(),
                        message: format!(
                            "cannot snapshot the session: the program was stopped as it resumed: {e:#}"
                        ),
                        output: None,
                    });
                }

                Ok((live_owned, captured))
            }),
            &mut noop_host,
        );
        let (live_back, capture_res) = match poll_res {
            Ok(pair) => pair,
            Err(e) => {
                self.mark_ended_and_drop("snapshot error", ShutdownOutcome::Skipped);
                return Err(e);
            }
        };

        self.live = Some(live_back);
        self.last_activity = Instant::now();
        let image = capture_res?;
        let origin = provenance.checkpoint_origin(&image);
        Snapshot::from_raw(image, origin)
    }

    /// Dynamically update the host door's pre-copy request size ceiling without taking any lock.
    pub fn set_max_host_request_bytes(&self, cap: Option<usize>) {
        self.door_max_request_bytes
            .store(cap.unwrap_or(usize::MAX), Ordering::Release);
    }

    /// Close the session cleanly, invoking the guest `shutdown` export within `shutdown_timeout`.
    pub fn close(&mut self) {
        let mut noop = |seq: u64, req: HostRequest| default_noop_reply(seq, req);
        self.close_with_handler(&mut noop);
    }

    /// Close the session cleanly while forwarding any shutdown host requests to `host_handler`.
    pub fn close_with_handler<F>(&mut self, host_handler: &mut F)
    where
        F: FnMut(u64, HostRequest) -> HostReply,
    {
        if self.phase == SessionPhase::Ended {
            return;
        }
        if process().check_not_forked().is_err() {
            self.mark_ended_and_drop("forked", ShutdownOutcome::Skipped);
            return;
        }
        if self.phase == SessionPhase::InTurn {
            self.close_requested = true;
            self.cancel.cancel();
            return;
        }
        let outcome = self.run_shutdown_internal(host_handler);
        self.mark_ended_and_drop("closed", outcome);
    }

    fn run_shutdown_internal<F>(&mut self, host_handler: &mut F) -> ShutdownOutcome
    where
        F: FnMut(u64, HostRequest) -> HostReply,
    {
        self.phase = SessionPhase::Stopping;
        let Some(mut live) = self.live.take() else {
            return ShutdownOutcome::Skipped;
        };
        if self.shutdown_timeout.is_zero() {
            live.store.data_mut().wasi.close_all_inline_handles(false);
            return ShutdownOutcome::Skipped;
        }
        self.cancel.clear();
        let shutdown_fuel = self.default_fuel_limit;
        let shutdown_slice = self.fuel_slice;
        arm_store_epoch(&mut live.store, Some(self.shutdown_timeout));
        let slot = Arc::clone(&self.slot);
        let res = poll_sync_future(
            &slot,
            Box::pin(async move {
                if shutdown_fuel == Some(0) {
                    finish_open_handles(&mut live.store, false).await;
                    return Ok(ShutdownOutcome::Trapped("out of fuel".to_string()));
                }
                let _ = arm_guest_fuel(&mut live.store, shutdown_fuel, shutdown_slice)?;
                let outcome = if let Ok(f) = live
                    .instance
                    .get_typed_func::<(), i32>(&mut live.store, "shutdown")
                {
                    match f.call_async(&mut live.store, ()).await {
                        Ok(_) => ShutdownOutcome::Clean,
                        Err(e) => ShutdownOutcome::Trapped(format!("{e:#}")),
                    }
                } else if let Ok(f) = live
                    .instance
                    .get_typed_func::<(), ()>(&mut live.store, "shutdown")
                {
                    match f.call_async(&mut live.store, ()).await {
                        Ok(()) => ShutdownOutcome::Clean,
                        Err(e) => ShutdownOutcome::Trapped(format!("{e:#}")),
                    }
                } else {
                    ShutdownOutcome::Skipped
                };
                finish_open_handles(&mut live.store, matches!(outcome, ShutdownOutcome::Clean))
                    .await;
                Ok(outcome)
            }),
            host_handler,
        );
        match res {
            Ok(outcome) => outcome,
            Err(e) => ShutdownOutcome::Trapped(e.to_string()),
        }
    }

    fn mark_ended_and_drop(&mut self, reason: &str, outcome: ShutdownOutcome) {
        drop(self.mark_ended(reason, outcome));
    }

    /// End the session and hand back the memory and the grants it held, to drop.
    fn mark_ended(&mut self, reason: &str, outcome: ShutdownOutcome) -> Released {
        let mut live = self.live.take();
        if let Some(live) = live.as_mut() {
            live.store.data_mut().wasi.close_all_inline_handles(false);
        }
        let grant_guard = self.grant_guard.take();
        self.ended_reason = Some(reason.to_string());
        self.shutdown_outcome = Some(outcome);
        self.phase = SessionPhase::Ended;
        if self.counted_open {
            self.counted_open = false;
            process()
                .stats
                .sessions_open
                .fetch_sub(1, Ordering::Relaxed);
        }
        let _ = &self.engine;
        let _ = self.memory_limit;
        Released {
            _live: live,
            _grant_guard: grant_guard,
        }
    }

    /// Attach a validated `ActiveGrantGuard` so writable host grants stay registered until this
    /// session ends or is dropped.
    pub fn with_grant_guard(mut self, guard: ActiveGrantGuard) -> Self {
        self.grant_guard = Some(guard);
        self
    }

    /// Start a suspendable, steppable session turn (`TurnStepMachine`) for async host drivers
    /// (Python `Session.run_async`, Node/Bun `Session.runAsync`). When the turn finishes, pass the
    /// returned `TurnStepFinished` back to [`SessionMachine::finish_turn_step`] so `(Store, Instance)`
    /// returns to the session and idle sessions hold zero fiber stacks.
    pub fn start_turn_step(&mut self, turn: TurnConfig) -> Result<TurnStepMachine, CoreError> {
        process().check_not_forked()?;
        self.check_bounds()?;
        if self.phase != SessionPhase::Open {
            return Err(CoreError::SessionEnded {
                reason: self
                    .ended_reason
                    .clone()
                    .unwrap_or_else(|| "busy".to_string()),
            });
        }
        if turn.code.len() > i32::MAX as usize || turn.stdin.len() > i32::MAX as usize {
            return Err(CoreError::ProtocolViolation(
                "turn code or stdin exceeds i32::MAX bytes".to_string(),
            ));
        }
        // Clear any cancel signal that arrived while the session was idle between turns so
        // between-turn cancellation is never sticky.
        self.cancel.clear();
        self.phase = SessionPhase::InTurn;
        let mut live = self.live.take().ok_or_else(|| CoreError::SessionEnded {
            reason: "closed".to_string(),
        })?;

        let max_fuel = if turn.override_fuel {
            turn.max_fuel
        } else {
            turn.max_fuel.or(self.default_fuel_limit)
        };
        let fuel_slice = if turn.fuel_slice > 0 {
            turn.fuel_slice
        } else {
            self.fuel_slice
        };
        let mut deadline = if turn.override_deadline {
            turn.deadline
        } else {
            turn.deadline.or(self.default_deadline)
        };
        if let Some(life) = self.lifetime {
            let rem = life.saturating_sub(self.opened_at.elapsed());
            deadline = Some(match deadline {
                Some(d) => d.min(rem),
                None => rem,
            });
        }
        let output_limit = if turn.override_output {
            turn.output.limit_bytes
        } else {
            turn.output.limit_bytes.or(self.default_output.limit_bytes)
        };

        live.store.data_mut().wasi.reset_turn_io(
            turn.stdin.clone(),
            output_limit,
            output_limit,
            turn.output.keep,
            turn.output.stream_to_host,
        );
        live.store.data_mut().limiter.reset_turn_hit();
        arm_store_epoch(&mut live.store, deadline);

        let slot = Arc::clone(&self.slot);
        let cancel = self.cancel.clone();
        let ticker_reg = Arc::clone(&self.ticker_reg);
        let code = turn.code;
        let stdin_bytes = turn.stdin;

        let fut = Box::pin(async move {
            if max_fuel == Some(0) {
                let out = TurnOutput {
                    termination: Termination::OutOfFuel,
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                    stdout_truncated: false,
                    stderr_truncated: false,
                    stdout_dropped_bytes: 0,
                    stderr_dropped_bytes: 0,
                    fuel_used: Some(0),
                    peak_memory_bytes: live.store.data().limiter.peak_memory_bytes(),
                    file_record: live.store.data_mut().wasi.take_file_record(),
                    ended_session: true,
                    cwd_not_entered: false,
                };
                return Ok(TurnStepFinished {
                    live,
                    output: out,
                    fatal_reason: Some("out of fuel".to_string()),
                });
            }

            // Arm the turn's real fuel limit and yield interval BEFORE calling ANY guest export
            // (`host_alloc`, `turn_input`, or `turn`) so guest helpers cannot bypass `max_fuel`.
            let budget = arm_guest_fuel(&mut live.store, max_fuel, fuel_slice)?;

            let host_alloc = live
                .instance
                .get_typed_func::<i32, i32>(&mut live.store, "host_alloc")
                .map_err(|_| CoreError::MissingExport("host_alloc".to_string()))?;
            let turn_fn = live
                .instance
                .get_typed_func::<(i32, i32), i32>(&mut live.store, "turn")
                .map_err(|_| CoreError::MissingExport("turn".to_string()))?;
            let turn_input_fn = live
                .instance
                .get_typed_func::<(i32, i32), i32>(&mut live.store, "turn_input")
                .ok();

            let raw_res: Result<i32, TurnGuestError> = async {
                if let Some(turn_input) = turn_input_fn {
                    let in_ptr = alloc_guest_input_raw(
                        &mut live.store,
                        &live.instance,
                        &host_alloc,
                        &stdin_bytes,
                    )
                    .await?;
                    turn_input
                        .call_async(&mut live.store, (in_ptr, stdin_bytes.len() as i32))
                        .await
                        .map_err(TurnGuestError::Wasm)?;
                }
                let code_ptr =
                    alloc_guest_input_raw(&mut live.store, &live.instance, &host_alloc, &code)
                        .await?;
                turn_fn
                    .call_async(&mut live.store, (code_ptr, code.len() as i32))
                    .await
                    .map_err(TurnGuestError::Wasm)
            }
            .await;

            let rem = live.store.get_fuel().unwrap_or(0);
            let used = budget.saturating_sub(rem);

            let (term, fuel_opt, ended_reason) = match raw_res {
                Ok(status) => {
                    if QUIT_STATUSES.contains(&status) {
                        let code = (status - QUIT_STATUSES.start()) as u8;
                        (
                            Termination::Exited(code),
                            Some(used),
                            Some("quit".to_string()),
                        )
                    } else {
                        let code = (status & 0xff) as u8;
                        (Termination::Exited(code), Some(used), None)
                    }
                }
                Err(TurnGuestError::Core(err)) => return Err(err),
                Err(TurnGuestError::Wasm(e)) => {
                    let mem_hit = live.store.data().limiter.memory_limit_hit();
                    let (term, fuel_opt) = classify_error(&e, mem_hit, used);
                    let reason = match &term {
                        Termination::Exited(_) => "exit".to_string(),
                        other => other
                            .trapped_string()
                            .unwrap_or_else(|| "error".to_string()),
                    };
                    (term, fuel_opt, Some(reason))
                }
            };

            if ended_reason.is_some() && ended_reason.as_deref() != Some("quit") {
                finish_open_handles(&mut live.store, false).await;
            } else if ended_reason.is_none() {
                flush_dirty_host_handles(&mut live.store).await;
            }

            let output = TurnOutput {
                termination: term,
                stdout: live.store.data().wasi.stdout_bytes(),
                stderr: live.store.data().wasi.stderr_bytes(),
                stdout_truncated: live.store.data().wasi.stdout_truncated(),
                stderr_truncated: live.store.data().wasi.stderr_truncated(),
                stdout_dropped_bytes: live.store.data().wasi.stdout_dropped_bytes(),
                stderr_dropped_bytes: live.store.data().wasi.stderr_dropped_bytes(),
                fuel_used: fuel_opt,
                peak_memory_bytes: live.store.data().limiter.peak_memory_bytes(),
                file_record: live.store.data_mut().wasi.take_file_record(),
                ended_session: ended_reason.is_some(),
                cwd_not_entered: false,
            };
            Ok(TurnStepFinished {
                live,
                output,
                fatal_reason: ended_reason,
            })
        });

        Ok(TurnStepMachine {
            phase: StepPhase::Ready,
            slot,
            cancel,
            _ticker_reg: ticker_reg,
            door_max_request_bytes: Arc::clone(&self.door_max_request_bytes),
            fut: Some(fut),
        })
    }

    /// Re-attach the returned `(Store, Instance)` from a completed [`TurnStepMachine`], releasing
    /// the turn's fiber stack and transitioning the session back to `Open` (or `Ended` on quit/trap).
    pub fn finish_turn_step(&mut self, finished: TurnStepFinished) -> TurnOutput {
        let mut noop = |seq: u64, req: HostRequest| default_noop_reply(seq, req);
        self.finish_turn_step_with_handler(finished, &mut noop)
    }

    /// Re-attach the returned `(Store, Instance)` while forwarding any shutdown host calls.
    pub fn finish_turn_step_with_handler<F>(
        &mut self,
        finished: TurnStepFinished,
        host_handler: &mut F,
    ) -> TurnOutput
    where
        F: FnMut(u64, HostRequest) -> HostReply,
    {
        let entering_cwd = std::mem::take(&mut self.entering_cwd);
        if self.phase == SessionPhase::Ended {
            drop(finished.live);
            return finished.output;
        }
        self.last_activity = Instant::now();
        self.live = Some(finished.live);
        if self.close_requested {
            let outcome = self.run_shutdown_internal(host_handler);
            self.mark_ended_and_drop("closed", outcome);
            return finished.output;
        }
        let mut output = finished.output;
        if let Some(reason) = finished.fatal_reason {
            if reason == "quit" {
                let outcome = self.run_shutdown_internal(host_handler);
                output.cwd_not_entered = entering_cwd.as_deref().is_some_and(|dir| {
                    crate::cwd::is_cannot_enter(
                        dir,
                        output.termination.exit_code(),
                        &output.stdout,
                        &output.stderr,
                    )
                });
                let reason = if output.cwd_not_entered {
                    String::from_utf8_lossy(&output.stderr)
                        .trim_end()
                        .to_string()
                } else {
                    reason
                };
                self.mark_ended_and_drop(&reason, outcome);
            } else {
                self.mark_ended_and_drop(&reason, ShutdownOutcome::Skipped);
            }
        } else {
            self.phase = SessionPhase::Open;
        }
        output
    }

    /// Mark the session ended after an aborted/dropped `TurnStepMachine` that did not return its store.
    pub fn abort_in_flight_turn(&mut self, reason: &str) {
        self.mark_ended_and_drop(reason, ShutdownOutcome::Skipped);
    }
}

/// What [`SessionMachine::expire_if_due`] found.
pub enum Expired {
    /// The session ended now; what it held is freed when this is dropped.
    Ended(Released),
    /// The session is due at this moment.
    NotYet(Instant),
    /// The session is not the timer's: it is in a turn, ending, ended, or has no bound.
    Off,
}

/// The memory and the grants of a session that ended, freed when this is dropped. The timer
/// drops it once it has let the session's lock go, so a read of the session's reason can see it
/// ended a moment before its memory is back; [`SharedMachine::wait_ended`] returns only after.
pub struct Released {
    _live: Option<LiveInstance>,
    _grant_guard: Option<ActiveGrantGuard>,
}

/// A session shared between its owner and the process's timer, which ends it at its idle time
/// or its lifetime with no call. Each use takes the session's lock for the use alone.
#[derive(Clone)]
pub struct SharedMachine {
    inner: Arc<SharedSession>,
}

/// The lock a session's owner and its timer share, and the signal of each change.
pub(crate) struct SharedSession {
    pub(crate) machine: Mutex<SessionMachine>,
    pub(crate) changed: Condvar,
    /// How many ends by the timer have not yet freed what they held. A lock of its own, taken
    /// last and for the count alone.
    releasing: Mutex<usize>,
    freed: Condvar,
    number: u64,
    expiry: Arc<Expiry>,
}

impl SharedSession {
    /// The timer's look at the session, under its lock: an end is counted as not yet freed
    /// before the lock is let go, so a waiter that sees the end also waits for the freeing.
    pub(crate) fn expire(&self, machine: &mut SessionMachine, now: Instant) -> Expired {
        let expired = machine.expire_if_due(now);
        if matches!(expired, Expired::Ended(_)) {
            *self
                .releasing
                .lock()
                .unwrap_or_else(PoisonError::into_inner) += 1;
        }
        expired
    }

    /// Free what an end by the timer held, with no lock of the session's held, then wake every
    /// waiter.
    pub(crate) fn free(&self, released: Released) {
        drop(released);
        let mut releasing = self
            .releasing
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *releasing = releasing.saturating_sub(1);
        drop(releasing);
        self.freed.notify_all();
        self.changed.notify_all();
    }
}

impl Drop for SharedSession {
    /// A session dropped by its last owner takes its entry off the timer's queue at once. No
    /// lock of the session's is held here, only the queue's.
    fn drop(&mut self) {
        self.expiry.dequeue(self.number);
    }
}

/// Wait on `signal` until `done` holds of what `lock` guards, or until `until` passes; `false`
/// when it passed first.
fn wait_for<T>(
    lock: &Mutex<T>,
    signal: &Condvar,
    until: Option<Instant>,
    mut done: impl FnMut(&T) -> bool,
) -> bool {
    let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        if done(&guard) {
            return true;
        }
        guard = match until {
            Some(until) => {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return false;
                }
                signal
                    .wait_timeout(guard, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
            None => signal.wait(guard).unwrap_or_else(PoisonError::into_inner),
        };
    }
}

impl SharedMachine {
    /// Share `machine` with the process's timer.
    pub fn new(machine: SessionMachine) -> Self {
        Self::queued_on(machine, Arc::clone(&process().expiry))
    }

    /// Share `machine` with the timer of `expiry`.
    pub fn queued_on(machine: SessionMachine, expiry: Arc<Expiry>) -> Self {
        let shared = Self {
            inner: Arc::new(SharedSession {
                machine: Mutex::new(machine),
                changed: Condvar::new(),
                releasing: Mutex::new(0),
                freed: Condvar::new(),
                number: expiry.next_number(),
                expiry,
            }),
        };
        shared.with(|_| ());
        shared
    }

    /// The session's number in its timer's queue.
    pub fn number(&self) -> u64 {
        self.inner.number
    }

    fn lock(&self) -> MutexGuard<'_, SessionMachine> {
        self.inner
            .machine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Use the session under its lock. Its entry in the timer's queue then follows its phase,
    /// under the session's lock and then the queue's: an open session is queued at its due
    /// time, an ended one taken off. A warning that the timer could not start is given once
    /// the lock is let go.
    pub fn with<R>(&self, f: impl FnOnce(&mut SessionMachine) -> R) -> R {
        let mut machine = self.lock();
        let out = f(&mut machine);
        let queued = self.follow(&mut machine);
        drop(machine);
        self.inner.changed.notify_all();
        if let Err(warning) = queued {
            process().emit_warning("session", warning);
        }
        out
    }

    fn follow(&self, machine: &mut SessionMachine) -> Result<(), String> {
        let expiry = &self.inner.expiry;
        match machine.phase {
            SessionPhase::Ended if machine.queued => {
                machine.queued = false;
                expiry.dequeue(self.inner.number);
            }
            SessionPhase::Open if !machine.queued => {
                if let Some(due) = machine.due_at() {
                    machine.queued = true;
                    return expiry.queue(self.inner.number, due, Arc::downgrade(&self.inner));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Wait until the session has ended, and what an end by the timer held is freed, and
    /// return why it ended, or `None` once `backstop` has passed. It applies no bound itself:
    /// the timer or a call ends the session.
    pub fn wait_ended(&self, backstop: Duration) -> Option<String> {
        let until = Instant::now().checked_add(backstop);
        let inner = &self.inner;
        let mut reason = None;
        let ended = wait_for(&inner.machine, &inner.changed, until, |m| {
            reason = m.ended().map(str::to_string);
            reason.is_some()
        });
        let freed = ended && wait_for(&inner.releasing, &inner.freed, until, |n| *n == 0);
        reason.filter(|_| freed)
    }
}

enum TurnGuestError {
    Wasm(wasmtime::Error),
    Core(CoreError),
}

/// Completed payload returned by `TurnStep::Done` and handed back to `SessionMachine::finish_turn_step`.
pub struct TurnStepFinished {
    live: LiveInstance,
    pub output: TurnOutput,
    fatal_reason: Option<String>,
}

/// One step outcome from a suspendable session turn.
pub enum TurnStep {
    NeedsHost {
        seq: u64,
        request: HostRequest,
        stdout_bytes_written: u64,
        stderr_bytes_written: u64,
    },
    Yielded,
    Done(TurnStepFinished),
}

type TurnStepFuture = Pin<Box<dyn Future<Output = Result<TurnStepFinished, CoreError>> + Send>>;

/// Suspendable, `Send` fiber step machine for a single `SessionMachine` turn.
pub struct TurnStepMachine {
    phase: StepPhase,
    slot: SharedStepSlot,
    cancel: CancelHandle,
    _ticker_reg: Arc<TickerRegistration>,
    door_max_request_bytes: Arc<AtomicUsize>,
    fut: Option<TurnStepFuture>,
}

impl TurnStepMachine {
    pub fn phase(&self) -> StepPhase {
        self.phase
    }

    pub fn cancel_handle(&self) -> CancelHandle {
        self.cancel.clone()
    }

    /// Dynamically update the host door's pre-copy request size ceiling without taking any lock.
    pub fn set_max_host_request_bytes(&self, cap: Option<usize>) {
        self.door_max_request_bytes
            .store(cap.unwrap_or(usize::MAX), Ordering::Release);
    }

    pub fn step(&mut self, reply: Option<HostReply>) -> Result<TurnStep, CoreError> {
        process().check_not_forked()?;
        match (self.phase, reply) {
            (StepPhase::Done, _) => {
                return Err(CoreError::ProtocolViolation(
                    "cannot step TurnStepMachine after Done".to_string(),
                ));
            }
            (StepPhase::Ready, Some(_)) | (StepPhase::Running, Some(_)) => {
                return Err(CoreError::ProtocolViolation(
                    "unexpected HostReply when TurnStepMachine is not awaiting host".to_string(),
                ));
            }
            (StepPhase::AwaitingHost { .. }, None) => {
                return Err(CoreError::ProtocolViolation(
                    "TurnStepMachine is awaiting HostReply but step(None) was called".to_string(),
                ));
            }
            (StepPhase::AwaitingHost { seq, expected }, Some(rep)) => {
                if rep.seq() != seq {
                    return Err(CoreError::ProtocolViolation(format!(
                        "HostReply sequence mismatch: expected {seq}, got {}",
                        rep.seq()
                    )));
                }
                if rep.kind() != expected {
                    return Err(CoreError::ProtocolViolation(format!(
                        "HostReply variant mismatch: expected {expected:?}, got {:?}",
                        rep.kind()
                    )));
                }
                self.slot.lock().unwrap().reply = Some(rep);
                self.phase = StepPhase::Running;
            }
            (StepPhase::Ready, None) | (StepPhase::Running, None) => {
                self.phase = StepPhase::Running;
            }
        }

        let Some(ref mut fut) = self.fut else {
            self.phase = StepPhase::Done;
            return Err(CoreError::ProtocolViolation(
                "missing turn execution future".to_string(),
            ));
        };

        let mut cx = Context::from_waker(Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(Ok(fin)) => {
                self.fut = None;
                self.phase = StepPhase::Done;
                Ok(TurnStep::Done(fin))
            }
            Poll::Ready(Err(e)) => {
                self.fut = None;
                self.phase = StepPhase::Done;
                Err(e)
            }
            Poll::Pending => {
                let pending = self.slot.lock().unwrap().pending_request.take();
                match pending {
                    Some((seq, request, stdout_bytes_written, stderr_bytes_written)) => {
                        self.phase = StepPhase::AwaitingHost {
                            seq,
                            expected: request.expected_reply_kind(),
                        };
                        Ok(TurnStep::NeedsHost {
                            seq,
                            request,
                            stdout_bytes_written,
                            stderr_bytes_written,
                        })
                    }
                    None => Ok(TurnStep::Yielded),
                }
            }
        }
    }
}

impl Drop for SessionMachine {
    fn drop(&mut self) {
        if self.phase != SessionPhase::Ended {
            self.mark_ended_and_drop("closed", ShutdownOutcome::Skipped);
        }
    }
}

/// Run a reactor module's `prepare(ptr, len) -> i32` export once and capture its linear memory as a
/// validated `Snapshot`.
#[allow(clippy::too_many_arguments)]
pub fn prepare_snapshot<F>(
    engine: Arc<Engine>,
    pre: InstancePre<StoreState>,
    ticker: EpochTicker,
    ticker_reg: Arc<TickerRegistration>,
    max_table_elements: usize,
    is_start_free: bool,
    config: SessionConfig,
    prelude_code: &str,
    provenance: SnapshotProvenance,
    mut host_handler: F,
) -> Result<Snapshot, CoreError>
where
    F: FnMut(u64, HostRequest) -> HostReply,
{
    let _keep_ticker = ticker_reg;
    if config.cwd.is_some() {
        return Err(CoreError::InvalidCwd(
            "a snapshot is made with no cwd: it carries no working directory of a run".to_string(),
        ));
    }
    crate::cwd::check_env_without_pwd(&config.env)?;
    let cancel = CancelHandle::new(Arc::clone(&engine));
    let slot: SharedStepSlot = Arc::default();
    let max_staged = config.max_memory_bytes.unwrap_or(4 * 1024 * 1024 * 1024);

    let wasi_cfg = WasiConfig {
        args: config.args,
        env: config.env,
        stdin: Vec::new(),
        stdout_limit: config.default_output.limit_bytes,
        stderr_limit: config.default_output.limit_bytes,
        output_keep: config.default_output.keep,
        stream_output: false,
        max_open_files: config.max_open_files,
        max_file_calls: config.max_file_calls,
        max_staged_bytes: max_staged,
        determinism: config.determinism,
        mounts: config.mounts,
    };
    let wasi = WasiState::new(wasi_cfg).map_err(CoreError::WasiSetup)?;
    let door = DoorState::new(config.host_door_enabled, config.max_host_call_bytes);
    let limiter = WasiverseLimiter::new(config.max_memory_bytes, max_table_elements);
    let state = StoreState::new(
        wasi,
        door,
        limiter,
        Arc::clone(&slot),
        cancel.flag(),
        ticker,
    );
    let mut store = Store::new(&engine, state);
    store.limiter(|s| &mut s.limiter);
    arm_store_epoch(&mut store, config.default_deadline);

    let prelude_bytes = prelude_code.as_bytes().to_vec();
    let max_fuel = config.default_fuel_limit;
    let fuel_slice = config.fuel_slice;

    let (image, used_fuel) = poll_sync_future(
        &slot,
        Box::pin(async move {
            let pre_budget = if is_start_free {
                store
                    .set_fuel(SETUP_FUEL_BUDGET)
                    .map_err(|e| CoreError::Wasmtime(format!("set_fuel(setup) failed: {e:#}")))?;
                None
            } else {
                Some(arm_guest_fuel(&mut store, max_fuel, fuel_slice)?)
            };
            let capture_out =
                |store: &mut Store<StoreState>, term: Termination, fuel_opt: Option<u64>| {
                    Box::new(RunOutput {
                        termination: term,
                        stdout: store.data().wasi.stdout_bytes(),
                        stderr: store.data().wasi.stderr_bytes(),
                        stdout_truncated: store.data().wasi.stdout_truncated(),
                        stderr_truncated: store.data().wasi.stderr_truncated(),
                        stdout_dropped_bytes: store.data().wasi.stdout_dropped_bytes(),
                        stderr_dropped_bytes: store.data().wasi.stderr_dropped_bytes(),
                        fuel_used: fuel_opt,
                        peak_memory_bytes: store.data().limiter.peak_memory_bytes(),
                        file_record: store.data_mut().wasi.take_file_record(),
                    })
                };
            let instance = pre.instantiate_async(&mut store).await.map_err(|e| {
                if is_pool_exhausted_error(&e) {
                    CoreError::PoolExhausted
                } else {
                    let mem_hit = store.data().limiter.memory_limit_hit();
                    let used = if let Some(b) = pre_budget {
                        let rem = store.get_fuel().unwrap_or(0);
                        b.saturating_sub(rem)
                    } else {
                        0
                    };
                    let (term, fuel_opt) = classify_error(&e, mem_hit, used);
                    let reason = term
                        .trapped_string()
                        .unwrap_or_else(|| "stopped".to_string());
                    let output = Some(capture_out(&mut store, term, fuel_opt));
                    CoreError::SnapshotFailed {
                        reason,
                        message: format!("the program could not start to run the code: {e:#}"),
                        output,
                    }
                }
            })?;
            let budget = match pre_budget {
                Some(b) => b,
                None => arm_guest_fuel(&mut store, max_fuel, fuel_slice)?,
            };
            let host_alloc = instance
                .get_typed_func::<i32, i32>(&mut store, "host_alloc")
                .map_err(|_| CoreError::MissingExport("host_alloc".to_string()))?;
            let prepare_fn = instance
                .get_typed_func::<(i32, i32), i32>(&mut store, "prepare")
                .map_err(|_| CoreError::MissingExport("prepare".to_string()))?;

            let ptr = if prelude_bytes.is_empty() {
                0i32
            } else {
                let p = host_alloc
                    .call_async(&mut store, prelude_bytes.len() as i32)
                    .await
                    .map_err(|e| {
                        let mem_hit = store.data().limiter.memory_limit_hit();
                        let rem = store.get_fuel().unwrap_or(0);
                        let used = budget.saturating_sub(rem);
                        let (term, fuel_opt) = classify_error(&e, mem_hit, used);
                        let reason = term
                            .trapped_string()
                            .unwrap_or_else(|| "stopped".to_string());
                        let output = Some(capture_out(&mut store, term, fuel_opt));
                        CoreError::SnapshotFailed {
                            reason,
                            message: format!("the program could not take the code: {e:#}"),
                            output,
                        }
                    })?;
                if p == 0 {
                    let output = Some(capture_out(
                        &mut store,
                        Termination::MemoryLimitExceeded,
                        None,
                    ));
                    return Err(CoreError::SnapshotFailed {
                        reason: "memory".to_string(),
                        message: "the program's host_alloc returned null for the snapshot's code"
                            .to_string(),
                        output,
                    });
                }
                write_guest_bytes(&mut store, &instance, p as u32, &prelude_bytes)?;
                p
            };

            let rc = prepare_fn
                .call_async(&mut store, (ptr, prelude_bytes.len() as i32))
                .await
                .map_err(|e| {
                    let mem_hit = store.data().limiter.memory_limit_hit();
                    let rem = store.get_fuel().unwrap_or(0);
                    let used = budget.saturating_sub(rem);
                    let (term, fuel_opt) = classify_error(&e, mem_hit, used);
                    let err_bytes = store.data().wasi.stderr_bytes();
                    let detail = String::from_utf8_lossy(&err_bytes);
                    let last_line = detail
                        .lines()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    // Code that ends the program outright was not stopped at a limit: it exited,
                    // and the refusal says so in the words of code that returned a failure.
                    let (reason, msg) = match term.trapped_string() {
                        None => {
                            let code = term.exit_code().unwrap_or(1);
                            let msg = if last_line.is_empty() {
                                format!("the code exited with status {code}")
                            } else {
                                format!("the code exited with status {code}: {last_line}")
                            };
                            ("exit".to_string(), msg)
                        }
                        Some(reason) => {
                            let msg = if last_line.is_empty() {
                                format!("the code was stopped ({reason}): {e:#}")
                            } else {
                                format!("the code was stopped ({reason}): {last_line}")
                            };
                            (reason, msg)
                        }
                    };
                    let output = Some(capture_out(&mut store, term, fuel_opt));
                    CoreError::SnapshotFailed {
                        reason,
                        message: msg,
                        output,
                    }
                })?;
            let rem = store.get_fuel().unwrap_or(0);
            let used = budget.saturating_sub(rem);

            if rc != 0 {
                let err_bytes = store.data().wasi.stderr_bytes();
                let detail = String::from_utf8_lossy(&err_bytes);
                let last_line = detail
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let msg = if last_line.is_empty() {
                    format!("the code exited with status {rc}")
                } else {
                    format!("the code exited with status {rc}: {last_line}")
                };
                let output = Some(capture_out(
                    &mut store,
                    Termination::Exited((rc & 0xff) as u8),
                    Some(used),
                ));
                return Err(CoreError::SnapshotFailed {
                    reason: "exit".to_string(),
                    message: msg,
                    output,
                });
            }
            let open_fds = store.data().wasi.open_guest_fds();
            if open_fds > 0 {
                let noun = if open_fds == 1 { "file" } else { "files" };
                let output = Some(capture_out(&mut store, Termination::Exited(0), Some(used)));
                return Err(CoreError::SnapshotFailed {
                    reason: "open file".to_string(),
                    message: format!("prepare left {open_fds} {noun} open"),
                    output,
                });
            }
            let mem = instance
                .get_memory(&mut store, "memory")
                .ok_or_else(|| CoreError::MissingExport("memory".to_string()))?;
            Ok((mem.data(&store).to_vec(), used))
        }),
        &mut host_handler,
    )?;

    let origin = provenance.prelude_origin(&image, prelude_code, Some(used_fuel));
    Snapshot::from_raw(image, origin)
}

async fn alloc_guest_input_raw(
    store: &mut Store<StoreState>,
    instance: &Instance,
    host_alloc: &wasmtime::TypedFunc<i32, i32>,
    bytes: &[u8],
) -> Result<i32, TurnGuestError> {
    if bytes.is_empty() {
        return Ok(0);
    }
    let p = host_alloc
        .call_async(&mut *store, bytes.len() as i32)
        .await
        .map_err(TurnGuestError::Wasm)?;
    if p == 0 {
        // Return null pointer without overwriting guest address 0 so the guest raises MemoryError.
        return Ok(0);
    }
    write_guest_bytes(store, instance, p as u32, bytes).map_err(TurnGuestError::Core)?;
    Ok(p)
}

fn write_guest_bytes(
    store: &mut Store<StoreState>,
    instance: &Instance,
    ptr: u32,
    bytes: &[u8],
) -> Result<(), CoreError> {
    let mem = instance
        .get_memory(&mut *store, "memory")
        .ok_or_else(|| CoreError::MissingExport("memory".to_string()))?;
    let start = ptr as usize;
    let end = start
        .checked_add(bytes.len())
        .ok_or_else(|| CoreError::Wasmtime("program buffer pointer overflow".to_string()))?;
    let data = mem.data_mut(&mut *store);
    if end > data.len() {
        return Err(CoreError::Wasmtime(
            "the program's host_alloc pointer is outside its memory".to_string(),
        ));
    }
    data[start..end].copy_from_slice(bytes);
    Ok(())
}

fn poll_sync_future<T, F>(
    slot: &SharedStepSlot,
    mut fut: Pin<Box<dyn Future<Output = Result<T, CoreError>> + Send>>,
    host_handler: &mut F,
) -> Result<T, CoreError>
where
    F: FnMut(u64, HostRequest) -> HostReply,
{
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(res) => return res,
            Poll::Pending => {
                let pending = slot.lock().unwrap().pending_request.take();
                if let Some((seq, req, _, _)) = pending {
                    let reply = host_handler(seq, req);
                    slot.lock().unwrap().reply = Some(reply);
                }
            }
        }
    }
}

pub(crate) fn default_noop_reply(seq: u64, req: HostRequest) -> HostReply {
    match req {
        HostRequest::Fs(_) => HostReply::Fs {
            seq,
            result: Err(wasiverse_wasi_p1::FsError::errno(
                wasiverse_wasi_p1::Errno::NoSys,
            )),
        },
        HostRequest::ToolCall { .. } | HostRequest::ToolCallOversize { .. } => {
            HostReply::ToolCall {
                seq,
                response: None,
            }
        }
        HostRequest::OutputFlush { .. } => HostReply::OutputFlushed {
            seq,
            broken_pipe: false,
        },
        HostRequest::Sleep { .. } => HostReply::Slept { seq },
        HostRequest::ClockTimeGet { .. } => HostReply::ClockTime {
            seq,
            result: Err(wasiverse_wasi_p1::Errno::NoSys),
        },
        HostRequest::RandomGet { .. } => HostReply::RandomBytes {
            seq,
            result: Err(wasiverse_wasi_p1::Errno::NoSys),
        },
    }
}

// Keep AwaitStepReply referenced for module cohesion.
#[allow(dead_code)]
fn _assert_await_send(_: &AwaitStepReply) {}
