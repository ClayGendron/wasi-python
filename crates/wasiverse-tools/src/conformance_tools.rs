//! The named tools every host serves to the conformance cases, and the gate a case may name:
//! one definition, included by each conformance driver.

use serde::Deserialize;
use std::collections::BTreeMap;
use wasiverse::Error;
use wasiverse::tools::{Gate, Tool, Value as ToolValue};

#[derive(Deserialize)]
pub struct GateCase {
    #[serde(default)]
    pub deny: Vec<String>,
    #[serde(default)]
    pub deny_with: BTreeMap<String, String>,
}

const ECHO_SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string",
    "maxLength": 20}}, "required": ["text"], "additionalProperties": false}"#;
const ADD_SCHEMA: &str = r#"{"type": "object", "properties": {"a": {"type": "integer"},
    "b": {"type": "number", "minimum": 0}}, "required": ["a", "b"],
    "additionalProperties": false}"#;
const BLOB_SCHEMA: &str = r#"{"type": "object", "properties": {"data": {"type": "string",
    "contentEncoding": "base64"}}, "required": ["data"]}"#;
const EMPTY_SCHEMA: &str = r#"{"type": "object", "properties": {}}"#;

/// The named tools every host serves to the tool cases, by the same schemas and behaviour.
pub fn named_tools() -> Vec<Tool> {
    let schema = |text: &str| ToolValue::parse(text).expect("a tool schema");
    let echo = Tool::builder("echo", "Say the text back.", schema(ECHO_SCHEMA), |a| {
        let text = a
            .get("text")
            .and_then(ToolValue::as_str)
            .unwrap_or_default();
        Ok(ToolValue::Object(vec![
            ("echo".into(), ToolValue::from(text)),
            ("length".into(), ToolValue::Int(text.chars().count() as i64)),
        ]))
    })
    .read_only(true)
    .build();
    let add = Tool::new("add", "Add two numbers.", schema(ADD_SCHEMA), |a| {
        let whole = |v: Option<&ToolValue>| match v {
            Some(ToolValue::Int(i)) => Some(i128::from(*i)),
            Some(ToolValue::BigInt(digits)) => digits.parse::<i128>().ok(),
            _ => None,
        };
        let sum = match (whole(a.get("a")), whole(a.get("b"))) {
            (Some(x), Some(y)) => match i64::try_from(x + y) {
                Ok(small) => ToolValue::Int(small),
                Err(_) => ToolValue::BigInt((x + y).to_string()),
            },
            _ => match (a.get("a"), a.get("b")) {
                (Some(x), Some(y)) => {
                    ToolValue::Float(x.as_f64().unwrap_or(0.0) + y.as_f64().unwrap_or(0.0))
                }
                _ => ToolValue::Null,
            },
        };
        Ok(ToolValue::Object(vec![("sum".into(), sum)]))
    });
    let blob = Tool::new("blob", "Reverse the bytes.", schema(BLOB_SCHEMA), |a| {
        let mut data = a
            .get("data")
            .and_then(ToolValue::as_bytes)
            .unwrap_or_default()
            .to_vec();
        data.reverse();
        Ok(ToolValue::Bytes(data))
    });
    let fail = Tool::new("fail", "Fail with a message.", schema(EMPTY_SCHEMA), |_| {
        Err(Error::ToolError {
            message: "the ledger is closed".into(),
        })
    });
    let crash = Tool::new("crash", "Fail inside.", schema(EMPTY_SCHEMA), |_| {
        Err(Error::Invalid {
            message: "boom".into(),
        })
    });
    let refuse = Tool::new("refuse", "Refuse.", schema(EMPTY_SCHEMA), |_| {
        Err(Error::ToolDenied {
            message: "not for this run".into(),
        })
    });
    let args = Tool::new(
        "args",
        "Give the arguments back.",
        schema(r#"{"type": "object"}"#),
        Ok,
    );
    [echo, add, blob, fail, crash, refuse, args]
        .into_iter()
        .map(|t| t.expect("a named tool"))
        .collect()
}

pub fn named_gate(spec: &GateCase) -> Gate {
    let (deny, deny_with) = (spec.deny.clone(), spec.deny_with.clone());
    Gate::new(move |call| {
        if let Some(message) = deny_with.get(call.tool.name()) {
            return Err(Error::ToolDenied {
                message: message.clone(),
            });
        }
        Ok(!deny.iter().any(|d| d == call.tool.name()))
    })
}
