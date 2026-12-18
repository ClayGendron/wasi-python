#![forbid(unsafe_code)]
//! The crate's one error type.

use std::fmt;
use std::path::PathBuf;
use wasiverse_core::error::CoreError;

/// Why the library could not run or fetch a catalogue program.
///
/// Its `Debug` form is its message followed by the variant's name in brackets, so a `main` that
/// returns this error prints a sentence.
#[non_exhaustive]
pub enum Error {
    /// The program is in the catalogue and not in the store. A library call never downloads:
    /// `wasiverse download <program>`, or [`crate::Wasiverse::download`], fetches it.
    NotInstalled { program: String },
    /// No program or alias of the catalogue has this name, or no name was given (`name` is
    /// empty); `known` lists every program.
    UnknownProgram { name: String, known: Vec<String> },
    /// A step of preparing a program that is in the store failed.
    Prepare {
        program: String,
        step: PrepareStep,
        reason: String,
    },
    /// The engine refused or failed: a grant it judged unsafe, a module it could not start, a
    /// download that did not match its pin, a starting image another program made.
    Core(CoreError),
    /// The program's catalogue entry says it has no sessions; `with_sessions` lists those that do.
    NoSessions {
        program: String,
        with_sessions: Vec<String>,
    },
    /// The program's catalogue entry says it has no snapshots, so `use_` cannot be done with it;
    /// `with_snapshots` lists the programs that have them.
    NoSnapshots {
        program: String,
        with_snapshots: Vec<String>,
        use_: SnapshotUse,
    },
    /// No program or alias of the catalogue has this name; `known` lists every name and alias.
    UnknownName { name: String, known: Vec<String> },
    /// The program keeps no package listing; only Python does.
    NoListing { program: String },
    /// The session has ended, for the reason given (`closed`, `idle`, `lifetime`, `quit`, ...).
    SessionEnded { reason: String },
    /// The store could not find, fetch or check a program's files.
    Store(wasiverse_catalog::CatalogError),
}

/// What a starting image was wanted for, in [`Error::NoSnapshots`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SnapshotUse {
    /// A session that starts from an image.
    StartSession,
    /// A run that starts from an image.
    StartRun,
    /// A checkpoint of a live session.
    Checkpoint,
}

/// Which step of [`crate::program::prepare`] failed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PrepareStep {
    /// The program's files are in the store, and one does not match its pin.
    Verify,
    /// The catalogue names no guest binary for the program.
    Guest,
    /// The guest binary at this path could not be loaded or compiled.
    Load(PathBuf),
    /// The loaded module could not be prepared for a run.
    Module,
    /// The program's own library could not be mounted.
    Library,
    /// A grant, a mount or the working directory names the path the program's own library is
    /// mounted at.
    Reserved,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInstalled { program } => write!(
                f,
                "{program} is not downloaded; run 'wasiverse download {program}' first"
            ),
            Self::UnknownProgram { name, known } if name.is_empty() => {
                write!(
                    f,
                    "name a program; the catalogue holds {}",
                    known.join(", ")
                )
            }
            Self::UnknownProgram { name, known } => write!(
                f,
                "unknown program '{name}'; the catalogue holds {}",
                known.join(", ")
            ),
            Self::Prepare {
                program,
                step,
                reason,
            } => match step {
                PrepareStep::Verify => write!(
                    f,
                    "{program} is in the store but does not match its pins ({reason}); \
                     run 'wasiverse download {program}' to fetch it again"
                ),
                PrepareStep::Guest => write!(f, "program '{program}' has no guest binary"),
                PrepareStep::Load(path) => {
                    write!(f, "loading '{}' failed: {reason}", path.display())
                }
                PrepareStep::Module => write!(f, "preparing module failed: {reason}"),
                PrepareStep::Library | PrepareStep::Reserved => {
                    write!(f, "mounting the library of '{program}' failed: {reason}")
                }
            },
            Self::Core(e) => e.fmt(f),
            Self::NoSessions {
                program,
                with_sessions,
            } => write!(
                f,
                "'{program}' has no sessions; programs with sessions: {}",
                with_sessions.join(", ")
            ),
            Self::NoSnapshots {
                program,
                with_snapshots,
                use_,
            } => {
                let what = match use_ {
                    SnapshotUse::StartSession => "so a session of it cannot start from one",
                    SnapshotUse::StartRun => "so a run of it cannot start from one",
                    SnapshotUse::Checkpoint => "so its session cannot be checkpointed",
                };
                write!(
                    f,
                    "'{program}' has no snapshots, {what}; programs with snapshots: {}",
                    with_snapshots.join(", ")
                )
            }
            Self::UnknownName { name, known } => {
                write!(
                    f,
                    "unknown name '{name}'; known names: {}",
                    known.join(", ")
                )
            }
            Self::NoListing { program } => {
                write!(
                    f,
                    "'{program}' has no package listing; only 'python' has one today"
                )
            }
            Self::SessionEnded { reason } => write!(f, "the session has ended: {reason}"),
            Self::Store(e) => e.fmt(f),
        }
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let variant = match self {
            Self::NotInstalled { .. } => "NotInstalled",
            Self::UnknownProgram { .. } => "UnknownProgram",
            Self::Prepare { .. } => "Prepare",
            Self::Core(_) => "Core",
            Self::NoSessions { .. } => "NoSessions",
            Self::NoSnapshots { .. } => "NoSnapshots",
            Self::UnknownName { .. } => "UnknownName",
            Self::NoListing { .. } => "NoListing",
            Self::SessionEnded { .. } => "SessionEnded",
            Self::Store(_) => "Store",
        };
        write!(f, "{self} [{variant}]")
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(e) => Some(e),
            Self::Store(e) => Some(e),
            _ => None,
        }
    }
}

impl From<CoreError> for Error {
    fn from(e: CoreError) -> Self {
        match e {
            CoreError::SessionEnded { reason } => Self::SessionEnded { reason },
            other => Self::Core(other),
        }
    }
}

impl From<wasiverse_catalog::CatalogError> for Error {
    fn from(e: wasiverse_catalog::CatalogError) -> Self {
        Self::Store(e)
    }
}
