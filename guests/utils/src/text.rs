#![forbid(unsafe_code)]
//! Text utilities: `comm`, `paste`, `rev`, `column`, `less`, and `yes`.

use crate::{read_input, write_checked};
use std::cmp::Ordering;
use std::io::{self, Write};
use unicode_width::UnicodeWidthStr;

fn split_lines(bytes: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(bytes);
    s.lines().map(ToOwned::to_owned).collect()
}

pub fn cmd_comm(args: &[String]) -> i32 {
    let (mut hide1, mut hide2, mut hide3) = (false, false, false);
    let mut files = Vec::new();
    for a in args {
        if a.starts_with('-') && a.len() > 1 && files.is_empty() {
            for ch in a[1..].chars() {
                match ch {
                    '1' => hide1 = true,
                    '2' => hide2 = true,
                    '3' => hide3 = true,
                    _ => {
                        eprintln!("comm: invalid option -{ch}");
                        return 1;
                    }
                }
            }
        } else {
            files.push(a.as_str());
        }
    }
    if files.len() != 2 {
        eprintln!("comm: expected two input files");
        return 1;
    }
    let (Ok(b1), Ok(b2)) = (read_input(files[0]), read_input(files[1])) else {
        eprintln!("comm: failed to read input file");
        return 1;
    };
    let (l1, l2) = (split_lines(&b1), split_lines(&b2));
    let (mut i, mut j) = (0usize, 0usize);
    let mut out = io::stdout().lock();
    let p2 = if hide1 { "" } else { "\t" };
    let p3 = format!(
        "{}{}",
        if hide1 { "" } else { "\t" },
        if hide2 { "" } else { "\t" }
    );
    while i < l1.len() || j < l2.len() {
        let ord = match (l1.get(i), l2.get(j)) {
            (Some(a), Some(b)) => a.as_bytes().cmp(b.as_bytes()),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => break,
        };
        let line = match ord {
            Ordering::Less => {
                let s = &l1[i];
                i += 1;
                if hide1 { None } else { Some(format!("{s}\n")) }
            }
            Ordering::Greater => {
                let s = &l2[j];
                j += 1;
                if hide2 {
                    None
                } else {
                    Some(format!("{p2}{s}\n"))
                }
            }
            Ordering::Equal => {
                let s = &l1[i];
                i += 1;
                j += 1;
                if hide3 {
                    None
                } else {
                    Some(format!("{p3}{s}\n"))
                }
            }
        };
        if let Some(txt) = line
            && let Err(c) = write_checked(&mut out, txt.as_bytes())
        {
            return c;
        }
    }
    0
}

fn unescape_delims(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push("\t".to_string()),
                Some('n') => out.push("\n".to_string()),
                Some('0') => out.push(String::new()),
                Some('\\') => out.push("\\".to_string()),
                Some(x) => out.push(x.to_string()),
                None => out.push("\\".to_string()),
            }
        } else {
            out.push(c.to_string());
        }
    }
    if out.is_empty() {
        out.push("\t".to_string());
    }
    out
}

pub fn cmd_paste(args: &[String]) -> i32 {
    let mut delims = vec!["\t".to_string()];
    let mut serial = false;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-s" => serial = true,
            "-d" if i + 1 < args.len() => {
                i += 1;
                delims = unescape_delims(&args[i]);
            }
            a if a.starts_with("-d") => delims = unescape_delims(&a[2..]),
            a => files.push(a),
        }
        i += 1;
    }
    if files.is_empty() {
        files.push("-");
    }
    let mut inputs = Vec::new();
    for f in files {
        match read_input(f) {
            Ok(b) => inputs.push(split_lines(&b)),
            Err(e) => {
                eprintln!("paste: {f}: {e}");
                return 1;
            }
        }
    }
    let mut out = io::stdout().lock();
    if serial {
        for lines in inputs {
            let mut row = String::new();
            for (idx, line) in lines.iter().enumerate() {
                if idx > 0 {
                    row.push_str(&delims[(idx - 1) % delims.len()]);
                }
                row.push_str(line);
            }
            row.push('\n');
            if let Err(c) = write_checked(&mut out, row.as_bytes()) {
                return c;
            }
        }
        return 0;
    }
    let max_rows = inputs.iter().map(Vec::len).max().unwrap_or(0);
    for r in 0..max_rows {
        let mut row = String::new();
        for (col, lines) in inputs.iter().enumerate() {
            if col > 0 {
                row.push_str(&delims[(col - 1) % delims.len()]);
            }
            if let Some(val) = lines.get(r) {
                row.push_str(val);
            }
        }
        row.push('\n');
        if let Err(c) = write_checked(&mut out, row.as_bytes()) {
            return c;
        }
    }
    0
}

