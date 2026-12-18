#![forbid(unsafe_code)]
//! The catalogue's own programs, as this tree builds them under `build/guests`, run by name
//! through the front door: a plain run of each, sessions of JavaScript and Perl, a snapshot of
//! each and two sessions started from it, and a session whose working folder is missing.
//!
//! The store is pinned to `build/guests`, since this machine's build of a program may differ from
//! the build the catalogue pins. A check whose programs are not built says so on standard error
//! and passes; where `WASIVERSE_REQUIRE_BUILT_GUESTS` is `1`, the programs were just built, and
//! the same absence fails it.

use std::path::PathBuf;
use tempfile::TempDir;
use wasiverse::{Completed, Error, Grant, RunOptions, SessionOptions, TurnOptions, Wasiverse};
use wasiverse_catalog::ArtifactStore;
use wasiverse_catalog::download::DownloadSource;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::PoolConfig;
use wasiverse_manifest::CatalogManifest;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn guests() -> PathBuf {
    repo_root().join("build").join("guests")
}

/// A front door over a new store holding `names`, installed from `build/guests` and pinned to
/// it, with the tests' compiled-module cache; `None` when a file of theirs is not built.
fn front_door(names: &[&str]) -> Option<(TempDir, Wasiverse)> {
    let manifest = CatalogManifest::embedded().unwrap();
    let mut missing = Vec::new();
    for name in names {
        let entry = manifest.resolve_program(name).unwrap();
        for file in entry.files.iter().filter(|f| f.role != "cwasm") {
            if !guests().join(&file.asset_name).is_file() {
                missing.push(file.asset_name.clone());
            }
        }
    }
    if !missing.is_empty() {
        let reason = format!(
            "not built under build/guests: {}; build the programs first",
            missing.join(", ")
        );
        if std::env::var("WASIVERSE_REQUIRE_BUILT_GUESTS").as_deref() == Ok("1") {
            panic!("{reason}");
        }
        eprintln!("skipped: {reason}");
        return None;
    }
    let tmp = TempDir::new().unwrap();
    let store = ArtifactStore::new(tmp.path().to_path_buf(), manifest).pinned_to_folder(&guests());
    for name in names {
        store
            .download_program_from(
                name,
                DownloadSource::Folder(&guests()),
                None,
                "portable",
                &mut |_, _| {},
            )
            .unwrap();
    }
    let cache = CacheConfig {
        dir: Some(repo_root().join("build").join("wasiverse-test-cache")),
        ..CacheConfig::default()
    };
    let engine = SandboxEngine::new(PoolConfig::on_demand(), cache).unwrap();
    Some((tmp, Wasiverse::from_parts(store, engine)))
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn turn(s: &mut wasiverse::Session, code: &str) -> Completed {
    s.run(code, TurnOptions::default()).unwrap()
}

fn out(done: &Completed) -> (Option<u8>, &str, &str) {
    (done.exit_code, text(&done.stdout), text(&done.stderr))
}

fn from(image: &wasiverse::Snapshot) -> SessionOptions {
    SessionOptions {
        snapshot: Some(image.clone()),
        ..SessionOptions::default()
    }
}

/// A plain run: the name, its arguments, standard input, and what it writes to stdout and stderr.
type Case<'a> = (&'a str, &'a [&'a str], &'a [u8], &'a str, &'a str);

#[test]
fn each_program_runs_by_name() {
    let names = ["awk", "sed", "utils", "sqlite3", "rg", "jq", "perl", "js"];
    let Some((_store, wv)) = front_door(&names) else {
        return;
    };
    let work = TempDir::new().unwrap();
    std::fs::write(work.path().join("lines.txt"), "one\ntwo\n").unwrap();
    let with_stdin = |stdin: &[u8]| RunOptions {
        stdin: stdin.to_vec(),
        grants: vec![Grant::read_only(work.path(), "/work")],
        ..RunOptions::default()
    };
    // sqlite3 says on standard error that a sandbox has no home folder, on every surface.
    let no_home = "-- warning: cannot find home directory; cannot read ~/.sqliterc\n";
    let cases: [Case; 8] = [
        ("awk", &["BEGIN { print 1 + 2 }"], b"", "3\n", ""),
        ("sed", &["s/hello/bye/"], b"hello\n", "bye\n", ""),
        ("rev", &[], b"abc\n", "cba\n", ""),
        (
            "sqlite3",
            &[":memory:", "select 1 + 2;"],
            b"",
            "3\n",
            no_home,
        ),
        ("rg", &["two", "/work/lines.txt"], b"", "two\n", ""),
        ("jq", &["-n", "[1,2] | add"], b"", "3\n", ""),
        ("perl", &["-e", "print 6 * 7, qq(\\n)"], b"", "42\n", ""),
        ("js", &["-e", "console.log(6 * 7)"], b"", "42\n", ""),
    ];
    for (name, args, stdin, want, said) in cases {
        let done = wv.run(name, args, with_stdin(stdin)).unwrap();
        assert_eq!(out(&done), (Some(0), want, said), "{name}");
    }
}

