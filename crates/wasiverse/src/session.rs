#![forbid(unsafe_code)]
//! Sessions of catalog programs at wasiverse: one live instance a program keeps across
//! turns, its snapshots, and the sessions that start from them.

use crate::drive::{Answer, Callbacks, HostSetup, HostSide, Next, completed};
use crate::error::{Error, SnapshotUse};
use crate::front_door::Completed;
use crate::lower::{self, PythonOptions, Scratch};
use crate::options::{SessionOptions, TurnOptions, invalid};
use crate::program;
use crate::snapshot::Snapshot;
use std::time::Instant;
use wasiverse_core::config::{OutputConfig, SessionConfig};
use wasiverse_core::session::{
    SharedMachine, ShutdownOutcome, TurnConfig, TurnStep, TurnStepMachine,
};
use wasiverse_core::snapshot::SnapshotProvenance;
use wasiverse_core::step::HostRequest;
use wasiverse_manifest::{CatalogManifest, ProgramEntry};

/// A catalog program kept alive across turns, opened by [`crate::Wasiverse::open_session`].
///
/// ```no_run
/// use wasiverse::{SessionOptions, TurnOptions, Wasiverse};
///
/// let wv = Wasiverse::new()?;
/// let mut base = wv.open_session("python", SessionOptions::default())?;
/// base.run("import json\nseen = [1]", TurnOptions::default())?;
/// let image = base.snapshot()?;
/// let fork = SessionOptions { snapshot: Some(image), ..SessionOptions::default() };
/// let mut agent = wv.open_session("python", fork)?;
/// let done = agent.run("print(json.dumps(seen))", TurnOptions::default())?;
/// assert_eq!(done.stdout, b"[1]\n");
/// # Ok::<(), wasiverse::Error>(())
/// ```
///
/// A turn can also be stepped by hand: [`Session::start`] begins it, [`Session::step`] runs it
/// to its next event or its end, and [`Session::answer`] answers an event.
pub struct Session {
    /// The engine's session, shared with the process's timer, which ends it at its idle time
    /// or its lifetime with no call.
    machine: SharedMachine,
    program: String,
    manifest: CatalogManifest,
    provenance: SnapshotProvenance,
    snapshot_memory_sha256: Option<String>,
    callbacks: Callbacks,
    /// Each turn's limits when the turn sets none of its own.
    turn_defaults: TurnDefaults,
    turn: Option<(TurnStepMachine, HostSide)>,
    _scratch: Option<Scratch>,
}

/// The session's own limits and tools for its turns.
#[derive(Clone)]
struct TurnDefaults {
    deadline: Option<std::time::Duration>,
    max_output_bytes: Option<usize>,
    tools: Vec<crate::tools::Tool>,
    max_tool_requests: Option<u64>,
    max_tool_request_bytes: Option<usize>,
    /// The session's own bound on a request the engine copies, before results or tools.
    max_host_call_bytes: Option<usize>,
    /// The results Python sends in each turn.
    results: crate::results::Results,
    /// Tool calls left running, counted across the session's turns.
    running: crate::tools::RunningCalls,
}

impl TurnDefaults {
    /// A turn's frame host, when the session serves tools.
    fn tool_host(&self, gated: bool) -> Option<crate::tools::ToolHost> {
        (!self.tools.is_empty()).then(|| {
            crate::tools::ToolHost::new(
                self.tools.clone(),
                gated,
                self.max_tool_requests,
                self.max_tool_request_bytes,
            )
        })
    }

    /// A turn's display frames, when results are on, with the turn's output limit as their room.
    fn result_host(&self, max_output_bytes: Option<usize>) -> Option<crate::results::ResultHost> {
        self.results
            .is_on()
            .then(|| crate::results::ResultHost::new(max_output_bytes, !self.tools.is_empty()))
    }
}

/// A session's options, lowered for the engine.
struct Opened {
    cfg: SessionConfig,
    grants: Vec<wasiverse_core::config::HostGrant>,
    start: Option<Snapshot>,
    writable_home: bool,
    callbacks: Callbacks,
    turn_defaults: TurnDefaults,
    judge: wasiverse_core::grants::GrantJudgeContext,
    scratch: Option<Scratch>,
}

