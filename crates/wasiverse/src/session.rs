#![forbid(unsafe_code)]
//! Sessions of catalogue programs at the front door: one live instance a program keeps across
//! turns, its snapshots, and the sessions that start from them.

use crate::drive::{Answer, Callbacks, HostSetup, HostSide, Next, completed};
use crate::error::{Error, Feature, SnapshotUse};
use crate::front_door::Completed;
use crate::lower::{self, PythonOptions, Scratch};
use crate::options::{SessionOptions, TurnOptions, invalid};
use crate::program;
use std::time::Instant;
use wasiverse_core::config::{OutputConfig, SessionConfig};
use wasiverse_core::session::{
    SessionMachine, ShutdownOutcome, TurnConfig, TurnStep, TurnStepMachine,
};
use wasiverse_core::snapshot::{Snapshot, SnapshotProvenance};
use wasiverse_core::step::HostRequest;
use wasiverse_manifest::CatalogManifest;

/// A catalogue program kept alive across turns, opened by [`crate::Wasiverse::open_session`].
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
    machine: SessionMachine,
    program: String,
    manifest: CatalogManifest,
    provenance: SnapshotProvenance,
    image_sha256: Option<String>,
    callbacks: Callbacks,
    /// Each turn's limits when the turn sets none of its own.
    turn_defaults: TurnDefaults,
    turn: Option<(TurnStepMachine, HostSide)>,
    _scratch: Option<Scratch>,
}

/// The session's own limits for its turns.
#[derive(Clone, Copy)]
struct TurnDefaults {
    deadline: Option<std::time::Duration>,
    output_bytes: Option<usize>,
}

/// A session's options, lowered for the engine.
struct Opened {
    cfg: SessionConfig,
    grants: Vec<wasiverse_core::config::HostGrant>,
    start: Option<Snapshot>,
    writable_home: bool,
    callbacks: Callbacks,
    scratch: Option<Scratch>,
}

fn lower_session(wv: &crate::Wasiverse, name: &str, opts: SessionOptions) -> Result<Opened, Error> {
    let entry = program::resolve(wv.store().manifest(), name)?;
    let python = PythonOptions {
        import_path: &opts.import_path,
        local_imports: opts.local_imports,
    };
    python.check(wv.store(), &entry, &opts.grants, &opts.mounts, &[])?;
    let (mounts, providers) = lower::mounts(&opts.mounts)?;
    let writable_home = lower::root_serves_tmp(opts.root.as_ref(), &opts.grants, &opts.mounts);
    let (root_grant, scratch) = lower::root(opts.root.as_ref())?;
    let mut grants: Vec<_> = root_grant.into_iter().collect();
    grants.extend(lower::grants(&opts.grants));
    let cfg = SessionConfig {
        args: python.session_args(),
        env: opts.env,
        mounts,
        memory_bytes: opts.memory_bytes,
        default_fuel_limit: opts.fuel_limit,
        default_deadline: opts.deadline,
        default_output: OutputConfig {
            limit_bytes: opts.output_bytes,
            ..OutputConfig::default()
        },
        max_file_calls: opts.max_file_calls,
        max_open_files: opts.max_open_files,
        host_door_enabled: opts.host.is_some(),
        max_host_request_bytes: opts.max_host_request_bytes,
        determinism: opts.determinism.lower(),
        idle_timeout: opts.idle,
        lifetime: opts.lifetime,
        shutdown_timeout: opts.shutdown,
        cwd: opts.cwd,
        ..SessionConfig::default()
    };
    let callbacks = Callbacks {
        host: opts.host,
        on_output: None,
        providers,
    };
    Ok(Opened {
        cfg,
        grants,
        start: opts.snapshot,
        writable_home,
        callbacks,
        scratch,
    })
}