pub fn cmd_rev(args: &[String]) -> i32 {
    let files: Vec<&str> = if args.is_empty() {
        vec!["-"]
    } else {
        args.iter().map(String::as_str).collect()
    };
    let mut out = io::stdout().lock();
    for f in files {
        let Ok(bytes) = read_input(f) else {
            eprintln!("rev: {f}: cannot read");
            return 1;
        };
        let text = String::from_utf8_lossy(&bytes);
        for chunk in text.split_inclusive('\n') {
            let (body, nl) = match chunk.strip_suffix('\n') {
                Some(b) => (b, "\n"),
                None => (chunk, ""),
            };
            let reversed: String = body.chars().rev().collect();
            if let Err(c) = write_checked(&mut out, format!("{reversed}{nl}").as_bytes()) {
                return c;
            }
        }
    }
    0
}

fn write_column_table(rows: &[Vec<String>], out_sep: &str, out: &mut impl Write) -> i32 {
    let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths = vec![0usize; ncols];
    for row in rows {
        for (c, cell) in row.iter().enumerate() {
            widths[c] = widths[c].max(UnicodeWidthStr::width(cell.as_str()));
        }
    }
    for row in rows {
        let mut line = String::new();
        for (c, cell) in row.iter().enumerate() {
            if c > 0 {
                line.push_str(out_sep);
            }
            line.push_str(cell);
            if c + 1 < row.len() {
                let pad = widths[c].saturating_sub(UnicodeWidthStr::width(cell.as_str()));
                for _ in 0..pad {
                    line.push(' ');
                }
            }
        }
        line.push('\n');
        if let Err(c) = write_checked(out, line.as_bytes()) {
            return c;
        }
    }
    0
}

pub fn cmd_column(args: &[String]) -> i32 {
    let mut table = false;
    let mut sep: Option<String> = None;
    let mut out_sep = "  ".to_string();
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-t" => table = true,
            "-s" if i + 1 < args.len() => {
                i += 1;
                sep = Some(args[i].clone());
            }
            "-o" if i + 1 < args.len() => {
                i += 1;
                out_sep = args[i].clone();
            }
            a if a.starts_with("-s") => sep = Some(a[2..].to_string()),
            a if a.starts_with("-o") => out_sep = a[2..].to_string(),
            a => files.push(a),
        }
        i += 1;
    }
    if files.is_empty() {
        files.push("-");
    }
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut raw_lines: Vec<String> = Vec::new();
    for f in files {
        let Ok(bytes) = read_input(f) else {
            eprintln!("column: {f}: cannot read");
            return 1;
        };
        for line in split_lines(&bytes) {
            if !table {
                raw_lines.push(line);
                continue;
            }
            let cells: Vec<String> = match &sep {
                Some(s) if !s.is_empty() => line
                    .split(|c| s.contains(c))
                    .map(ToOwned::to_owned)
                    .collect(),
                _ => line.split_whitespace().map(ToOwned::to_owned).collect(),
            };
            rows.push(cells);
        }
    }
    let mut out = io::stdout().lock();
    if !table {
        for l in raw_lines {
            if let Err(c) = write_checked(&mut out, format!("{l}\n").as_bytes()) {
                return c;
            }
        }
        return 0;
    }
    write_column_table(&rows, &out_sep, &mut out)
}

pub fn cmd_less(args: &[String]) -> i32 {
    let mut line_nums = false;
    let mut files = Vec::new();
    for a in args {
        match a.as_str() {
            "-N" => line_nums = true,
            "-R" | "-S" | "-F" | "-X" | "-Q" | "--quit-if-one-screen" => {}
            x => files.push(x),
        }
    }
    if files.is_empty() {
        files.push("-");
    }
    let mut out = io::stdout().lock();
    for f in files {
        let Ok(bytes) = read_input(f) else {
            eprintln!("less: {f}: cannot read");
            return 1;
        };
        if !line_nums {
            if let Err(c) = write_checked(&mut out, &bytes) {
                return c;
            }
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        for (idx, line) in text.lines().enumerate() {
            if let Err(c) = write_checked(&mut out, format!("{:>7} {line}\n", idx + 1).as_bytes()) {
                return c;
            }
        }
    }
    0
}

pub fn cmd_yes(args: &[String]) -> i32 {
    let line = if args.is_empty() {
        "y\n".to_string()
    } else {
        format!("{}\n", args.join(" "))
    };
    let mut block = Vec::with_capacity(8192);
    while block.len() + line.len() <= 8192 {
        block.extend_from_slice(line.as_bytes());
    }
    if block.is_empty() {
        block.extend_from_slice(line.as_bytes());
    }
    let mut out = io::stdout().lock();
    loop {
        if let Err(code) = write_checked(&mut out, &block) {
            return code;
        }
        if out.flush().is_err() {
            return 0;
        }
    }
}
