#![forbid(unsafe_code)]
//! The `wasiverse` crate: the `wasiverse` command (built with the default `cli` feature) and,
//! for a program that embeds the sandbox, the engine underneath it.
//!
//! ```toml
//! [dependencies]
//! wasiverse = { version = "0.1", default-features = false, features = ["cranelift", "download"] }
//! ```

mod error;
pub mod program;

pub use error::{Error, PrepareStep};

/// The sandbox engine: the step machine, the artifact store, grants, sessions and snapshots.
pub use wasiverse_core as core;
