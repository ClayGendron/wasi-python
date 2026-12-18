use wasiverse::{RunOptions, Wasiverse};

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::with_options(page_options())?;
    // jq is in the catalogue, and this store does not hold it yet
    match wv.run("jq", &["-n", "1"], RunOptions::default()) {
        Ok(done) => print!("{}", String::from_utf8_lossy(&done.stdout)),
        Err(e) => println!("{}", e.code()),
    }
    Ok(())
}
