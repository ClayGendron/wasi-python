#![forbid(unsafe_code)]
//! The `wasiverse` crate: the `wasiverse` command (built with the default `cli` feature) and a
//! library that downloads catalogue programs and runs them by name in a sandbox.
//!
//! [`Wasiverse`] is the front door: [`Wasiverse::download`] fetches a program once and checks it
//! against its pin, [`Wasiverse::run`] runs it and never downloads, and
//! [`Wasiverse::open_session`] keeps one alive across turns, to checkpoint and fork. The engine
//! underneath is [`core`].
//!
//! ```toml
//! [dependencies]
//! wasiverse = { version = "0.1", default-features = false, features = ["cranelift", "download"] }
//! ```

mod error;
mod front_door;
pub mod listing;
pub mod program;
mod session;
pub mod store;

pub use error::{Error, PrepareStep, SnapshotUse};
pub use front_door::{Completed, Program, RunOptions, Wasiverse};
pub use listing::Package;
pub use session::{Session, SessionOptions, TurnOptions};
pub use wasiverse_catalog::VerifiedFile;
pub use wasiverse_core::config::HostGrant;
pub use wasiverse_core::snapshot::{Snapshot, SnapshotOrigin};
pub use wasiverse_manifest::ExecModel;

/// The sandbox engine: the step machine, the artifact store, grants, sessions and snapshots.
pub use wasiverse_core as core;
