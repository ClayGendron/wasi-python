#![forbid(unsafe_code)]
//! JSON as the tool protocol reads and writes it: a value type that keeps the order of an
//! object's keys and holds bytes, the strict parse of a request frame, and the encoding of an
//! answer. Every rule here is the protocol's, so an answer is the same bytes on every host: the
//! parse refuses what the reference host refuses with the same message, and the encoding is
//! compact ASCII JSON with the reference host's spelling of a number.

use crate::error::Error;
use crate::options::invalid;

/// A JSON value as a tool sees it: its arguments, and what it returns.
///
/// An object keeps its keys in the order they came. `Bytes` is the protocol's
/// `{"$bytes": "<base64>"}`: a tool receives bytes only where its input schema says
/// `{"type": "string", "contentEncoding": "base64"}`, and bytes it returns reach the program as
/// bytes. An integer too wide for 64 bits is kept as its decimal text in `BigInt`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    /// An integer too wide for 64 bits, as its decimal text. Make one with [`Value::big_int`],
    /// which checks the text; other text is never written into a frame, but written as `null`.
    BigInt(String),
    Float(f64),
    String(String),
    Bytes(Vec<u8>),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// Read JSON text, keeping the order of each object's keys. A `{"$bytes": ...}` object stays
    /// an object here; the protocol decodes it only in a frame.
    pub fn parse(text: &str) -> Result<Value, Error> {
        if nesting(text.as_bytes(), PARSE_NESTING) > PARSE_NESTING {
            return Err(invalid(format!(
                "the JSON nests deeper than {PARSE_NESTING} levels"
            )));
        }
        let chars: Vec<char> = text.chars().collect();
        let value = Parser { s: &chars }
            .document()
            .map_err(|e| invalid(String::from_utf16_lossy(&e.0)))?;
        to_value(value, false).map_err(|e| invalid(String::from_utf16_lossy(&e.0)))
    }

    /// An integer too wide for 64 bits, from its decimal text: an optional minus and digits.
    /// Other text is refused, so no caller can write raw text into a frame through it.
    pub fn big_int(text: impl Into<String>) -> Result<Value, Error> {
        let text = text.into();
        if is_integer_text(&text) {
            Ok(Value::BigInt(text))
        } else {
            Err(invalid(format!(
                "{} is not an integer's digits",
                shown(&Value::String(text))
            )))
        }
    }

    /// The value as compact ASCII JSON, as an answer carries it.
    pub fn to_json(&self) -> String {
        let mut out = Vec::new();
        encode(&mut out, self);
        String::from_utf8_lossy(&out).into_owned()
    }

    /// The value at `key` of an object, or `None`.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }
}

/// What indexing finds where there is nothing: a missing key, a position past the end, or a
/// value that is not an object or an array.
static NULL: Value = Value::Null;

impl std::ops::Index<&str> for Value {
    type Output = Value;

    /// The value at `key` of an object, or `Null` when there is none, as `serde_json` indexes.
    fn index(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NULL)
    }
}

impl std::ops::Index<usize> for Value {
    type Output = Value;

    /// The item at `position` of an array, or `Null` when there is none, as `serde_json` indexes.
    fn index(&self, position: usize) -> &Value {
        match self {
            Value::Array(items) => items.get(position).unwrap_or(&NULL),
            _ => &NULL,
        }
    }
}

