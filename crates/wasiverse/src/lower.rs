#![forbid(unsafe_code)]
//! How the caller's options become the engine's: grants, mounts and the caller's providers, the
//! private root folder, and Python's import path and local imports.

use crate::drive::{Callbacks, HostSetup};
use crate::error::Error;
use crate::options::RunOptions;
use crate::options::{Grant, Mount, MountProvider, MountSource, Root, invalid};
use crate::results::ResultHost;
use crate::tools::ToolHost;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use wasiverse_catalog::{ArtifactStore, CatalogError};
use wasiverse_core::config::HostGrant;
use wasiverse_core::config::{Entrypoint, OutputConfig, RunConfig};
use wasiverse_core::grants::GrantJudgeContext;
use wasiverse_core::snapshot::Snapshot;
use wasiverse_manifest::ProgramEntry;
use wasiverse_wasi_p1::{MemFs, MountBackend, MountSpec, StagedByteBudget, ZipFs};

/// The guest's argument that turns on Python's local imports.
const LOCAL_IMPORTS_FLAG: &str = "-Xhost-local-imports";

/// The path Python's interpreter expects to live at, as its first argument.
pub(crate) const PYTHON_ARGV0: &str = "/usr/local/bin/python.wasm";

/// The caller's mounts the engine hands back as file operations, by the engine's mount number:
/// where each is mounted, and the provider that serves it.
#[derive(Default, Clone)]
pub(crate) struct ProviderTable {
    pub(crate) by_id: BTreeMap<u32, (String, Arc<dyn MountProvider>)>,
}

impl ProviderTable {
    pub(crate) fn path_of(&self, id: u32) -> Option<&str> {
        self.by_id.get(&id).map(|(path, _)| path.as_str())
    }

    pub(crate) fn provider_at(&self, path: &str) -> Option<&Arc<dyn MountProvider>> {
        self.by_id
            .values()
            .find(|(p, _)| p == path)
            .map(|(_, provider)| provider)
    }
}

pub(crate) fn grants(grants: &[Grant]) -> Vec<HostGrant> {
    grants
        .iter()
        .map(|g| HostGrant {
            host_path: g.host_path.clone(),
            guest_path: g.sandbox_path.clone(),
            writable: g.writable,
        })
        .collect()
}

/// The engine's mounts for the caller's, and the table of those the caller serves.
pub(crate) fn mounts(
    mounts: &[Mount],
    staged_bytes: usize,
) -> Result<(Vec<MountSpec>, ProviderTable), Error> {
    let budget = StagedByteBudget::new(staged_bytes);
    let mut specs = Vec::with_capacity(mounts.len());
    let mut table = ProviderTable::default();
    for (i, m) in mounts.iter().enumerate() {
        if !m.sandbox_path.starts_with('/') {
            return Err(invalid(format!(
                "mounts[{i}]: sandbox_path must be absolute, got '{}'",
                m.sandbox_path
            )));
        }
        if let Some(j) = mounts[..i]
            .iter()
            .position(|o| o.sandbox_path == m.sandbox_path)
        {
            return Err(invalid(format!(
                "mounts[{i}]: '{}' is already mounted by mounts[{j}]",
                m.sandbox_path
            )));
        }
        let backend = match &m.source {
            MountSource::Memory(files) => {
                let mem = MemFs::with_budget(m.writable, budget.clone());
                for (path, bytes) in files {
                    match path.strip_suffix('/') {
                        Some(dir) => mem.add_dir(dir.trim_start_matches('/')),
                        None => mem.add_file_bytes(path.trim_start_matches('/'), bytes.clone()),
                    }
                }
                MountBackend::Inline(mem.into_arc())
            }
            MountSource::Zip(path) => {
                if m.writable {
                    return Err(invalid(format!("mounts[{i}]: a zip mount is read-only")));
                }
                let bytes = std::fs::read(path)
                    .map_err(|e| invalid(format!("mounts[{i}]: {}: {e}", path.display())))?;
                let zip = ZipFs::from_bytes_with_budget(bytes, budget.clone())
                    .map_err(|e| invalid(format!("mounts[{i}]: {}: {e}", path.display())))?;
                MountBackend::Inline(zip.into_arc())
            }
            MountSource::Provider(provider) => {
                let mount_id = u32::try_from(i + 1).unwrap_or(u32::MAX);
                table
                    .by_id
                    .insert(mount_id, (m.sandbox_path.clone(), Arc::clone(provider)));
                MountBackend::Host { mount_id }
            }
        };
        specs.push(MountSpec::new(m.sandbox_path.clone(), m.writable, backend));
    }
    Ok((specs, table))
}

/// A private folder made for one run or session as its `/`, removed when it is dropped.
pub(crate) struct Scratch {
    path: PathBuf,
}

