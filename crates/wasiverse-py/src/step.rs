#![deny(unsafe_code)]
//! PyO3 wrappers around `CancelHandle` and `StepMachine` releasing the GIL on every step.

use crate::convert::{core_err_to_py, host_request_to_py, py_to_host_reply, run_output_to_py};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use wasiverse_core::step::{CancelHandle, Step, StepMachine};

#[pyclass(name = "NativeCancelHandle", module = "wasiverse._native")]
#[derive(Clone)]
pub struct NativeCancelHandle {
    inner: CancelHandle,
}

impl NativeCancelHandle {
    pub fn new(inner: CancelHandle) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl NativeCancelHandle {
    pub fn cancel(&self) {
        self.inner.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }
}

#[pyclass(name = "NativeStepMachine", module = "wasiverse._native")]
pub struct NativeStepMachine {
    cancel: CancelHandle,
    closed: AtomicBool,
    inner: Mutex<Option<StepMachine>>,
}

impl NativeStepMachine {
    pub fn new(machine: StepMachine) -> Self {
        let cancel = machine.cancel_handle();
        Self {
            cancel,
            closed: AtomicBool::new(false),
            inner: Mutex::new(Some(machine)),
        }
    }
}

#[pymethods]
impl NativeStepMachine {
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

    /// Advance the guest by one slice or host request while releasing the Python GIL.
    #[pyo3(signature = (reply=None))]
    pub fn step(&self, py: Python<'_>, reply: Option<Bound<'_, PyAny>>) -> PyResult<PyObject> {
        let parsed_reply = match reply {
            None => None,
            Some(ref r) if r.is_none() => None,
            Some(r) => Some(py_to_host_reply(&r)?),
        };
        if self.closed.load(Ordering::Acquire) {
            return Err(PyRuntimeError::new_err("step machine is closed"));
        }

        let mut machine = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| PyRuntimeError::new_err("step machine lock poisoned"))?;
            guard.take().ok_or_else(|| {
                PyRuntimeError::new_err("step machine is closed or already in use")
            })?
        };

        let (machine, res) = py.allow_threads(move || {
            let res = machine.step(parsed_reply);
            (machine, res)
        });

        let finished = matches!(&res, Ok(Step::Done(_)) | Err(_));
        if !finished
            && !self.closed.load(Ordering::Acquire)
            && let Ok(mut guard) = self.inner.lock()
            && !self.closed.load(Ordering::Acquire)
        {
            *guard = Some(machine);
        }
        // When finished or closed, `machine` (and its `ActiveGrantGuard` + pool slot) drops here.
        match res.map_err(core_err_to_py)? {
            Step::Yielded { fuel_used } => {
                let d = PyDict::new(py);
                d.set_item("kind", "yielded")?;
                d.set_item("fuel_used", fuel_used)?;
                Ok(d.into_any().unbind())
            }
            Step::NeedsHost {
                seq,
                request,
                fuel_used,
                stdout_bytes_written,
                stderr_bytes_written,
            } => {
                let d = PyDict::new(py);
                d.set_item("kind", "needs_host")?;
                d.set_item("seq", seq)?;
                d.set_item("request", host_request_to_py(py, request)?)?;
                d.set_item("fuel_used", fuel_used)?;
                d.set_item("stdout_bytes_written", stdout_bytes_written)?;
                d.set_item("stderr_bytes_written", stderr_bytes_written)?;
                Ok(d.into_any().unbind())
            }
            Step::Done(out) => {
                let d = PyDict::new(py);
                d.set_item("kind", "done")?;
                d.set_item("output", run_output_to_py(py, out)?)?;
                Ok(d.into_any().unbind())
            }
        }
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.cancel.cancel();
        if let Ok(mut guard) = self.inner.lock() {
            *guard = None;
        }
    }
}
