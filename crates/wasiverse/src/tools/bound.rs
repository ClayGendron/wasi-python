#![forbid(unsafe_code)]
//! A blocking run's tool call under its bounds: the tool's own time limit, the run's deadline,
//! and the run's cancel. A call that has a bound runs on a thread of its own while the run's
//! thread waits beside it in slices; a call past its bound is answered and left running, and a
//! run may leave at most four such calls running before its next call is refused.

use super::json::{Value, general};
use super::{ToolCall, host::ToolHost};
use crate::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use wasiverse_core::step::CancelHandle as EngineCancel;

/// Calls one run may leave running before its next call is answered `timeout` at once.
const MAX_ABANDONED: usize = 4;
/// How long a call waits when nothing else bounds it.
const WAIT_CEILING: Duration = Duration::from_secs(3600);
/// A call ends this long before the run's deadline.
const DEADLINE_MARGIN: Duration = Duration::from_millis(20);
/// The waiting thread's slice.
const SLICE: Duration = Duration::from_millis(10);

/// What bounds a run's tool calls.
#[derive(Clone, Default)]
pub(crate) struct Bound {
    pub(crate) deadline_at: Option<Instant>,
    pub(crate) cancel: Option<EngineCancel>,
    /// The calls this run left running that have not ended yet.
    pub(crate) left_running: Arc<AtomicUsize>,
}

/// How a bounded call came out.
pub(crate) enum Ran {
    Done(Result<Value, Error>),
    Interrupted {
        kind: &'static str,
        message: String,
        abandoned: bool,
    },
}

/// A call's state, shared by the thread that runs it and the thread that waits.
#[derive(Default)]
struct Slot {
    done: bool,
    abandoned: bool,
}

impl Bound {
    fn cancelled(&self) -> bool {
        self.cancel.as_ref().is_some_and(EngineCancel::is_cancelled)
    }

    fn deadline_near(&self) -> bool {
        self.deadline_at
            .is_some_and(|d| Instant::now() + DEADLINE_MARGIN >= d)
    }

    /// Run `call`'s tool within the bounds.
    pub(crate) fn run(&self, call: &ToolCall) -> Ran {
        let name = call.tool.name().to_string();
        let early = |message: String| Ran::Interrupted {
            kind: "timeout",
            message,
            abandoned: false,
        };
        if self.cancelled() {
            return Ran::Interrupted {
                kind: "cancelled",
                message: format!("{name} was cancelled"),
                abandoned: false,
            };
        }
        if self.deadline_near() {
            return early(format!(
                "{name} timed out: the run's deadline is too near to start it"
            ));
        }
        if self.left_running.load(Ordering::Acquire) >= MAX_ABANDONED {
            return early(format!(
                "{name} timed out: {MAX_ABANDONED} earlier tool calls are still running"
            ));
        }
        let limit = call.tool.timeout();
        if limit.is_none() && self.deadline_at.is_none() && self.cancel.is_none() {
            return Ran::Done(call.run());
        }
        self.on_a_thread(
            call,
            limit.unwrap_or(if self.deadline_at.is_none() {
                WAIT_CEILING
            } else {
                Duration::MAX
            }),
        )
    }

    fn on_a_thread(&self, call: &ToolCall, limit: Duration) -> Ran {
        let name = call.tool.name().to_string();
        let slot = Arc::new(Mutex::new(Slot::default()));
        let (send, receive) = mpsc::channel();
        let (theirs, left) = (Arc::clone(&slot), Arc::clone(&self.left_running));
        let work = call.clone();
        let started = std::thread::Builder::new()
            .name(format!("wasiverse-tool-{name}"))
            .spawn(move || {
                let result = work.run();
                let mut s = theirs.lock().unwrap_or_else(|e| e.into_inner());
                s.done = true;
                if s.abandoned {
                    left.fetch_sub(1, Ordering::AcqRel);
                }
                drop(s);
                let _ = send.send(result);
            });
        if let Err(e) = started {
            return Ran::Done(Err(crate::options::invalid(format!(
                "the tool's thread could not start: {e}"
            ))));
        }
        let until = Instant::now().checked_add(limit);
        loop {
            let mut pause = SLICE;
            if let Some(u) = until {
                pause = pause.min(u.saturating_duration_since(Instant::now()));
            }
            if let Ok(result) = receive.recv_timeout(pause) {
                return Ran::Done(result);
            }
            let ended = if self.cancelled() {
                Some(("cancelled", format!("{name} was cancelled")))
            } else if self.deadline_near() {
                Some(("timeout", format!("{name} timed out at the run's deadline")))
            } else if until.is_some_and(|u| Instant::now() >= u) {
                let secs = general(limit.as_secs_f64());
                Some(("timeout", format!("{name} timed out after {secs} s")))
            } else {
                None
            };
            let Some((kind, message)) = ended else {
                continue;
            };
            let mut s = slot.lock().unwrap_or_else(|e| e.into_inner());
            if s.done {
                drop(s);
                if let Ok(result) = receive.recv() {
                    return Ran::Done(result);
                }
            } else {
                s.abandoned = true;
                self.left_running.fetch_add(1, Ordering::AcqRel);
            }
            return Ran::Interrupted {
                kind,
                message,
                abandoned: true,
            };
        }
    }
}

/// Answer the call `host` waits on by running it within `bound`.
pub(crate) fn answer_by_running(host: &mut ToolHost, bound: &Bound, call: &ToolCall) -> Vec<u8> {
    match bound.run(call) {
        Ran::Done(result) => host.tool_answered(result),
        Ran::Interrupted {
            kind,
            message,
            abandoned,
        } => host.interrupted(kind, message, abandoned),
    }
}