impl Scratch {
    /// The folder on the host.
    pub(crate) fn path(&self) -> &std::path::Path {
        &self.path
    }

    fn new() -> Result<Self, Error> {
        let mut attempt = 0u32;
        let path = loop {
            let path = std::env::temp_dir().join(scratch_name(attempt));
            match wasiverse_core::platform::create_private_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempt < 8 => {
                    attempt += 1;
                }
                Err(e) => return Err(invalid(format!("root: {}: {e}", path.display()))),
            }
        };
        let scratch = Self { path };
        let inner = |e: std::io::Error| invalid(format!("root: {e}"));
        std::fs::create_dir_all(scratch.path.join("usr").join("local").join("lib"))
            .map_err(inner)?;
        std::fs::create_dir_all(scratch.path.join("tmp")).map_err(inner)?;
        Ok(scratch)
    }
}

/// A folder name no other run is using: the process, 64 random bits from a freshly keyed hasher,
/// and the attempt.
fn scratch_name(attempt: u32) -> String {
    use std::hash::BuildHasher;
    let random = std::collections::hash_map::RandomState::new().hash_one(attempt);
    format!(
        "wasiverse-root-{}-{random:016x}-{attempt}",
        std::process::id()
    )
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// The grant a root gives, and the private folder it made, which lives as long as the run.
pub(crate) fn root(root: Option<&Root>) -> Result<(Option<HostGrant>, Option<Scratch>), Error> {
    let at_root = |host_path: PathBuf| HostGrant {
        host_path,
        guest_path: "/".to_string(),
        writable: true,
    };
    match root {
        None => Ok((None, None)),
        Some(Root::Folder(path)) => Ok((Some(at_root(path.clone())), None)),
        Some(Root::Private) => {
            let scratch = Scratch::new()?;
            Ok((Some(at_root(scratch.path.clone())), Some(scratch)))
        }
    }
}

/// Python's own options, checked: `import_path` entries each served by a read-only grant with
/// nothing writable under them, and `local_imports` only where the Python set can take it.
pub(crate) struct PythonOptions<'a> {
    pub import_path: &'a [String],
    pub local_imports: bool,
    pub results: crate::results::Results,
}

impl PythonOptions<'_> {
    pub(crate) fn is_empty(&self) -> bool {
        self.import_path.is_empty() && !self.local_imports && !self.results.is_on()
    }

    /// The judge of the grants: no writable grant may reach a host folder an import path entry
    /// reads from, which is the longest read-only grant that serves the entry.
    pub(crate) fn judge(&self, grants: &[Grant]) -> GrantJudgeContext {
        let mut judge = GrantJudgeContext::default();
        for (i, entry) in self.import_path.iter().enumerate() {
            let mut best: Option<(usize, &Grant)> = None;
            for (j, g) in grants.iter().enumerate() {
                let longer = best.is_none_or(|(_, b)| g.sandbox_path.len() > b.sandbox_path.len());
                if !g.writable && under(entry, &g.sandbox_path) && longer {
                    best = Some((j, g));
                }
            }
            if let Some((j, g)) = best {
                let label = format!(
                    "import_path[{i}] '{entry}' (served by grants[{j}], whose folder holds it)"
                );
                judge
                    .extra_protected_dirs
                    .push((label, g.host_path.clone()));
            }
        }
        judge
    }

    /// Refuse the options for a program that is not Python, before anything is prepared.
    pub(crate) fn check_program(&self, entry: &ProgramEntry) -> Result<(), Error> {
        if entry.name == "python" || self.is_empty() {
            return Ok(());
        }
        if self.local_imports {
            return Err(invalid(
                "local_imports= is for the Python program alone: \
                 other programs reach the files beside them by their own rules",
            ));
        }
        let option = if self.import_path.is_empty() {
            "results="
        } else {
            "import_path="
        };
        Err(invalid(format!(
            "{option} is for the Python program alone, not '{}'",
            entry.name
        )))
    }

    pub(crate) fn check(
        &self,
        store: &ArtifactStore,
        entry: &ProgramEntry,
        grants: &[Grant],
        mounts: &[Mount],
        argv: &[String],
    ) -> Result<(), Error> {
        self.check_program(entry)?;
        if entry.name != "python" {
            return Ok(());
        }
        if argv.first().map(String::as_str) == Some(LOCAL_IMPORTS_FLAG) {
            return Err(invalid(format!(
                "argv may not begin with {LOCAL_IMPORTS_FLAG}: pass local_imports= instead"
            )));
        }
        crate::results::check_args(argv)?;
        if self.local_imports {
            require_local_imports(store, entry)?;
        }
        check_import_path(self.import_path, grants, mounts)
    }

    /// The arguments a run's Python takes before the caller's: the import path's start line, the
    /// results flag and the local-imports flag.
    pub(crate) fn run_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if !self.import_path.is_empty() {
            let quoted: Vec<String> = self
                .import_path
                .iter()
                .map(|e| format!("'{}'", e.replace('\\', "\\\\").replace('\'', "\\'")))
                .collect();
            args.push("-c".to_string());
            args.push(format!(
                "__import__('linecache')._interactive_cache.clear() or \
                 __import__('sys').path.extend([{}]) or \
                 __import__('sys').exit(__import__('_reactor').run(\
                 ['{PYTHON_ARGV0}', *__import__('sys').argv[1:]], dict(__import__('os').environ)))",
                quoted.join(", ")
            ));
        }
        args.extend(self.results.flag().map(str::to_string));
        if self.local_imports {
            args.push(LOCAL_IMPORTS_FLAG.to_string());
        }
        args
    }

    /// The arguments a session's Python opens with: the flags, then the import path's folders.
    pub(crate) fn session_args(&self) -> Vec<String> {
        let mut args: Vec<String> = self
            .results
            .flag()
            .map(str::to_string)
            .into_iter()
            .collect();
        if self.local_imports {
            args.push(LOCAL_IMPORTS_FLAG.to_string());
        }
        args.extend(self.import_path.iter().cloned());
        args
    }
}

