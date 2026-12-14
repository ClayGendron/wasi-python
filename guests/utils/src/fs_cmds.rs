#![forbid(unsafe_code)]
//! Filesystem utilities: `readlink`, `realpath`, `ln`, `du` (with hardlink dedup), and `df`.

use crate::write_checked;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

fn dev_ino_of(path: &Path) -> Option<(u64, u64)> {
    rustix::fs::lstat(path)
        .ok()
        .map(|st| (st.st_dev, st.st_ino))
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("/"))
            .join(path)
    };
    let mut stack: Vec<std::ffi::OsString> = Vec::new();
    for comp in abs.components() {
        match comp {
            Component::RootDir => stack.clear(),
            Component::CurDir => {}
            Component::ParentDir => {
                stack.pop();
            }
            Component::Normal(seg) => stack.push(seg.to_os_string()),
            Component::Prefix(_) => {}
        }
    }
    let mut out = PathBuf::from("/");
    for seg in stack {
        out.push(seg);
    }
    out
}

fn canonicalize_preopen(path: &Path, must_exist: bool) -> io::Result<PathBuf> {
    let mut pending: Vec<std::ffi::OsString> = normalize_lexical(path)
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_os_string()),
            _ => None,
        })
        .collect();
    pending.reverse();
    let mut resolved = PathBuf::from("/");
    let mut hops = 0usize;
    while let Some(seg) = pending.pop() {
        resolved.push(&seg);
        if let Ok(target) = fs::read_link(&resolved) {
            hops += 1;
            if hops > 40 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "too many levels of symbolic links",
                ));
            }
            let base = if target.is_absolute() {
                PathBuf::from("/")
            } else {
                resolved.parent().unwrap_or(Path::new("/")).to_path_buf()
            };
            let next = normalize_lexical(&base.join(target));
            let mut extra: Vec<std::ffi::OsString> = next
                .components()
                .filter_map(|c| match c {
                    Component::Normal(s) => Some(s.to_os_string()),
                    _ => None,
                })
                .collect();
            extra.reverse();
            resolved = PathBuf::from("/");
            pending.extend(extra);
        }
    }
    if must_exist {
        fs::symlink_metadata(&resolved)?;
    }
    Ok(resolved)
}

pub fn cmd_readlink(args: &[String]) -> i32 {
    let (mut canon, mut no_nl) = (false, false);
    let mut targets = Vec::new();
    for a in args {
        match a.as_str() {
            "-f" | "-e" => canon = true,
            "-n" => no_nl = true,
            t => targets.push(t),
        }
    }
    if targets.is_empty() {
        eprintln!("readlink: missing operand");
        return 1;
    }
    let mut out = io::stdout().lock();
    for t in targets {
        let res = if canon {
            canonicalize_preopen(Path::new(t), true)
        } else {
            fs::read_link(t)
        };
        match res {
            Ok(p) => {
                let s = if no_nl {
                    p.to_string_lossy().into_owned()
                } else {
                    format!("{}\n", p.display())
                };
                if let Err(c) = write_checked(&mut out, s.as_bytes()) {
                    return c;
                }
            }
            Err(_) => return 1,
        }
    }
    0
}

pub fn cmd_realpath(args: &[String]) -> i32 {
    let mut must_exist = true;
    let mut targets = Vec::new();
    for a in args {
        match a.as_str() {
            "-m" => must_exist = false,
            "-e" => must_exist = true,
            t => targets.push(t),
        }
    }
    if targets.is_empty() {
        eprintln!("realpath: missing operand");
        return 1;
    }
    let mut out = io::stdout().lock();
    for t in targets {
        match canonicalize_preopen(Path::new(t), must_exist) {
            Ok(p) => {
                if let Err(c) = write_checked(&mut out, format!("{}\n", p.display()).as_bytes()) {
                    return c;
                }
            }
            Err(e) => {
                eprintln!("realpath: {t}: {e}");
                return 1;
            }
        }
    }
    0
}

