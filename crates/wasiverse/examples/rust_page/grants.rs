use std::time::Duration;

use wasiverse::{Grant, RunOptions, Wasiverse};

const CODE: &str = r#"
import csv

rows = list(csv.DictReader(open("/data/sales.csv")))
total = sum(int(row["amount"]) for row in rows)
open("/out/total.txt", "w").write(str(total))
print(len(rows), "rows,", total, "in all")
"#;

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::with_options(page_options())?;
    // data is read-only and out is writable, with ten seconds and 256 MiB
    let opts = RunOptions {
        grants: vec![Grant::read_only("data", "/data"), Grant::writable("out", "/out")],
        timeout: Some(Duration::from_secs(10)),
        max_memory_bytes: Some(256 << 20),
        max_fuel: Some(5_000_000_000),
        ..RunOptions::default()
    };
    let done = wv.run("python", &["-c", CODE], opts)?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    println!("{:?} {:?}", done.exit_code, done.stopped);
    Ok(())
}
