#![deny(unsafe_code)]
//! Tools at the front door, bound for Python. The front door reads each frame, checks it against
//! the tool's schema and its budgets, and keeps the record; Python runs the gate and the tool,
//! with its own threads and event loop, and answers each call with its value or how it ended.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString};
use std::time::Duration;
use wasiverse::tools::{Tool, ToolCall, ToolRecord, Value};
use wasiverse::{Answer, Error};

/// Each of the caller's tools, from the descriptors Python's layer builds. The front door never
/// calls the function a tool holds here: a stepped run hands every call to Python.
pub(crate) fn tools_from_py(list: Option<Bound<'_, PyList>>) -> PyResult<Vec<Tool>> {
    let Some(list) = list else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in list.iter() {
        let d = item.downcast::<PyDict>()?;
        let text = |key: &str| -> PyResult<Option<String>> {
            match d.get_item(key)? {
                Some(v) if !v.is_none() => Ok(Some(v.extract()?)),
                _ => Ok(None),
            }
        };
        let parse =
            |json: String| Value::parse(&json).map_err(|e| PyValueError::new_err(e.to_string()));
        let name = text("name")?.unwrap_or_default();
        let schema = parse(text("input_schema")?.unwrap_or_default())?;
        let hints: [bool; 4] = d
            .get_item("hints")?
            .map(|h| h.extract())
            .transpose()?
            .unwrap_or([false; 4]);
        let mut b = Tool::builder(
            name,
            text("description")?.unwrap_or_default(),
            schema,
            |_| {
                Err(Error::Invalid {
                    message: "a Python tool runs in Python".to_string(),
                })
            },
        )
        .validates_input(
            d.get_item("validates_input")?
                .map(|v| v.extract())
                .transpose()?
                .unwrap_or(false),
        )
        .read_only(hints[0])
        .destructive(hints[1])
        .idempotent(hints[2])
        .open_world(hints[3]);
        if let Some(out_schema) = text("output_schema")? {
            b = b.output_schema(parse(out_schema)?);
        }
        if let Some(Ok(secs)) = d
            .get_item("timeout_s")?
            .filter(|v| !v.is_none())
            .map(|v| v.extract::<f64>())
        {
            b = b.timeout(Duration::from_secs_f64(secs));
        }
        out.push(
            b.build()
                .map_err(|e| PyValueError::new_err(e.to_string()))?,
        );
    }
    Ok(out)
}

/// A call as Python reads it: its number, its tool's name, its arguments as JSON and its size.
pub(crate) fn call_to_py(py: Python<'_>, d: &Bound<'_, PyDict>, call: &ToolCall) -> PyResult<()> {
    let _ = py;
    d.set_item("seq", call.seq)?;
    d.set_item("tool", call.tool.name())?;
    d.set_item("arguments", call.arguments.to_json())?;
    d.set_item("request_bytes", call.request_bytes)?;
    Ok(())
}

/// The tool's value for the call that waits: None, a bool, an int, a float, a str, bytes, a
/// list or a dict with str keys, which Python's layer has already checked has a JSON form.
pub(crate) fn value_answer(value: &Bound<'_, PyAny>) -> PyResult<Answer> {
    Ok(Answer::Tool(Ok(value_of(value)?)))
}

fn value_of(v: &Bound<'_, PyAny>) -> PyResult<Value> {
    if v.is_none() {
        return Ok(Value::Null);
    }
    if let Ok(b) = v.downcast::<PyBool>() {
        return Ok(Value::Bool(b.is_true()));
    }
    if v.is_instance_of::<PyInt>() {
        return Ok(match v.extract::<i64>() {
            Ok(i) => Value::Int(i),
            Err(_) => Value::BigInt(v.str()?.to_string()),
        });
    }
    if let Ok(f) = v.downcast::<PyFloat>() {
        return Ok(Value::Float(f.value()));
    }
    if let Ok(s) = v.downcast::<PyString>() {
        return Ok(Value::String(s.to_str()?.to_string()));
    }
    if let Ok(b) = v.downcast::<PyBytes>() {
        return Ok(Value::Bytes(b.as_bytes().to_vec()));
    }
    if let Ok(items) = v.downcast::<PyList>() {
        return items
            .iter()
            .map(|i| value_of(&i))
            .collect::<PyResult<_>>()
            .map(Value::Array);
    }
    if let Ok(d) = v.downcast::<PyDict>() {
        let mut pairs = Vec::with_capacity(d.len());
        for (k, i) in d.iter() {
            pairs.push((
                k.downcast::<PyString>()?.to_str()?.to_string(),
                value_of(&i)?,
            ));
        }
        return Ok(Value::Object(pairs));
    }
    Err(PyValueError::new_err(format!(
        "a tool's value has no JSON form: {}",
        v.get_type().name()?
    )))
}

/// The call that waits, ended as Python's tool host ended it.
pub(crate) fn ended_answer(
    kind: String,
    message: String,
    fault: Option<String>,
    abandoned: bool,
) -> Answer {
    Answer::Ended {
        kind,
        message,
        fault,
        abandoned,
    }
}

/// The record of a run's tool frames, for Python's `ToolRecord`.
pub(crate) fn record_to_py(py: Python<'_>, record: Option<ToolRecord>) -> PyResult<PyObject> {
    let Some(r) = record else {
        return Ok(py.None());
    };
    let d = PyDict::new(py);
    d.set_item("frames", r.frames)?;
    d.set_item("unlisted", r.unlisted)?;
    d.set_item("abandoned", r.abandoned)?;
    let outcomes = PyList::empty(py);
    for o in r.outcomes {
        let od = PyDict::new(py);
        od.set_item("seq", o.seq)?;
        od.set_item("op", o.op)?;
        od.set_item("tool", o.tool)?;
        od.set_item("outcome", o.outcome)?;
        od.set_item("message", o.message)?;
        od.set_item("request_bytes", o.request_bytes)?;
        od.set_item("response_bytes", o.response_bytes)?;
        od.set_item("fault", o.fault)?;
        od.set_item("abandoned", o.abandoned)?;
        outcomes.append(od)?;
    }
    d.set_item("outcomes", outcomes)?;
    Ok(d.into_any().unbind())
}