/// Refuse a session's opening, or a snapshot's making, that is wrong in its arguments, before
/// anything is read or made; then what the store must hold for the call's options. Returns the
/// program's catalog entry.
fn refuse(
    wv: &crate::Wasiverse,
    target: lower::Target<'_>,
    opts: &SessionOptions,
) -> Result<ProgramEntry, Error> {
    let call = lower::Call::of_session(opts);
    let entry = lower::refuse_program_call(wv.store().manifest(), target, &call)?;
    call.python.check_store(wv.store(), &entry)?;
    Ok(entry)
}

/// A session's options lowered for the engine, once [`refuse`] has passed them.
fn lower_session(wv: &crate::Wasiverse, opts: SessionOptions) -> Result<Opened, Error> {
    let python = PythonOptions {
        import_path: &opts.import_path,
        local_imports: opts.local_imports,
        results: opts.results,
    };
    let judge = wv.judge(python.judge(&opts.grants));
    let staged_bytes = opts.staged_bytes_limit();
    let turn_defaults = TurnDefaults {
        deadline: opts.turn_timeout(),
        max_output_bytes: opts.max_output_bytes,
        tools: opts.tools,
        max_tool_requests: opts.max_tool_requests,
        max_tool_request_bytes: opts.max_tool_request_bytes,
        max_host_call_bytes: opts.max_host_call_bytes,
        results: opts.results,
        running: Default::default(),
    };
    let serves_tools = !turn_defaults.tools.is_empty();
    let first_results = turn_defaults.result_host(opts.max_output_bytes);
    let (mounts, providers) = lower::mounts(&opts.mounts, staged_bytes)?;
    let writable_home = lower::root_serves_tmp(opts.root.as_ref(), &opts.grants, &opts.mounts);
    let (root_grant, scratch) = lower::root(opts.root.as_ref())?;
    let mut grants: Vec<_> = root_grant.into_iter().collect();
    grants.extend(lower::grants(&opts.grants));
    let cfg = SessionConfig {
        args: python.session_args(),
        env: opts.env,
        mounts,
        max_memory_bytes: opts.max_memory_bytes,
        default_fuel_limit: opts.max_fuel,
        default_deadline: turn_defaults.deadline,
        default_output: OutputConfig {
            limit_bytes: opts.max_output_bytes,
            ..OutputConfig::default()
        },
        max_file_calls: opts.max_file_calls,
        max_open_files: opts.max_open_files,
        host_door_enabled: opts.on_host_call.is_some() || serves_tools || first_results.is_some(),
        max_host_call_bytes: crate::lower::pre_copy_cap(
            first_results.as_ref(),
            turn_defaults.tool_host(false).as_ref(),
            opts.max_host_call_bytes,
        ),
        yield_oversize_door: serves_tools || first_results.is_some(),
        determinism: opts.determinism.lower(),
        idle_timeout: opts.idle_timeout,
        lifetime: opts.lifetime,
        shutdown_timeout: opts.shutdown_timeout,
        cwd: opts.cwd,
        ..SessionConfig::default()
    };
    let callbacks = Callbacks {
        host: opts.on_host_call,
        providers,
        gate: opts.gate,
        ..Callbacks::default()
    };
    Ok(Opened {
        cfg,
        grants,
        start: opts.snapshot,
        writable_home,
        callbacks,
        turn_defaults,
        judge,
        scratch,
    })
}

/// A handler for the engine's own calls into the host, at a session's opening and its close and
/// while a snapshot is made: what wasiverse answers, and the callbacks for the rest.
fn direct(
    callbacks: &Callbacks,
) -> impl FnMut(u64, HostRequest) -> wasiverse_core::step::HostReply + '_ {
    let setup = HostSetup {
        providers: callbacks.providers.clone(),
        ..HostSetup::default()
    };
    let mut host = HostSide::new(setup, None);
    move |seq, request| host.reply_now(seq, request, callbacks)
}

