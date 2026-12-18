#![forbid(unsafe_code)]
//! The library's front door: download a catalogue program, run it by name or run a module of the
//! caller's own, open a session of a program, make a snapshot, and list the packages a program
//! carries.

use crate::drive::{Callbacks, HostSetup, Run};
use crate::error::Error;
use crate::listing::{self, Package};
use crate::lower::{self, PythonOptions};
use crate::options::{OutputStream, RunOptions, SessionOptions};
use crate::program;
use crate::results::ResultHost;
use crate::session::Session;
use crate::tools::ToolHost;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use wasiverse_catalog::ArtifactStore;
#[cfg(feature = "download")]
use wasiverse_catalog::VerifiedFile;
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::{Entrypoint, OutputConfig, PoolConfig, RunConfig};
use wasiverse_core::grants::GrantJudgeContext;
use wasiverse_core::snapshot::Snapshot;
#[cfg(feature = "download")]
use wasiverse_manifest::CatalogManifest;
use wasiverse_wasi_p1::FileRecord;

pub use wasiverse_manifest::CatalogManifest as Catalogue;

/// The instances a pooled front door keeps ready.
const POOLED_INSTANCES: u32 = 16;
/// The largest memory of a pooled instance: 1 GiB.
const POOLED_MEMORY_BYTES: usize = 1 << 30;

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
    /// The engine of the runs that canonicalize NaNs, made at the first one.
    nan_engine: OnceLock<SandboxEngine>,
    /// What the engines are made from.
    pool: PoolConfig,
    cache: CacheConfig,
    /// The caller's folders no writable grant may reach.
    protected: Vec<PathBuf>,
    /// Whether a catalogue other than the built-in one may put compiled modules in the engine's
    /// cache, which the caller has said is a folder of its own.
    #[cfg(feature = "download")]
    unattested_cache: bool,
}

/// How a run or a turn ended and what it wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Completed {
    /// The program's exit status, or `None` when it was stopped.
    pub exit_code: Option<u8>,
    /// Why the program was stopped (`"out of fuel"`, `"deadline"`, `"cancelled"`, a trap), or
    /// `None`.
    pub trapped: Option<String>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// Instructions the program used, or `None` when an interrupt stopped it mid-count.
    pub fuel_used: Option<u64>,
    /// The streams that reached their byte limit.
    pub truncated: Vec<OutputStream>,
    /// The hash of the snapshot the run or the session started from, or `None`.
    pub image_sha256: Option<String>,
    /// The file calls the run made under its mounts, the faults, and the writes refused.
    pub files: FileRecord,
    /// Every tool frame the program sent, when the run served tools.
    pub tools: Option<crate::tools::ToolRecord>,
    /// The value of Python's last expression, when results are on and it sent one.
    pub value: Option<crate::results::Display>,
    /// Each other display Python sent, in order, when results are on.
    pub displays: Vec<crate::results::Display>,
    /// Whether a display was refused for want of room, left unkept, or cut by the program.
    pub displays_truncated: bool,
    /// The most memory the program held, for the crate's own command.
    #[doc(hidden)]
    pub peak_memory_bytes: usize,
}

/// One catalogue program, with the same fields in every library.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Program {
    pub name: String,
    pub aliases: Vec<String>,
    pub version: String,
    pub licence: String,
    pub description: String,
    /// Whether every file a run of the program reads is in the store.
    pub installed: bool,
    /// Whether the program keeps a live instance across turns.
    pub sessions: bool,
    /// Whether a session of the program can be saved and started from.
    pub snapshots: bool,
    /// Whether the program can call the host's tools.
    pub tools: bool,
    /// Whether the program lists the packages it carries.
    pub packages: bool,
}

/// Where a front door keeps programs and compiled modules, and how it makes instances.
#[derive(Debug, Clone, Default)]
pub struct WasiverseOptions {
    /// The store's folder; `None` is `$WASIVERSE_ARTIFACTS`, else the platform's folder.
    pub store: Option<PathBuf>,
    /// A catalogue in place of the built-in one.
    pub catalogue: Option<Catalogue>,
    /// Where compiled modules are kept.
    pub cache: Cache,
    /// Keep instances ready in a pool, each of at most 1 GiB, rather than make each on demand.
    pub pooling: bool,
    /// Host folders no writable grant may reach, beside the store, the default store, and the
    /// compile caches, which are always kept: a binding's own folder, for one.
    pub protected: Vec<PathBuf>,
}

