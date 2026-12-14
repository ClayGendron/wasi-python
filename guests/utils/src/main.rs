#![forbid(unsafe_code)]
//! Pure-Rust 16-command multicall utility binary for `wasm32-wasip1`.

mod diff_cmp;
mod fs_cmds;
mod hash_b64;
mod text;

use std::env;
use std::io::{self, ErrorKind, Write};
use std::path::Path;
use std::process;

const COMMANDS: &[&str] = &[
    "comm",
    "paste",
    "readlink",
    "realpath",
    "ln",
    "du",
    "df",
    "yes",
    "md5sum",
    "sha256sum",
    "base64",
    "diff",
    "cmp",
    "rev",
    "column",
    "less",
];

pub fn write_checked(out: &mut impl Write, data: &[u8]) -> Result<(), i32> {
    match out.write_all(data) {
        Ok(()) => Ok(()),
        Err(e)
            if e.kind() == ErrorKind::BrokenPipe
                || matches!(e.raw_os_error(), Some(5 | 29 | 32 | 47)) =>
        {
            Err(0)
        }
        Err(e) => {
            let _ = writeln!(io::stderr(), "write error: {e}");
            Err(1)
        }
    }
}

pub fn read_input(path: &str) -> io::Result<Vec<u8>> {
    if path == "-" {
        let mut buf = Vec::new();
        io::Read::read_to_end(&mut io::stdin().lock(), &mut buf)?;
        Ok(buf)
    } else {
        std::fs::read(path)
    }
}

fn dispatch(cmd: &str, args: &[String]) -> i32 {
    match cmd {
        "comm" => text::cmd_comm(args),
        "paste" => text::cmd_paste(args),
        "rev" => text::cmd_rev(args),
        "column" => text::cmd_column(args),
        "less" => text::cmd_less(args),
        "yes" => text::cmd_yes(args),
        "md5sum" => hash_b64::cmd_md5sum(args),
        "sha256sum" => hash_b64::cmd_sha256sum(args),
        "base64" => hash_b64::cmd_base64(args),
        "diff" => diff_cmp::cmd_diff(args),
        "cmp" => diff_cmp::cmd_cmp(args),
        "readlink" => fs_cmds::cmd_readlink(args),
        "realpath" => fs_cmds::cmd_realpath(args),
        "ln" => fs_cmds::cmd_ln(args),
        "du" => fs_cmds::cmd_du(args),
        "df" => fs_cmds::cmd_df(args),
        "--list" => {
            let mut out = io::stdout().lock();
            for c in COMMANDS {
                if write_checked(&mut out, format!("{c}\n").as_bytes()).is_err() {
                    return 0;
                }
            }
            0
        }
        "--version" => {
            println!("wasiverse-utils 0.1.0");
            0
        }
        other => {
            eprintln!("wasiverse-utils: unknown command '{other}'");
            127
        }
    }
}

fn main() {
    let raw: Vec<String> = env::args().collect();
    let argv0 = raw.first().map(String::as_str).unwrap_or("wasiverse-utils");
    let base = Path::new(argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(argv0)
        .trim_end_matches(".wasm");

    let code = if COMMANDS.contains(&base) {
        dispatch(base, &raw[1..])
    } else if let Some(sub) = raw.get(1) {
        dispatch(sub.as_str(), &raw[2..])
    } else {
        eprintln!("usage: wasiverse-utils <command> [args...] (use --list)");
        2
    };
    process::exit(code);
}
