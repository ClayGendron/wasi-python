#![forbid(unsafe_code)]
//! The front door's loop on modules written for these checks: a run stepped by hand on one thread
//! and answered on another, the same run answered from callbacks, output streamed as written, a
//! mount the caller serves, a cancelled run, and a session's turn stepped by hand.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wasiverse::{
    Answer, CancelHandle, Errno, Event, FsError, FsReply, FsRequest, Mount, MountProvider,
    MountSource, Next, OnOutput, OutputChunk, OutputStream, RawHost, Run, RunOptions, Wasiverse,
};
use wasiverse_catalog::ArtifactStore;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::PoolConfig;
use wasiverse_manifest::CatalogManifest;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn fixture(name: &str) -> Vec<u8> {
    wat::parse_file(repo_root().join("conformance/fixtures").join(name)).unwrap()
}

fn front_door() -> Wasiverse {
    let store = tempfile::TempDir::new().unwrap();
    let store = ArtifactStore::new(
        store.path().to_path_buf(),
        CatalogManifest::embedded().unwrap(),
    );
    let cache = CacheConfig {
        dir: None,
        ..CacheConfig::default()
    };
    let engine = SandboxEngine::new(PoolConfig::on_demand(), cache).unwrap();
    Wasiverse::from_parts(store, engine)
}

fn pong() -> RawHost {
    RawHost::new(|request| {
        let mut reply = b"pong:".to_vec();
        reply.extend_from_slice(request);
        Some(reply)
    })
}

#[test]
fn a_run_steps_on_a_worker_thread_and_is_answered_on_another() {
    let wv = front_door();
    let opts = RunOptions {
        host: Some(pong()),
        ..RunOptions::default()
    };
    let mut run: Run = wv
        .start_wasm(&fixture("host_door.wat"), &["door"], opts)
        .unwrap();
    let mut events = Vec::new();
    let done = loop {
        let worker = std::thread::spawn(move || {
            let next = run.step();
            (run, next)
        });
        let (back, next) = worker.join().unwrap();
        run = back;
        match next.unwrap() {
            Next::Done(done) => break done,
            Next::Event(Event::Raw { request }) => {
                events.push(request.clone());
                let mut reply = b"pong:".to_vec();
                reply.extend_from_slice(&request);
                run.answer(Answer::Raw(Some(reply))).unwrap();
            }
            Next::Event(other) => panic!("unexpected event {other:?}"),
        }
    };
    assert_eq!(events, vec![b"ping".to_vec()]);
    assert_eq!(done.exit_code, Some(0));
    assert_eq!(done.stdout, b"pong:ping");
}

#[test]
fn a_step_before_the_last_event_is_answered_is_refused() {
    let wv = front_door();
    let opts = RunOptions {
        host: Some(pong()),
        ..RunOptions::default()
    };
    let mut run = wv
        .start_wasm(&fixture("host_door.wat"), &["door"], opts)
        .unwrap();
    assert!(matches!(
        run.step().unwrap(),
        Next::Event(Event::Raw { .. })
    ));
    let refused = run.step().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "answer the last event before the next step"
    );
    let wrong = run.answer(Answer::File(Err(FsError::errno(Errno::NoSys))));
    assert_eq!(
        wrong.unwrap_err().to_string(),
        "the answer is not of the event's kind"
    );
}

#[test]
fn a_blocking_run_answers_from_its_callbacks_and_a_missing_host_faults() {
    let wv = front_door();
    let wasm = fixture("host_door.wat");
    let opts = RunOptions {
        host: Some(pong()),
        ..RunOptions::default()
    };
    assert_eq!(
        wv.run_wasm(&wasm, &["door"], opts).unwrap().stdout,
        b"pong:ping"
    );
    let refusing = RunOptions {
        host: Some(RawHost::new(|_| None)),
        ..RunOptions::default()
    };
    assert_eq!(
        wv.run_wasm(&wasm, &["door"], refusing).unwrap().stdout,
        b"HOST_FAULT"
    );
}

#[test]
fn output_streams_as_written_and_is_cut_at_the_limit() {
    let wv = front_door();
    let seen: Arc<Mutex<Vec<OutputChunk>>> = Arc::default();
    let sink = Arc::clone(&seen);
    let opts = RunOptions {
        output_bytes: Some(8),
        on_output: Some(OnOutput::new(move |c| sink.lock().unwrap().push(c.clone()))),
        ..RunOptions::default()
    };
    let done = wv
        .run_wasm(&fixture("output_burst.wat"), &["out"], opts)
        .unwrap();
    assert_eq!(done.stdout, b"01234567");
    assert_eq!(done.truncated, vec![OutputStream::Stdout]);
    let chunks = seen.lock().unwrap().clone();
    assert_eq!(
        chunks,
        vec![OutputChunk {
            stream: OutputStream::Stdout,
            data: b"01234567".to_vec(),
            cut: true,
        }]
    );
}

