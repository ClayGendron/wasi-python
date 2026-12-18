use std::time::Duration;

use wasiverse::{RunOptions, Wasiverse};

const MIB: usize = 1024 * 1024;

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::with_options(page_options())?;

    let code_spin = "while True: pass";
    let opts = RunOptions {
        deadline: Some(Duration::from_secs(1)),
        ..Default::default()
    };
    let done = wv.run("python", &["-c", code_spin], opts)?;
    println!("time    -> {}", done.trapped.unwrap_or_default());

    let code_heavy = "print(sum(n * n for n in range(10**9)))";
    let opts = RunOptions {
        fuel_limit: Some(1_000_000_000),
        ..Default::default()
    };
    let done = wv.run("python", &["-c", code_heavy], opts)?;
    println!("compute -> {}", done.trapped.unwrap_or_default());

    let code_big = "data = bytearray(512 * 1024 * 1024)";
    let opts = RunOptions {
        memory_bytes: Some(128 * MIB),
        ..Default::default()
    };
    let done = wv.run("python", &["-c", code_big], opts)?;
    let stderr = String::from_utf8_lossy(&done.stderr);
    println!(
        "memory  -> {}",
        stderr.trim().lines().last().unwrap_or_default()
    );

    let code_loud = "print('x' * 10_000_000)";
    let opts = RunOptions {
        output_bytes: Some(1_000_000),
        ..Default::default()
    };
    let done = wv.run("python", &["-c", code_loud], opts)?;
    println!("output  -> {} bytes kept of 10,000,001", done.stdout.len());
    Ok(())
}
