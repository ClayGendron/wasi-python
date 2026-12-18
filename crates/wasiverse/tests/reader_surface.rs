#![forbid(unsafe_code)]
//! The names a reader of the crate's documentation reaches for first: the tool types at the
//! crate's root, a tool's arguments indexed as `serde_json` indexes, a tool value turned into a
//! `serde_json::Value`, one turn's limits set in one call each, and `?` on a file read in a
//! function that returns the crate's error, and a package as one line of text. A mount of the
//! reader's own is written from the crate's names alone: it reads every part of a file request
//! and makes each kind of reply a read-only mount makes.

use std::error::Error as _;
use std::time::Duration;

use wasiverse::tools::{self, Value};
use wasiverse::{
    AccessMode, DirEntry, DirPage, Errno, FdFlags, FileStat, FileType, FsError, FsReply, FsRequest,
    MountProvider, OpenFlags, OpenedHandle, TimeSpec, WriteTarget,
};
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

/// A mount with one file, `hello.txt`, in its folder, written with this crate as its only
/// dependency.
struct OneFile;

const HELLO: &[u8] = b"hello\n";

fn stat(file_type: FileType, ino: u64, size: u64) -> FileStat {
    FileStat {
        dev: 1,
        ino,
        file_type,
        nlink: 1,
        size,
        atim_ns: 0,
        mtim_ns: 0,
        ctim_ns: 0,
    }
}

impl MountProvider for OneFile {
    fn serve(&self, request: FsRequest) -> Result<FsReply, FsError> {
        match request {
            FsRequest::StatPath { path, .. } if path.is_empty() => {
                Ok(FsReply::Stat(stat(FileType::Directory, 1, 0)))
            }
            FsRequest::StatPath { path, .. } if path == "hello.txt" => Ok(FsReply::Stat(stat(
                FileType::RegularFile,
                2,
                HELLO.len() as u64,
            ))),
            FsRequest::Open {
                path,
                open_flags:
                    OpenFlags {
                        create: false,
                        truncate: false,
                        ..
                    },
                access: AccessMode::ReadOnly,
                fd_flags: FdFlags { append: false, .. },
                ..
            } if path == "hello.txt" => Ok(FsReply::Opened(OpenedHandle {
                handle: 7,
                stat: stat(FileType::RegularFile, 2, HELLO.len() as u64),
            })),
            FsRequest::Open { .. } => Err(FsError::errno(Errno::Rofs)),
            FsRequest::ReadAt {
                handle: 7, offset, ..
            } => Ok(FsReply::Bytes(
                HELLO.get(offset as usize..).unwrap_or_default().to_vec(),
            )),
            FsRequest::ReaddirPage { cursor: None, .. } => Ok(FsReply::DirPage(DirPage {
                entries: vec![DirEntry {
                    name: "hello.txt".to_string(),
                    file_type: FileType::RegularFile,
                    ino: 2,
                }],
                next_cursor: None,
            })),
            FsRequest::Write {
                target: WriteTarget::At(_) | WriteTarget::Append,
                ..
            } => Err(FsError::errno(Errno::Rofs)),
            FsRequest::SetTimes {
                atim: TimeSpec::Omit,
                mtim: TimeSpec::Omit,
                ..
            } => Ok(FsReply::Unit),
            FsRequest::SetTimes {
                atim: TimeSpec::Now | TimeSpec::TimestampNs(_) | TimeSpec::Omit,
                ..
            } => Err(FsError::errno(Errno::Rofs)),
            FsRequest::Close { .. } => Ok(FsReply::Unit),
            _ => Err(FsError::errno(Errno::NoSys)),
        }
    }
}

#[test]
fn a_mount_of_the_readers_own_is_written_from_the_crates_names_alone() {
    let mount = OneFile;
    let folder = mount.serve(FsRequest::StatPath {
        mount_id: 0,
        path: String::new(),
        follow_symlinks: true,
    });
    assert_eq!(folder, Ok(FsReply::Stat(stat(FileType::Directory, 1, 0))));
    let page = mount.serve(FsRequest::ReaddirPage {
        mount_id: 0,
        handle: 1,
        cursor: None,
        max_entries: 16,
    });
    let Ok(FsReply::DirPage(page)) = page else {
        panic!("not a page of entries: {page:?}");
    };
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].name, "hello.txt");
    assert_eq!(page.next_cursor, None);
    let opened = mount.serve(FsRequest::Open {
        mount_id: 0,
        path: "hello.txt".to_string(),
        folder_only: false,
        follow_symlinks: true,
        open_flags: OpenFlags::default(),
        access: AccessMode::ReadOnly,
        fd_flags: FdFlags::default(),
    });
    let Ok(FsReply::Opened(OpenedHandle { handle, stat })) = opened else {
        panic!("not opened: {opened:?}");
    };
    assert_eq!((handle, stat.size), (7, 6));
    let read = mount.serve(FsRequest::ReadAt {
        mount_id: 0,
        handle,
        offset: 2,
        max_bytes: 64,
    });
    assert_eq!(read, Ok(FsReply::Bytes(b"llo\n".to_vec())));
    let written = mount.serve(FsRequest::Write {
        mount_id: 0,
        handle,
        target: WriteTarget::Append,
        data: b"x".to_vec(),
    });
    assert_eq!(written.unwrap_err().errno, Errno::Rofs);
    let touched = mount.serve(FsRequest::SetTimes {
        mount_id: 0,
        path: Some("hello.txt".to_string()),
        handle: None,
        follow_symlinks: true,
        atim: TimeSpec::Now,
        mtim: TimeSpec::Omit,
    });
    assert_eq!(touched.unwrap_err().errno, Errno::Rofs);
}
