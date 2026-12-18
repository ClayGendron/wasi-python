#![deny(unsafe_code)]
//! PyO3 wrappers around `SessionMachine` and suspendable `TurnStepMachine`.

use crate::NativeSessionEnded;
use crate::convert::{
    call_py_host_handler, core_err_to_py, host_request_to_py, parse_turn_config, py_to_host_reply,
    shutdown_outcome_str, turn_output_to_py,
};
use crate::snapshot::NativeSnapshot;
use crate::step::NativeCancelHandle;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use wasiverse_core::session::{SessionMachine, TurnStep, TurnStepFinished, TurnStepMachine};
use wasiverse_core::snapshot::SnapshotProvenance;
use wasiverse_core::step::CancelHandle;

#[pyclass(name = "NativeTurnFinished", module = "wasiverse._native")]
pub struct NativeTurnFinished {
    pub(crate) inner: Mutex<Option<TurnStepFinished>>,
}

#[pyclass(name = "NativeTurnStepMachine", module = "wasiverse._native")]
pub struct NativeTurnStepMachine {
    cancel: CancelHandle,
    closed: AtomicBool,
    finished: AtomicBool,
    inner: Mutex<Option<TurnStepMachine>>,
}

impl NativeTurnStepMachine {
    pub fn new(machine: TurnStepMachine) -> Self {
        let cancel = machine.cancel_handle();
        Self {
            cancel,
            closed: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            inner: Mutex::new(Some(machine)),
        }
    }
}

#[pymethods]
impl NativeTurnStepMachine {
    pub fn cancel_handle(&self) -> NativeCancelHandle {
        NativeCancelHandle::new(self.cancel.clone())
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    #[pyo3(signature = (cap=None))]
    pub fn set_max_host_request_bytes(&self, cap: Option<usize>) {
        if let Ok(guard) = self.inner.lock()
            && let Some(ref m) = *guard
        {
            m.set_max_host_request_bytes(cap);
        }
    }

    #[pyo3(signature = (reply=None))]
    pub fn step(&self, py: Python<'_>, reply: Option<Bound<'_, PyAny>>) -> PyResult<PyObject> {
        let parsed_reply = match reply {
            None => None,
            Some(ref r) if r.is_none() => None,
            Some(r) => Some(py_to_host_reply(&r)?),
        };
        if self.closed.load(Ordering::Acquire) {
            return Err(PyRuntimeError::new_err("turn step machine is closed"));
        }
        let mut machine = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| PyRuntimeError::new_err("turn step machine lock poisoned"))?;
            guard.take().ok_or_else(|| {
                PyRuntimeError::new_err("turn step machine is closed or already in use")
            })?
        };

        let (machine, res) = py.allow_threads(move || {
            let r = machine.step(parsed_reply);
            (machine, r)
        });
        let finished = matches!(&res, Ok(TurnStep::Done(_)) | Err(_));
        if finished {
            self.finished.store(true, Ordering::Release);
        } else if !self.closed.load(Ordering::Acquire)
            && let Ok(mut guard) = self.inner.lock()
            && !self.closed.load(Ordering::Acquire)
        {
            *guard = Some(machine);
        }
        match res.map_err(core_err_to_py)? {
            TurnStep::Yielded => {
                let d = PyDict::new(py);
                d.set_item("kind", "yielded")?;
                Ok(d.into_any().unbind())
            }
            TurnStep::NeedsHost {
                seq,
                request,
                stdout_bytes_written,
                stderr_bytes_written,
            } => {
                let d = PyDict::new(py);
                d.set_item("kind", "needs_host")?;
                d.set_item("seq", seq)?;
                d.set_item("request", host_request_to_py(py, request)?)?;
                d.set_item("stdout_bytes_written", stdout_bytes_written)?;
                d.set_item("stderr_bytes_written", stderr_bytes_written)?;
                Ok(d.into_any().unbind())
            }
            TurnStep::Done(fin) => {
                let token = Py::new(
                    py,
                    NativeTurnFinished {
                        inner: Mutex::new(Some(fin)),
                    },
                )?;
                let d = PyDict::new(py);
                d.set_item("kind", "done")?;
                d.set_item("finished", token)?;
                Ok(d.into_any().unbind())
            }
        }
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        if !self.finished.load(Ordering::Acquire) {
            self.cancel.cancel();
        }
        if let Ok(mut guard) = self.inner.lock() {
            *guard = None;
        }
    }
}

#[pyclass(name = "NativeSession", module = "wasiverse._native")]
pub struct NativeSession {
    cancel: CancelHandle,
    inner: Mutex<Option<SessionMachine>>,
}