impl From<Value> for serde_json::Value {
    /// The value as `serde_json` holds it. Bytes become `{"$bytes": "<base64>"}`, as the protocol
    /// writes them, an integer wider than 64 bits becomes the nearest float, a float with no JSON
    /// spelling becomes `null`, and an object's keys take `serde_json`'s order.
    fn from(value: Value) -> Self {
        let number = |f: f64| serde_json::Number::from_f64(f).map_or(Self::Null, Self::Number);
        match value {
            Value::Null => Self::Null,
            Value::Bool(b) => Self::Bool(b),
            Value::Int(i) => Self::from(i),
            Value::BigInt(digits) => digits.parse().map_or(Self::Null, number),
            Value::Float(f) => number(f),
            Value::String(s) => Self::String(s),
            Value::Bytes(b) => serde_json::json!({ "$bytes": base64_encode(&b) }),
            Value::Array(items) => Self::Array(items.into_iter().map(Self::from).collect()),
            Value::Object(pairs) => {
                Self::Object(pairs.into_iter().map(|(k, v)| (k, Self::from(v))).collect())
            }
        }
    }
}

impl From<serde_json::Value> for Value {
    /// A `serde_json` value, whose objects hold their keys in name order.
    fn from(v: serde_json::Value) -> Self {
        match v {
            serde_json::Value::Null => Value::Null,
            serde_json::Value::Bool(b) => Value::Bool(b),
            serde_json::Value::Number(n) => match (n.as_i64(), n.as_u64()) {
                (Some(i), _) => Value::Int(i),
                (None, Some(u)) => Value::BigInt(u.to_string()),
                _ => Value::Float(n.as_f64().unwrap_or(0.0)),
            },
            serde_json::Value::String(s) => Value::String(s),
            serde_json::Value::Array(a) => Value::Array(a.into_iter().map(Value::from).collect()),
            serde_json::Value::Object(o) => {
                Value::Object(o.into_iter().map(|(k, v)| (k, Value::from(v))).collect())
            }
        }
    }
}

macro_rules! value_from {
    ($($t:ty => $arm:expr),* $(,)?) => {
        $(impl From<$t> for Value {
            fn from(v: $t) -> Self {
                $arm(v)
            }
        })*
    };
}

value_from!(
    bool => Value::Bool,
    i64 => Value::Int,
    f64 => Value::Float,
    String => Value::String,
    Vec<u8> => Value::Bytes,
    Vec<Value> => Value::Array,
);

impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(i64::from(v))
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::String(v.to_string())
    }
}

// -------------------------------------------------------------------------------------------
// Text as the reference host holds it: UTF-16 units, so a lone surrogate an escape made can be
// carried into a message and written back out as the escape it came from.

/// A refusal of a frame: the message of a `protocol` answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refused(pub(crate) Vec<u16>);

impl Refused {
    pub(crate) fn new(message: impl AsRef<str>) -> Self {
        Self(units(message.as_ref()))
    }
}

pub(crate) fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The number of characters in `u`: a surrogate pair is one, a lone surrogate one.
pub(crate) fn char_len(u: &[u16]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < u.len() {
        i += pair_at(u, i);
        n += 1;
    }
    n
}

fn pair_at(u: &[u16], i: usize) -> usize {
    let high = (0xD800..0xDC00).contains(&u[i]);
    if high && i + 1 < u.len() && (0xDC00..0xE000).contains(&u[i + 1]) {
        2
    } else {
        1
    }
}

/// The first `n` characters of `u`.
pub(crate) fn cut(u: &[u16], n: usize) -> &[u16] {
    let mut i = 0;
    let mut taken = 0;
    while i < u.len() && taken < n {
        i += pair_at(u, i);
        taken += 1;
    }
    &u[..i]
}

fn has_lone_surrogate(u: &[u16]) -> bool {
    let mut i = 0;
    while i < u.len() {
        let step = pair_at(u, i);
        if step == 1 && (0xD800..0xE000).contains(&u[i]) {
            return true;
        }
        i += step;
    }
    false
}

/// The longest piece of the program's text a message repeats.
pub(crate) const ECHO_CHARS: usize = 64;

/// A piece of the program's text for a message: cut to 64 characters, in quotes.
pub(crate) fn echo_units(u: &[u16]) -> Vec<u16> {
    let mut out = units("'");
    out.extend_from_slice(cut(u, ECHO_CHARS));
    out.extend(units("'"));
    if char_len(u) > ECHO_CHARS {
        out.extend(units("..."));
    }
    out
}

