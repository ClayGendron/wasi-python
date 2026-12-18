#![forbid(unsafe_code)]
//! The `wasiverse` crate: the `wasiverse` command (built with the default `cli` feature) and a
//! library that downloads catalogue programs and runs them by name in a sandbox.
//!
//! [`Wasiverse`] is the front door: [`Wasiverse::download`] fetches a program once and checks it
//! against its pin, [`Wasiverse::run`] runs it and never downloads, and
//! [`Wasiverse::open_session`] keeps one alive across turns, to snapshot and start again from.
//!
//! A run answers the program from the callbacks its options hold. [`Wasiverse::start`] hands
//! back the run instead, to step by hand: each [`Event`] it returns is answered with an
//! [`Answer`], on any thread.
//!
//! ```toml
//! [dependencies]
//! wasiverse = { version = "0.1", default-features = false, features = ["cranelift", "download"] }
//! ```

mod catalogue;
mod drive;
mod error;
mod front_door;
#[doc(hidden)]
pub mod internal;
mod listing;
mod lower;
mod options;
mod program;
pub mod results;
mod session;
mod store;
pub mod tools;

pub use catalogue::Catalogue;
pub use drive::{Answer, Event, Next, Run};
pub use error::{
    EngineError, EngineErrorKind, Error, Feature, SnapshotOutput, SnapshotUse, StoreError,
};
// The fields of two errors, which the command and the bindings read; not a promise.
#[doc(hidden)]
pub use error::{KnownNames, PrepareStep};
pub use front_door::{
    Cache, Completed, DownloadFrom, SnapshotFrom, Stats, Wasiverse, WasiverseOptions,
};
pub use listing::Package;
pub use options::{
    CancelHandle, DeterminismConfig, Entrypoint, Grant, Mount, MountProvider, MountSource,
    OnOutput, OutputChunk, OutputKeep, OutputStream, RawHost, Root, RunOptions, SessionOptions,
    TurnOptions,
};
pub use program::Program;
pub use session::Session;
pub use tools::{Gate, Tool, ToolCall, ToolOutcome, ToolRecord};
pub use wasiverse_catalog::VerifiedFile;
pub use wasiverse_core::snapshot::{Snapshot, SnapshotOrigin};
pub use wasiverse_wasi_p1::{Errno, FileRecord, FsError, FsReply, FsRequest};
// The parts of a file request and of its reply, which a `MountProvider` reads and writes.
pub use wasiverse_wasi_p1::{
    AccessMode, DirEntry, DirPage, FdFlags, FileStat, FileType, OpenFlags, OpenedHandle, TimeSpec,
    WriteTarget,
};
