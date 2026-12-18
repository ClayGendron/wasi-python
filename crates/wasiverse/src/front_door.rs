#![forbid(unsafe_code)]
//! The library's front door: download a catalogue program, run it by name, read its output, open
//! a session of it, and list the packages it carries.

use crate::error::Error;
use crate::listing::{self, Package};
use crate::program;
use crate::session::{Session, SessionOptions};
use std::collections::BTreeMap;
use std::time::Duration;
use wasiverse_catalog::ArtifactStore;
#[cfg(feature = "download")]
use wasiverse_catalog::VerifiedFile;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::{
    Defaults, Entrypoint, HostGrant, OutputConfig, PoolConfig, RunConfig,
};
use wasiverse_core::grants::GrantJudgeContext;
use wasiverse_core::snapshot::Snapshot;
use wasiverse_core::step::RunOutput;
use wasiverse_manifest::{CatalogManifest, ExecModel};

/// A store of downloaded programs and an engine that runs them.
///
/// ```no_run
/// use wasiverse::{RunOptions, Wasiverse};
///
/// let wv = Wasiverse::new()?;
/// wv.download(&["jq"])?;
/// let done = wv.run("jq", &["-n", "[1,2]|add"], RunOptions::default())?;
/// assert_eq!(done.stdout, b"3\n");
/// # Ok::<(), wasiverse::Error>(())
/// ```
pub struct Wasiverse {
    store: ArtifactStore,
    engine: SandboxEngine,
}

/// What a run may use and how far it may go. The default is the command's: the engine's limits,
/// no folder of the host, no standard input, and the guest starting at `/`.
#[derive(Debug, Clone)]
pub struct RunOptions {
    /// The guest's environment.
    pub env: BTreeMap<String, String>,
    /// The bytes the guest reads on standard input.
    pub stdin: Vec<u8>,
    /// Host folders the guest may see, read-only unless a grant says writable.
    pub grants: Vec<HostGrant>,
    /// The folder the guest starts in: an absolute guest path a grant serves.
    pub cwd: Option<String>,
    /// Memory limit in bytes; `None` for none.
    pub memory_bytes: Option<usize>,
    /// Wall-clock limit; `None` for none.
    pub deadline: Option<Duration>,
    /// Instruction budget; `None` for none.
    pub fuel_limit: Option<u64>,
    /// Bytes kept of each output stream; `None` for no limit.
    pub output_bytes: Option<usize>,
    /// File calls allowed; `None` for no limit.
    pub max_file_calls: Option<u64>,
    /// Files open at once; `None` for no limit.
    pub max_open_files: Option<usize>,
    /// A checkpoint to start from. The program's catalogue entry must have snapshots, and the
    /// engine refuses an image another program made.
    pub snapshot: Option<Snapshot>,
}

impl Default for RunOptions {
    fn default() -> Self {
        let d = Defaults::default();
        Self {
            env: BTreeMap::new(),
            stdin: Vec::new(),
            grants: Vec::new(),
            cwd: None,
            memory_bytes: d.memory_bytes,
            deadline: d.deadline_s.map(Duration::from_secs_f64),
            fuel_limit: d.fuel_limit,
            output_bytes: d.output_bytes,
            max_file_calls: d.max_file_calls,
            max_open_files: d.max_open_files,
            snapshot: None,
        }
    }
}

/// How a run ended and what it wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completed {
    /// The guest's exit status, or `None` when it was stopped.
    pub exit_code: Option<u8>,
    /// Why the guest was stopped (`"out of fuel"`, `"deadline"`, a trap), or `None`.
    pub trapped: Option<String>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// Instructions the guest used, or `None` when an interrupt stopped it mid-count.
    pub fuel_used: Option<u64>,
}

impl From<RunOutput> for Completed {
    fn from(out: RunOutput) -> Self {
        Self {
            exit_code: out.termination.exit_code(),
            trapped: out.termination.trapped_string(),
            stdout: out.stdout,
            stderr: out.stderr,
            fuel_used: out.fuel_used,
        }
    }
}

/// One catalogue program, with the same eleven fields in every library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub aliases: Vec<String>,
    pub tier: u8,
    pub version: String,
    pub licence: String,
    pub description: String,
    pub exec_model: ExecModel,
    pub has_host_door: bool,
    pub supports_sessions: bool,
    pub supports_snapshots: bool,
    /// Whether every file a run of the program reads is in the store.
    pub installed: bool,
}

impl Wasiverse {
    /// The default store (`$WASIVERSE_ARTIFACTS`, else the platform's folder) with the built-in
    /// catalogue, and an engine with the default compiled-module cache (`$WASIVERSE_CACHE`, else
    /// the platform's folder). A download reads `$WASIVERSE_BASE_URL` for a mirror.
    pub fn new() -> Result<Self, Error> {
        let store = crate::store::default_store()?;
        let engine = SandboxEngine::new(PoolConfig::on_demand(), CacheConfig::default())?;
        Ok(Self::from_parts(store, engine))
    }

