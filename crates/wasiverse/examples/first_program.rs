use wasiverse::{RunOptions, Wasiverse};

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::new()?;
    wv.download(&["jq"])?;
    let done = wv.run("jq", &["-n", "[1,2]|add"], RunOptions::default())?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}