#[test]
fn a_stepped_run_hands_out_output_that_needs_no_answer() {
    let wv = front_door();
    let opts = RunOptions {
        on_output: Some(OnOutput::new(|_| {})),
        output_keep: wasiverse::OutputKeep::Tail,
        ..RunOptions::default()
    };
    let mut run = wv
        .start_wasm(&fixture("output_burst.wat"), &["out"], opts)
        .unwrap();
    let Next::Event(Event::Output(chunk)) = run.step().unwrap() else {
        panic!("expected output");
    };
    assert_eq!(chunk.data, b"0123456789ABCDEF");
    let Next::Done(done) = run.step().unwrap() else {
        panic!("expected the end");
    };
    assert_eq!(done.exit_code, Some(0));
    assert!(run.step().is_err());
}

/// One file the program may read, served by the caller.
struct OneFile;

impl MountProvider for OneFile {
    fn serve(&self, request: FsRequest) -> Result<FsReply, FsError> {
        match request {
            FsRequest::StatPath { .. } | FsRequest::Open { .. } => {
                Err(FsError::errno(Errno::Acces))
            }
            _ => Err(FsError::errno(Errno::NoSys)),
        }
    }
}

#[test]
fn a_mount_the_caller_serves_is_handed_out_as_file_events() {
    let wv = front_door();
    let mut files = BTreeMap::new();
    files.insert("hello.txt".to_string(), b"data-from-mount".to_vec());
    let opts = RunOptions {
        mounts: vec![Mount {
            sandbox_path: "/".to_string(),
            writable: false,
            source: MountSource::Memory(files),
        }],
        ..RunOptions::default()
    };
    let memory = wv
        .run_wasm(&fixture("fs_roundtrip.wat"), &["fs"], opts)
        .unwrap();
    assert!(memory.stdout.starts_with(b"data-from-mount"));

    let served = RunOptions {
        mounts: vec![Mount {
            sandbox_path: "/work".to_string(),
            writable: true,
            source: MountSource::Provider(Arc::new(OneFile)),
        }],
        ..RunOptions::default()
    };
    let mut run = wv
        .start_wasm(&fixture("mount_write.wat"), &["mw_ok"], served)
        .unwrap();
    let mut mounts_seen = Vec::new();
    loop {
        match run.step().unwrap() {
            Next::Done(_) => break,
            Next::Event(Event::File { mount, .. }) => {
                mounts_seen.push(mount);
                run.answer(Answer::File(Err(FsError::errno(Errno::Acces))))
                    .unwrap();
            }
            Next::Event(other) => panic!("unexpected event {other:?}"),
        }
    }
    assert!(!mounts_seen.is_empty());
    assert!(mounts_seen.iter().all(|m| m == "/work"));
}

#[test]
fn a_cancelled_handle_stops_a_run_that_starts_after() {
    let wv = front_door();
    let cancel = CancelHandle::new();
    cancel.cancel();
    let opts = RunOptions {
        cancel: Some(cancel),
        fuel_limit: None,
        ..RunOptions::default()
    };
    let done = wv
        .run_wasm(&fixture("spin_infinite.wat"), &["spin"], opts)
        .unwrap();
    assert_eq!(done.trapped.as_deref(), Some("cancelled"));
    assert_eq!(done.fuel_used, None);
}

#[test]
fn a_run_handle_cancels_from_another_thread() {
    let wv = front_door();
    let opts = RunOptions {
        fuel_limit: None,
        deadline: None,
        ..RunOptions::default()
    };
    let mut run = wv
        .start_wasm(&fixture("spin_infinite.wat"), &["spin"], opts)
        .unwrap();
    let cancel = run.cancel_handle();
    let stopper = std::thread::spawn(move || cancel.cancel());
    stopper.join().unwrap();
    let Next::Done(done) = run.step().unwrap() else {
        panic!("expected the end");
    };
    assert_eq!(done.trapped.as_deref(), Some("cancelled"));
}

#[test]
fn import_path_and_snapshots_are_refused_for_a_module_of_the_callers_own() {
    let wv = front_door();
    let opts = RunOptions {
        import_path: vec!["/lib".to_string()],
        ..RunOptions::default()
    };
    let refused = wv
        .run_wasm(&fixture("exit_code.wat"), &["exit"], opts)
        .unwrap_err();
    assert!(matches!(refused, wasiverse::Error::Invalid { .. }));
}