/// Where a front door keeps the modules it compiles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Cache {
    /// `$WASIVERSE_CACHE`, else the platform's cache folder.
    #[default]
    Default,
    /// A folder of the caller's own.
    Folder(PathBuf),
    /// Nowhere: every module is compiled at its first use in the process.
    Off,
}

/// What [`Wasiverse::make_snapshot`] makes a snapshot from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotFrom {
    /// Code the program runs once.
    Code(String),
    /// Python's packages, by distribution name, imported once.
    Packages(Vec<String>),
    /// Every package Python's listing names, imported once.
    AllPackages,
}

impl From<&str> for SnapshotFrom {
    fn from(code: &str) -> Self {
        Self::Code(code.to_string())
    }
}

impl From<String> for SnapshotFrom {
    fn from(code: String) -> Self {
        Self::Code(code)
    }
}

/// The process's counters: modules compiled, loaded from the cache and written to it, snapshots
/// made and started from, and sessions open now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stats {
    pub compiled: u64,
    pub loaded: u64,
    pub written: u64,
    pub snapshots_made: u64,
    pub snapshots_restored: u64,
    pub sessions_open: u64,
    /// Threads running a tool call now, Python's and the front door's alike.
    pub tool_threads_running: u64,
}

impl Wasiverse {
    /// The default store (`$WASIVERSE_ARTIFACTS`, else the platform's folder) with the built-in
    /// catalogue, and an engine with the default compiled-module cache (`$WASIVERSE_CACHE`, else
    /// the platform's folder). A download reads `$WASIVERSE_BASE_URL` for a mirror.
    pub fn new() -> Result<Self, Error> {
        Self::with_options(WasiverseOptions::default())
    }

    /// A front door over the store, the catalogue and the cache `opts` name.
    pub fn with_options(opts: WasiverseOptions) -> Result<Self, Error> {
        let store = match &opts.store {
            Some(dir) => ArtifactStore::embedded_at(dir.clone())?,
            None => crate::store::default_store()?,
        };
        let store = match opts.catalogue {
            Some(catalogue) => ArtifactStore::new(store.root().to_path_buf(), catalogue),
            None => store,
        };
        let protected = opts.protected;
        let mut pool = if opts.pooling {
            PoolConfig::default()
        } else {
            PoolConfig::on_demand()
        };
        pool.total_core_instances = POOLED_INSTANCES;
        pool.max_memory_size = POOLED_MEMORY_BYTES;
        let default_cache = CacheConfig::default();
        let cache = match opts.cache {
            Cache::Default => default_cache,
            Cache::Folder(dir) => CacheConfig {
                dir: Some(dir),
                ..default_cache
            },
            Cache::Off => CacheConfig {
                dir: None,
                allow_system_cache: false,
                ..default_cache
            },
        };
        let mut door = Self::from_parts(store, pool, cache)?;
        door.protected = protected;
        Ok(door)
    }

    /// A front door over a store, from the engine settings the command and the bindings choose.
    pub(crate) fn from_parts(
        store: ArtifactStore,
        pool: PoolConfig,
        cache: CacheConfig,
    ) -> Result<Self, Error> {
        let engine = SandboxEngine::new(pool.clone(), cache.clone())?;
        Ok(Self {
            store,
            engine,
            nan_engine: OnceLock::new(),
            pool,
            cache,
            protected: Vec::new(),
            #[cfg(feature = "download")]
            unattested_cache: false,
        })
    }

    /// The engine a run with `determinism` uses: the one that canonicalizes NaNs when it asks.
    pub(crate) fn engine_for(
        &self,
        determinism: &crate::DeterminismConfig,
    ) -> Result<&SandboxEngine, Error> {
        if !determinism.canonicalize_nans || self.pool.canonicalize_nans {
            return Ok(&self.engine);
        }
        if let Some(engine) = self.nan_engine.get() {
            return Ok(engine);
        }
        let pool = PoolConfig {
            canonicalize_nans: true,
            ..self.pool.clone()
        };
        let made = SandboxEngine::new(pool, self.cache.clone())?;
        Ok(self.nan_engine.get_or_init(|| made))
    }