impl Session {
    pub(crate) fn open(
        wv: &crate::Wasiverse,
        program_name: &str,
        opts: SessionOptions,
    ) -> Result<Self, Error> {
        refuse(wv, lower::Target::Session(program_name), &opts)?;
        let engine = wv.engine_for(&opts.determinism)?;
        let mut opened = lower_session(wv, opts)?;
        let prepared = program::prepare_session_judged(
            engine,
            wv.store(),
            program_name,
            &opened.grants,
            &opened.judge,
            &mut opened.cfg,
            opened.start.as_ref(),
            opened.writable_home,
        )?;
        let machine = engine
            .open_session(prepared.program.pre, opened.cfg, direct(&opened.callbacks))?
            .with_grant_guard(prepared.program.grant_guard);
        Ok(Self {
            machine: SharedMachine::new(machine),
            program: program_name.to_string(),
            manifest: wv.store().manifest().clone(),
            provenance: prepared.provenance,
            snapshot_memory_sha256: opened.start.map(|s| s.origin().memory_sha256.clone()),
            callbacks: opened.callbacks,
            turn_defaults: opened.turn_defaults,
            turn: None,
            _scratch: opened.scratch,
        })
    }

    /// The program's name as the session was opened with it.
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Why the session ended (`closed`, `idle`, `lifetime`, `quit`, `exit`, a trap), or `None`
    /// while it is open. The process's timer ends a session at its idle time or its lifetime,
    /// with no call; [`Session::check`] ends one past its bound at once.
    pub fn ended_reason(&self) -> Option<String> {
        self.machine.with(|m| m.ended().map(str::to_string))
    }

    /// Apply the idle and lifetime bounds now, between turns: a session past one ends here, with
    /// `idle` or `lifetime` as its reason, and its memory goes back at once. Every turn and
    /// snapshot does this first. Returns why the session ended, if it has.
    pub fn check(&mut self) -> Option<String> {
        let between_turns = self.turn.is_none();
        self.machine.with(|m| {
            if between_turns && m.ended().is_none() {
                let _ = m.check_bounds();
            }
            m.ended().map(str::to_string)
        })
    }

    /// The engine's session, for a caller that waits for its end.
    pub(crate) fn shared_machine(&self) -> &SharedMachine {
        &self.machine
    }

    /// The private folder on the host the session sees as `/`, with `root: Some(Root::Private)`;
    /// it is removed when the session is dropped.
    pub fn private_root(&self) -> Option<&std::path::Path> {
        self._scratch.as_ref().map(Scratch::path)
    }

