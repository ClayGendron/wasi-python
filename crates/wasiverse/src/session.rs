#![forbid(unsafe_code)]
//! Sessions of catalogue programs at the front door: one live instance a program keeps across
//! turns, its checkpoints, and the forks that start from them.

use crate::error::{Error, SnapshotUse};
use crate::front_door::Completed;
use crate::program;
use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use wasiverse_core::config::{Defaults, HostGrant, OutputConfig, SessionConfig};
use wasiverse_core::session::{SessionMachine, TurnConfig, TurnStep};
use wasiverse_core::snapshot::{Snapshot, SnapshotProvenance};
use wasiverse_core::step::{HostReply, HostRequest, sleep_bounded};
use wasiverse_manifest::CatalogManifest;

/// What a session may use and how far each turn may go. The default is a run's, with a session's
/// own bounds: it ends after 15 minutes with no turn, and has no age limit.
#[derive(Debug, Clone)]
pub struct SessionOptions {
    /// The guest's environment.
    pub env: BTreeMap<String, String>,
    /// Host folders the guest may see, read-only unless a grant says writable.
    pub grants: Vec<HostGrant>,
    /// The folder the guest starts in: an absolute guest path a grant serves.
    pub cwd: Option<String>,
    /// Memory limit in bytes; `None` for none.
    pub memory_bytes: Option<usize>,
    /// Each turn's wall-clock limit; `None` for none.
    pub deadline: Option<Duration>,
    /// Each turn's instruction budget; `None` for none.
    pub fuel_limit: Option<u64>,
    /// Bytes kept of each output stream of a turn; `None` for no limit.
    pub output_bytes: Option<usize>,
    /// File calls allowed in a turn; `None` for no limit.
    pub max_file_calls: Option<u64>,
    /// Files open at once; `None` for no limit.
    pub max_open_files: Option<usize>,
    /// How long the session may go with no turn before it ends; `None` for no bound.
    pub idle: Option<Duration>,
    /// How long the session may live from its opening; `None` for no bound.
    pub lifetime: Option<Duration>,
    /// How long the program's own shutdown may take at a close.
    pub shutdown: Duration,
    /// A checkpoint to start from: the session is a fork of the session that made it.
    pub snapshot: Option<Snapshot>,
}

impl Default for SessionOptions {
    fn default() -> Self {
        let d = Defaults::default();
        Self {
            env: BTreeMap::new(),
            grants: Vec::new(),
            cwd: None,
            memory_bytes: d.memory_bytes,
            deadline: d.deadline_s.map(Duration::from_secs_f64),
            fuel_limit: d.fuel_limit,
            output_bytes: d.output_bytes,
            max_file_calls: d.max_file_calls,
            max_open_files: d.max_open_files,
            idle: d.session_idle_s.map(Duration::from_secs_f64),
            lifetime: d.session_lifetime_s.map(Duration::from_secs_f64),
            shutdown: Duration::from_secs_f64(d.session_shutdown_s),
            snapshot: None,
        }
    }
}

/// One turn's own input and limits. A limit left `None` is the session's; `Some(None)` lifts it
/// for this turn.
#[derive(Debug, Clone, Default)]
pub struct TurnOptions {
    /// The bytes the turn reads on standard input.
    pub stdin: Vec<u8>,
    pub deadline: Option<Option<Duration>>,
    pub fuel_limit: Option<Option<u64>>,
    pub output_bytes: Option<Option<usize>>,
}

/// A catalogue program kept alive across turns, opened by [`crate::Wasiverse::open_session`].
///
/// ```no_run
/// use wasiverse::{SessionOptions, Wasiverse};
///
/// let wv = Wasiverse::new()?;
/// let mut base = wv.open_session("python", SessionOptions::default())?;
/// base.run("import json\nseen = [1]")?;
/// let image = base.checkpoint()?;
/// let fork = SessionOptions { snapshot: Some(image), ..SessionOptions::default() };
/// let mut agent = wv.open_session("python", fork)?;
/// assert_eq!(agent.run("print(json.dumps(seen))")?.stdout, b"[1]\n");
/// # Ok::<(), wasiverse::Error>(())
/// ```
pub struct Session {
    machine: SessionMachine,
    program: String,
    manifest: CatalogManifest,
    provenance: SnapshotProvenance,
}

