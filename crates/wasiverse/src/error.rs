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
    /// download that did not match its pin.
    Core(CoreError),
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
        };
        write!(f, "{self} [{variant}]")
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(e) => Some(e),
            _ => None,
        }
    }
}

impl From<CoreError> for Error {
    fn from(e: CoreError) -> Self {
        Self::Core(e)
    }
}
