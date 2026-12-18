use wasiverse::{RunOptions, Wasiverse, WasiverseOptions};

fn main() -> Result<(), wasiverse::Error> {
    // keep this application's programs in its own folder
    let options = WasiverseOptions {
        store_dir: Some("programs".into()),
        ..page_options()
    };
    let wv = Wasiverse::with_options(options)?;
    let done = wv.run("jq", &["-n", "[1,2]|add"], RunOptions::default())?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}