/// A handler for the engine's own calls into the host, at a session's opening and its close and
/// while a snapshot is made: what the front door answers, and the callbacks for the rest.
fn direct(
    callbacks: &Callbacks,
) -> impl FnMut(u64, HostRequest) -> wasiverse_core::step::HostReply + '_ {
    let setup = HostSetup {
        deadline_at: None,
        providers: callbacks.providers.clone(),
        stream_cap: None,
        image_sha256: None,
        cancel: None,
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
        let mut opened = lower_session(wv, program_name, opts)?;
        let prepared = program::prepare_session_judged(
            wv.engine(),
            wv.store(),
            program_name,
            &opened.grants,
            &Default::default(),
            &mut opened.cfg,
            opened.start.as_ref(),
            opened.writable_home,
        )?;
        let turn_defaults = TurnDefaults {
            deadline: opened.cfg.default_deadline,
            output_bytes: opened.cfg.default_output.limit_bytes,
        };
        let machine = wv
            .engine()
            .open_session(prepared.program.pre, opened.cfg, direct(&opened.callbacks))?
            .with_grant_guard(prepared.program.grant_guard);
        Ok(Self {
            machine,
            program: program_name.to_string(),
            manifest: wv.store().manifest().clone(),
            provenance: prepared.provenance,
            image_sha256: opened.start.map(|s| s.origin().image_sha256.clone()),
            callbacks: opened.callbacks,
            turn_defaults,
            turn: None,
            _scratch: opened.scratch,
        })
    }

    /// The program's name as the session was opened with it.
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Why the session ended (`closed`, `idle`, `lifetime`, `quit`, `exit`, a trap), or `None`
    /// while it is open.
    pub fn ended(&self) -> Option<&str> {
        self.machine.ended()
    }

    /// How the program's own shutdown went once the session ended: `finished` when it returned,
    /// `stopped` when it trapped or ran past its bound, `skipped` when it was not run. `None`
    /// while the session is open.
    pub fn shutdown_outcome(&self) -> Option<&'static str> {
        self.machine.shutdown_outcome().map(|o| match o {
            ShutdownOutcome::Clean => "finished",
            ShutdownOutcome::Trapped(_) => "stopped",
            ShutdownOutcome::Skipped => "skipped",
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
                Next::Event(event) => {
                    if let Some(answer) = callbacks.answer(event) {
                        self.answer(answer)?;
                    }
                }
            }
        }
    }

    /// Begin a turn that runs `code`, to step by hand with [`Session::step`].
    pub fn start(&mut self, code: &str, opts: TurnOptions) -> Result<(), Error> {
        if self.turn.is_some() {
            return Err(invalid("a turn is already running in this session"));
        }
        let defaults = self.turn_defaults;
        let deadline_at = opts
            .deadline
            .unwrap_or(defaults.deadline)
            .and_then(|d| Instant::now().checked_add(d));
        let stream_cap = opts
            .on_output
            .is_some()
            .then_some(opts.output_bytes.unwrap_or(defaults.output_bytes));
        let turn = TurnConfig {
            code: code.as_bytes().to_vec(),
            stdin: opts.stdin,
            fuel_limit: opts.fuel_limit.flatten(),
            deadline: opts.deadline.flatten(),
            output: OutputConfig {
                limit_bytes: opts.output_bytes.flatten(),
                keep: opts.output_keep,
                stream_to_host: opts.on_output.is_some(),
            },
            override_fuel: opts.fuel_limit.is_some(),
            override_deadline: opts.deadline.is_some(),
            override_output: opts.output_bytes.is_some(),
            ..TurnConfig::default()
        };
        let machine = self.machine.start_turn_step(turn)?;
        let setup = HostSetup {
            deadline_at,
            providers: self.callbacks.providers.clone(),
            stream_cap,
            image_sha256: self.image_sha256.clone(),
            cancel: opts.cancel,
        };
        let host = HostSide::new(setup, Some(machine.cancel_handle()));
        self.turn = Some((machine, host));
        Ok(())
    }

    /// Run the turn [`Session::start`] began until its next event or its end.
    pub fn step(&mut self) -> Result<Next, Error> {
        let Some((machine, host)) = self.turn.as_mut() else {
            return Err(invalid("no turn is running in this session"));
        };
        loop {
            let reply = host.take_reply()?;
            match machine.step(reply) {
                Ok(TurnStep::NeedsHost { seq, request, .. }) => {
                    if let Some(event) = host.on_request(seq, request) {
                        return Ok(Next::Event(event));
                    }
                }
                Ok(TurnStep::Yielded) => {}
                Ok(TurnStep::Done(finished)) => {
                    let image = host.image_sha256();
                    self.turn = None;
                    let out = self.machine.finish_turn_step(finished);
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
                    )));
                }
                Err(e) => {
                    self.turn = None;
                    self.machine.abort_in_flight_turn("error");
                    return Err(e.into());
                }
            }
        }
    }

    /// Answer the event the last step returned.
    pub fn answer(&mut self, answer: Answer) -> Result<(), Error> {
        match self.turn.as_mut() {
            Some((_, host)) => host.answer(answer),
            None => Err(invalid("no turn is running in this session")),
        }
    }

    /// Save the live session's memory between two turns as a snapshot, for a session or a run of
    /// the same program to start from. A program whose catalogue entry has no snapshots is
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
        Ok(self.machine.checkpoint(provenance)?)
    }

    /// End the session, running the program's own shutdown within the session's bound.
    pub fn close(&mut self) {
        if self.turn.take().is_some() {
            self.machine.abort_in_flight_turn("closed");
        }
        let callbacks = self.callbacks.clone();
        self.machine.close_with_handler(&mut direct(&callbacks));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.machine.ended().is_none() {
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
    let entry = program::resolve(wv.store().manifest(), name)?;
    if !entry.supports_snapshots {
        return Err(Error::NotSupported {
            program: name.to_string(),
            feature: Feature::Snapshots {
                use_: SnapshotUse::Snapshot,
                with: program::programs_with(wv.store().manifest(), |e| e.supports_snapshots),
            },
        });
    }
    if entry.name != "python" {
        return snapshot_after_a_turn(wv, name, code, opts);
    }
    let mut opened = lower_session(wv, name, opts)?;
    let prepared = program::prepare_session_judged(
        wv.engine(),
        wv.store(),
        name,
        &opened.grants,
        &Default::default(),
        &mut opened.cfg,
        opened.start.as_ref(),
        opened.writable_home,
    )?;
    let provenance = SnapshotProvenance {
        made_at: program::utc_now(),
        ..prepared.provenance
    };
    let _guard = prepared.program.grant_guard;
    let made = wv.engine().prepare_snapshot(
        prepared.program.pre,
        opened.cfg,
        code,
        provenance,
        direct(&opened.callbacks),
    )?;
    drop(opened.scratch);
    Ok(made)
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
        stdout: done.stdout.clone(),
        stderr: done.stderr.clone(),
    };
    if let Some(trap) = &done.trapped {
        return Err(failed("trapped", format!("the code was stopped: {trap}")));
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