#[test]
fn a_javascript_session_keeps_its_declarations_echoes_and_refuses_a_static_import() {
    let Some((_store, wv)) = front_door(&["js"]) else {
        return;
    };
    let mut s = wv.open_session("js", SessionOptions::default()).unwrap();
    assert_eq!(
        out(&turn(&mut s, "const prices = [3, 4, 5]")),
        (Some(0), "", "")
    );
    assert_eq!(
        out(&turn(&mut s, "prices.reduce((a, b) => a + b, 0)")),
        (Some(0), "12\n", "")
    );
    assert_eq!(
        out(&turn(&mut s, "prices.push(6); prices.length")),
        (Some(0), "4\n", "")
    );
    assert_eq!(
        out(&turn(
            &mut s,
            "await new Promise((r) => setTimeout(() => r('done'), 10))"
        )),
        (Some(0), "done\n", "")
    );
    assert_eq!(
        out(&turn(&mut s, "import fs from 'node:fs'")),
        (
            Some(1),
            "",
            "SyntaxError: a turn cannot use a static import; \
             write const m = await import(\"node:fs\") instead\n"
        )
    );
    assert_eq!(out(&turn(&mut s, "process.exit(2)")), (Some(2), "", ""));
    assert_eq!(s.ended(), Some("quit"));
    let Err(Error::SessionEnded { reason }) = s.run("1", TurnOptions::default()) else {
        panic!("a turn after process.exit must be refused");
    };
    assert_eq!(reason, "quit");
}

#[test]
fn a_session_opened_as_bun_takes_typescript() {
    let Some((_store, wv)) = front_door(&["js"]) else {
        return;
    };
    let mut s = wv.open_session("bun", SessionOptions::default()).unwrap();
    assert_eq!(
        out(&turn(&mut s, "const n: number = 6; n * 7")),
        (Some(0), "42\n", "")
    );
}

#[test]
fn a_perl_session_keeps_our_and_loses_my() {
    let Some((_store, wv)) = front_door(&["perl"]) else {
        return;
    };
    let mut s = wv.open_session("perl", SessionOptions::default()).unwrap();
    assert_eq!(
        out(&turn(&mut s, "our @prices = (3, 4, 5); my $lost = 1;")),
        (Some(0), "", "")
    );
    assert_eq!(
        out(&turn(
            &mut s,
            "my $sum = 0; $sum += $_ for @prices; print qq($sum\\n)"
        )),
        (Some(0), "12\n", "")
    );
    assert_eq!(
        out(&turn(
            &mut s,
            "print defined $lost ? qq(kept\\n) : qq(gone\\n)"
        )),
        (Some(0), "gone\n", "")
    );
    assert_eq!(
        out(&turn(&mut s, "die qq(nope\\n)")),
        (Some(255), "", "nope\n")
    );
    assert_eq!(out(&turn(&mut s, "exit 4")), (Some(4), "", ""));
    assert_eq!(s.ended(), Some("quit"));
}

/// Two sessions from one snapshot: each starts with the state at the snapshot, neither sees the
/// other's turns, and their random numbers differ.
fn two_sessions_from_a_snapshot(program: &str, setup: &str, add: &str, read: &str, draw: &str) {
    let Some((_store, wv)) = front_door(&[program]) else {
        return;
    };
    let mut s = wv.open_session(program, SessionOptions::default()).unwrap();
    turn(&mut s, setup);
    let image = s.snapshot().unwrap();
    s.close();
    let mut a = wv.open_session(program, from(&image)).unwrap();
    let mut b = wv.open_session(program, from(&image)).unwrap();
    assert_eq!(out(&turn(&mut a, add)), (Some(0), "42\n", ""), "{program}");
    assert_eq!(out(&turn(&mut b, read)), (Some(0), "40\n", ""), "{program}");
    let (ra, rb) = (turn(&mut a, draw), turn(&mut b, draw));
    assert_eq!(
        (ra.exit_code, rb.exit_code),
        (Some(0), Some(0)),
        "{program}"
    );
    assert_ne!(
        ra.stdout, rb.stdout,
        "{program}: both sessions drew the same numbers"
    );
}

#[test]
fn a_javascript_snapshot_starts_sessions_apart() {
    two_sessions_from_a_snapshot(
        "js",
        "let total = 40",
        "total += 2; total",
        "total",
        "[Math.random(), Math.random()].join(' ')",
    );
}

#[test]
fn a_perl_snapshot_starts_sessions_apart() {
    two_sessions_from_a_snapshot(
        "perl",
        "our $total = 40;",
        "$total += 2; print qq($total\\n)",
        "print qq($total\\n)",
        "print rand(), qq( ), rand(), qq(\\n)",
    );
}

/// A session whose working folder does not exist ends at its first turn, with status 125 and
/// one line that says why.
fn a_missing_working_folder_ends_the_session(program: &str) {
    let Some((_store, wv)) = front_door(&[program]) else {
        return;
    };
    let work = TempDir::new().unwrap();
    let opts = SessionOptions {
        grants: vec![Grant::read_only(work.path(), "/work")],
        cwd: Some("/work/nowhere".to_string()),
        ..SessionOptions::default()
    };
    let mut s = wv.open_session(program, opts).unwrap();
    assert_eq!(
        out(&turn(&mut s, "1")),
        (
            Some(125),
            "",
            "wasiverse: cannot enter working directory /work/nowhere: No such file or directory\n"
        ),
        "{program}"
    );
    assert_eq!(
        s.ended(),
        Some("wasiverse: cannot enter working directory /work/nowhere: No such file or directory"),
        "{program}"
    );
}

#[test]
fn a_session_on_a_missing_folder_ends_at_its_first_turn() {
    a_missing_working_folder_ends_the_session("js");
    a_missing_working_folder_ends_the_session("perl");
}
