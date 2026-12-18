use wasiverse::{SessionOptions, TurnOptions, Wasiverse};

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::with_options(page_options())?;
    // load once, then start each session from the snapshot
    let mut base = wv.open_session("python", SessionOptions::default())?;
    let setup = "import pandas as pd\nsales = pd.Series({'east': 165, 'west': 80})";
    base.run(setup, TurnOptions::default())?;
    let snapshot = base.snapshot()?;
    base.close();

    let fork = SessionOptions { snapshot: Some(snapshot), ..SessionOptions::default() };
    let mut session = wv.open_session("python", fork)?;
    let done = session.run("sales.sum()", TurnOptions::default())?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}
