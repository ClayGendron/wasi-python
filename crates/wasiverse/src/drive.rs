#![forbid(unsafe_code)]
//! The front door's loop. The engine stops a program at each request it cannot answer alone; the
//! front door answers what it can (sleeps within the deadline, collected output, memory and zip
//! mounts, the clocks and random bytes its determinism settings fix) and hands the caller only
//! what needs the caller's code, as an [`Event`].
//!
//! A run can be stepped by hand: [`Run::step`] runs the program until the next event or its end,
//! and [`Run::answer`] gives the answer to the event that needs one. Nothing is borrowed, so a
//! binding may step on one thread and answer on another. [`Run::finish`] answers each event from
//! the callbacks the options hold, which is what a blocking run does.

use crate::error::Error;
use crate::front_door::Completed;
use crate::lower::{ProviderTable, Scratch};
use crate::options::{CancelHandle, OnOutput, OutputChunk, OutputStream, RawHost, invalid};
use std::time::Instant;
use wasiverse_core::grants::ActiveGrantGuard;
use wasiverse_core::step::{
    CancelHandle as EngineCancel, HostReply, HostRequest, RunOutput, Step, StepMachine,
    sleep_bounded,
};
use wasiverse_wasi_p1::{Errno, FsError, FsReply, FsRequest};

/// Something the program asked for that the caller's code answers.
///
/// Tool calls and the gate will join this list when tools come to the Rust library; a `match`
/// on it keeps a wildcard arm.
#[derive(Debug)]
#[non_exhaustive]
pub enum Event {
    /// The program sent a raw request. Answer with [`Answer::Raw`].
    Raw { request: Vec<u8> },
    /// A file operation under a mount the caller serves, by the mount's `sandbox_path`. Answer
    /// with [`Answer::File`].
    File { mount: String, request: FsRequest },
    /// Output as it was written, when the options ask for it with `on_output`. It needs no answer.
    Output(OutputChunk),
}

/// The caller's answer to an [`Event`].
#[derive(Debug)]
#[non_exhaustive]
pub enum Answer {
    /// The bytes the program reads back, or `None` to tell it the host failed.
    Raw(Option<Vec<u8>>),
    /// The result of a file operation.
    File(Result<FsReply, FsError>),
}

/// What a step came to: an event for the caller, or the end.
#[derive(Debug)]
pub enum Next {
    Event(Event),
    Done(Completed),
}

/// The callbacks a blocking run answers events with.
#[derive(Clone, Default)]
pub(crate) struct Callbacks {
    pub(crate) host: Option<RawHost>,
    pub(crate) on_output: Option<OnOutput>,
    pub(crate) providers: ProviderTable,
}

impl Callbacks {
    /// The answer to `event`, or `None` for one that needs none.
    pub(crate) fn answer(&self, event: Event) -> Option<Answer> {
        match event {
            Event::Output(chunk) => {
                if let Some(cb) = &self.on_output {
                    (cb.0)(&chunk);
                }
                None
            }
            Event::Raw { request } => Some(Answer::Raw(
                self.host.as_ref().and_then(|h| (h.0)(&request)),
            )),
            Event::File { mount, request } => {
                Some(Answer::File(match self.providers.provider_at(&mount) {
                    Some(p) => p.serve(request),
                    None => Err(FsError::errno(Errno::NoSys)),
                }))
            }
        }
    }
}

/// Which answer an event waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waiting {
    Raw,
    File,
}

/// Output delivered as it is written, cut at the stream's byte limit as the collected output is.
struct Relay {
    cap: Option<usize>,
    written: [usize; 2],
    cut: [bool; 2],
}

impl Relay {
    fn chunk(&mut self, stream: OutputStream, data: Vec<u8>) -> Option<OutputChunk> {
        let i = usize::from(stream == OutputStream::Stderr);
        let before = self.written[i];
        let after = before.saturating_add(data.len());
        self.written[i] = after;
        let Some(cap) = self.cap else {
            return (!data.is_empty()).then_some(OutputChunk {
                stream,
                data,
                cut: false,
            });
        };
        let room = cap.saturating_sub(before);
        let cut = after > cap && !self.cut[i];
        if room == 0 && !cut {
            return None;
        }
        self.cut[i] |= cut;
        let mut data = data;
        data.truncate(room);
        Some(OutputChunk { stream, data, cut })
    }
}

/// The part of the loop a run and a session's turn share: answering what the front door can,
/// and keeping the one event that waits for the caller.
pub(crate) struct HostSide {
    deadline_at: Option<Instant>,
    engine_cancel: Option<EngineCancel>,
    providers: ProviderTable,
    relay: Option<Relay>,
    waiting: Option<(u64, Waiting)>,
    reply: Option<HostReply>,
    image_sha256: Option<String>,
    cancel: Option<(CancelHandle, u64)>,
}

