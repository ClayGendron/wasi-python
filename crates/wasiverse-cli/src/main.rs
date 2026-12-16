#![forbid(unsafe_code)]
//! Standalone `wasiverse` CLI entry point dispatching catalog, manual, download, run, compile, and
//! verify.

mod args;
mod catalog;
mod compile;
mod download;
mod run;
mod verify;

use std::process::ExitCode;

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.is_empty() || matches!(raw[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::from(if raw.is_empty() { 2 } else { 0 });
    }
    if matches!(raw[0].as_str(), "-V" | "--version") {
        println!("wasiverse {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let sub = raw[0].as_str();
    let rest = &raw[1..];
    let code = match sub {
        "catalog" => catalog::cmd_catalog(rest),
        "manual" => catalog::cmd_manual(rest),
        "download" => download::cmd_download(rest),
        "run" => run::cmd_run(rest),
        "compile" => compile::cmd_compile(rest),
        "verify" => verify::cmd_verify(rest),
        other => {
            eprintln!("error: unknown subcommand '{other}'\n");
            print_usage();
            2
        }
    };
    ExitCode::from(code)
}

fn print_usage() {
    eprintln!(
        "wasiverse {} — sandboxed WebAssembly multi-language runtime\n\n\
USAGE:\n\
    wasiverse <SUBCOMMAND> [OPTIONS]\n\n\
SUBCOMMANDS:\n\
    catalog     List available catalog programs, aliases, and sizes\n\
    manual      Print the manual of a catalog program or alias\n\
    download    Download and SHA-256 verify pinned guest programs and precompiled modules\n\
    run         Execute a staged catalog program or arbitrary .wasm file inside the sandbox\n\
    compile     Compile a verified catalog program into the cache or cross-compile to --out\n\
    verify      Verify staged program SHA-256 digests and guarded .cwasm cache integrity\n\n\
Run `wasiverse <subcommand> --help` for subcommand options.",
        env!("CARGO_PKG_VERSION")
    );
}