    /// How the program's own shutdown went once the session ended: `finished` when it returned,
    /// `stopped` when it trapped or ran past its bound, `skipped` when it was not run. `None`
    /// while the session is open.
    pub fn shutdown_outcome(&self) -> Option<&'static str> {
        self.machine.with(|m| {
            m.shutdown_outcome().map(|o| match o {
                ShutdownOutcome::Clean => "finished",
                ShutdownOutcome::Trapped(_) => "stopped",
                ShutdownOutcome::Skipped => "skipped",
            })
        })
    }

    /// Run `code` as one turn with this turn's input and limits, and wait for it to end,
    /// answering each event from the session's callbacks and the turn's `on_output`.
    pub fn run(&mut self, code: &str, opts: TurnOptions) -> Result<Completed, Error> {
        let on_output = opts.on_output.clone();
        self.start(code, opts)?;
        let mut callbacks = self.callbacks.clone();
        callbacks.on_output = on_output;
        loop {
            match self.step()? {
                Next::Done(done) => return Ok(done),
                Next::Event(event) => match self.turn.as_mut() {
                    Some((_, host)) => callbacks.serve(event, host)?,
                    None => return Err(invalid("no turn is running in this session")),
                },
            }
        }
    }

    /// Begin a turn that runs `code`, to step by hand with [`Session::step`].
    pub fn start(&mut self, code: &str, opts: TurnOptions) -> Result<(), Error> {
        let limits = crate::options::Limits {
            timeout: opts.timeout.flatten(),
            ..crate::options::Limits::default()
        };
        limits.check()?;
        if self.turn.is_some() {
            return Err(invalid("a turn is already running in this session"));
        }
        let defaults = &self.turn_defaults;
        // A turn cannot outlast its session. The engine stops the program at the session's
        // lifetime; this stops a wait on a gate or a tool there too, which the engine cannot.
        let turn_ends = opts
            .timeout
            .unwrap_or(defaults.deadline)
            .and_then(|d| Instant::now().checked_add(d));
        let deadline_at = match (turn_ends, self.machine.with(|m| m.lifetime_ends_at())) {
            (Some(turn), Some(life)) => Some(turn.min(life)),
            (turn, life) => turn.or(life),
        };
        let stream_cap = opts
            .on_output
            .is_some()
            .then_some(opts.max_output_bytes.unwrap_or(defaults.max_output_bytes));
        let turn = TurnConfig {
            code: code.as_bytes().to_vec(),
            stdin: opts.stdin,
            max_fuel: opts.max_fuel.flatten(),
            deadline: opts.timeout.flatten(),
            output: OutputConfig {
                limit_bytes: opts.max_output_bytes.flatten(),
                keep: opts.output_keep,
                stream_to_host: opts.on_output.is_some(),
            },
            override_fuel: opts.max_fuel.is_some(),
            override_deadline: opts.timeout.is_some(),
            override_output: opts.max_output_bytes.is_some(),
            ..TurnConfig::default()
        };
        let tools = defaults.tool_host(self.callbacks.gate.is_some());
        let results =
            defaults.result_host(opts.max_output_bytes.unwrap_or(defaults.max_output_bytes));
        let running = defaults.running.clone();
        let machine = self.machine.with(|m| m.start_turn_step(turn))?;
        // Every turn sets its own cap, so none is left from the turn before; a turn without
        // results or tools has the session's own limit.
        machine.set_max_host_request_bytes(crate::lower::pre_copy_cap(
            results.as_ref(),
            tools.as_ref(),
            defaults.max_host_call_bytes,
        ));
        let setup = HostSetup {
            deadline_at,
            providers: self.callbacks.providers.clone(),
            stream_cap,
            snapshot_memory_sha256: self.snapshot_memory_sha256.clone(),
            cancel: opts.cancel,
            tools,
            results,
            running,
        };
        let host = HostSide::new(setup, Some(machine.cancel_handle()));
        self.turn = Some((machine, host));
        Ok(())
    }

    /// Run the turn [`Session::start`] began until its next event or its end. A first turn whose
    /// working folder cannot be entered ran no code: it ends the session and is refused with
    /// [`Error::SessionEnded`], the program's one line as the reason.
    pub fn step(&mut self) -> Result<Next, Error> {
        let Some((machine, host)) = self.turn.as_mut() else {
            return Err(invalid("no turn is running in this session"));
        };
        if let Some(event) = host.take_event() {
            return Ok(Next::Event(event));
        }
        loop {
            let reply = host.take_reply()?;
            if let Some(cap) = host.take_door_cap() {
                machine.set_max_host_request_bytes(Some(cap));
            }
            match machine.step(reply) {
                Ok(TurnStep::NeedsHost {
                    seq,
                    request,
                    stdout_bytes_written,
                    stderr_bytes_written,
                }) => {
                    host.written(stdout_bytes_written, stderr_bytes_written);
                    if let Some(event) = host.on_request(seq, request) {
                        return Ok(Next::Event(event));
                    }
                }
                Ok(TurnStep::Yielded) => {}
                Ok(TurnStep::Done(finished)) => {
                    let image = host.snapshot_memory_sha256();
                    let tools = host.tool_record();
                    let kept = host.kept();
                    self.turn = None;
                    let out = self.machine.with(|m| m.finish_turn_step(finished));
                    if out.cwd_not_entered {
                        return Err(Error::SessionEnded {
                            reason: String::from_utf8_lossy(&out.stderr).trim_end().to_string(),
                        });
                    }
                    return Ok(Next::Done(completed(
                        wasiverse_core::step::RunOutput {
                            termination: out.termination,
                            stdout: out.stdout,
                            stderr: out.stderr,
                            stdout_truncated: out.stdout_truncated,
                            stderr_truncated: out.stderr_truncated,
                            stdout_dropped_bytes: out.stdout_dropped_bytes,
                            stderr_dropped_bytes: out.stderr_dropped_bytes,
                            fuel_used: out.fuel_used,
                            peak_memory_bytes: out.peak_memory_bytes,
                            file_record: out.file_record,
                        },
                        image,
                        tools,
                        kept,
                    )));
                }
                Err(e) => {
                    self.turn = None;
                    self.machine.with(|m| m.abort_in_flight_turn("error"));
                    return Err(e.into());
                }
            }
        }
    }

    /// Answer the event the last step returned.
    pub fn answer(&mut self, answer: Answer) -> Result<(), Error> {
        match self.turn.as_mut() {
            Some((_, host)) => host.answer(answer),
            None => match self.ended_reason() {
                Some(reason) => Err(Error::SessionEnded { reason }),
                None => Err(invalid("no turn is running in this session")),
            },
        }
    }

    /// The tool calls this session's turns answered without waiting for and that have not
    /// ended, counted across its turns. A caller that answers a call [`Answer::Timeout`] or
    /// [`Answer::Cancelled`] says here when it ends.
    pub fn running_calls(&self) -> crate::tools::RunningCalls {
        self.turn_defaults.running.clone()
    }

    /// How long the caller may wait on the gate or the tool the last step handed out, as
    /// [`crate::Run::wait_limit`] says.
    pub fn wait_limit(&self) -> Option<std::time::Duration> {
        self.turn.as_ref().and_then(|(_, host)| host.wait_limit())
    }

    /// Save the live session's memory between two turns as a snapshot, for a session or a run of
    /// the same program to start from. A program whose catalog entry has no snapshots is
    /// refused by name, and so is a session with a file left open.
    pub fn snapshot(&mut self) -> Result<Snapshot, Error> {
        if self.turn.is_some() {
            return Err(invalid("a turn is running; snapshot between turns"));
        }
        if let Some(refused) =
            program::snapshot_refusal(&self.manifest, &self.program, SnapshotUse::Snapshot)
        {
            return Err(refused);
        }
        let provenance = SnapshotProvenance {
            made_at: program::utc_now(),
            ..self.provenance.clone()
        };
        Ok(Snapshot::of(
            self.machine.with(|m| m.checkpoint(provenance))?,
        ))
    }

    /// End the session, running the program's own shutdown within the session's bound.
    pub fn close(&mut self) {
        let in_turn = self.turn.take().is_some();
        let callbacks = self.callbacks.clone();
        self.machine.with(|m| {
            if in_turn {
                m.abort_in_flight_turn("closed");
            }
            m.close_with_handler(&mut direct(&callbacks));
        });
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.ended_reason().is_none() {
            self.close();
        }
    }
}