/// Refuse local imports for a Python in the store whose start step cannot take them: the store's
/// files, not the caller's argument, are what fall short.
fn require_local_imports(store: &ArtifactStore, entry: &ProgramEntry) -> Result<(), Error> {
    let named = entry
        .file_by_role("manifest")
        .map(|f| store.local_path_for(entry, f))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .is_some_and(|text| {
            text.lines().any(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some("x-host-features") && words.any(|w| w == "local-imports")
            })
        });
    if named {
        return Ok(());
    }
    Err(Error::from(CatalogError::Artifact(
        "the Python set's MANIFEST does not name local-imports on its x-host-features line; \
         local_imports needs a Python set built with it"
            .to_string(),
    )))
}

fn under(path: &str, folder: &str) -> bool {
    path == folder || folder == "/" || path.starts_with(&format!("{folder}/"))
}

fn check_import_path(entries: &[String], grants: &[Grant], mounts: &[Mount]) -> Result<(), Error> {
    let mut seen: Vec<&str> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let entry = entry.as_str();
        check_import_entry(i, entry)?;
        if seen.contains(&entry) {
            return Err(invalid(format!(
                "import_path[{i}]: duplicate import_path '{entry}'"
            )));
        }
        seen.push(entry);
        check_import_server(i, entry, grants, mounts)?;
    }
    Ok(())
}

/// The shape of one import path entry: absolute, plain, and not `/`.
fn check_import_entry(i: usize, entry: &str) -> Result<(), Error> {
    if entry.chars().any(char::is_control) {
        return Err(invalid(format!(
            "import_path[{i}]: a control character cannot be on the import path"
        )));
    }
    if !entry.starts_with('/') {
        return Err(invalid(format!(
            "import_path[{i}]: must be absolute, got '{entry}'"
        )));
    }
    if entry.len() > 1
        && entry[1..]
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
    {
        return Err(invalid(format!("import_path[{i}]: invalid path '{entry}'")));
    }
    if entry == "/" {
        return Err(invalid(format!(
            "import_path[{i}]: / cannot be on the import path"
        )));
    }
    Ok(())
}

/// The folder that serves an import path entry: the closest one above it must be a read-only
/// grant, with nothing writable and no mount under it.
fn check_import_server(
    i: usize,
    entry: &str,
    grants: &[Grant],
    mounts: &[Mount],
) -> Result<(), Error> {
    let mount = mounts
        .iter()
        .enumerate()
        .filter(|(_, m)| under(entry, &m.sandbox_path))
        .max_by_key(|(_, m)| m.sandbox_path.len());
    let grant = grants
        .iter()
        .enumerate()
        .filter(|(_, g)| under(entry, &g.sandbox_path))
        .max_by_key(|(_, g)| g.sandbox_path.len());
    let mount = match (mount, grant) {
        (Some((_, m)), Some((_, g))) if g.sandbox_path.len() > m.sandbox_path.len() => None,
        (m, _) => m.map(|(j, _)| j),
    };
    let refuse = |why: String| invalid(format!("import_path[{i}] '{entry}' {why}"));
    match (mount, grant) {
        (Some(j), _) => {
            return Err(refuse(format!(
                "is served by mounts[{j}]; only a read-only grant may serve it"
            )));
        }
        (None, None) => {
            return Err(invalid(format!(
                "import_path[{i}] '{entry}': no grant serves it"
            )));
        }
        (None, Some((j, g))) if g.writable => {
            return Err(refuse(format!(
                "is served by grants[{j}], which is writable; only a read-only grant may serve it"
            )));
        }
        (None, Some(_)) => {}
    }
    let prefix = format!("{entry}/");
    if let Some(j) = grants
        .iter()
        .position(|g| g.writable && g.sandbox_path.starts_with(&prefix))
    {
        return Err(invalid(format!(
            "import_path[{i}] '{entry}': writable grants[{j}] lies under it"
        )));
    }
    if let Some(j) = mounts
        .iter()
        .position(|m| m.sandbox_path.starts_with(&prefix))
    {
        return Err(invalid(format!(
            "import_path[{i}] '{entry}': mounts[{j}] lies under it"
        )));
    }
    Ok(())
}