pub fn cmd_ln(args: &[String]) -> i32 {
    let (mut symbolic, mut force) = (false, false);
    let mut operands = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 && operands.is_empty() {
            for ch in a[1..].chars() {
                match ch {
                    's' => symbolic = true,
                    'f' => force = true,
                    _ => {
                        eprintln!("ln: invalid option -{ch}");
                        return 1;
                    }
                }
            }
        } else {
            operands.push(a.as_str());
        }
    }
    if operands.len() != 2 {
        eprintln!("ln: expected TARGET LINK_NAME");
        return 1;
    }
    let (target, link_name) = (operands[0], operands[1]);
    if force {
        let _ = fs::remove_file(link_name);
    }
    let res: io::Result<()> = if symbolic {
        rustix::fs::symlink(target, link_name).map_err(io::Error::from)
    } else {
        fs::hard_link(target, link_name)
    };
    if let Err(e) = res {
        eprintln!("ln: {link_name}: {e}");
        return 1;
    }
    0
}

fn du_walk(path: &Path, seen: &mut HashSet<(u64, u64)>, bytes_mode: bool) -> io::Result<u64> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_file() {
        if let Some(key) = dev_ino_of(path)
            && !seen.insert(key)
        {
            return Ok(0);
        }
        let sz = meta.len();
        return Ok(if bytes_mode {
            sz
        } else {
            sz.div_ceil(1024).max(1)
        });
    }
    if meta.is_dir() {
        let mut total = if bytes_mode { 0 } else { 4 };
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            total += du_walk(&entry.path(), seen, bytes_mode)?;
        }
        return Ok(total);
    }
    Ok(0)
}

fn fmt_human(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T"];
    let mut val = bytes as f64;
    let mut u = 0;
    while val >= 1024.0 && u + 1 < UNITS.len() {
        val /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes}B")
    } else {
        format!("{val:.1}{}", UNITS[u])
    }
}

pub fn cmd_du(args: &[String]) -> i32 {
    let (mut bytes_mode, mut human) = (false, false);
    let mut paths = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 {
            for ch in a[1..].chars() {
                match ch {
                    's' | 'k' => {}
                    'b' => bytes_mode = true,
                    'h' => {
                        human = true;
                        bytes_mode = true;
                    }
                    _ => {}
                }
            }
        } else {
            paths.push(a.as_str());
        }
    }
    if paths.is_empty() {
        paths.push(".");
    }
    let mut seen = HashSet::new();
    let mut out = io::stdout().lock();
    for p in paths {
        match du_walk(Path::new(p), &mut seen, bytes_mode) {
            Ok(total) => {
                let disp = if human {
                    fmt_human(total)
                } else {
                    total.to_string()
                };
                if let Err(c) = write_checked(&mut out, format!("{disp}\t{p}\n").as_bytes()) {
                    return c;
                }
            }
            Err(e) => {
                eprintln!("du: {p}: {e}");
                return 1;
            }
        }
    }
    0
}

pub fn cmd_df(args: &[String]) -> i32 {
    let mut human = false;
    let mut mount = "/";
    for a in args {
        match a.as_str() {
            "-h" => human = true,
            "-k" | "-B1" => {}
            p => mount = p,
        }
    }
    let quota: u64 = env::var("WASIVERSE_FS_QUOTA_BYTES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(64 * 1024 * 1024);
    let mut seen = HashSet::new();
    let used = du_walk(Path::new(mount), &mut seen, true).unwrap_or(0);
    let avail = quota.saturating_sub(used);
    let pct = used.saturating_mul(100).checked_div(quota).unwrap_or(0);
    let mut out = io::stdout().lock();
    let header = if human {
        "Filesystem      Size  Used Avail Use% Mounted on\n"
    } else {
        "Filesystem     1K-blocks  Used Available Use% Mounted on\n"
    };
    let row = if human {
        format!(
            "sandbox {:>11} {:>5} {:>5} {:>3}% {}\n",
            fmt_human(quota),
            fmt_human(used),
            fmt_human(avail),
            pct,
            mount
        )
    } else {
        format!(
            "sandbox {:>16} {:>5} {:>9} {:>3}% {}\n",
            quota / 1024,
            used.div_ceil(1024),
            avail / 1024,
            pct,
            mount
        )
    };
    let _ = write_checked(&mut out, header.as_bytes());
    let _ = write_checked(&mut out, row.as_bytes());
    0
}
