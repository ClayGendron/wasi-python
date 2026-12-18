#![deny(unsafe_code)]
//! A session of the front door, bound for Python. A turn is stepped with Python's lock released,
//! as a run is; the file operations that come while the session opens or closes go to a Python
//! callable, which takes the lock only for that call.

use crate::convert::{host_request_to_py, parse_fs_reply};
use crate::front::{error_to_py, get, next_to_py, run_options};
use crate::snapshot::NativeSnapshot;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wasiverse::{
    Answer, CancelHandle, Errno, FsError, FsReply, FsRequest, MountProvider, OnOutput, OutputKeep,
    Session, SessionOptions, TurnOptions,
};
use wasiverse_core::step::HostRequest;

/// A mount Python serves, asked directly while a session opens or closes. A turn hands each of
/// its file operations to Python as an event instead.
struct PythonMount {
    serve: Option<Py<PyAny>>,
}

impl MountProvider for PythonMount {
    fn serve(&self, request: FsRequest) -> Result<FsReply, FsError> {
        let Some(serve) = &self.serve else {
            return Err(FsError::errno(Errno::NoSys));
        };
        Python::with_gil(|py| -> PyResult<Result<FsReply, FsError>> {
            let req = host_request_to_py(py, HostRequest::Fs(request))?;
            let reply = serve.call1(py, (req,))?;
            parse_fs_reply(reply.bind(py).downcast::<PyDict>()?)
        })
        .unwrap_or_else(|_| Err(FsError::errno(Errno::Io)))
    }
}

/// The front door's session options from the dict Python's layer builds of its checked
/// arguments: a run's, and the session's own bounds.
pub(crate) fn session_options(
    d: &Bound<'_, PyDict>,
    serve: Option<Py<PyAny>>,
) -> PyResult<SessionOptions> {
    let run = run_options(d, Arc::new(PythonMount { serve }))?;
    let secs = |key: &str| -> PyResult<Option<Duration>> {
        Ok(get::<f64>(d, key)?.map(Duration::from_secs_f64))
    };
    let defaults = SessionOptions::default();
    Ok(SessionOptions {
        env: run.env,
        grants: run.grants,
        mounts: run.mounts,
        root: run.root,
        cwd: run.cwd,
        import_path: run.import_path,
        local_imports: run.local_imports,
        results: run.results,
        memory_bytes: run.memory_bytes,
        deadline: run.deadline,
        fuel_limit: run.fuel_limit,
        output_bytes: run.output_bytes,
        max_file_calls: run.max_file_calls,
        max_open_files: run.max_open_files,
        max_host_request_bytes: run.max_host_request_bytes,
        max_staged_bytes: run.max_staged_bytes,
        host: run.host,
        tools: run.tools,
        gate: run.gate,
        max_tool_calls: run.max_tool_calls,
        max_tool_request_bytes: run.max_tool_request_bytes,
        determinism: run.determinism,
        idle: secs("idle_s")?,
        lifetime: secs("lifetime_s")?,
        shutdown: secs("shutdown_s")?.unwrap_or(defaults.shutdown),
        snapshot: run.snapshot,
    })
}

/// One turn's options: its input, and the limits Python settled from the turn's own and the
/// session's.
fn turn_options(d: &Bound<'_, PyDict>, cancel: CancelHandle) -> PyResult<TurnOptions> {
    let keep = match get::<String>(d, "output_keep")?.as_deref() {
        Some("tail") => OutputKeep::Tail,
        _ => OutputKeep::Head,
    };
    Ok(TurnOptions {
        stdin: get(d, "stdin")?.unwrap_or_default(),
        deadline: Some(get::<f64>(d, "deadline_s")?.map(Duration::from_secs_f64)),
        fuel_limit: Some(get(d, "fuel")?),
        output_bytes: Some(get(d, "output_bytes")?),
        output_keep: keep,
        on_output: get::<bool>(d, "stream")?
            .unwrap_or(false)
            .then(|| OnOutput::new(|_| {})),
        cancel: Some(cancel),
    })
}

/// What Python may read of a session at any time, kept apart from the session itself, which a
/// turn holds while it runs.
#[derive(Default)]
struct Status {
    ended: Option<String>,
    shutdown: Option<&'static str>,
}

/// A session of a catalogue program. Every wait on the session happens with Python's lock
/// released, so a turn on one thread and a question on another cannot hold each other up.
#[pyclass(name = "NativeDoorSession", module = "wasiverse._native", frozen)]
pub struct NativeDoorSession {
    private_root: Option<String>,
    inner: Mutex<Option<Session>>,
    running: wasiverse::tools::RunningCalls,
    turn_cancel: Mutex<Option<CancelHandle>>,
    status: Mutex<Status>,
}

impl NativeDoorSession {
    pub(crate) fn new(session: Session) -> Self {
        Self {
            private_root: session
                .private_root()
                .map(|p| p.to_string_lossy().into_owned()),
            running: session.running_calls(),
            inner: Mutex::new(Some(session)),
            turn_cancel: Mutex::new(None),
            status: Mutex::new(Status::default()),
        }
    }