/// What a [`HostSide`] starts from.
pub(crate) struct HostSetup {
    pub(crate) deadline_at: Option<Instant>,
    pub(crate) providers: ProviderTable,
    pub(crate) stream_cap: Option<Option<usize>>,
    pub(crate) image_sha256: Option<String>,
    pub(crate) cancel: Option<CancelHandle>,
}

impl HostSide {
    /// The loop's host side; with no `engine_cancel`, a sleep is answered at once.
    pub(crate) fn new(setup: HostSetup, engine_cancel: Option<EngineCancel>) -> Self {
        let cancel = match (setup.cancel, &engine_cancel) {
            (Some(c), Some(engine)) => {
                let id = c.attach(engine.clone());
                Some((c, id))
            }
            _ => None,
        };
        Self {
            deadline_at: setup.deadline_at,
            engine_cancel,
            providers: setup.providers,
            relay: setup.stream_cap.map(|cap| Relay {
                cap,
                written: [0; 2],
                cut: [false; 2],
            }),
            waiting: None,
            reply: None,
            image_sha256: setup.image_sha256,
            cancel,
        }
    }

    pub(crate) fn engine_cancel(&self) -> Option<&EngineCancel> {
        self.engine_cancel.as_ref()
    }

    pub(crate) fn image_sha256(&self) -> Option<String> {
        self.image_sha256.clone()
    }

    /// The reply the engine resumes with. A step while an event waits for its answer is refused.
    pub(crate) fn take_reply(&mut self) -> Result<Option<HostReply>, Error> {
        if self.waiting.is_some() {
            return Err(invalid("answer the last event before the next step"));
        }
        Ok(self.reply.take())
    }

    /// Answer `request` here when the front door can; otherwise the event the caller answers.
    pub(crate) fn on_request(&mut self, seq: u64, request: HostRequest) -> Option<Event> {
        let (reply, event) = match request {
            HostRequest::Sleep { duration_ns } => {
                if let Some(cancel) = &self.engine_cancel {
                    sleep_bounded(duration_ns, self.deadline_at, cancel);
                }
                (Some(HostReply::Slept { seq }), None)
            }
            HostRequest::OutputFlush { stream, bytes } => {
                let chunk = self.relay.as_mut().and_then(|r| r.chunk(stream, bytes));
                let flushed = HostReply::OutputFlushed {
                    seq,
                    broken_pipe: false,
                };
                (Some(flushed), chunk.map(Event::Output))
            }
            HostRequest::ToolCall { frame } => {
                self.waiting = Some((seq, Waiting::Raw));
                (None, Some(Event::Raw { request: frame }))
            }
            HostRequest::ToolCallOversize { .. } => {
                let refused = HostReply::ToolCall {
                    seq,
                    response: None,
                };
                (Some(refused), None)
            }
            HostRequest::ClockTimeGet { .. } => (
                Some(HostReply::ClockTime {
                    seq,
                    result: Err(Errno::NoSys),
                }),
                None,
            ),
            HostRequest::RandomGet { .. } => (
                Some(HostReply::RandomBytes {
                    seq,
                    result: Err(Errno::NoSys),
                }),
                None,
            ),
            HostRequest::Fs(request) => match self.providers.path_of(mount_of(&request)) {
                Some(mount) => {
                    self.waiting = Some((seq, Waiting::File));
                    let mount = mount.to_string();
                    (None, Some(Event::File { mount, request }))
                }
                None => (
                    Some(HostReply::Fs {
                        seq,
                        result: Err(FsError::errno(Errno::NoSys)),
                    }),
                    None,
                ),
            },
        };
        self.reply = reply;
        event
    }

    /// The reply to `request` with no caller in between: what the front door answers, and what
    /// `callbacks` answer of the rest. A maker of snapshots, which the engine drives, uses it.
    pub(crate) fn reply_now(
        &mut self,
        seq: u64,
        request: HostRequest,
        callbacks: &Callbacks,
    ) -> HostReply {
        if let Some(event) = self.on_request(seq, request)
            && let Some(answer) = callbacks.answer(event)
        {
            let _ = self.answer(answer);
        }
        self.waiting = None;
        self.reply.take().unwrap_or(HostReply::ToolCall {
            seq,
            response: None,
        })
    }

