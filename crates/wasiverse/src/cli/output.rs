#![forbid(unsafe_code)]
//! Every byte the command writes goes through here, so each write is flushed and a failed one is
//! reported rather than lost. A reader that has gone away (a broken pipe, as in `… | head -1`)
//! ends the command quietly with status 1, as other command-line tools do.

use std::io::{ErrorKind, Write};

/// Write a diagnostic line to standard error. A failure to write it cannot be reported anywhere,
/// so it is ignored rather than allowed to end the command.
macro_rules! errln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let mut err = std::io::stderr().lock();
        let _ = writeln!(err, $($arg)*);
        let _ = err.flush();
    }};
}
pub(crate) use errln;

/// Write `bytes` to standard output and flush them. On failure, report it (unless the reader has
/// gone) and return the exit status the command ends with.
pub fn out(bytes: &[u8]) -> Result<(), u8> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(bytes)
        .and_then(|()| stdout.flush())
        .map_err(failed)
}

/// Write `bytes` to standard error and flush them; a failure ends the command with status 1.
pub fn err(bytes: &[u8]) -> Result<(), u8> {
    let mut stderr = std::io::stderr().lock();
    stderr
        .write_all(bytes)
        .and_then(|()| stderr.flush())
        .map_err(failed)
}

/// Write one line of text to standard output.
pub fn out_line(line: &str) -> Result<(), u8> {
    let mut text = String::with_capacity(line.len() + 1);
    text.push_str(line);
    text.push('\n');
    out(text.as_bytes())
}

fn failed(e: std::io::Error) -> u8 {
    if e.kind() != ErrorKind::BrokenPipe {
        errln!("error: writing the program's output failed: {e}");
    }
    1
}

/// Flush both streams before the command ends, whatever path it took.
pub fn finish(code: u8) -> u8 {
    let flushed = std::io::stdout().flush().map_err(failed);
    let _ = std::io::stderr().flush();
    match flushed {
        Err(c) if code == 0 => c,
        _ => code,
    }
}

/// Format one line and write it to standard output: `Ok(())`, or the status to end with.
macro_rules! outln {
    ($($arg:tt)*) => {
        $crate::output::out_line(&format!($($arg)*))
    };
}
pub(crate) use outln;
