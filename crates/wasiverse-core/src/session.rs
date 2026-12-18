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
//!   starting images. The `SnapshotOrigin` they record binds an image to a Python set: the digest
//!   of its standard library and the `wasi_python` version. Only a program with snapshots calls
//!   them, and today that is Python alone.

use crate::config::{OutputConfig, SessionConfig};
use crate::door::DoorState;
use crate::epoch::{EpochTicker, TickerRegistration};
use crate::error::{CoreError, Termination};
use crate::grants::ActiveGrantGuard;
use crate::limiter::WasiverseLimiter;
use crate::process::process;
use crate::snapshot::{Snapshot, SnapshotOrigin};
use crate::step::{
    AwaitStepReply, CancelHandle, HostReply, HostRequest, RunOutput, SETUP_FUEL_BUDGET,
    SharedStepSlot, StepPhase, StoreState, arm_guest_fuel, arm_store_epoch, classify_error,
    finish_open_handles, flush_dirty_host_handles, is_pool_exhausted_error, restore_memory_image,
};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};
use wasiverse_manifest::sha256_hex;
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
    pub fuel_limit: Option<u64>,
    pub fuel_slice: u64,
    pub deadline: Option<Duration>,
    pub output: OutputConfig,
    /// When true, `fuel_limit == None` explicitly disables the fuel limit for this turn instead of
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
            fuel_limit: None,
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
        let max_staged = config.memory_bytes.unwrap_or(4 * 1024 * 1024 * 1024);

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
            config.max_host_request_bytes,
            config.yield_oversize_door,
        );
        let door_max_request_bytes = door.cap_handle();
        let limiter = WasiverseLimiter::new(config.memory_bytes, max_table_elements);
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

        let memory_limit = config.memory_bytes;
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
                        .snapshots_restored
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
    #[allow(clippy::too_many_arguments)]
    pub fn checkpoint(
        &mut self,
        snapshot_sha256: String,
        stdlib_zip_sha256: String,
        home: String,
        guest_paths: Vec<String>,
        env_names: Vec<String>,
        parent_sha256: Option<String>,
        made_at: String,
    ) -> Result<Snapshot, CoreError> {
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
                    "cannot checkpoint session: left {open_fds} {noun} open; close them first"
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
                            reason: "trapped".to_string(),
                            message: format!("checkpoint(1) trapped: {e:#}"),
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
                            message: format!("checkpoint(1) returned non-zero status {rc}"),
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
                        reason: "trapped".to_string(),
                        message: format!("checkpoint(0) trapped: {e:#}"),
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
                self.mark_ended_and_drop("checkpoint error", ShutdownOutcome::Skipped);
                return Err(e);
            }
        };

        self.live = Some(live_back);
        self.last_activity = Instant::now();
        let image = capture_res?;
        let image_sha256 = sha256_hex(&image);
        let origin = SnapshotOrigin {
            prelude: String::new(),
            prelude_sha256: sha256_hex(b""),
            prelude_fuel: None,
            image_bytes: image.len(),
            image_sha256,
            home,
            guest_paths,
            env_names,
            snapshot_sha256,
            stdlib_zip_sha256,
            wasi_python: env!("CARGO_PKG_VERSION").to_string(),
            made_at,
            kind: "checkpoint".to_string(),
            parent_sha256,
        };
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
        if let Some(mut live) = self.live.take() {
            live.store.data_mut().wasi.close_all_inline_handles(false);
        }
        self.grant_guard = None;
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

        let fuel_limit = if turn.override_fuel {
            turn.fuel_limit
        } else {
            turn.fuel_limit.or(self.default_fuel_limit)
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
            if fuel_limit == Some(0) {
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
                };
                return Ok(TurnStepFinished {
                    live,
                    output: out,
                    fatal_reason: Some("out of fuel".to_string()),
                });
            }

            // Arm the turn's real fuel limit and yield interval BEFORE calling ANY guest export
            // (`host_alloc`, `turn_input`, or `turn`) so guest helpers cannot bypass `fuel_limit`.
            let budget = arm_guest_fuel(&mut live.store, fuel_limit, fuel_slice)?;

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
        if let Some(reason) = finished.fatal_reason {
            if reason == "quit" {
                let outcome = self.run_shutdown_internal(host_handler);
                let out = &finished.output;
                let reason = if entering_cwd.as_deref().is_some_and(|dir| {
                    crate::cwd::is_cannot_enter(
                        dir,
                        out.termination.exit_code(),
                        &out.stdout,
                        &out.stderr,
                    )
                }) {
                    String::from_utf8_lossy(&out.stderr).trim_end().to_string()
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
        finished.output
    }

    /// Mark the session ended after an aborted/dropped `TurnStepMachine` that did not return its store.
    pub fn abort_in_flight_turn(&mut self, reason: &str) {
        self.mark_ended_and_drop(reason, ShutdownOutcome::Skipped);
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
    snapshot_sha256: String,
    stdlib_zip_sha256: String,
    home: String,
    guest_paths: Vec<String>,
    env_names: Vec<String>,
    made_at: String,
    mut host_handler: F,
) -> Result<Snapshot, CoreError>
where
    F: FnMut(u64, HostRequest) -> HostReply,
{
    let _keep_ticker = ticker_reg;
    if config.cwd.is_some() {
        return Err(CoreError::InvalidCwd(
            "a starting image is made with no cwd: it carries no directory of a call".to_string(),
        ));
    }
    crate::cwd::check_env_without_pwd(&config.env)?;
    let cancel = CancelHandle::new(Arc::clone(&engine));
    let slot: SharedStepSlot = Arc::default();
    let max_staged = config.memory_bytes.unwrap_or(4 * 1024 * 1024 * 1024);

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
    let door = DoorState::new(config.host_door_enabled, config.max_host_request_bytes);
    let limiter = WasiverseLimiter::new(config.memory_bytes, max_table_elements);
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
    let fuel_limit = config.default_fuel_limit;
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
                Some(arm_guest_fuel(&mut store, fuel_limit, fuel_slice)?)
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
                        .unwrap_or_else(|| "trapped".to_string());
                    let output = Some(capture_out(&mut store, term, fuel_opt));
                    CoreError::SnapshotFailed {
                        reason,
                        message: format!("prepare instantiate failed: {e:#}"),
                        output,
                    }
                }
            })?;
            let budget = match pre_budget {
                Some(b) => b,
                None => arm_guest_fuel(&mut store, fuel_limit, fuel_slice)?,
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
                            .unwrap_or_else(|| "trapped".to_string());
                        let output = Some(capture_out(&mut store, term, fuel_opt));
                        CoreError::SnapshotFailed {
                            reason,
                            message: format!("host_alloc(prepare) failed: {e:#}"),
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
                        message: "guest host_alloc returned null for prepare prelude".to_string(),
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
                    let reason = term
                        .trapped_string()
                        .unwrap_or_else(|| "trapped".to_string());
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
                        format!("prepare failed ({reason}): {e:#}")
                    } else {
                        format!("prepare failed ({reason}): {last_line}")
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
                    format!("prepare exited with status {rc}")
                } else {
                    format!("prepare exited with status {rc}: {last_line}")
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

    let origin = SnapshotOrigin {
        prelude: prelude_code.to_string(),
        prelude_sha256: sha256_hex(prelude_code.as_bytes()),
        prelude_fuel: Some(used_fuel),
        image_bytes: image.len(),
        image_sha256: sha256_hex(&image),
        home,
        guest_paths,
        env_names,
        snapshot_sha256,
        stdlib_zip_sha256,
        wasi_python: env!("CARGO_PKG_VERSION").to_string(),
        made_at,
        kind: "prelude".to_string(),
        parent_sha256: None,
    };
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
        .ok_or_else(|| CoreError::Wasmtime("guest buffer pointer overflow".to_string()))?;
    let data = mem.data_mut(&mut *store);
    if end > data.len() {
        return Err(CoreError::Wasmtime(
            "guest host_alloc pointer out of memory bounds".to_string(),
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