/// Whether a writable `/` serves `/tmp`: a root, with no grant or mount of `/tmp` of its own.
pub(crate) fn root_serves_tmp(root: Option<&Root>, grants: &[Grant], mounts: &[Mount]) -> bool {
    root.is_some()
        && !grants.iter().any(|g| under(&g.sandbox_path, "/tmp"))
        && !mounts.iter().any(|m| under(&m.sandbox_path, "/tmp"))
}

/// The largest request the engine copies out of the program before the host side reads it:
/// what results allow when they are on, else what the tools allow, else the caller's own limit.
pub(crate) fn pre_copy_cap(
    results: Option<&ResultHost>,
    tools: Option<&ToolHost>,
    own: Option<usize>,
) -> Option<usize> {
    match (results, tools) {
        (Some(r), t) => r.pre_copy_cap(t.map(ToolHost::pre_copy_cap)).or(own),
        (None, Some(t)) => Some(t.pre_copy_cap()),
        (None, None) => own,
    }
}

/// A run's options, lowered for the engine, until the module is prepared.
pub(crate) struct Started {
    pub(crate) cfg: RunConfig,
    pub(crate) grants: Vec<wasiverse_core::config::HostGrant>,
    pub(crate) snapshot: Option<Snapshot>,
    pub(crate) writable_home: bool,
    pub(crate) setup: HostSetup,
    pub(crate) callbacks: Callbacks,
    pub(crate) scratch: Option<Scratch>,
}

impl Started {
    pub(crate) fn new(opts: RunOptions, args: Vec<String>) -> Result<Self, Error> {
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
        let (mounts, providers) = crate::lower::mounts(&opts.mounts, opts.staged_bytes_limit())?;
        let writable_home = root_serves_tmp(opts.root.as_ref(), &opts.grants, &opts.mounts);
        let (root_grant, scratch) = crate::lower::root(opts.root.as_ref())?;
        let mut grants: Vec<_> = root_grant.into_iter().collect();
        grants.extend(crate::lower::grants(&opts.grants));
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
            max_host_request_bytes: pre_copy_cap(
                results.as_ref(),
                tools.as_ref(),
                opts.max_host_request_bytes,
            ),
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
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_folder_each_import_path_entry_reads_from_is_kept_from_writable_grants() {
        let grants = [
            Grant::read_only("/host/all", "/lib"),
            Grant::read_only("/host/deep", "/lib/deep"),
            Grant {
                host_path: "/host/out".into(),
                sandbox_path: "/lib/deep/out".into(),
                writable: true,
            },
        ];
        let import_path = ["/lib/deep/out".to_string(), "/lib/x".to_string()];
        let python = PythonOptions {
            import_path: &import_path,
            local_imports: false,
            results: crate::results::Results::Off,
        };
        let judge = python.judge(&grants);
        assert_eq!(
            judge.extra_protected_dirs,
            [
                (
                    "import_path[0] '/lib/deep/out' (served by grants[1], whose folder holds it)"
                        .to_string(),
                    PathBuf::from("/host/deep")
                ),
                (
                    "import_path[1] '/lib/x' (served by grants[0], whose folder holds it)"
                        .to_string(),
                    PathBuf::from("/host/all")
                ),
            ]
        );
    }

    use super::*;

    #[test]
    fn a_root_serves_tmp_only_when_nothing_else_does() {
        let mount = |path: &str| Mount {
            sandbox_path: path.to_string(),
            writable: true,
            source: MountSource::Memory(BTreeMap::new()),
        };
        let root = Some(&Root::Private);
        assert!(!root_serves_tmp(None, &[], &[]));
        assert!(root_serves_tmp(root, &[], &[]));
        assert!(root_serves_tmp(root, &[], &[mount("/tmpfiles")]));
        assert!(!root_serves_tmp(root, &[], &[mount("/tmp")]));
        assert!(!root_serves_tmp(root, &[], &[mount("/tmp/inner")]));
        let grant = Grant::writable("/somewhere", "/tmp");
        assert!(!root_serves_tmp(root, &[grant], &[]));
    }
}