impl NativeSession {
    pub fn new(session: SessionMachine) -> Self {
        let cancel = session.cancel_handle();
        Self {
            cancel,
            inner: Mutex::new(Some(session)),
        }
    }

    fn take_session(&self) -> PyResult<SessionMachine> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("session lock poisoned"))?;
        guard
            .take()
            .ok_or_else(|| NativeSessionEnded::new_err("session is closed or busy"))
    }

    fn put_session(&self, session: SessionMachine) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = Some(session);
        }
    }
}

#[pymethods]
impl NativeSession {
    pub fn cancel_handle(&self) -> NativeCancelHandle {
        NativeCancelHandle::new(self.cancel.clone())
    }

    pub fn ended(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(|s| s.ended().map(str::to_string)))
    }

    pub fn shutdown_outcome(&self) -> Option<String> {
        self.inner.lock().ok().and_then(|g| {
            g.as_ref()
                .and_then(|s| shutdown_outcome_str(s.shutdown_outcome()))
        })
    }

    #[pyo3(signature = (cap=None))]
    pub fn set_max_host_request_bytes(&self, cap: Option<usize>) {
        if let Ok(guard) = self.inner.lock()
            && let Some(ref s) = *guard
        {
            s.set_max_host_request_bytes(cap);
        }
    }

    pub fn start_turn(&self, turn_config: &Bound<'_, PyDict>) -> PyResult<NativeTurnStepMachine> {
        let cfg = parse_turn_config(turn_config)?;
        let mut session = self.take_session()?;
        let res = session.start_turn_step(cfg);
        self.put_session(session);
        let machine = res.map_err(core_err_to_py)?;
        Ok(NativeTurnStepMachine::new(machine))
    }

    #[pyo3(signature = (finished, host_callback=None))]
    pub fn finish_turn(
        &self,
        py: Python<'_>,
        finished: &NativeTurnFinished,
        host_callback: Option<Py<PyAny>>,
    ) -> PyResult<PyObject> {
        let fin = {
            let mut guard = finished
                .inner
                .lock()
                .map_err(|_| PyRuntimeError::new_err("finished token lock poisoned"))?;
            guard
                .take()
                .ok_or_else(|| PyRuntimeError::new_err("turn finished token already consumed"))?
        };
        let mut session = self.take_session()?;
        let (session, out) = py.allow_threads(move || {
            let mut cb = |seq, req| call_py_host_handler(host_callback.as_ref(), seq, req);
            let out = session.finish_turn_step_with_handler(fin, &mut cb);
            (session, out)
        });
        self.put_session(session);
        turn_output_to_py(py, out)
    }

    pub fn abort_in_flight_turn(&self, reason: &str) {
        if let Ok(mut guard) = self.inner.lock()
            && let Some(ref mut s) = *guard
        {
            s.abort_in_flight_turn(reason);
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (program, snapshot_sha256, stdlib_zip_sha256, home, guest_paths, env_names, made_at, parent_sha256=None))]
    pub fn checkpoint(
        &self,
        py: Python<'_>,
        program: String,
        snapshot_sha256: String,
        stdlib_zip_sha256: String,
        home: String,
        guest_paths: Vec<String>,
        env_names: Vec<String>,
        made_at: String,
        parent_sha256: Option<String>,
    ) -> PyResult<NativeSnapshot> {
        let mut session = self.take_session()?;
        let (session, res) = py.allow_threads(move || {
            let r = session.checkpoint(SnapshotProvenance {
                program,
                binary_sha256: snapshot_sha256,
                library_sha256: stdlib_zip_sha256,
                home,
                guest_paths,
                env_names,
                parent_sha256,
                made_at,
            });
            (session, r)
        });
        self.put_session(session);
        let snap = res.map_err(core_err_to_py)?;
        Ok(NativeSnapshot::from_core(snap))
    }

    #[pyo3(signature = (host_callback=None))]
    pub fn close(&self, py: Python<'_>, host_callback: Option<Py<PyAny>>) -> PyResult<()> {
        let session_opt = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| PyRuntimeError::new_err("session lock poisoned"))?;
            guard.take()
        };
        let Some(mut session) = session_opt else {
            return Ok(());
        };
        let session = py.allow_threads(move || {
            let mut cb = |seq, req| call_py_host_handler(host_callback.as_ref(), seq, req);
            session.close_with_handler(&mut cb);
            session
        });
        self.put_session(session);
        Ok(())
    }
}