/// Run `code` in a new session of `name` and keep its memory as a snapshot.
pub(crate) fn make_snapshot(
    wv: &crate::Wasiverse,
    name: &str,
    code: &str,
    opts: SessionOptions,
) -> Result<Snapshot, Error> {
    let entry = refuse(wv, lower::Target::Snapshot(name, Some(code)), &opts)?;
    if entry.name != "python" {
        return snapshot_after_a_turn(wv, name, code, opts);
    }
    let engine = wv.engine_for(&opts.determinism)?;
    let mut opened = lower_session(wv, opts)?;
    let prepared = program::prepare_session_judged(
        engine,
        wv.store(),
        name,
        &opened.grants,
        &opened.judge,
        &mut opened.cfg,
        opened.start.as_ref(),
        opened.writable_home,
    )?;
    let provenance = SnapshotProvenance {
        made_at: program::utc_now(),
        ..prepared.provenance
    };
    let _guard = prepared.program.grant_guard;
    let made = engine.prepare_snapshot(
        prepared.program.pre,
        opened.cfg,
        code,
        provenance,
        direct(&opened.callbacks),
    )?;
    drop(opened.scratch);
    Ok(Snapshot::of(made))
}

/// A program with no start step of its own for snapshots runs `code` as a session's first turn,
/// and the session is saved after it. Code that exits with a failure or traps is refused, as the
/// start step's would be.
fn snapshot_after_a_turn(
    wv: &crate::Wasiverse,
    name: &str,
    code: &str,
    opts: SessionOptions,
) -> Result<Snapshot, Error> {
    let mut session = Session::open(wv, name, opts)?;
    let done = session.run(code, TurnOptions::default())?;
    let failed = |reason: &str, message: String| Error::SnapshotFailed {
        reason: reason.to_string(),
        message,
        completed: Some(Box::new(crate::error::SnapshotOutput {
            stdout: done.stdout.clone(),
            stderr: done.stderr.clone(),
            exit_code: done.exit_code,
            stopped: done.stopped.clone(),
        })),
    };
    if let Some(trap) = &done.stopped {
        return Err(failed("stopped", format!("the code was stopped: {trap}")));
    }
    if let Some(rc) = done.exit_code.filter(|rc| *rc != 0) {
        let detail = String::from_utf8_lossy(&done.stderr);
        let last = detail.lines().rev().find(|l| !l.trim().is_empty());
        let message = match last {
            Some(line) => format!("the code exited with status {rc}: {}", line.trim()),
            None => format!("the code exited with status {rc}"),
        };
        return Err(failed("exit", message));
    }
    session.snapshot()
}