    /// Call `f` on the session with Python's lock released, and note how it stands after.
    fn with<T: Send>(
        &self,
        py: Python<'_>,
        f: impl FnOnce(&mut Session) -> Result<T, wasiverse::Error> + Send,
    ) -> PyResult<T> {
        py.allow_threads(|| {
            let mut slot = self
                .inner
                .lock()
                .map_err(|_| PyRuntimeError::new_err("the session's lock is poisoned"))?;
            let session = slot
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("the session is gone"))?;
            let out = f(session);
            if let Ok(mut status) = self.status.lock() {
                status.ended = session.ended().map(str::to_string);
                status.shutdown = session.shutdown_outcome();
            }
            out.map_err(error_to_py)
        })
    }
}

#[pymethods]
impl NativeDoorSession {
    /// Begin a turn that runs `code`, to step as a run is stepped.
    fn start(&self, py: Python<'_>, code: String, options: &Bound<'_, PyDict>) -> PyResult<()> {
        let cancel = CancelHandle::default();
        let opts = turn_options(options, cancel.clone())?;
        if let Ok(mut slot) = self.turn_cancel.lock() {
            *slot = Some(cancel);
        }
        self.with(py, move |s| s.start(&code, opts))
    }

    /// Run the turn to its next event or its end, as `NativeRun.step` does.
    fn step(&self, py: Python<'_>) -> PyResult<PyObject> {
        let next = self.with(py, |s| s.step())?;
        next_to_py(py, next)
    }

    #[pyo3(signature = (response=None))]
    fn answer_raw(&self, py: Python<'_>, response: Option<Vec<u8>>) -> PyResult<()> {
        self.with(py, move |s| s.answer(Answer::Raw(response)))
    }

    fn answer_file(&self, py: Python<'_>, reply: &Bound<'_, PyDict>) -> PyResult<()> {
        let result = parse_fs_reply(reply)?;
        self.with(py, move |s| s.answer(Answer::File(result)))
    }

    #[pyo3(signature = (allowed, message=None, fault=None))]
    fn answer_gate(
        &self,
        py: Python<'_>,
        allowed: bool,
        message: Option<String>,
        fault: Option<String>,
    ) -> PyResult<()> {
        let answer = crate::front_tools::gate_answer(allowed, message, fault);
        self.with(py, move |s| s.answer(answer))
    }

    fn answer_tool(&self, py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let answer = crate::front_tools::value_answer(value);
        self.with(py, move |s| s.answer(answer))
    }

    #[pyo3(signature = (denied, message=None, fault=None))]
    fn answer_tool_failed(
        &self,
        py: Python<'_>,
        denied: bool,
        message: Option<String>,
        fault: Option<String>,
    ) -> PyResult<()> {
        let answer = crate::front_tools::tool_failed(denied, message, fault);
        self.with(py, move |s| s.answer(answer))
    }

    fn answer_timeout(&self, py: Python<'_>) -> PyResult<()> {
        self.with(py, |s| s.answer(Answer::Timeout))
    }

    fn answer_cancelled(&self, py: Python<'_>) -> PyResult<()> {
        self.with(py, |s| s.answer(Answer::Cancelled))
    }

    /// The calls this session's turns left running, counted across its turns.
    fn running_calls(&self) -> crate::front_tools::NativeRunningCalls {
        crate::front_tools::NativeRunningCalls(self.running.clone())
    }

    /// How long, in seconds, Python may wait on the gate or the tool the last step handed out.
    fn wait_limit(&self, py: Python<'_>) -> PyResult<Option<f64>> {
        let limit = self.with(py, |s| Ok(s.wait_limit()))?;
        Ok(crate::front_tools::seconds(limit))
    }

    fn answer_ended(
        &self,
        py: Python<'_>,
        kind: String,
        message: String,
        fault: Option<String>,
        abandoned: bool,
    ) -> PyResult<()> {
        let answer = crate::front_tools::ended_answer(kind, message, fault, abandoned);
        self.with(py, move |s| s.answer(answer))
    }

    /// Stop the turn under way, from any thread.
    fn cancel(&self) {
        if let Ok(slot) = self.turn_cancel.lock()
            && let Some(cancel) = slot.as_ref()
        {
            cancel.cancel();
        }
    }

    /// Keep the live session's memory as a snapshot, between turns.
    fn snapshot(&self, py: Python<'_>) -> PyResult<NativeSnapshot> {
        let snap = self.with(py, |s| s.snapshot())?;
        Ok(NativeSnapshot::from_core(snap))
    }

    /// End the session, running the program's own shutdown within the session's bound.
    fn close(&self, py: Python<'_>) -> PyResult<()> {
        self.with(py, |s| {
            s.close();
            Ok(())
        })
    }

    /// Let go of the session without running anything in it: a forked child's copy of a
    /// parent's session.
    fn forget(&self) {
        if let Ok(mut slot) = self.inner.lock()
            && let Some(session) = slot.take()
        {
            std::mem::forget(session);
        }
    }

    /// The private folder on the host the session sees as `/`, if it has one.
    fn private_root(&self) -> Option<String> {
        self.private_root.clone()
    }

    fn ended(&self) -> Option<String> {
        self.status.lock().ok().and_then(|s| s.ended.clone())
    }

    fn shutdown_outcome(&self) -> Option<&'static str> {
        self.status.lock().ok().and_then(|s| s.shutdown)
    }
}
