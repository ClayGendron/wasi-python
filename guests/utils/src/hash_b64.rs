#![forbid(unsafe_code)]
//! Hashing and encoding utilities: `md5sum`, `sha256sum`, and `base64`.

use crate::{read_input, write_checked};
use md5::Md5;
use sha2::{Digest, Sha256};
use std::io;

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn digest_file(alg: &str, data: &[u8]) -> String {
    if alg == "md5" {
        let mut h = Md5::new();
        h.update(data);
        hex_lower(&h.finalize())
    } else {
        let mut h = Sha256::new();
        h.update(data);
        hex_lower(&h.finalize())
    }
}

fn run_checksum(alg: &str, name: &str, args: &[String]) -> i32 {
    let mut check_mode = false;
    let mut files = Vec::new();
    for a in args {
        match a.as_str() {
            "-c" | "--check" => check_mode = true,
            "-b" | "-t" => {}
            f => files.push(f),
        }
    }
    if files.is_empty() {
        files.push("-");
    }
    let mut out = io::stdout().lock();
    let mut rc = 0;
    if check_mode {
        for cf in files {
            let Ok(raw) = read_input(cf) else {
                eprintln!("{name}: {cf}: cannot read");
                return 1;
            };
            for line in String::from_utf8_lossy(&raw).lines() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let Some((want, rest)) = line.split_once(' ') else {
                    rc = 1;
                    continue;
                };
                let target = rest.trim_start_matches([' ', '*']);
                match read_input(target) {
                    Ok(data) if digest_file(alg, &data) == want.to_ascii_lowercase() => {
                        let _ = write_checked(&mut out, format!("{target}: OK\n").as_bytes());
                    }
                    _ => {
                        let _ = write_checked(&mut out, format!("{target}: FAILED\n").as_bytes());
                        rc = 1;
                    }
                }
            }
        }
        return rc;
    }
    for f in files {
        match read_input(f) {
            Ok(data) => {
                let hex = digest_file(alg, &data);
                if let Err(c) = write_checked(&mut out, format!("{hex}  {f}\n").as_bytes()) {
                    return c;
                }
            }
            Err(e) => {
                eprintln!("{name}: {f}: {e}");
                rc = 1;
            }
        }
    }
    rc
}

pub fn cmd_md5sum(args: &[String]) -> i32 {
    run_checksum("md5", "md5sum", args)
}

pub fn cmd_sha256sum(args: &[String]) -> i32 {
    run_checksum("sha256", "sha256sum", args)
}

fn b64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((triple >> 18) & 0x3f) as usize] as char);
        out.push(T[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn b64_decode(input: &[u8]) -> Result<Vec<u8>, &'static str> {
    let cleaned: Vec<u8> = input
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if !cleaned.len().is_multiple_of(4) {
        return Err("invalid base64 length");
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.as_chunks::<4>().0 {
        let v0 = b64_val(chunk[0])?;
        let v1 = b64_val(chunk[1])?;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        let v2 = if p2 { 0 } else { b64_val(chunk[2])? };
        let v3 = if p3 { 0 } else { b64_val(chunk[3])? };
        let triple = ((v0 as u32) << 18) | ((v1 as u32) << 12) | ((v2 as u32) << 6) | (v3 as u32);
        out.push(((triple >> 16) & 0xff) as u8);
        if !p2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !p3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

fn b64_val(b: u8) -> Result<u8, &'static str> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err("invalid base64 character"),
    }
}

pub fn cmd_base64(args: &[String]) -> i32 {
    let mut decode = false;
    let mut wrap = 76usize;
    let mut file = "-";
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-d" | "--decode" => decode = true,
            "-w" if i + 1 < args.len() => {
                i += 1;
                wrap = args[i].parse().unwrap_or(76);
            }
            a if a.starts_with("-w") => wrap = a[2..].parse().unwrap_or(76),
            a if a.starts_with("--wrap=") => wrap = a[7..].parse().unwrap_or(76),
            f => file = f,
        }
        i += 1;
    }
    let Ok(data) = read_input(file) else {
        eprintln!("base64: {file}: cannot read");
        return 1;
    };
    let mut out = io::stdout().lock();
    if decode {
        match b64_decode(&data) {
            Ok(bytes) => return write_checked(&mut out, &bytes).err().unwrap_or(0),
            Err(msg) => {
                eprintln!("base64: {msg}");
                return 1;
            }
        }
    }
    let encoded = b64_encode(&data);
    if wrap == 0 {
        return write_checked(&mut out, encoded.as_bytes())
            .err()
            .unwrap_or(0);
    }
    let mut pos = 0;
    while pos < encoded.len() {
        let end = (pos + wrap).min(encoded.len());
        if let Err(c) = write_checked(&mut out, format!("{}\n", &encoded[pos..end]).as_bytes()) {
            return c;
        }
        pos = end;
    }
    0
}
