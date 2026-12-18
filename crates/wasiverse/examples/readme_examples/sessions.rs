use wasiverse::{SessionOptions, TurnOptions, Wasiverse};

fn main() -> Result<(), wasiverse::Error> {
    // each string is one turn
    let turns = [
        "import pandas as pd",
        "sales = pd.Series({'east': 165, 'west': 80, 'north': 45})",
        "sales.idxmax()",
    ];

    // all three turns run in the same interpreter
    let wv = Wasiverse::with_options(page_options())?;
    let mut session = wv.open_session("python", SessionOptions::default())?;
    for code in turns {
        let done = session.run(code, TurnOptions::default())?;
        let millions = done.fuel_used.unwrap_or_default() as f64 / 1e6;
        let used = format!("{millions:>7.1} million instructions");
        println!("{used} {}", String::from_utf8_lossy(&done.stdout).trim());
    }
    session.close();
    Ok(())
}
