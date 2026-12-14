#![forbid(unsafe_code)]
//! Comparison utilities: `diff` (using `imara-diff`) and `cmp`.

use crate::{read_input, write_checked};
use imara_diff::intern::InternedInput;
use imara_diff::{Algorithm, UnifiedDiffBuilder, diff};
use std::io;

pub fn cmd_diff(args: &[String]) -> i32 {
    let mut brief = false;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-u" | "--unified" => {}
            "-q" | "--brief" => brief = true,
            "-U" if i + 1 < args.len() => i += 1,
            a if a.starts_with("-U") => {}
            f => files.push(f),
        }
        i += 1;
    }
    if files.len() != 2 {
        eprintln!("diff: expected two file operands");
        return 2;
    }
    let (Ok(b1), Ok(b2)) = (read_input(files[0]), read_input(files[1])) else {
        eprintln!("diff: failed to read input files");
        return 2;
    };
    if b1 == b2 {
        return 0;
    }
    let mut out = io::stdout().lock();
    if brief {
        let msg = format!("Files {} and {} differ\n", files[0], files[1]);
        let _ = write_checked(&mut out, msg.as_bytes());
        return 1;
    }
    let s1 = String::from_utf8_lossy(&b1);
    let s2 = String::from_utf8_lossy(&b2);
    let input = InternedInput::new(s1.as_ref(), s2.as_ref());
    let body = diff(
        Algorithm::Histogram,
        &input,
        UnifiedDiffBuilder::new(&input),
    );
    let header = format!("--- {}\n+++ {}\n", files[0], files[1]);
    if let Err(c) = write_checked(&mut out, header.as_bytes()) {
        return c;
    }
    if let Err(c) = write_checked(&mut out, body.as_bytes()) {
        return c;
    }
    1
}

pub fn cmd_cmp(args: &[String]) -> i32 {
    let mut silent = false;
    let mut verbose = false;
    let mut files = Vec::new();
    for a in args {
        match a.as_str() {
            "-s" | "--silent" | "--quiet" => silent = true,
            "-l" | "--verbose" => verbose = true,
            f => files.push(f),
        }
    }
    if files.len() != 2 {
        if !silent {
            eprintln!("cmp: expected two file operands");
        }
        return 2;
    }
    let (Ok(b1), Ok(b2)) = (read_input(files[0]), read_input(files[1])) else {
        if !silent {
            eprintln!("cmp: failed to read input files");
        }
        return 2;
    };
    if b1 == b2 {
        return 0;
    }
    if silent {
        return 1;
    }
    let mut out = io::stdout().lock();
    let min_len = b1.len().min(b2.len());
    if verbose {
        for idx in 0..min_len {
            if b1[idx] != b2[idx] {
                let line = format!("{} {:o} {:o}\n", idx + 1, b1[idx], b2[idx]);
                if let Err(c) = write_checked(&mut out, line.as_bytes()) {
                    return c;
                }
            }
        }
        if b1.len() != b2.len() {
            let shorter = if b1.len() < b2.len() {
                files[0]
            } else {
                files[1]
            };
            eprintln!("cmp: EOF on {shorter} after byte {min_len}");
        }
        return 1;
    }
    let mut line_no = 1usize;
    for idx in 0..min_len {
        if b1[idx] != b2[idx] {
            let msg = format!(
                "{} {} differ: byte {}, line {}\n",
                files[0],
                files[1],
                idx + 1,
                line_no
            );
            let _ = write_checked(&mut out, msg.as_bytes());
            return 1;
        }
        if b1[idx] == b'\n' {
            line_no += 1;
        }
    }
    let shorter = if b1.len() < b2.len() {
        files[0]
    } else {
        files[1]
    };
    eprintln!("cmp: EOF on {shorter} after byte {min_len}");
    1
}
