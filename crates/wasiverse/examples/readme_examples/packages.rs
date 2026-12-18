use wasiverse::Wasiverse;

fn main() -> Result<(), wasiverse::Error> {
    let wv = Wasiverse::with_options(page_options())?;
    // tell the model which packages it can import
    let packages = wv.packages("python")?;
    let lines: Vec<String> = packages.iter().map(ToString::to_string).collect();
    let prompt = format!("Python packages you can import:\n{}", lines.join("\n"));
    println!("{prompt}");
    Ok(())
}
