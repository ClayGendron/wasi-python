#![forbid(unsafe_code)]
//! The `wasiverse` command: it lists, downloads, runs, compiles and verifies the catalogue's
//! programs, and lists the packages of the Python set.

mod args;
mod catalog;
mod compile;
mod download;
mod output;
mod packages;
mod run;
mod verify;

use output::errln;
use std::process::ExitCode;

/// The lines `wasiverse --help` prints. Asked for, they go to standard output; after a usage
/// error, or with no subcommand at all, to standard error.
fn usage() -> String {
    format!(
        "wasiverse {version} - run WebAssembly programs in a sandbox

Usage: wasiverse <subcommand> [options]

Subcommands:
    run         Run a catalogue program, downloading it first if needed: run jq -n 1
    download    Download and verify catalogue programs: download jq python
    catalog     List the catalogue's programs, aliases and sizes
    manual      Print the manual of a catalogue program
    packages    List the packages a program carries (Python only): packages python
    compile     Compile a verified program into the cache, or for another target
    verify      Verify downloaded programs and the compiled-module cache

Options:
    -h, --help       Print this help
    -V, --version    Print the version, the target and the catalogue's release

Run 'wasiverse <subcommand> --help' for its options.
",
        version = env!("CARGO_PKG_VERSION")
    )
}

fn version_line() -> String {
    let tag = wasiverse_manifest::CatalogManifest::embedded()
        .map(|m| m.release_tag)
        .unwrap_or_else(|_| "unknown".to_string());
    format!(
        "wasiverse {} ({}; catalogue {tag})\n",
        env!("CARGO_PKG_VERSION"),
        env!("WASIVERSE_BUILD_TARGET")
    )
}

fn dispatch(raw: &[String]) -> u8 {
    let Some(first) = raw.first() else {
        let _ = output::err(usage().as_bytes());
        return 2;
    };
    let rest = &raw[1..];
    match first.as_str() {
        "-h" | "--help" | "help" => output::out(usage().as_bytes()).err().unwrap_or(0),
        "-V" | "--version" => output::out(version_line().as_bytes()).err().unwrap_or(0),
        "catalog" => catalog::cmd_catalog(rest),
        "manual" => catalog::cmd_manual(rest),
        "download" => download::cmd_download(rest),
        "run" => run::cmd_run(rest),
        "packages" => packages::cmd_packages(rest),
        "compile" => compile::cmd_compile(rest),
        "verify" => verify::cmd_verify(rest),
        other => {
            errln!("error: unknown subcommand '{other}'\n");
            let _ = output::err(usage().as_bytes());
            2
        }
    }
}

/// Say the first warning about the compiled-module cache on standard error, once per call. A
/// cache folder that others may open is not used, and each module is compiled again in memory
/// on every call; without this line nothing would say why.
fn say_the_first_cache_warning() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let said = Arc::new(AtomicBool::new(false));
    wasiverse_core::process::set_warning_sink(Some(Arc::new(move |warning| {
        if warning.category == "cache" && !said.swap(true, Ordering::Relaxed) {
            errln!("wasiverse: warning: {}", warning.message);
        }
    })));
}

fn main() -> ExitCode {
    say_the_first_cache_warning();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let code = dispatch(&raw);
    ExitCode::from(output::finish(code))
}
