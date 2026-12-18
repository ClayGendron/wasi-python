//! The examples of the crate's Rust documentation page, run by name: `rust_page <example>`
//! prints what that example prints.
//!
//! Each file under `rust_page/` is an example as the page shows it, but for one call. The page
//! opens its front door with `Wasiverse::new()`, and the file writes
//! `Wasiverse::with_options(page_options())`. Where the page fills its own options from
//! `..WasiverseOptions::default()`, the file writes `..page_options()`. Either is the same
//! front door, with the catalogue named by `$WASIVERSE_PAGE_CATALOGUE` in place of the
//! built-in one when it is set. A machine whose own build of a program differs from the
//! catalogue's pins runs the examples against a catalogue pinned to its build. The page's check
//! holds each file to its block on the page.

use wasiverse::{Catalogue, WasiverseOptions};

const EXAMPLES: [&str; 11] = [
    "download_then_run",
    "standard_input",
    "grants",
    "mounts",
    "tools",
    "gate",
    "sessions",
    "results",
    "figures",
    "own_store",
    "error_codes",
];

/// The default front door's options, with the catalogue `$WASIVERSE_PAGE_CATALOGUE` names.
fn page_options() -> WasiverseOptions {
    let catalogue = std::env::var_os("WASIVERSE_PAGE_CATALOGUE").map(|path| {
        let text = std::fs::read_to_string(&path).expect("the page's catalogue file");
        Catalogue::from_toml_str(&text).expect("the page's catalogue")
    });
    WasiverseOptions {
        catalogue,
        ..WasiverseOptions::default()
    }
}

mod download_then_run {
    use super::page_options;
    include!("rust_page/download_then_run.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod standard_input {
    use super::page_options;
    include!("rust_page/standard_input.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod grants {
    use super::page_options;
    include!("rust_page/grants.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod mounts {
    use super::page_options;
    include!("rust_page/mounts.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod tools {
    use super::page_options;
    include!("rust_page/tools.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod gate {
    use super::page_options;
    include!("rust_page/gate.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod sessions {
    use super::page_options;
    include!("rust_page/sessions.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod results {
    use super::page_options;
    include!("rust_page/results.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod figures {
    use super::page_options;
    include!("rust_page/figures.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod own_store {
    use super::page_options;
    include!("rust_page/own_store.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

mod error_codes {
    use super::page_options;
    include!("rust_page/error_codes.rs");
    pub fn run() -> Result<(), wasiverse::Error> {
        main()
    }
}

fn main() -> Result<(), wasiverse::Error> {
    let name = std::env::args().nth(1).unwrap_or_default();
    match name.as_str() {
        "download_then_run" => download_then_run::run(),
        "standard_input" => standard_input::run(),
        "grants" => grants::run(),
        "mounts" => mounts::run(),
        "tools" => tools::run(),
        "gate" => gate::run(),
        "sessions" => sessions::run(),
        "results" => results::run(),
        "figures" => figures::run(),
        "own_store" => own_store::run(),
        "error_codes" => error_codes::run(),
        _ => {
            eprintln!("usage: rust_page <{}>", EXAMPLES.join("|"));
            std::process::exit(2);
        }
    }
}