    /// A front door over a store and an engine made by the caller.
    pub fn from_parts(store: ArtifactStore, engine: SandboxEngine) -> Self {
        Self { store, engine }
    }

    pub fn store(&self) -> &ArtifactStore {
        &self.store
    }

    pub fn engine(&self) -> &SandboxEngine {
        &self.engine
    }

    /// Fetch each named program (a name or an alias), check every file against its pin and keep
    /// it in the store. A program already in place is checked and left alone, with no request.
    /// An empty list is an error.
    #[cfg(feature = "download")]
    pub fn download(&self, names: &[&str]) -> Result<Vec<VerifiedFile>, Error> {
        let manifest = self.store.manifest();
        if names.is_empty() {
            return Err(Error::UnknownProgram {
                name: String::new(),
                known: program::known_programs(manifest),
            });
        }
        let mut canonical: Vec<String> = Vec::new();
        for name in names {
            let entry = program::resolve(manifest, name)?;
            if !canonical.contains(&entry.name) {
                canonical.push(entry.name);
            }
        }
        let cache = crate::store::EngineCache(self.engine.module_cache());
        let profile = self.engine.pool_config().cpu_profile.clone();
        let mut files = Vec::new();
        for name in &canonical {
            files.extend(
                self.store
                    .download_program(name, None, Some(&cache), &profile)?,
            );
        }
        Ok(files)
    }

    /// Run the catalogue program `program` (a name or an alias) with `args` after its name. It
    /// never downloads: a program not in the store fails with [`Error::NotInstalled`].
    pub fn run(&self, program: &str, args: &[&str], opts: RunOptions) -> Result<Completed, Error> {
        let guest_args = args.iter().map(|a| a.to_string()).collect();
        let start = opts.snapshot.clone();
        let (mut cfg, grants) = run_config(opts, guest_args);
        let prepared = program::prepare_run_judged(
            &self.engine,
            &self.store,
            program,
            &grants,
            &GrantJudgeContext::default(),
            &mut cfg,
            start.as_ref(),
        )?;
        let out = program::drive(&self.engine, prepared, cfg, program::command_reply)?;
        Ok(out.into())
    }

    /// Open a session of the catalogue program `program` (a name or an alias): one live instance
    /// kept across turns. Its catalogue entry must say it has sessions; the refusal lists those
    /// that do. With `opts.snapshot`, the session is a fork that starts from that checkpoint.
    pub fn open_session(&self, program: &str, opts: SessionOptions) -> Result<Session, Error> {
        Session::open(self, program, opts)
    }

    /// Check that `image` can start a session or a run here: the program it names is in the store
    /// with the same files that made it. A changed file is refused, as a start from it would be.
    pub fn check_snapshot(&self, image: &Snapshot) -> Result<(), Error> {
        program::check_snapshot(&self.store, image, None)
    }

    /// The packages the program `program` carries, by name, read without starting a guest. Only
    /// Python has a listing; another program and an unknown name are refused.
    pub fn packages(&self, program: &str) -> Result<Vec<Package>, Error> {
        listing::packages(&self.store, program)
    }

    /// Run a WebAssembly module of the caller's own. `args` is the whole argument list the guest
    /// sees, its own name first.
    pub fn run_wasm(
        &self,
        wasm: &[u8],
        args: &[&str],
        opts: RunOptions,
    ) -> Result<Completed, Error> {
        let argv = args.iter().map(|a| a.to_string()).collect();
        let (mut cfg, grants) = run_config(opts, argv);
        let pre = self.engine.prepare_arbitrary_wasm(wasm, false)?;
        let mut judge = GrantJudgeContext::default();
        judge.artifacts_dirs.push(self.store.root().to_path_buf());
        let (mounts, guard) = self.engine.prepare_host_grants(&grants, &judge)?;
        cfg.mounts.extend(mounts);
        let out =
            program::drive_module(&self.engine, pre, Some(guard), cfg, program::command_reply)?;
        Ok(out.into())
    }

    /// Every catalogue program, by tier and then name, and whether the store holds it.
    pub fn catalog(&self) -> Vec<Program> {
        program::catalog(&self.store)
    }

    /// The manual of any name the built-in catalogue answers to, whether or not it is installed.
    pub fn manual(name: &str) -> Option<&'static str> {
        CatalogManifest::embedded().ok()?.manual(name)
    }
}

fn run_config(opts: RunOptions, args: Vec<String>) -> (RunConfig, Vec<HostGrant>) {
    let cfg = RunConfig {
        entrypoint: Entrypoint::Command,
        args,
        env: opts.env,
        stdin: opts.stdin,
        memory_bytes: opts.memory_bytes,
        deadline: opts.deadline,
        fuel_limit: opts.fuel_limit,
        output: OutputConfig {
            limit_bytes: opts.output_bytes,
            ..OutputConfig::default()
        },
        max_file_calls: opts.max_file_calls,
        max_open_files: opts.max_open_files,
        host_door_enabled: false,
        cwd: opts.cwd,
        ..RunConfig::default()
    };
    (cfg, opts.grants)
}