/// A string for a message, cut and quoted.
pub(crate) fn echo(s: &str) -> String {
    String::from_utf16_lossy(&echo_units(&units(s)))
}

/// A value for a message, at a cost bounded whatever its size: a string cut and quoted, any
/// other value named by its kind and size.
pub(crate) fn shown(v: &Value) -> String {
    match v {
        Value::String(s) => echo(s),
        Value::Null => "null".into(),
        Value::Bool(b) => if *b { "true" } else { "false" }.into(),
        Value::Int(i) => i.to_string(),
        Value::BigInt(t) => {
            if t.trim_start_matches('-').len() <= ECHO_CHARS {
                t.clone()
            } else {
                "a long integer".into()
            }
        }
        Value::Float(f) => float_repr(*f),
        Value::Array(a) => format!("an array of {} items", a.len()),
        Value::Object(o) => format!("an object of {} keys", o.len()),
        Value::Bytes(b) => format!("{} bytes", b.len()),
    }
}

/// The kind of a value, as a message names it.
pub(crate) fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Int(_) | Value::BigInt(_) => "integer",
        Value::Float(_) => "number",
        Value::String(_) => "string",
        Value::Bytes(_) => "bytes",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

// -------------------------------------------------------------------------------------------
// Numbers spelled as the reference host spells them.

/// A float as the reference host writes it: the shortest digits that read back the same, plain
/// from 1e-4 up to 1e16 with at least one digit after the point, else in exponent form.
pub(crate) fn float_repr(f: f64) -> String {
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    let sci = format!("{f:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    if !(-4..16).contains(&exp) {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let esign = if exp < 0 { '-' } else { '+' };
        return format!("{sign}{first}{point}e{esign}{:02}", exp.abs());
    }
    let point = exp + 1;
    if point <= 0 {
        let zeros = "0".repeat(point.unsigned_abs() as usize);
        return format!("{sign}0.{zeros}{digits}");
    }
    let point = point as usize;
    if digits.len() <= point {
        let zeros = "0".repeat(point - digits.len());
        return format!("{sign}{digits}{zeros}.0");
    }
    format!("{sign}{}.{}", &digits[..point], &digits[point..])
}

/// A number of seconds as the reference host's general format writes it: six significant
/// digits, trailing zeros dropped, in exponent form below 1e-4 and from 1e6.
pub(crate) fn general(f: f64) -> String {
    if f == 0.0 {
        return "0".into();
    }
    let sci = format!("{f:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let m = mantissa.trim_end_matches('0').trim_end_matches('.');
        let esign = if exp < 0 { '-' } else { '+' };
        return format!("{m}e{esign}{:02}", exp.abs());
    }
    let decimals = (5 - exp).max(0) as usize;
    let fixed = format!("{f:.decimals$}");
    if fixed.contains('.') {
        fixed
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        fixed
    }
}

// -------------------------------------------------------------------------------------------
// The encoding of an answer.

pub(crate) fn encode(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Int(i) => out.extend_from_slice(i.to_string().as_bytes()),
        Value::BigInt(t) if is_integer_text(t) => out.extend_from_slice(t.as_bytes()),
        Value::BigInt(t) => {
            debug_assert!(
                is_integer_text(t),
                "a BigInt holds text that is not digits: {t:?}"
            );
            out.extend_from_slice(b"null");
        }
        Value::Float(f) => out.extend_from_slice(float_repr(*f).as_bytes()),
        Value::String(s) => encode_units(out, &units(s)),
        Value::Bytes(b) => {
            out.extend_from_slice(b"{\"$bytes\":\"");
            out.extend_from_slice(base64_encode(b).as_bytes());
            out.extend_from_slice(b"\"}");
        }
        Value::Array(items) => {
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                encode(out, item);
            }
            out.push(b']');
        }
        Value::Object(pairs) => {
            out.push(b'{');
            for (i, (k, item)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                encode_units(out, &units(k));
                out.push(b':');
                encode(out, item);
            }
            out.push(b'}');
        }
    }
}

