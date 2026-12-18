#![forbid(unsafe_code)]
//! Run a catalogue program the store already holds, by name, with the words after it as its
//! arguments: `cargo run --example run_program -- jq -n '[1,2]|add'`. Each leading
//! `--grant HOST:GUEST` lends the program a host folder, read-only, at a guest path, and a leading
//! `--manifest FILE` puts a catalogue of the caller's in place of the built-in one, over the same
//! store and cache. It never downloads; a program not downloaded is reported, with status 3.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use wasiverse::{ArtifactStore, Error, Grant, RunOptions, SandboxEngine, Wasiverse};
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::PoolConfig;
use wasiverse_manifest::CatalogManifest;

const USAGE: &str =
    "usage: run_program [--manifest FILE] [--grant HOST:GUEST]... <program> [args...]";

/// The front door over the default store and cache, with the catalogue in `manifest` when given.
fn front_door(manifest: Option<&str>) -> Result<Wasiverse, String> {
    let Some(path) = manifest else {
        return Wasiverse::new().map_err(|e| e.to_string());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let catalogue = CatalogManifest::from_toml_str(&text).map_err(|e| format!("{path}: {e}"))?;
    let root = wasiverse::store::default_store().map_err(|e| e.to_string())?;
    let store = ArtifactStore::new(root.root().to_path_buf(), catalogue);
    let engine = SandboxEngine::new(PoolConfig::on_demand(), CacheConfig::default())
        .map_err(|e| e.to_string())?;
    Ok(Wasiverse::from_parts(store, engine))
}

fn main() -> ExitCode {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut options = RunOptions::default();
    let mut manifest = None;
    if words.first().map(String::as_str) == Some("--manifest") && words.len() > 1 {
        manifest = Some(words.remove(1));
        words.remove(0);
    }
    while words.first().map(String::as_str) == Some("--grant") {
        let Some((host, guest)) = words.get(1).and_then(|g| g.rsplit_once(':')) else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        options.grants.push(Grant {
            host_path: PathBuf::from(host),
            sandbox_path: guest.to_string(),
            writable: false,
        });
        words.drain(..2);
    }
    let Some((program, args)) = words.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let wv = match front_door(manifest.as_deref()) {
        Ok(wv) => wv,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let ran = wv.run(program, &args, options);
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