    /// The judge of a run's grants: `base`, with the store, the default store, and the caller's
    /// protected folders kept from writable grants.
    pub(crate) fn judge(&self, mut base: GrantJudgeContext) -> GrantJudgeContext {
        let store = self.store.root().to_path_buf();
        let default = wasiverse_core::platform::default_artifacts_dir();
        for dir in std::iter::once(store).chain(default) {
            if !base.artifacts_dirs.contains(&dir) {
                let label = format!("the program store ({})", dir.display());
                base.extra_protected_dirs.push((label, dir));
            }
        }
        for dir in &self.protected {
            let label = format!("a folder the caller protects ({})", dir.display());
            base.extra_protected_dirs.push((label, dir.clone()));
        }
        base
    }

    /// The folder of the store.
    pub fn store_dir(&self) -> &std::path::Path {
        self.store.root()
    }

    /// Let a catalogue other than the built-in one put the compiled modules it pins into the
    /// engine's cache, for tests. The cache must be a folder of the caller's own, apart from
    /// every default cache; without this, a download with such a catalogue compiles nothing
    /// ahead.
    #[cfg(feature = "download")]
    pub fn allow_unattested_test_manifest(&mut self) -> Result<(), Error> {
        let Some(dir) = self.engine.module_cache().cache_dir() else {
            return Err(crate::options::invalid(
                "allow_unattested_test_manifest needs an engine with a cache folder of its own",
            ));
        };
        wasiverse_core::grants::check_unattested_cache_dir(dir)?;
        self.unattested_cache = true;
        Ok(())
    }

    /// Whether a download may install compiled modules: only into a cache folder, and then the
    /// built-in catalogue's always, another catalogue's only when the caller allowed it for a
    /// cache of its own.
    #[cfg(feature = "download")]
    pub(crate) fn installs_precompiled(&self) -> bool {
        if self.engine.module_cache().cache_dir().is_none() {
            return false;
        }
        let attested = CatalogManifest::embedded().is_ok_and(|m| &m == self.store.manifest());
        attested || self.unattested_cache
    }

    pub(crate) fn store(&self) -> &ArtifactStore {
        &self.store
    }

    pub(crate) fn engine(&self) -> &SandboxEngine {
        &self.engine
    }

    /// Fetch each named program (a name or an alias), check every file against its pin and keep
    /// it in the store. A program already in place is checked and left alone, with no request.
    /// An empty list is an error.
    #[cfg(feature = "download")]
    pub fn download(&self, names: &[&str]) -> Result<Vec<VerifiedFile>, Error> {
        self.download_with(
            names,
            wasiverse_catalog::download::DownloadSource::Url(None),
        )
    }

    /// Install each named program from `folder`, which holds the release's files by their asset
    /// names, as [`Wasiverse::download`] installs it from the release: every file is checked
    /// against its pin, and no socket is opened.
    #[cfg(feature = "download")]
    pub fn download_from(
        &self,
        names: &[&str],
        folder: &std::path::Path,
    ) -> Result<Vec<VerifiedFile>, Error> {
        self.download_with(
            names,
            wasiverse_catalog::download::DownloadSource::Folder(folder),
        )
    }

