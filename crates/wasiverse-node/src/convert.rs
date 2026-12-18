#![deny(unsafe_code)]
//! What JavaScript and the library hand each other: error codes, base64, and the numbers
//! JavaScript passes as a number, a bigint's decimal string, or `null`.

use napi::Status;
use serde_json::Value;
use std::time::Duration;
use wasiverse::{EngineErrorKind, Error};

/// The largest integer JavaScript holds exactly (`2^53 - 1`).
pub const MAX_JS_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

/// An error whose message starts with its `[ERR_WASIVERSE_*]` code, which the JavaScript layer
/// moves to the error's `code`.
pub fn coded_error(code: &str, msg: impl std::fmt::Display) -> napi::Error {
    napi::Error::new(Status::GenericFailure, format!("[{code}] {msg}"))
}

/// The library's error with its stable code and the library's own message.
pub fn lib_err(err: Error) -> napi::Error {
    let code = match &err {
        Error::UnknownProgram { .. } => "ERR_WASIVERSE_UNKNOWN_PROGRAM",
        Error::NotInstalled { .. } => "ERR_WASIVERSE_NOT_INSTALLED",
        Error::NotSupported { .. } => "ERR_WASIVERSE_NOT_SUPPORTED",
        Error::SessionEnded { .. } => "ERR_WASIVERSE_SESSION_ENDED",
        Error::SnapshotMismatch { .. } => "ERR_WASIVERSE_SNAPSHOT_MISMATCH",
        Error::SnapshotFailed { .. } => "ERR_WASIVERSE_SNAPSHOT_FAILED",
        Error::ToolError { .. } => "ERR_WASIVERSE_TOOL_ERROR",
        Error::ToolDenied { .. } => "ERR_WASIVERSE_TOOL_DENIED",
        Error::InvalidGrant { .. } => "ERR_WASIVERSE_INVALID_GRANT",
        Error::Prepare {
            step: wasiverse::PrepareStep::Reserved,
            ..
        } => "ERR_WASIVERSE_INVALID_GRANT",
        Error::Invalid { .. } => "ERR_WASIVERSE_INVALID",
        Error::Engine(e) => match e.kind() {
            EngineErrorKind::DisallowedImport => "ERR_WASIVERSE_DISALLOWED_IMPORT",
            EngineErrorKind::PoolExhausted => "ERR_WASIVERSE_POOL_EXHAUSTED",
            EngineErrorKind::Protocol => "ERR_WASIVERSE_PROTOCOL",
            _ => "ERR_WASIVERSE_RUNTIME",
        },
        _ => "ERR_WASIVERSE_RUNTIME",
    };
    if let Error::SnapshotFailed { reason, output, .. } = &err {
        // A refused snapshot carries its reason and the output of the code that ran, or none
        // when no code ran, as base64 JSON after the code; the JavaScript layer reads it back.
        let detail = serde_json::json!({
            "reason": reason,
            "output": output.as_ref().map(|o| serde_json::json!({
                "stdoutB64": b64_encode(&o.stdout),
                "stderrB64": b64_encode(&o.stderr),
            })),
        });
        let detail = b64_encode(detail.to_string().as_bytes());
        return napi::Error::new(Status::GenericFailure, format!("[{code} {detail}] {err}"));
    }
    coded_error(code, err)
}

/// An argument JavaScript passed wrongly, with the code the library gives a wrong argument.
pub fn invalid(msg: impl std::fmt::Display) -> napi::Error {
    coded_error("ERR_WASIVERSE_INVALID", msg)
}

/// Encode bytes as standard base64.
pub fn b64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((triple >> 18) & 0x3f) as usize] as char);
        out.push(T[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Decode standard base64.
pub fn b64_decode(s: &str) -> napi::Result<Vec<u8>> {
    let bytes: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !bytes.len().is_multiple_of(4) {
        return Err(coded_error(
            "ERR_WASIVERSE_PROTOCOL",
            "invalid base64 length",
        ));
    }
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let v0 = b64_val(chunk[0])?;
        let v1 = b64_val(chunk[1])?;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        let v2 = if p2 { 0 } else { b64_val(chunk[2])? };
        let v3 = if p3 { 0 } else { b64_val(chunk[3])? };
        let triple = ((v0 as u32) << 18) | ((v1 as u32) << 12) | ((v2 as u32) << 6) | (v3 as u32);
        out.push(((triple >> 16) & 0xff) as u8);
        if !p2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !p3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

fn b64_val(b: u8) -> napi::Result<u8> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(coded_error(
            "ERR_WASIVERSE_PROTOCOL",
            "invalid base64 character",
        )),
    }
}

/// A non-negative integer given as a number or a bigint's decimal string.
pub fn u64_of(v: &Value, field: &str) -> napi::Result<u64> {
    match v {
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                return Ok(u);
            }
            match n.as_f64() {
                Some(f) if f.is_finite() && f >= 0.0 && f.fract() == 0.0 => Ok(f as u64),
                _ => Err(invalid(format!("{field} must be a non-negative integer"))),
            }
        }
        Value::String(s) => s
            .parse::<u64>()
            .map_err(|_| invalid(format!("{field} string '{s}' is not a valid u64"))),
        _ => Err(invalid(format!(
            "{field} must be an integer, bigint, or decimal string"
        ))),
    }
}

/// A limit the options may leave out (its default), set to `null` (none), or give.
pub fn limit(opts: &Value, field: &str, default: Option<u64>) -> napi::Result<Option<u64>> {
    match opts.get(field) {
        None => Ok(default),
        Some(Value::Null) => Ok(None),
        Some(v) => u64_of(v, field).map(Some),
    }
}

/// A limit in bytes, as [`limit`] reads it.
pub fn limit_usize(
    opts: &Value,
    field: &str,
    default: Option<usize>,
) -> napi::Result<Option<usize>> {
    limit(opts, field, default.map(|d| d as u64))?
        .map(|u| usize::try_from(u).map_err(|_| invalid(format!("{field} is too large"))))
        .transpose()
}

/// A time in milliseconds the options may leave out (its default), set to `null` (none), or
/// give, finite and above 0.
pub fn millis(
    opts: &Value,
    field: &str,
    default: Option<Duration>,
) -> napi::Result<Option<Duration>> {
    match opts.get(field) {
        None => Ok(default),
        Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(ms) if ms.is_finite() && ms > 0.0 => {
                Ok(Some(Duration::from_secs_f64(ms / 1000.0)))
            }
            _ => Err(invalid(format!(
                "{field} must be finite and positive, or null for no bound"
            ))),
        },
    }
}

/// A string field, if present.
pub fn text<'a>(opts: &'a Value, field: &str) -> Option<&'a str> {
    opts.get(field).and_then(Value::as_str)
}

/// A JavaScript number for a count that may pass `2^53 - 1`.
pub fn js_count(n: u64) -> Value {
    Value::from(n.min(MAX_JS_SAFE_INTEGER))
}
