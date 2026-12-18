#![forbid(unsafe_code)]
//! The names a reader of the crate's documentation reaches for first: the tool types at the
//! crate's root, a tool's arguments indexed as `serde_json` indexes, a tool value turned into a
//! `serde_json::Value`, one turn's limits set in one call each, and `?` on a file read in a
//! function that returns the crate's error, and a package as one line of text.

use std::error::Error as _;
use std::time::Duration;

use wasiverse::tools::{self, Value};
use wasiverse::{Error, Gate, Tool, ToolCall, ToolOutcome, ToolRecord, TurnOptions};

#[test]
fn the_tool_types_are_the_same_at_the_root_and_under_tools() {
    fn same<T>(_: Option<T>, _: Option<T>) {}
    same::<Tool>(None, None::<tools::Tool>);
    same::<Gate>(None, None::<tools::Gate>);
    same::<ToolCall>(None, None::<tools::ToolCall>);
    same::<ToolOutcome>(None, None::<tools::ToolOutcome>);
    same::<ToolRecord>(None, None::<tools::ToolRecord>);
    let tool = Tool::new(
        "echo",
        "Echo a word.",
        Value::parse(r#"{"type": "object", "properties": {"word": {"type": "string"}}}"#).unwrap(),
        |args| Ok(args["word"].clone()),
    )
    .unwrap();
    assert_eq!(tool.name(), "echo");
}

#[test]
fn a_value_indexes_by_key_and_by_position_and_finds_null_where_nothing_is() {
    let args = Value::parse(r#"{"region": "EMEA", "rows": [1, 2]}"#).unwrap();
    assert_eq!(args["region"].as_str(), Some("EMEA"));
    assert_eq!(args["rows"][1].as_i64(), Some(2));
    assert_eq!(args["missing"], Value::Null);
    assert_eq!(args["rows"][2], Value::Null);
    assert_eq!(args["region"][0], Value::Null);
    assert_eq!(args[0], Value::Null);
    assert_eq!(args["missing"]["deeper"], Value::Null);
}

#[test]
fn a_value_becomes_the_serde_json_value_the_protocol_would_write() {
    let value = Value::Object(vec![
        ("z".into(), Value::Int(1)),
        (
            "a".into(),
            Value::Array(vec![Value::Bool(true), Value::Null]),
        ),
        ("bytes".into(), Value::Bytes(b"hi".to_vec())),
        ("text".into(), Value::from("x")),
    ]);
    let json = serde_json::Value::from(value.clone());
    assert_eq!(json["z"], serde_json::json!(1));
    assert_eq!(json["a"], serde_json::json!([true, null]));
    assert_eq!(json["bytes"], serde_json::json!({"$bytes": "aGk="}));
    assert_eq!(json["text"], serde_json::json!("x"));
    // serde_json keeps an object's keys in its own order, so the round trip is compared there
    assert_eq!(serde_json::Value::from(Value::from(json.clone())), json);
    assert_eq!(
        serde_json::Value::from(Value::Float(f64::NAN)),
        serde_json::Value::Null
    );
    let wide = Value::BigInt("18446744073709551616".into());
    assert_eq!(
        serde_json::Value::from(wide),
        serde_json::json!(18446744073709551616.0)
    );
}

#[test]
fn a_turn_sets_or_lifts_each_limit_in_one_call() {
    let set = TurnOptions::default()
        .deadline(Duration::from_secs(5))
        .fuel_limit(1_000)
        .output_bytes(64);
    assert_eq!(set.deadline, Some(Some(Duration::from_secs(5))));
    assert_eq!(set.fuel_limit, Some(Some(1_000)));
    assert_eq!(set.output_bytes, Some(Some(64)));
    let lifted = TurnOptions::default()
        .no_deadline()
        .no_fuel_limit()
        .no_output_bytes();
    assert_eq!(lifted.deadline, Some(None));
    assert_eq!(lifted.fuel_limit, Some(None));
    assert_eq!(lifted.output_bytes, Some(None));
    let left = TurnOptions::default();
    assert_eq!(
        (left.deadline, left.fuel_limit, left.output_bytes),
        (None, None, None)
    );
}

#[test]
fn a_file_read_in_a_function_that_returns_the_crates_error_takes_a_question_mark() {
    fn read(path: &std::path::Path) -> Result<Vec<u8>, Error> {
        Ok(std::fs::read(path)?)
    }
    let dir = tempfile::tempdir().unwrap();
    let err = read(&dir.path().join("missing.csv")).unwrap_err();
    let Error::Io(io) = &err else {
        panic!("not an I/O error: {err:?}");
    };
    assert_eq!(io.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(err.to_string(), io.to_string());
    assert!(format!("{err:?}").ends_with("[Io]"));
    assert!(err.source().is_some());
}

/// A package prints as one line: its name and version, and the names it imports as when it has
/// any. The Python library's `str(package)` gives the same line.
#[test]
fn a_package_prints_as_one_line_of_text() {
    let package = |imports: &[&str]| wasiverse::Package {
        name: "scikit-learn".to_string(),
        version: "1.7.2".to_string(),
        imports: imports.iter().map(|s| s.to_string()).collect(),
    };
    assert_eq!(package(&[]).to_string(), "scikit-learn 1.7.2");
    assert_eq!(
        package(&["sklearn"]).to_string(),
        "scikit-learn 1.7.2 (import sklearn)"
    );
    assert_eq!(
        format!("{}", package(&["a", "b"])),
        "scikit-learn 1.7.2 (import a, b)"
    );
}