/// A string as ASCII JSON: every character outside the printable ASCII range escaped, as its
/// UTF-16 units.
pub(crate) fn encode_units(out: &mut Vec<u8>, u: &[u16]) {
    out.push(b'"');
    for &c in u {
        match c {
            0x22 => out.extend_from_slice(b"\\\""),
            0x5C => out.extend_from_slice(b"\\\\"),
            0x0A => out.extend_from_slice(b"\\n"),
            0x0D => out.extend_from_slice(b"\\r"),
            0x09 => out.extend_from_slice(b"\\t"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x0C => out.extend_from_slice(b"\\f"),
            0x20..=0x7E => out.push(c as u8),
            _ => out.extend_from_slice(format!("\\u{c:04x}").as_bytes()),
        }
    }
    out.push(b'"');
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Strict base64: only the alphabet, whole groups of four, and padding only at the end.
pub(crate) fn base64_decode(text: &[u16]) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let groups = text.len() / 4;
    for (g, group) in text.chunks(4).enumerate() {
        let mut n = 0u32;
        let mut pad = 0;
        for (i, &c) in group.iter().enumerate() {
            let v = match c {
                0x41..=0x5A => c - 0x41,
                0x61..=0x7A => c - 0x61 + 26,
                0x30..=0x39 => c - 0x30 + 52,
                0x2B => 62,
                0x2F => 63,
                0x3D if g + 1 == groups && i >= 2 => {
                    pad += 1;
                    0
                }
                _ => return None,
            };
            if pad > 0 && c != 0x3D {
                return None;
            }
            n = (n << 6) | u32::from(v);
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(out)
}

// -------------------------------------------------------------------------------------------
// The strict parse of a frame.

/// The deepest nesting of arrays and objects outside the frame's strings, read from its bytes
/// in one pass that stops once it passes `most`.
pub(crate) fn nesting(frame: &[u8], most: i64) -> i64 {
    let (mut depth, mut deepest) = (0i64, 0i64);
    let mut in_string = false;
    let mut i = 0;
    while i < frame.len() {
        let b = frame[i];
        if b == b'\\' && i + 1 < frame.len() {
            i += 2;
            continue;
        }
        if in_string {
            in_string = b != b'"';
        } else {
            match b {
                b'"' => in_string = true,
                b']' | b'}' => depth -= 1,
                b'[' | b'{' => {
                    depth += 1;
                    if depth > deepest {
                        deepest = depth;
                        if deepest > most {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    deepest
}

/// A parsed value before its strings are checked and its `$bytes` objects decoded.
enum P {
    Null,
    Bool(bool),
    Int(i64),
    Big(String),
    Float(f64),
    Str(Vec<u16>),
    Arr(Vec<P>),
    Obj(Vec<(Vec<u16>, P)>),
}

enum Fail {
    /// No value where one was expected, at this character.
    Stop(usize),
    /// A syntax error, with the decoder's message, at this character.
    At(&'static str, usize),
    /// A rule of the protocol, with its message.
    Rule(Refused),
}

struct Parser<'a> {
    s: &'a [char],
}

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

impl Parser<'_> {
    fn at(&self, i: usize) -> Option<char> {
        self.s.get(i).copied()
    }

    fn ws(&self, mut i: usize) -> usize {
        while self.at(i).is_some_and(is_ws) {
            i += 1;
        }
        i
    }

    fn syntax(&self, msg: &str, pos: usize) -> Refused {
        let line = self.s[..pos].iter().filter(|c| **c == '\n').count() + 1;
        let col = match self.s[..pos].iter().rposition(|c| *c == '\n') {
            Some(nl) => pos - nl,
            None => pos + 1,
        };
        let text = format!("{msg}: line {line} column {col} (char {pos})");
        let first: String = text.chars().take(200).collect();
        Refused::new(format!("the frame is not JSON ({first})"))
    }

    /// The whole text as one value, or the decoder's refusal of it.
    fn document(&self) -> Result<P, Refused> {
        if self.at(0) == Some('\u{feff}') {
            return Err(self.syntax("Unexpected UTF-8 BOM (decode using utf-8-sig)", 0));
        }
        let (value, end) = match self.value(self.ws(0)) {
            Ok(v) => v,
            Err(Fail::Stop(i)) => return Err(self.syntax("Expecting value", i)),
            Err(Fail::At(msg, i)) => return Err(self.syntax(msg, i)),
            Err(Fail::Rule(r)) => return Err(r),
        };
        let end = self.ws(end);
        if end != self.s.len() {
            return Err(self.syntax("Extra data", end));
        }
        Ok(value)
    }

    fn word(&self, i: usize, word: &str) -> bool {
        let n = word.chars().count();
        i + n <= self.s.len() && self.s[i..i + n].iter().copied().eq(word.chars())
    }

    fn value(&self, i: usize) -> Result<(P, usize), Fail> {
        let Some(c) = self.at(i) else {
            return Err(Fail::Stop(i));
        };
        let constant = |name: &str| {
            Fail::Rule(Refused::new(format!(
                "the frame holds {name}, which JSON does not allow"
            )))
        };
        match c {
            '"' => self.string(i + 1).map(|(s, e)| (P::Str(s), e)),
            '{' => self.object(i + 1),
            '[' => self.array(i + 1),
            'n' if self.word(i, "null") => Ok((P::Null, i + 4)),
            't' if self.word(i, "true") => Ok((P::Bool(true), i + 4)),
            'f' if self.word(i, "false") => Ok((P::Bool(false), i + 5)),
            'N' if self.word(i, "NaN") => Err(constant("NaN")),
            'I' if self.word(i, "Infinity") => Err(constant("Infinity")),
            '-' if self.word(i, "-Infinity") => Err(constant("-Infinity")),
            _ => self.number(i),
        }
    }

    fn digit(&self, i: usize) -> bool {
        self.at(i).is_some_and(|c| c.is_ascii_digit())
    }

    fn number(&self, start: usize) -> Result<(P, usize), Fail> {
        let mut i = start;
        if self.at(i) == Some('-') {
            i += 1;
            if i >= self.s.len() {
                return Err(Fail::Stop(start));
            }
        }
        match self.at(i) {
            Some('1'..='9') => {
                i += 1;
                while self.digit(i) {
                    i += 1;
                }
            }
            Some('0') => i += 1,
            _ => return Err(Fail::Stop(start)),
        }
        let last = self.s.len().saturating_sub(1);
        let mut is_float = false;
        if i < last && self.at(i) == Some('.') && self.digit(i + 1) {
            is_float = true;
            i += 2;
            while self.digit(i) {
                i += 1;
            }
        }
        if i < last && matches!(self.at(i), Some('e' | 'E')) {
            let e_start = i;
            i += 1;
            if i < last && matches!(self.at(i), Some('-' | '+')) {
                i += 1;
            }
            while self.digit(i) {
                i += 1;
            }
            if self.digit(i - 1) {
                is_float = true;
            } else {
                i = e_start;
            }
        }
        let text: String = self.s[start..i].iter().collect();
        if is_float {
            let f: f64 = text.parse().unwrap_or(f64::INFINITY);
            if !f.is_finite() {
                return Err(Fail::Rule(Refused::new(format!(
                    "the number {} is out of range",
                    echo(&text)
                ))));
            }
            return Ok((P::Float(f), i));
        }
        let n = text.chars().count();
        if n > 64 {
            return Err(Fail::Rule(Refused::new(format!(
                "an integer of {n} characters; at most 64"
            ))));
        }
        Ok((int_of(&text), i))
    }

    fn string(&self, mut end: usize) -> Result<(Vec<u16>, usize), Fail> {
        let begin = end - 1;
        let mut out = Vec::new();
        loop {
            let mut next = end;
            let mut c = '\0';
            while next < self.s.len() {
                c = self.s[next];
                if c == '"' || c == '\\' {
                    break;
                }
                if (c as u32) <= 0x1f {
                    return Err(Fail::At("Invalid control character at", next));
                }
                next += 1;
            }
            if next >= self.s.len() {
                return Err(Fail::At("Unterminated string starting at", begin));
            }
            for ch in &self.s[end..next] {
                let mut buf = [0u16; 2];
                out.extend_from_slice(ch.encode_utf16(&mut buf));
            }
            next += 1;
            if c == '"' {
                return Ok((out, next));
            }
            if next == self.s.len() {
                return Err(Fail::At("Unterminated string starting at", begin));
            }
            let e = self.s[next];
            if e != 'u' {
                end = next + 1;
                let unit = match e {
                    '"' => 0x22,
                    '\\' => 0x5C,
                    '/' => 0x2F,
                    'b' => 0x08,
                    'f' => 0x0C,
                    'n' => 0x0A,
                    'r' => 0x0D,
                    't' => 0x09,
                    _ => return Err(Fail::At("Invalid \\escape", end - 2)),
                };
                out.push(unit);
                continue;
            }
            next += 1;
            end = next + 4;
            if end >= self.s.len() {
                return Err(Fail::At("Invalid \\uXXXX escape", next - 1));
            }
            let c1 = self.hex4(next, end)?;
            out.push(c1);
            if (0xD800..0xDC00).contains(&c1)
                && end + 6 < self.s.len()
                && self.s[end] == '\\'
                && self.s[end + 1] == 'u'
            {
                let c2 = self.hex4(end + 2, end + 6)?;
                if (0xDC00..0xE000).contains(&c2) {
                    out.push(c2);
                    end += 6;
                }
            }
        }
    }

    fn hex4(&self, from: usize, end: usize) -> Result<u16, Fail> {
        let mut c: u16 = 0;
        for digit in &self.s[from..end] {
            let d = digit
                .to_digit(16)
                .ok_or(Fail::At("Invalid \\uXXXX escape", end - 5))?;
            c = (c << 4) | d as u16;
        }
        Ok(c)
    }

    fn object(&self, start: usize) -> Result<(P, usize), Fail> {
        let mut i = self.ws(start);
        let mut pairs: Vec<(Vec<u16>, P)> = Vec::new();
        if self.at(i) != Some('}') {
            loop {
                if self.at(i) != Some('"') {
                    return Err(Fail::At(
                        "Expecting property name enclosed in double quotes",
                        i,
                    ));
                }
                let (key, next) = self.string(i + 1)?;
                i = self.ws(next);
                if self.at(i) != Some(':') {
                    return Err(Fail::At("Expecting ':' delimiter", i));
                }
                i = self.ws(i + 1);
                let (value, next) = self.value(i)?;
                pairs.push((key, value));
                i = self.ws(next);
                if self.at(i) == Some('}') {
                    break;
                }
                if self.at(i) != Some(',') {
                    return Err(Fail::At("Expecting ',' delimiter", i));
                }
                let comma = i;
                i = self.ws(i + 1);
                if self.at(i) == Some('}') {
                    return Err(Fail::At(
                        "Illegal trailing comma before end of object",
                        comma,
                    ));
                }
            }
        }
        unique_keys(&pairs)?;
        Ok((P::Obj(pairs), i + 1))
    }

    fn array(&self, start: usize) -> Result<(P, usize), Fail> {
        let mut i = self.ws(start);
        let mut items = Vec::new();
        if self.at(i) != Some(']') {
            loop {
                let (value, next) = self.value(i)?;
                items.push(value);
                i = self.ws(next);
                if self.at(i) == Some(']') {
                    break;
                }
                if self.at(i) != Some(',') {
                    return Err(Fail::At("Expecting ',' delimiter", i));
                }
                let comma = i;
                i = self.ws(i + 1);
                if self.at(i) == Some(']') {
                    return Err(Fail::At(
                        "Illegal trailing comma before end of array",
                        comma,
                    ));
                }
            }
        }
        Ok((P::Arr(items), i + 1))
    }
}

fn int_of(text: &str) -> P {
    match text.parse::<i64>() {
        Ok(i) => P::Int(i),
        Err(_) => {
            let negative = text.starts_with('-');
            let digits = text.trim_start_matches('-');
            P::Big(format!("{}{digits}", if negative { "-" } else { "" }))
        }
    }
}

fn unique_keys(pairs: &[(Vec<u16>, P)]) -> Result<(), Fail> {
    let mut seen = std::collections::HashSet::new();
    for (k, _) in pairs {
        if !seen.insert(k.as_slice()) {
            let mut message = units("the frame repeats the key ");
            message.extend(echo_units(k));
            return Err(Fail::Rule(Refused(message)));
        }
    }
    Ok(())
}

/// Strings checked for lone surrogates, and, in a frame, each `{"$bytes": "<base64>"}` made
/// bytes.
fn to_value(p: P, frame: bool) -> Result<Value, Refused> {
    let lone = |what: &str, u: &[u16]| {
        let mut message = units(&format!("a {what} holds a lone surrogate: "));
        message.extend(echo_units(u));
        Refused(message)
    };
    Ok(match p {
        P::Null => Value::Null,
        P::Bool(b) => Value::Bool(b),
        P::Int(i) => Value::Int(i),
        P::Big(t) => Value::BigInt(t),
        P::Float(f) => Value::Float(f),
        P::Str(u) => {
            if has_lone_surrogate(&u) {
                return Err(lone("string", &u));
            }
            Value::String(String::from_utf16_lossy(&u))
        }
        P::Arr(items) => Value::Array(
            items
                .into_iter()
                .map(|v| to_value(v, frame))
                .collect::<Result<_, _>>()?,
        ),
        P::Obj(pairs) => {
            for (k, _) in &pairs {
                if has_lone_surrogate(k) {
                    return Err(lone("key", k));
                }
            }
            let dollar_bytes = units("$bytes");
            if frame && pairs.iter().any(|(k, _)| *k == dollar_bytes) {
                return bytes_of(pairs);
            }
            let mut out = Vec::with_capacity(pairs.len());
            for (k, v) in pairs {
                out.push((String::from_utf16_lossy(&k), to_value(v, frame)?));
            }
            Value::Object(out)
        }
    })
}

fn bytes_of(mut pairs: Vec<(Vec<u16>, P)>) -> Result<Value, Refused> {
    let shape = Refused::new("a \"$bytes\" object must have that one key, holding a string");
    if pairs.len() != 1 {
        return Err(shape);
    }
    let Some((_, P::Str(data))) = pairs.pop() else {
        return Err(shape);
    };
    base64_decode(&data)
        .map(Value::Bytes)
        .ok_or_else(|| Refused::new("a \"$bytes\" value is not strict base64"))
}

/// Whether `t` is an integer's decimal text, as a `BigInt` must hold: an optional minus and
/// digits, nothing else.
pub(crate) fn is_integer_text(t: &str) -> bool {
    let digits = t.strip_prefix('-').unwrap_or(t);
    match digits.as_bytes() {
        [b'0'] => true,
        [b'1'..=b'9', rest @ ..] => rest.iter().all(u8::is_ascii_digit),
        _ => false,
    }
}

/// How deeply JSON text [`Value::parse`] reads may nest; deeper text is refused before it is
/// read, so no caller's text can exhaust the stack.
const PARSE_NESTING: i64 = 512;

/// The protocol's nesting bound, the envelope included.
pub(crate) const NESTING: i64 = 64;

/// A request frame, by the protocol's rules in their order: its nesting, UTF-8, JSON with no
/// constant, no out-of-range number, no long integer and no repeated key, no lone surrogate,
/// and an object at the top, with each `$bytes` object made bytes.
pub(crate) fn parse_frame(frame: &[u8]) -> Result<Vec<(String, Value)>, Refused> {
    if nesting(frame, NESTING) > NESTING {
        return Err(Refused::new(format!(
            "the frame nests deeper than {NESTING} levels"
        )));
    }
    let text = std::str::from_utf8(frame).map_err(|_| Refused::new("the frame is not UTF-8"))?;
    let chars: Vec<char> = text.chars().collect();
    let parsed = Parser { s: &chars }.document()?;
    match to_value(parsed, true)? {
        Value::Object(pairs) => Ok(pairs),
        _ => Err(Refused::new("the frame is not a JSON object")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_are_spelled_as_the_reference_host_spells_them() {
        let cases = [
            (1.0, "1.0"),
            (0.1, "0.1"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (-2.5e-7, "-2.5e-07"),
            (123456789.125, "123456789.125"),
            (1.5e300, "1.5e+300"),
            (-0.0, "-0.0"),
        ];
        for (f, text) in cases {
            assert_eq!(float_repr(f), text, "{f}");
        }
        assert_eq!(general(0.05), "0.05");
        assert_eq!(general(1.0), "1");
        assert_eq!(general(3600.0), "3600");
        assert_eq!(general(1e-5), "1e-05");
        assert_eq!(general(1234567.0), "1.23457e+06");
    }

    #[test]
    fn base64_is_strict() {
        assert_eq!(base64_decode(&units("aGk=")), Some(b"hi".to_vec()));
        assert_eq!(base64_decode(&units("")), Some(Vec::new()));
        assert_eq!(base64_decode(&units("aGk")), None);
        assert_eq!(base64_decode(&units("a=Gk")), None);
        assert_eq!(base64_decode(&units("aGk=aGk=")), None);
        assert_eq!(base64_encode(b"hi"), "aGk=");
    }

    #[test]
    fn a_frame_keeps_its_order_and_decodes_bytes() {
        let pairs = parse_frame(br#"{"b":1,"a":{"$bytes":"aGk="}}"#).unwrap();
        assert_eq!(pairs[0].0, "b");
        assert_eq!(pairs[1].1, Value::Bytes(b"hi".to_vec()));
    }
}

#[cfg(test)]
mod untrusted_text {
    use super::*;

    #[test]
    fn a_bigint_that_is_not_an_integers_text_is_never_written_raw() {
        let bad = Value::BigInt("1,\"injected\":true".into());
        let written = std::panic::catch_unwind(|| {
            let mut out = Vec::new();
            encode(&mut out, &bad);
            out
        });
        #[cfg(not(debug_assertions))]
        assert_eq!(written.unwrap(), b"null");
        #[cfg(debug_assertions)]
        assert!(written.is_err(), "a debug build stops on it");
        assert!(Value::big_int("00012").is_err());
        assert!(is_integer_text("-12345678901234567890123"));
        assert!(is_integer_text("0") && is_integer_text("-0"));
        assert!(!is_integer_text("00012") && !is_integer_text("-01"));
        assert!(!is_integer_text("-") && !is_integer_text("1e5") && !is_integer_text(""));
    }

    #[test]
    fn text_nested_past_the_bound_is_refused_before_it_is_read() {
        let deep = "[".repeat(50_000) + &"]".repeat(50_000);
        let refused = std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || Value::parse(&deep).is_err())
            .unwrap()
            .join()
            .unwrap();
        assert!(refused);
    }
}
