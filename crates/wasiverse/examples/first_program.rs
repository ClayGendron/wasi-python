use wasiverse::{RunOptions, Wasiverse};

const CODE: &str = r#"
import numpy as np
import pandas as pd

days = pd.date_range("2026-01-01", periods=365)
sales = pd.Series(np.random.default_rng(7).poisson(40, 365), index=days)
print(sales.resample("QE").sum().to_frame("total"))
"#;

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::new()?;
    wv.download(&["python"])?;
    let done = wv.run("python", &["-c", CODE], RunOptions::default())?;
    print!("{}", String::from_utf8_lossy(&done.stdout));
    Ok(())
}
