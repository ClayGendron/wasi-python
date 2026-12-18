use std::collections::BTreeMap;

use wasiverse::{Mount, MountSource, RunOptions, Wasiverse};

const CODE: &str = r#"
import os

for name in sorted(os.listdir("/reports")):
    print(name, open(f"/reports/{name}").read().strip())
"#;

fn main() -> Result<(), wasiverse::Error> {
    let files = BTreeMap::from([
        ("q1.txt".to_string(), b"revenue 3632\n".to_vec()),
        ("q2.txt".to_string(), b"revenue 3606\n".to_vec()),
    ]);
    // a read-only folder served from memory
    let reports = Mount {
        sandbox_path: "/reports".to_string(),
        writable: false,
        source: MountSource::Memory(files),
    };
    let wv = Wasiverse::with_options(page_options())?;
    let opts = RunOptions {
        mounts: vec![reports],
        ..RunOptions::default()
    };
    let done = wv.run("python", &["-c", CODE], opts)?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}