    pub(crate) fn answer(&mut self, answer: Answer) -> Result<(), Error> {
        let reply = match (self.waiting, answer) {
            (Some((seq, Waiting::Raw)), Answer::Raw(response)) => {
                HostReply::ToolCall { seq, response }
            }
            (Some((seq, Waiting::File)), Answer::File(result)) => HostReply::Fs { seq, result },
            (None, _) => return Err(invalid("no event waits for an answer")),
            (Some(_), _) => return Err(invalid("the answer is not of the event's kind")),
        };
        self.waiting = None;
        self.reply = Some(reply);
        Ok(())
    }
}

impl Drop for HostSide {
    fn drop(&mut self) {
        if let Some((handle, id)) = self.cancel.take() {
            handle.detach(id);
        }
    }
}

fn mount_of(request: &FsRequest) -> u32 {
    match request {
        FsRequest::Open { mount_id, .. }
        | FsRequest::ReadAt { mount_id, .. }
        | FsRequest::Write { mount_id, .. }
        | FsRequest::SetSize { mount_id, .. }
        | FsRequest::SetFlags { mount_id, .. }
        | FsRequest::StatHandle { mount_id, .. }
        | FsRequest::Sync { mount_id, .. }
        | FsRequest::Close { mount_id, .. }
        | FsRequest::ReaddirPage { mount_id, .. }
        | FsRequest::StatPath { mount_id, .. }
        | FsRequest::Mkdir { mount_id, .. }
        | FsRequest::Unlink { mount_id, .. }
        | FsRequest::Rmdir { mount_id, .. }
        | FsRequest::Rename { mount_id, .. }
        | FsRequest::SetTimes { mount_id, .. }
        | FsRequest::Readlink { mount_id, .. }
        | FsRequest::Symlink { mount_id, .. }
        | FsRequest::Link { mount_id, .. } => *mount_id,
    }
}

/// A run in progress, made by [`crate::Wasiverse::start`] or [`crate::Wasiverse::start_wasm`].
/// It owns all it needs, so it may move between threads.
pub struct Run {
    machine: StepMachine,
    host: HostSide,
    callbacks: Callbacks,
    done: bool,
    _scratch: Option<Scratch>,
}

impl Run {
    pub(crate) fn new(
        machine: StepMachine,
        grant_guard: Option<ActiveGrantGuard>,
        setup: HostSetup,
        callbacks: Callbacks,
        scratch: Option<Scratch>,
    ) -> Self {
        let machine = match grant_guard {
            Some(guard) => machine.with_grant_guard(guard),
            None => machine,
        };
        let host = HostSide::new(setup, Some(machine.cancel_handle()));
        Self {
            machine,
            host,
            callbacks,
            done: false,
            _scratch: scratch,
        }
    }

    /// Run the program until it asks for something the caller answers, or until it ends.
    pub fn step(&mut self) -> Result<Next, Error> {
        if self.done {
            return Err(invalid("the run has ended"));
        }
        loop {
            let reply = self.host.take_reply()?;
            let step = self.machine.step(reply).inspect_err(|_| self.done = true)?;
            match step {
                Step::NeedsHost { seq, request, .. } => {
                    if let Some(event) = self.host.on_request(seq, request) {
                        return Ok(Next::Event(event));
                    }
                }
                Step::Yielded { .. } => {}
                Step::Done(out) => {
                    self.done = true;
                    return Ok(Next::Done(completed(out, self.host.image_sha256())));
                }
            }
        }
    }

    /// Answer the event the last step returned.
    pub fn answer(&mut self, answer: Answer) -> Result<(), Error> {
        self.host.answer(answer)
    }

    /// A handle that stops this run from another thread.
    pub fn cancel_handle(&self) -> CancelHandle {
        let handle = CancelHandle::new();
        if let Some(engine) = self.host.engine_cancel() {
            handle.attach(engine.clone());
        }
        handle
    }

    /// Run to the end, answering each event from the callbacks the options held.
    pub fn finish(mut self) -> Result<Completed, Error> {
        loop {
            match self.step()? {
                Next::Done(done) => return Ok(done),
                Next::Event(event) => {
                    if let Some(answer) = self.callbacks.answer(event) {
                        self.answer(answer)?;
                    }
                }
            }
        }
    }
}

pub(crate) fn completed(out: RunOutput, image_sha256: Option<String>) -> Completed {
    let mut truncated = Vec::new();
    if out.stdout_truncated {
        truncated.push(OutputStream::Stdout);
    }
    if out.stderr_truncated {
        truncated.push(OutputStream::Stderr);
    }
    Completed {
        exit_code: out.termination.exit_code(),
        trapped: out.termination.trapped_string(),
        stdout: out.stdout,
        stderr: out.stderr,
        fuel_used: out.fuel_used,
        truncated,
        image_sha256,
        files: out.file_record,
    }
}