impl Session {
    pub(crate) fn open(
        wv: &crate::Wasiverse,
        program_name: &str,
        opts: SessionOptions,
    ) -> Result<Self, Error> {
        let (mut cfg, grants, start) = session_config(opts);
        let prepared = program::prepare_session_judged(
            wv.engine(),
            wv.store(),
            program_name,
            &grants,
            &Default::default(),
            &mut cfg,
            start.as_ref(),
        )?;
        let machine = wv
            .engine()
            .open_session(prepared.program.pre, cfg, program::command_reply)?
            .with_grant_guard(prepared.program.grant_guard);
        Ok(Self {
            machine,
            program: program_name.to_string(),
            manifest: wv.store().manifest().clone(),
            provenance: prepared.provenance,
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

    /// Run `code` as one turn, with the session's limits and no standard input.
    pub fn run(&mut self, code: &str) -> Result<Completed, Error> {
        self.run_with(code, TurnOptions::default())
    }

    /// Run `code` as one turn, with this turn's standard input and limits.
    pub fn run_with(&mut self, code: &str, opts: TurnOptions) -> Result<Completed, Error> {
        let deadline_at = opts
            .deadline
            .flatten()
            .and_then(|d| Instant::now().checked_add(d));
        let turn = TurnConfig {
            code: code.as_bytes().to_vec(),
            stdin: opts.stdin,
            fuel_limit: opts.fuel_limit.flatten(),
            deadline: opts.deadline.flatten(),
            output: OutputConfig {
                limit_bytes: opts.output_bytes.flatten(),
                ..OutputConfig::default()
            },
            override_fuel: opts.fuel_limit.is_some(),
            override_deadline: opts.deadline.is_some(),
            override_output: opts.output_bytes.is_some(),
            ..TurnConfig::default()
        };
        let mut machine = self.machine.start_turn_step(turn)?;
        let cancel = machine.cancel_handle();
        let mut reply: Option<HostReply> = None;
        let finished = loop {
            match machine.step(reply.take()) {
                Ok(TurnStep::NeedsHost { seq, request, .. }) => {
                    reply = Some(match request {
                        HostRequest::Sleep { duration_ns } => {
                            sleep_bounded(duration_ns, deadline_at, &cancel);
                            HostReply::Slept { seq }
                        }
                        other => program::command_reply(seq, other),
                    });
                }
                Ok(TurnStep::Yielded) => {}
                Ok(TurnStep::Done(done)) => break done,
                Err(e) => {
                    drop(machine);
                    self.machine.abort_in_flight_turn("error");
                    return Err(e.into());
                }
            }
        };
        let out = self.machine.finish_turn_step(finished);
        Ok(Completed {
            exit_code: out.termination.exit_code(),
            trapped: out.termination.trapped_string(),
            stdout: out.stdout,
            stderr: out.stderr,
            fuel_used: out.fuel_used,
        })
    }

    /// Capture the live session's memory between two turns as a starting image, for a session or
    /// a run of the same program to start from. A program whose catalogue entry has no snapshots
    /// is refused by name, and so is a session with a file left open.
    pub fn checkpoint(&mut self) -> Result<Snapshot, Error> {
        if let Some(refused) =
            program::snapshot_refusal(&self.manifest, &self.program, SnapshotUse::Checkpoint)
        {
            return Err(refused);
        }
        let provenance = SnapshotProvenance {
            made_at: utc_now(),
            ..self.provenance.clone()
        };
        Ok(self.machine.checkpoint(provenance)?)
    }

    /// End the session, running the program's own shutdown within the session's bound.
    pub fn close(&mut self) {
        self.machine.close();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.machine.ended().is_none() {
            self.machine.close();
        }
    }
}

fn session_config(opts: SessionOptions) -> (SessionConfig, Vec<HostGrant>, Option<Snapshot>) {
    let cfg = SessionConfig {
        env: opts.env,
        memory_bytes: opts.memory_bytes,
        default_fuel_limit: opts.fuel_limit,
        default_deadline: opts.deadline,
        default_output: OutputConfig {
            limit_bytes: opts.output_bytes,
            ..OutputConfig::default()
        },
        max_file_calls: opts.max_file_calls,
        max_open_files: opts.max_open_files,
        idle_timeout: opts.idle,
        lifetime: opts.lifetime,
        shutdown_timeout: opts.shutdown,
        cwd: opts.cwd,
        ..SessionConfig::default()
    };
    (cfg, opts.grants, opts.snapshot)
}

/// The time now, in UTC, as a checkpoint records it: `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc_from_unix(secs)
}

fn utc_from_unix(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Days since 1970-01-01 to a civil date, by the proleptic Gregorian calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checkpoint_time_is_written_in_utc() {
        assert_eq!(utc_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_from_unix(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc_from_unix(1_797_551_999), "2026-12-17T23:59:59Z");
    }
}
