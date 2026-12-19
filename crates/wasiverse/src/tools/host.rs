#![forbid(unsafe_code)]
//! The frame host: it admits each frame by its length, parses it, answers `list` itself, checks
//! a call's arguments, and hands the gate and the tool out as steps; then it encodes the answer
//! and keeps every frame in the record.

use super::json::{
    ECHO_CHARS, NESTING, Refused, Value, cut, echo, encode, encode_units, general, parse_frame,
    shown, units,
};
use super::schema::Validator;
use super::{PROTOCOL_VERSION, Tool, ToolCall, ToolOutcome, ToolRecord};
use crate::error::Error;

/// A request frame's cap.
pub(crate) const REQUEST_BYTES: usize = 1 << 20;
/// An answer's cap.
const RESPONSE_BYTES: usize = 16 << 20;
/// The longest message the program is told, in characters.
const MESSAGE_CHARS: usize = 4096;
/// The frames a record lists, whatever the limit.
const RECORD_OUTCOMES: usize = 1000;
/// The largest frame id echoed back.
const MAX_ID: i64 = (1 << 53) - 1;
/// The longest fault the record keeps.
const FAULT_CHARS: usize = 200;

/// What the host makes of a frame or an answer: the bytes the program reads, or the gate or the
/// tool to ask next.
#[derive(Debug)]
pub(crate) enum Step {
    Answer(Vec<u8>),
    Gate(ToolCall),
    Tool(ToolCall),
}

/// A call that has passed its checks and waits for the gate or the tool.
struct InFlight {
    seq: u64,
    frame_id: Option<i64>,
    call: ToolCall,
    size: usize,
    name: String,
}

pub(crate) struct ToolHost {
    tools: Vec<Tool>,
    gated: bool,
    max_calls: Option<u64>,
    max_bytes: Option<usize>,
    frames: u64,
    admitted: usize,
    pending: Option<(u64, usize)>,
    outcomes: Vec<ToolOutcome>,
    abandoned: u64,
    tools_json: Option<Vec<u8>>,
    call: Option<InFlight>,
}

fn bounded(message: &str) -> String {
    let u = units(message);
    String::from_utf16_lossy(cut(&u, MESSAGE_CHARS))
}

fn fault_of(e: &Error) -> String {
    let text = e.to_string();
    let first = text.trim().lines().next().unwrap_or_default().to_string();
    first.chars().take(FAULT_CHARS).collect()
}

fn head(frame_id: Option<i64>, ok: bool) -> Vec<u8> {
    let id = frame_id.map_or_else(|| "null".to_string(), |i| i.to_string());
    let ok = if ok { "true" } else { "false" };
    format!("{{\"v\":{PROTOCOL_VERSION},\"id\":{id},\"ok\":{ok},").into_bytes()
}

/// An error answer: `{"v":1,"id":..,"ok":false,"error":{"kind":..,"message":..}}`.
fn error_answer(frame_id: Option<i64>, kind: &str, message: &[u16]) -> Vec<u8> {
    let mut out = head(frame_id, false);
    out.extend_from_slice(b"\"error\":{\"kind\":");
    encode_units(&mut out, &units(kind));
    out.extend_from_slice(b",\"message\":");
    encode_units(&mut out, cut(message, MESSAGE_CHARS));
    out.extend_from_slice(b"}}");
    out
}

/// Why a tool's result has no JSON form, or `None`.
fn no_json_form(v: &Value, depth: i64) -> Option<String> {
    if depth > NESTING - 2 {
        return Some(format!(
            "the value nests deeper than {} levels",
            NESTING - 2
        ));
    }
    match v {
        Value::Float(f) if !f.is_finite() => Some(format!("{f} is not a finite number")),
        Value::BigInt(t) if !super::json::is_integer_text(t) => {
            Some("a BigInt holds text that is not an integer's digits".into())
        }
        Value::Array(items) => items.iter().find_map(|i| no_json_form(i, depth + 1)),
        Value::Object(pairs) => {
            if pairs.len() == 1 && pairs[0].0 == "$bytes" {
                return Some("a dict whose only key is \"$bytes\" would read as bytes".into());
            }
            pairs.iter().find_map(|(_, i)| no_json_form(i, depth + 1))
        }
        _ => None,
    }
}

