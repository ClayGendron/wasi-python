#![forbid(unsafe_code)]
//! Run a catalogue program the store already holds, by name, with the words after it as its
//! arguments: `cargo run --example run_program -- jq -n '[1,2]|add'`. Each leading
//! `--grant HOST:GUEST` lends the program a host folder, read-only, at a guest path. It never
//! downloads; a program not downloaded is reported, with status 3.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use wasiverse::{Error, HostGrant, RunOptions, Wasiverse};

fn main() -> ExitCode {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut options = RunOptions::default();
    while words.first().map(String::as_str) == Some("--grant") {
        let Some((host, guest)) = words.get(1).and_then(|g| g.rsplit_once(':')) else {
            eprintln!("usage: run_program [--grant HOST:GUEST]... <program> [args...]");
            return ExitCode::from(2);
        };
        options.grants.push(HostGrant {
            host_path: PathBuf::from(host),
            guest_path: guest.to_string(),
            writable: false,
        });
        words.drain(..2);
    }
    let Some((program, args)) = words.split_first() else {
        eprintln!("usage: run_program [--grant HOST:GUEST]... <program> [args...]");
        return ExitCode::from(2);
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ran = Wasiverse::new().and_then(|wv| wv.run(program, &args, options));
    match ran {
        Ok(done) => {
            let _ = std::io::stdout().write_all(&done.stdout);
            let _ = std::io::stderr().write_all(&done.stderr);
            ExitCode::from(done.exit_code.unwrap_or(125))
        }
        Err(e @ Error::NotInstalled { .. }) => {
            eprintln!("error: {e}");
            ExitCode::from(3)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}
