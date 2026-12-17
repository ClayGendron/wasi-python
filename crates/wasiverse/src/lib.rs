#![forbid(unsafe_code)]
//! The `wasiverse` crate: the `wasiverse` command (built with the default `cli` feature) and a
//! library that downloads catalogue programs and runs them by name in a sandbox.
//!
//! [`Wasiverse`] is the front door: [`Wasiverse::download`] fetches a program once and checks it
//! against its pin, and [`Wasiverse::run`] runs it and never downloads. The engine underneath
//! is [`core`].
//!
//! ```toml
//! [dependencies]
//! wasiverse = { version = "0.1", default-features = false, features = ["cranelift", "download"] }
//! ```

mod error;
mod front_door;
pub mod program;

pub use error::{Error, PrepareStep};
pub use front_door::{Completed, Program, RunOptions, Wasiverse};
pub use wasiverse_core::artifacts::VerifiedFile;
pub use wasiverse_core::config::HostGrant;
pub use wasiverse_manifest::ExecModel;

/// The sandbox engine: the step machine, the artifact store, grants, sessions and snapshots.
pub use wasiverse_core as core;