    #[cfg(feature = "download")]
    fn download_with(
        &self,
        names: &[&str],
        source: wasiverse_catalog::download::DownloadSource<'_>,
    ) -> Result<Vec<VerifiedFile>, Error> {
        let manifest = self.store.manifest();
        if names.is_empty() {
            return Err(Error::UnknownProgram {
                name: String::new(),
                known: program::known_programs(manifest),
                listed: crate::error::KnownNames::Programs,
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
        let cache = self.installs_precompiled().then_some(&cache);
        let profile = self.engine.pool_config().cpu_profile.clone();
        let mut files = Vec::new();
        for name in &canonical {
            files.extend(self.store.download_program_from(
                name,
                source,
                cache.map(|c| c as _),
                &profile,
                &mut |_, _| {},
            )?);
        }
        Ok(files)
    }

    /// Run the catalogue program `program` (a name or an alias) with `args` after its name, and
    /// wait for it to end, answering each event from the callbacks in `opts`. It never downloads:
    /// a program not in the store fails with [`Error::NotInstalled`].
    pub fn run(&self, program: &str, args: &[&str], opts: RunOptions) -> Result<Completed, Error> {
        self.start(program, args, opts)?.finish()
    }

    /// Start the catalogue program `program` as [`Wasiverse::run`] does, and hand back the run to
    /// step by hand.
    pub fn start(&self, program: &str, args: &[&str], opts: RunOptions) -> Result<Run, Error> {
        if opts.entrypoint != crate::options::Entrypoint::Command {
            return Err(crate::options::invalid(
                "entrypoint is for a module of the caller's own; a catalogue program starts where \
                 its catalogue says",
            ));
        }
        if opts.allow_host_door {
            return Err(crate::options::invalid(
                "allow_host_door is for a module of the caller's own; a catalogue program's entry \
                 says whether it has the door",
            ));
        }
        let entry = program::resolve(self.store.manifest(), program)?;
        let argv: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let python = PythonOptions {
            import_path: &opts.import_path,
            local_imports: opts.local_imports,
            results: opts.results,
        };
        python.check(&self.store, &entry, &opts.grants, &opts.mounts, &argv)?;
        let mut guest_args = python.run_args();
        guest_args.extend(argv);
        let judge = self.judge(python.judge(&opts.grants));
        let engine = self.engine_for(&opts.determinism)?;
        let mut started = Started::new(opts, guest_args)?;
        let prepared = program::prepare_run_judged(
            engine,
            &self.store,
            program,
            &started.grants,
            &judge,
            &mut started.cfg,
            started.snapshot.as_ref(),
            started.writable_home,
        )?;
        started.into_run(engine, prepared.pre, Some(prepared.grant_guard))
    }

    /// Run a WebAssembly module of the caller's own and wait for it to end. `args` is the whole
    /// argument list the module sees, its own name first.
    pub fn run_wasm(
        &self,
        wasm: &[u8],
        args: &[&str],
        opts: RunOptions,
    ) -> Result<Completed, Error> {
        self.start_wasm(wasm, args, opts)?.finish()
    }

    /// Start a module of the caller's own as [`Wasiverse::run_wasm`] does, and hand back the run
    /// to step by hand.
    pub fn start_wasm(&self, wasm: &[u8], args: &[&str], opts: RunOptions) -> Result<Run, Error> {
        if !opts.import_path.is_empty() || opts.local_imports {
            return Err(crate::options::invalid(
                "import_path= and local_imports= are for the Python program alone",
            ));
        }
        if opts.results.is_on() {
            return Err(crate::options::invalid(
                "results= is for the Python program alone, not a module of the caller's own",
            ));
        }
        if opts.snapshot.is_some() {
            return Err(crate::options::invalid(
                "a snapshot starts a catalogue program, not a module of the caller's own",
            ));
        }
        let entrypoint = match &opts.entrypoint {
            crate::options::Entrypoint::Command => Entrypoint::Command,
            crate::options::Entrypoint::Reactor => Entrypoint::ReactorRun,
            crate::options::Entrypoint::Export(name) if name.is_empty() => {
                return Err(crate::options::invalid("entrypoint must not be empty"));
            }
            crate::options::Entrypoint::Export(name) => Entrypoint::NamedExport(name.clone()),
        };
        let argv = args.iter().map(|a| a.to_string()).collect();
        let engine = self.engine_for(&opts.determinism)?;
        let links_door = opts.allow_host_door;
        let mut started = Started::new(opts, argv)?;
        started.cfg.entrypoint = entrypoint;
        let links_door = links_door || started.cfg.host_door_enabled;
        let pre = engine.prepare_arbitrary_wasm(wasm, links_door)?;
        let judge = self.judge(GrantJudgeContext::default());
        let (mounts, guard) = engine.prepare_host_grants(&started.grants, &judge)?;
        started.cfg.mounts.extend(mounts);
        started.into_run(engine, pre, Some(guard))
    }

    /// Open a session of the catalogue program `program` (a name or an alias): one live instance
    /// kept across turns. Its catalogue entry must say it has sessions; the refusal lists those
    /// that do. With `opts.snapshot`, the session starts from that snapshot.
    pub fn open_session(&self, program: &str, opts: SessionOptions) -> Result<Session, Error> {
        Session::open(self, program, opts)
    }

    /// Run code in a new session of `program` and keep its memory as a snapshot, for a session
    /// or a run to start from. `from` is the code, or the packages to import: a `&str` is code.
    /// Its deadline is ten minutes unless `opts` names another, since importing many packages
    /// takes longer than a turn.
    /// Code that fails is refused with [`Error::SnapshotFailed`]. Packages are Python's alone,
    /// named by distribution; a name its listing lacks that is a Python identifier is imported
    /// as itself.
    pub fn make_snapshot(
        &self,
        program: &str,
        from: impl Into<SnapshotFrom>,
        opts: SessionOptions,
    ) -> Result<Snapshot, Error> {
        let opts = with_snapshot_deadline(opts);
        let code = match from.into() {
            SnapshotFrom::Code(code) => code,
            SnapshotFrom::Packages(names) => {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                self.package_code(program, Some(&names))?
            }
            SnapshotFrom::AllPackages => self.package_code(program, None)?,
        };
        crate::session::make_snapshot(self, program, &code, opts)
    }

    fn package_code(&self, program: &str, packages: Option<&[&str]>) -> Result<String, Error> {
        listing::check_listed(self.store.manifest(), program)?;
        listing::check_packages(packages)?;
        listing::package_imports(&self.packages(program)?, packages)
    }

    /// Check that `image` can start a session or a run here: the program it names is in the store
    /// with the same files that made it. A changed file is refused, as a start from it would be.
    pub fn check_snapshot(&self, image: &Snapshot) -> Result<(), Error> {
        program::check_snapshot(&self.store, image, None)
    }

    /// The packages the program `program` carries, by name, read without starting it. Only
    /// Python has a listing; another program and an unknown name are refused.
    pub fn packages(&self, program: &str) -> Result<Vec<Package>, Error> {
        listing::packages(&self.store, program)
    }

    /// Every catalogue program, by name, and whether the store holds it.
    pub fn catalog(&self) -> Vec<Program> {
        program::catalog(&self.store)
    }

    /// The manual of any name the catalogue answers to, whether or not it is installed.
    pub fn manual(&self, name: &str) -> Option<&'static str> {
        self.store.manifest().manual(name)
    }

    /// The process's counters, shared by every `Wasiverse` in it.
    pub fn stats(&self) -> Stats {
        let s = wasiverse_core::process::stats();
        Stats {
            compiled: s.compiled,
            loaded: s.loaded,
            written: s.written,
            snapshots_made: s.snapshots_made,
            snapshots_restored: s.snapshots_restored,
            sessions_open: s.sessions_open,
            tool_threads_running: s.tool_threads_running,
        }
    }
}

/// How long making a snapshot may take when the caller leaves the deadline at its default.
const SNAPSHOT_DEADLINE: Duration = Duration::from_secs(600);

/// `opts` with the snapshot's own deadline in place of the session's default one.
fn with_snapshot_deadline(mut opts: SessionOptions) -> SessionOptions {
    if opts.deadline == SessionOptions::default().deadline {
        opts.deadline = Some(SNAPSHOT_DEADLINE);
    }
    opts
}

/// A run's options, lowered for the engine, until the module is prepared.
struct Started {
    cfg: RunConfig,
    grants: Vec<wasiverse_core::config::HostGrant>,
    snapshot: Option<Snapshot>,
    writable_home: bool,
    setup: HostSetup,
    callbacks: Callbacks,
    scratch: Option<lower::Scratch>,
}

impl Started {
    fn new(opts: RunOptions, args: Vec<String>) -> Result<Self, Error> {
        crate::options::check_tools(&opts.tools, opts.gate.as_ref(), opts.host.as_ref())?;
        crate::results::check(opts.results, opts.host.is_some())?;
        let results = opts
            .results
            .is_on()
            .then(|| ResultHost::new(opts.output_bytes, !opts.tools.is_empty()));
        let tools = (!opts.tools.is_empty()).then(|| {
            ToolHost::new(
                opts.tools.clone(),
                opts.gate.is_some(),
                opts.max_tool_calls,
                opts.max_tool_request_bytes,
            )
        });
        let (mounts, providers) = lower::mounts(&opts.mounts, opts.staged_bytes_limit())?;
        let writable_home = lower::root_serves_tmp(opts.root.as_ref(), &opts.grants, &opts.mounts);
        let (root_grant, scratch) = lower::root(opts.root.as_ref())?;
        let mut grants: Vec<_> = root_grant.into_iter().collect();
        grants.extend(lower::grants(&opts.grants));
        let cfg = RunConfig {
            entrypoint: Entrypoint::Command,
            args,
            env: opts.env,
            stdin: opts.stdin,
            mounts,
            memory_bytes: opts.memory_bytes,
            deadline: opts.deadline,
            fuel_limit: opts.fuel_limit,
            output: OutputConfig {
                limit_bytes: opts.output_bytes,
                keep: opts.output_keep,
                stream_to_host: opts.on_output.is_some(),
            },
            max_file_calls: opts.max_file_calls,
            max_open_files: opts.max_open_files,
            host_door_enabled: opts.host.is_some() || tools.is_some() || results.is_some(),
            max_host_request_bytes: match (&results, &tools) {
                (Some(r), t) => r
                    .pre_copy_cap(t.as_ref().map(ToolHost::pre_copy_cap))
                    .or(opts.max_host_request_bytes),
                (None, Some(t)) => Some(t.pre_copy_cap()),
                (None, None) => opts.max_host_request_bytes,
            },
            yield_oversize_door: tools.is_some() || results.is_some(),
            determinism: opts.determinism.lower(),
            cwd: opts.cwd,
            ..RunConfig::default()
        };
        let image_sha256 = opts
            .snapshot
            .as_ref()
            .map(|s| s.origin().image_sha256.clone());
        let setup = HostSetup {
            deadline_at: None,
            providers: providers.clone(),
            stream_cap: opts.on_output.is_some().then_some(opts.output_bytes),
            image_sha256,
            cancel: opts.cancel,
            tools,
            results,
            ..HostSetup::default()
        };
        let callbacks = Callbacks {
            host: opts.host,
            on_output: opts.on_output,
            providers,
            gate: opts.gate,
            ..Callbacks::default()
        };
        Ok(Self {
            cfg,
            grants,
            snapshot: opts.snapshot,
            writable_home,
            setup,
            callbacks,
            scratch,
        })
    }

    fn into_run(
        mut self,
        engine: &SandboxEngine,
        pre: wasiverse_core::wasmtime::InstancePre<wasiverse_core::step::StoreState>,
        guard: Option<wasiverse_core::grants::ActiveGrantGuard>,
    ) -> Result<Run, Error> {
        self.setup.deadline_at = self
            .cfg
            .deadline
            .and_then(|d| Instant::now().checked_add(d));
        let machine = engine.start_step_machine(pre, self.cfg)?;
        Ok(Run::new(
            machine,
            guard,
            self.setup,
            self.callbacks,
            self.scratch,
        ))
    }
}

#[cfg(all(test, feature = "download"))]
mod tests {
    use super::*;

    fn front_door(manifest: CatalogManifest, cache_dir: Option<&std::path::Path>) -> Wasiverse {
        let store = tempfile::TempDir::new().unwrap();
        Wasiverse::with_options(WasiverseOptions {
            store: Some(store.path().to_path_buf()),
            catalogue: Some(manifest),
            cache: cache_dir.map_or(Cache::Off, |d| Cache::Folder(d.to_path_buf())),
            ..WasiverseOptions::default()
        })
        .unwrap()
    }

    #[test]
    fn only_the_built_in_catalogue_installs_compiled_modules_into_a_folder_unless_the_caller_allows_it()
     {
        let embedded = CatalogManifest::embedded().unwrap();
        let cache = tempfile::TempDir::new().unwrap();
        assert!(front_door(embedded.clone(), Some(cache.path())).installs_precompiled());
        // With the cache off there is no folder to install into, whatever the catalogue.
        assert!(!front_door(embedded.clone(), None).installs_precompiled());
        let mut other = embedded;
        other.release_tag = "v0.0.0-test".to_string();
        let mut wv = front_door(other.clone(), Some(cache.path()));
        assert!(!wv.installs_precompiled());
        wv.allow_unattested_test_manifest().unwrap();
        assert!(wv.installs_precompiled());
        let mut no_cache = front_door(other, None);
        assert!(no_cache.allow_unattested_test_manifest().is_err());
        assert!(!no_cache.installs_precompiled());
    }
}

#[cfg(test)]
mod snapshot_deadline {
    use super::*;

    #[test]
    fn a_snapshot_waits_ten_minutes_unless_the_caller_names_a_deadline() {
        let made = with_snapshot_deadline(SessionOptions::default());
        assert_eq!(made.deadline, Some(Duration::from_secs(600)));
        let named = SessionOptions {
            deadline: Some(Duration::from_secs(5)),
            ..SessionOptions::default()
        };
        assert_eq!(
            with_snapshot_deadline(named).deadline,
            Some(Duration::from_secs(5))
        );
        let none = SessionOptions {
            deadline: None,
            ..SessionOptions::default()
        };
        assert_eq!(with_snapshot_deadline(none).deadline, None);
    }
}