impl ToolHost {
    pub(crate) fn new(
        tools: Vec<Tool>,
        gated: bool,
        max_calls: Option<u64>,
        max_bytes: Option<usize>,
    ) -> Self {
        Self {
            tools,
            gated,
            max_calls,
            max_bytes,
            frames: 0,
            admitted: 0,
            pending: None,
            outcomes: Vec::new(),
            abandoned: 0,
            tools_json: None,
            call: None,
        }
    }

    /// The largest frame the engine copies before it asks the host: 0 once the frames are used
    /// up, the request bytes left when fewer than a frame's cap, else the cap.
    pub(crate) fn pre_copy_cap(&self) -> usize {
        if self.max_calls.is_some_and(|m| self.frames >= m) {
            return 0;
        }
        match self.max_bytes {
            Some(most) => REQUEST_BYTES.min(most.saturating_sub(self.admitted)),
            None => REQUEST_BYTES,
        }
    }

    pub(crate) fn record(&self) -> ToolRecord {
        ToolRecord {
            requests: self.frames,
            outcomes: self.outcomes.clone(),
            unlisted: self.frames - self.outcomes.len() as u64,
            abandoned: self.abandoned,
        }
    }

    fn note(&mut self, outcome: ToolOutcome) {
        if outcome.abandoned {
            self.abandoned += 1;
        }
        if self.outcomes.len() < RECORD_OUTCOMES {
            self.outcomes.push(outcome);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn noted(
        &mut self,
        seq: u64,
        op: Option<&str>,
        tool: Option<&str>,
        outcome: &str,
        message: Option<String>,
        size: usize,
        answer: &[u8],
        fault: Option<String>,
    ) {
        self.note(ToolOutcome {
            seq,
            op: op.map(str::to_string),
            tool: tool.map(str::to_string),
            outcome: outcome.to_string(),
            message,
            request_bytes: size,
            response_bytes: answer.len(),
            fault,
            abandoned: false,
        });
    }

    /// Count a frame from its length alone: an answer for one past the frame limit, over the
    /// cap, or past the request-byte limit, else `None`, and the length is kept for the frame.
    pub(crate) fn admit(&mut self, length: usize) -> Option<Vec<u8>> {
        self.frames += 1;
        let seq = self.frames;
        self.pending = None;
        let (kind, message) = if let Some(most) = self.max_calls.filter(|m| seq > *m) {
            (
                "budget_exceeded",
                format!("this run allows {most} tool requests; this was request {seq}"),
            )
        } else if length > REQUEST_BYTES {
            (
                "too_large",
                format!("the frame is {length} bytes; at most {REQUEST_BYTES} (1 MiB)"),
            )
        } else if let Some(most) = self.max_bytes.filter(|m| self.admitted + length > *m) {
            (
                "budget_exceeded",
                format!(
                    "this run allows {most} bytes of tool requests; {} are used, and this frame \
                     is {length}",
                    self.admitted
                ),
            )
        } else {
            self.admitted += length;
            self.pending = Some((seq, length));
            return None;
        };
        let answer = error_answer(None, kind, &units(&message));
        self.noted(seq, None, None, kind, Some(message), length, &answer, None);
        Some(answer)
    }

    /// Count and answer a frame the engine did not copy: past the frame limit, over the cap, or
    /// past the byte limit. A length the limits would let in is still refused, as too large
    /// for the cap the engine was given, since no body follows it.
    pub(crate) fn admit_uncopied(&mut self, length: usize) -> Vec<u8> {
        if let Some(answer) = self.admit(length) {
            return answer;
        }
        self.admitted -= length;
        let seq = self.pending.take().map_or(self.frames, |(s, _)| s);
        let message = format!("the frame is {length} bytes; more than this run copies");
        let answer = error_answer(None, "too_large", &units(&message));
        self.noted(
            seq,
            None,
            None,
            "too_large",
            Some(message),
            length,
            &answer,
            None,
        );
        answer
    }

    /// The answer to a frame, or the gate or the tool to ask before there is one.
    pub(crate) fn frame(&mut self, frame: &[u8]) -> Step {
        if self.pending.is_none()
            && let Some(early) = self.admit(frame.len())
        {
            return Step::Answer(early);
        }
        let Some((seq, admitted)) = self.pending.take() else {
            return Step::Answer(error_answer(None, "protocol", &units("no frame admitted")));
        };
        if admitted != frame.len() {
            let message = format!(
                "the request was admitted at {admitted} bytes but {} arrived",
                frame.len()
            );
            let answer = error_answer(None, "protocol", &units(&message));
            let fault = Some(format!("RuntimeError: {message}"));
            self.noted(
                seq,
                None,
                None,
                "protocol",
                Some(message),
                frame.len(),
                &answer,
                fault,
            );
            return Step::Answer(answer);
        }
        self.envelope(seq, frame)
    }

    /// The envelope of a frame: it parses, its id and version, its operation and, for a call,
    /// the tool it names and its arguments.
    /// A frame answered with an error of `kind`, and noted in the record.
    #[allow(clippy::too_many_arguments)]
    fn refused(
        &mut self,
        seq: u64,
        size: usize,
        op: Option<&str>,
        name: Option<&str>,
        kind: &str,
        message: &[u16],
        frame_id: Option<i64>,
    ) -> Step {
        let answer = error_answer(frame_id, kind, message);
        let shown = String::from_utf16_lossy(cut(message, MESSAGE_CHARS));
        self.noted(seq, op, name, kind, Some(shown), size, &answer, None);
        Step::Answer(answer)
    }

    /// A frame's envelope: it parses, its version, and its operation.
    fn envelope(&mut self, seq: u64, frame: &[u8]) -> Step {
        let size = frame.len();
        let request = match parse_frame(frame) {
            Ok(r) => Value::Object(r),
            Err(Refused(message)) => {
                return self.refused(seq, size, None, None, "protocol", &message, None);
            }
        };
        let frame_id = match request.get("id") {
            Some(Value::Int(i)) if (0..=MAX_ID).contains(i) => Some(*i),
            _ => None,
        };
        if request.get("v") != Some(&Value::Int(1)) {
            let asked = request.get("v").map_or_else(|| "none".to_string(), shown);
            let message = format!(
                "this host serves protocol version {PROTOCOL_VERSION}; the frame asks for {asked}"
            );
            return self.refused(
                seq,
                size,
                None,
                None,
                "protocol",
                &units(&message),
                frame_id,
            );
        }
        match request.get("op") {
            Some(Value::String(op)) if op == "list" => self.list(seq, size, frame_id),
            Some(Value::String(op)) if op == "call" => {
                self.call_frame(seq, size, frame_id, &request)
            }
            other => {
                let reserved = if other == Some(&Value::from("batch")) {
                    " (batch is reserved for a later version)"
                } else {
                    ""
                };
                let named = other.map_or_else(|| "null".to_string(), shown);
                let message =
                    format!("unknown operation {named}; this host serves list and call{reserved}");
                self.refused(
                    seq,
                    size,
                    None,
                    None,
                    "protocol",
                    &units(&message),
                    frame_id,
                )
            }
        }
    }

    /// A call frame: its tool and its arguments, checked, then the gate or the tool to ask.
    fn call_frame(
        &mut self,
        seq: u64,
        size: usize,
        frame_id: Option<i64>,
        request: &Value,
    ) -> Step {
        let Some(Value::String(raw)) = request.get("tool") else {
            let message = units("a call names its tool with a string");
            return self.refused(
                seq,
                size,
                Some("call"),
                None,
                "protocol",
                &message,
                frame_id,
            );
        };
        let name = String::from_utf16_lossy(cut(&units(raw), ECHO_CHARS));
        let failed = |host: &mut Self, kind: &str, message: String| {
            let m = units(&message);
            host.refused(seq, size, Some("call"), Some(&name), kind, &m, frame_id)
        };
        let Some(tool) = self.tools.iter().find(|t| t.name() == raw).cloned() else {
            let offered: Vec<&str> = self.tools.iter().map(Tool::name).collect();
            let offered = if offered.is_empty() {
                "none".to_string()
            } else {
                offered.join(", ")
            };
            let message = format!("no tool named {}; this run offers: {offered}", echo(raw));
            return failed(self, "unknown_tool", message);
        };
        let args = request
            .get("args")
            .cloned()
            .unwrap_or(Value::Object(Vec::new()));
        if !matches!(args, Value::Object(_)) {
            let message = format!("{}: the arguments must be an object", tool.name());
            return failed(self, "invalid_arguments", message);
        }
        if let Some(error) = Validator::new(tool.input_schema()).check(&args) {
            return failed(
                self,
                "invalid_arguments",
                format!("{}: {error}", tool.name()),
            );
        }
        let call = ToolCall {
            seq,
            tool,
            arguments: args,
            request_bytes: size,
        };
        self.call = Some(InFlight {
            seq,
            frame_id,
            call: call.clone(),
            size,
            name: name.clone(),
        });
        if self.gated {
            Step::Gate(call)
        } else {
            Step::Tool(call)
        }
    }

    fn list(&mut self, seq: u64, size: usize, frame_id: Option<i64>) -> Step {
        if self.tools_json.is_none() {
            let mut out = Vec::new();
            let descriptors = Value::Array(self.tools.iter().map(Tool::descriptor).collect());
            encode(&mut out, &descriptors);
            self.tools_json = Some(out);
        }
        let array = self.tools_json.as_deref().unwrap_or_default();
        let mut answer = head(frame_id, true);
        if answer.len() + b"\"tools\":".len() + array.len() + 1 > RESPONSE_BYTES {
            let message = units("the tool list is over the 16 MiB cap");
            let answer = error_answer(frame_id, "too_large", &message);
            let shown = Some("the tool list is over the 16 MiB cap".to_string());
            self.noted(
                seq,
                Some("list"),
                None,
                "too_large",
                shown,
                size,
                &answer,
                None,
            );
            return Step::Answer(answer);
        }
        answer.extend_from_slice(b"\"tools\":");
        answer.extend_from_slice(array);
        answer.push(b'}');
        self.noted(seq, Some("list"), None, "ok", None, size, &answer, None);
        Step::Answer(answer)
    }

    /// The call that waits, finished with an answer of `kind`.
    fn finish(&mut self, kind: &str, message: Option<String>, fault: Option<String>) -> Vec<u8> {
        let Some(f) = self.call.take() else {
            return error_answer(None, "protocol", &units("no call waits for an answer"));
        };
        let answer = match &message {
            Some(m) => error_answer(f.frame_id, kind, &units(m)),
            None => Vec::new(),
        };
        self.noted(
            f.seq,
            Some("call"),
            Some(&f.name),
            kind,
            message.map(|m| bounded(&m)),
            f.size,
            &answer,
            fault,
        );
        answer
    }

    /// The time limit of the tool the waiting call names.
    pub(crate) fn waiting_limit(&self) -> Option<std::time::Duration> {
        self.call.as_ref().and_then(|f| f.call.tool.timeout())
    }

    fn waiting_name(&self) -> String {
        self.call
            .as_ref()
            .map(|f| f.call.tool.name().to_string())
            .unwrap_or_default()
    }

    /// The gate's verdict on the call that waits: the tool to run next, or the refusal.
    pub(crate) fn gate_answered(&mut self, verdict: Result<bool, Error>) -> Step {
        let name = self.waiting_name();
        let refused = format!("{name} was refused");
        let answer = match verdict {
            Ok(true) => match &self.call {
                Some(f) => return Step::Tool(f.call.clone()),
                None => return Step::Answer(self.finish("protocol", None, None)),
            },
            Ok(false) => self.finish("denied", Some(refused), None),
            Err(Error::ToolDenied { message } | Error::ToolError { message }) => {
                self.finish("denied", Some(bounded(&message)), None)
            }
            Err(other) => {
                let fault = fault_of(&other);
                self.finish("denied", Some(refused), Some(fault))
            }
        };
        Step::Answer(answer)
    }

    /// The tool's result for the call that waits, as the answer the program reads.
    pub(crate) fn tool_answered(&mut self, result: Result<Value, Error>) -> Vec<u8> {
        let name = self.waiting_name();
        let internal = format!("{name} failed (internal error)");
        let value = match result {
            Ok(v) => v,
            Err(Error::ToolDenied { message }) => {
                return self.finish("denied", Some(bounded(&message)), None);
            }
            Err(Error::ToolError { message }) => {
                return self.finish("tool_error", Some(bounded(&message)), None);
            }
            Err(other) => {
                let fault = fault_of(&other);
                return self.finish("tool_error", Some(internal), Some(fault));
            }
        };
        if let Some(why) = no_json_form(&value, 0) {
            return self.finish(
                "tool_error",
                Some(internal),
                Some(format!("_NotJSON: {why}")),
            );
        }
        let Some(f) = self.call.take() else {
            return error_answer(None, "protocol", &units("no call waits for an answer"));
        };
        let mut answer = head(f.frame_id, true);
        answer.extend_from_slice(b"\"value\":");
        encode(&mut answer, &value);
        answer.push(b'}');
        if answer.len() > RESPONSE_BYTES {
            let message = format!(
                "the result of {name} is {} bytes encoded, over the {RESPONSE_BYTES}-byte \
                 (16 MiB) cap",
                answer.len()
            );
            self.call = Some(f);
            return self.finish("too_large", Some(message), None);
        }
        self.noted(
            f.seq,
            Some("call"),
            Some(&f.name),
            "ok",
            None,
            f.size,
            &answer,
            None,
        );
        answer
    }

    /// The call that waits, answered without its tool's result: `timeout` or `cancelled`, with
    /// `message`, and whether the tool was left running.
    pub(crate) fn interrupted(&mut self, kind: &str, message: String, abandoned: bool) -> Vec<u8> {
        self.ended(kind, message, None, abandoned)
    }

    /// The call that waits, ended with `kind` and `message` as the caller chose, `fault` kept in
    /// the record, and whether the tool was left running.
    pub(crate) fn ended(
        &mut self,
        kind: &str,
        message: String,
        fault: Option<String>,
        abandoned: bool,
    ) -> Vec<u8> {
        let seq = self.call.as_ref().map(|f| f.seq);
        let answer = self.finish(kind, Some(message), fault);
        if abandoned {
            self.abandoned += 1;
            if let Some(last) = self.outcomes.last_mut().filter(|o| Some(o.seq) == seq) {
                last.abandoned = true;
            }
        }
        answer
    }

    /// The message of a call that ran out of time: at the run's timeout when that came first,
    /// else after the tool's own limit.
    pub(crate) fn timeout_message(&self, at_deadline: bool) -> String {
        let name = self.waiting_name();
        let limit = self.call.as_ref().and_then(|f| f.call.tool.timeout());
        match (at_deadline, limit) {
            (true, _) => format!("{name} timed out at the run's timeout"),
            (false, Some(t)) => format!("{name} timed out after {} s", general(t.as_secs_f64())),
            (false, None) => format!("{name} timed out"),
        }
    }

    pub(crate) fn cancelled_message(&self) -> String {
        format!("{} was cancelled", self.waiting_name())
    }
}

#[cfg(test)]
mod admission_tests {
    use super::*;

    fn outcome_of(host: &ToolHost) -> (String, usize) {
        let last = host.record().outcomes.last().cloned().unwrap();
        (last.outcome, last.request_bytes)
    }

    #[test]
    fn a_frame_past_the_byte_budget_is_refused_from_its_length_before_its_body_is_copied() {
        let mut host = ToolHost::new(Vec::new(), false, None, Some(1_000_000));
        assert_eq!(host.pre_copy_cap(), 1_000_000);
        assert!(host.admit(400_071).is_none());
        assert!(host.admit(400_071).is_none());
        // The engine copies no frame longer than this; it hands over the length alone.
        assert_eq!(host.pre_copy_cap(), 1_000_000 - 800_142);
        assert!(host.pre_copy_cap() < 400_071);
        let refused = host.admit(400_071).expect("refused from its length");
        assert!(
            String::from_utf8(refused)
                .unwrap()
                .contains("budget_exceeded")
        );
        assert_eq!(outcome_of(&host), ("budget_exceeded".to_string(), 400_071));
        // The refused frame used none of the limit: a small one after it fits.
        assert!(host.admit(2).is_none());
        assert_eq!(host.record().requests, 4);
    }

    #[test]
    fn a_frame_past_the_frame_cap_is_refused_from_its_length_before_its_body_is_copied() {
        let mut host = ToolHost::new(Vec::new(), false, None, None);
        assert_eq!(host.pre_copy_cap(), REQUEST_BYTES);
        let refused = host
            .admit(REQUEST_BYTES + 1)
            .expect("refused from its length");
        assert!(String::from_utf8(refused).unwrap().contains("too_large"));
        assert_eq!(
            outcome_of(&host),
            ("too_large".to_string(), REQUEST_BYTES + 1)
        );
    }

    #[test]
    fn once_the_frames_are_used_up_no_frame_is_copied() {
        let mut host = ToolHost::new(Vec::new(), false, Some(1), None);
        assert!(host.admit(10).is_none());
        assert_eq!(host.pre_copy_cap(), 0);
        let refused = host.admit(10).expect("refused from its length");
        assert!(
            String::from_utf8(refused)
                .unwrap()
                .contains("budget_exceeded")
        );
    }
}
