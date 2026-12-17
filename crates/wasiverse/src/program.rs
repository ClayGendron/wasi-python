#![forbid(unsafe_code)]
//! How a catalogue name becomes a run: the one piece of code the command, the Rust front door and
//! the Node binding share.
//!
//! [`prepare`] resolves the name, checks the program's files in the store without writing, loads
//! or compiles its guest against the pin, judges the grants, mounts the program's own library and
//! sets the entry point and the guest's first argument. [`drive`] runs what it prepared, answering
//! a sleep itself and passing every other request to the caller. Neither ever downloads.

use crate::Program;
use crate::error::{Error, PrepareStep};
use std::time::Instant;
use wasiverse_core::SandboxEngine;
use wasiverse_core::artifacts::{ArtifactStore, VerifiedFile};
use wasiverse_core::config::{Entrypoint, HostGrant, RunConfig};
use wasiverse_core::grants::{ActiveGrantGuard, GrantJudgeContext};
use wasiverse_core::step::{HostReply, HostRequest, RunOutput, Step, StoreState, sleep_bounded};
use wasiverse_core::wasmtime::InstancePre;
use wasiverse_manifest::{CatalogManifest, ExecModel, ProgramEntry};
use wasiverse_wasi_p1::{
    DEFAULT_MAX_STAGED_BYTES, MemFs, MountBackend, MountSpec, StagedByteBudget, ZipFs,
};

/// The first argument a Python run's guest sees: the path its interpreter expects to live at.
const PYTHON_ARGV0: &str = "/usr/local/bin/python.wasm";

/// A catalogue program ready to run: its catalogue entry, its module bound to the sandbox's
/// imports, and the guard that keeps its writable grants registered. The guard must live until
/// the run ends; [`drive`] holds it for as long as the run lasts.
pub struct PreparedProgram {
    /// Serves the crate's own command and bindings; it may change in any release.
    #[doc(hidden)]
    pub entry: ProgramEntry,
    /// Serves the crate's own command and bindings; it may change in any release.
    #[doc(hidden)]
    pub pre: InstancePre<StoreState>,
    /// Serves the crate's own command and bindings; it may change in any release.
    #[doc(hidden)]
    pub grant_guard: ActiveGrantGuard,
}

/// Every program the catalogue holds, by name, in name order.
pub fn known_programs(manifest: &CatalogManifest) -> Vec<String> {
    let mut names: Vec<String> = manifest.programs.iter().map(|p| p.name.clone()).collect();
    names.sort();
    names
}

/// Resolve a name or alias to its catalogue entry.
pub fn resolve(manifest: &CatalogManifest, name: &str) -> Result<ProgramEntry, Error> {
    manifest
        .resolve_program(name)
        .cloned()
        .ok_or_else(|| Error::UnknownProgram {
            name: name.to_string(),
            known: known_programs(manifest),
        })
}

/// Whether every file a run of `entry` reads is in the store. Presence only: a run still checks
/// each file against its pin. Precompiled modules live in the cache, not the store.
pub fn installed(store: &ArtifactStore, entry: &ProgramEntry) -> bool {
    entry
        .files
        .iter()
        .filter(|f| f.role != "cwasm")
        .all(|f| store.local_path_for(entry, f).exists())
}

/// Every program of the store's catalogue, by tier and then name, and whether the store holds it.
pub fn catalog(store: &ArtifactStore) -> Vec<Program> {
    let mut entries: Vec<&ProgramEntry> = store.manifest().programs.iter().collect();
    entries.sort_by(|a, b| (a.tier, &a.name).cmp(&(b.tier, &b.name)));
    entries
        .into_iter()
        .map(|p| Program {
            name: p.name.clone(),
            aliases: p.aliases.clone(),
            tier: p.tier,
            version: p.version.clone(),
            licence: p.licence.clone(),
            description: p.description.clone(),
            exec_model: p.exec_model,
            has_host_door: p.has_host_door,
            supports_sessions: p.supports_sessions,
            supports_snapshots: p.supports_snapshots,
            installed: installed(store, p),
        })
        .collect()
}

/// Prepare the catalogue program `name` (a name or an alias) for a run.
///
/// `cfg.args` holds the guest's arguments; the guest's first argument is put before them, the
/// name as given, or the interpreter's path for Python. The entry point is set, the program's own
/// library is mounted, and the grants' mounts follow it. The grants may not reach the store's own
/// folder. A program not in the store fails with [`Error::NotInstalled`] and nothing is fetched.
pub fn prepare(
    engine: &SandboxEngine,
    store: &ArtifactStore,
    name: &str,
    grants: &[HostGrant],
    cfg: &mut RunConfig,
) -> Result<PreparedProgram, Error> {
    prepare_judged(
        engine,
        store,
        name,
        grants,
        &GrantJudgeContext::default(),
        cfg,
    )
}

/// Prepare the catalogue program `name` (a name or an alias) for a run.
///
/// `cfg.args` holds the guest's arguments; the guest's first argument is put before them, the
/// name as given, or the interpreter's path for Python. The entry point is set, the program's own
/// library is mounted, and the grants' mounts follow it. `judge` names folders the grants may not
/// reach, beside the store's own folder, which is always added. A program not in the store fails
/// with [`Error::NotInstalled`] and nothing is fetched.
///
/// Serves the crate's own command and bindings; it may change in any release.
#[doc(hidden)]
pub fn prepare_judged(
    engine: &SandboxEngine,
    store: &ArtifactStore,
    name: &str,
    grants: &[HostGrant],
    judge: &GrantJudgeContext,
    cfg: &mut RunConfig,
) -> Result<PreparedProgram, Error> {
    let entry = resolve(store.manifest(), name)?;
    if !installed(store, &entry) {
        return Err(Error::NotInstalled {
            program: entry.name.clone(),
        });
    }
    let failed = |step: PrepareStep, reason: String| Error::Prepare {
        program: entry.name.clone(),
        step,
        reason,
    };
    let verified = store
        .verify_program_readonly(&entry.name)
        .map_err(|e| failed(PrepareStep::Verify, e.to_string()))?;
    let guest = entry
        .primary_guest_file()
        .and_then(|p| {
            verified
                .iter()
                .find(|f| f.role == p.role && f.sha256 == p.sha256)
        })
        .ok_or_else(|| failed(PrepareStep::Guest, "no guest binary".to_string()))?;
    let (module, _) = engine
        .load_or_compile_wasm_file(&guest.path, Some(&guest.sha256))
        .map_err(|e| failed(PrepareStep::Load(guest.path.clone()), e.to_string()))?;
    let pre = engine
        .prepare_module(&module, entry.has_host_door)
        .map_err(|e| failed(PrepareStep::Module, e.to_string()))?;
    let mut judge = judge.clone();
    judge.artifacts_dirs.push(store.root().to_path_buf());
    let (grant_mounts, grant_guard) = engine.prepare_host_grants(grants, &judge)?;
    cfg.entrypoint = select_entrypoint(entry.exec_model, &guest.role);
    let argv0 = if entry.name == "python" {
        PYTHON_ARGV0.to_string()
    } else {
        name.to_string()
    };
    cfg.args.insert(0, argv0);
    if entry.name == "python"
        && let Some(reason) = python_reserved_refusal(grants, cfg)
    {
        return Err(failed(PrepareStep::Reserved, reason));
    }
    attach_program_library(&entry, &verified, grants, cfg)
        .map_err(|e| failed(PrepareStep::Library, e))?;
    cfg.mounts.extend(grant_mounts);
    Ok(PreparedProgram {
        entry,
        pre,
        grant_guard,
    })
}

/// Run a prepared program to its end. A sleep is answered here, bounded by the run's deadline and
/// its cancel handle; every other request of the guest goes to `host`.
pub fn drive(
    engine: &SandboxEngine,
    prepared: PreparedProgram,
    cfg: RunConfig,
    host: impl FnMut(u64, HostRequest) -> HostReply,
) -> Result<RunOutput, Error> {
    drive_module(engine, prepared.pre, Some(prepared.grant_guard), cfg, host)
}

/// Run any prepared module to its end, as [`drive`] runs a catalogue program; `grant_guard`, when
/// given, lives as long as the run.
///
/// Serves the crate's own command and bindings; it may change in any release.
#[doc(hidden)]
pub fn drive_module(
    engine: &SandboxEngine,
    pre: InstancePre<StoreState>,
    grant_guard: Option<ActiveGrantGuard>,
    cfg: RunConfig,
    mut host: impl FnMut(u64, HostRequest) -> HostReply,
) -> Result<RunOutput, Error> {
    let deadline_at = cfg.deadline.and_then(|d| Instant::now().checked_add(d));
    let mut machine = engine.start_step_machine(pre, cfg)?;
    if let Some(guard) = grant_guard {
        machine = machine.with_grant_guard(guard);
    }
    let cancel = machine.cancel_handle();
    let mut reply: Option<HostReply> = None;
    loop {
        match machine.step(reply.take())? {
            Step::NeedsHost { seq, request, .. } => {
                reply = Some(match request {
                    HostRequest::Sleep { duration_ns } => {
                        sleep_bounded(duration_ns, deadline_at, &cancel);
                        HostReply::Slept { seq }
                    }
                    other => host(seq, other),
                });
            }
            Step::Yielded { .. } => {}
            Step::Done(out) => return Ok(out),
        }
    }
}

/// The command's answers to a guest's requests: output is taken as written, the host door and
/// the host's clock and random numbers are absent, and no file call reaches the host. A sleep is
/// answered at once; [`drive`] answers sleeps itself before they come here.
///
/// Serves the crate's own command and bindings; it may change in any release.
#[doc(hidden)]
pub fn command_reply(seq: u64, req: HostRequest) -> HostReply {
    match req {
        HostRequest::OutputFlush { .. } => HostReply::OutputFlushed {
            seq,
            broken_pipe: false,
        },
        HostRequest::ToolCall { .. } | HostRequest::ToolCallOversize { .. } => {
            HostReply::ToolCall {
                seq,
                response: None,
            }
        }
        HostRequest::Sleep { .. } => HostReply::Slept { seq },
        HostRequest::ClockTimeGet { .. } => HostReply::ClockTime {
            seq,
            result: Err(wasiverse_wasi_p1::Errno::NoSys),
        },
        HostRequest::RandomGet { .. } => HostReply::RandomBytes {
            seq,
            result: Err(wasiverse_wasi_p1::Errno::NoSys),
        },
        HostRequest::Fs(_) => HostReply::Fs {
            seq,
            result: Err(wasiverse_wasi_p1::FsError::errno(
                wasiverse_wasi_p1::Errno::NoSys,
            )),
        },
    }
}

fn select_entrypoint(exec_model: ExecModel, guest_role: &str) -> Entrypoint {
    if exec_model == ExecModel::Reactor && matches!(guest_role, "snapshot" | "reactor") {
        Entrypoint::ReactorRun
    } else {
        Entrypoint::Command
    }
}

fn grant_overlaps_mount(grants: &[HostGrant], mount: &str) -> bool {
    let prefix = format!("{mount}/");
    grants.iter().any(|g| {
        if g.guest_path == "/" {
            return false;
        }
        g.guest_path == mount
            || g.guest_path.starts_with(&prefix)
            || mount.starts_with(&format!("{}/", g.guest_path))
    })
}

/// Whether a guest path is the folder a Python run mounts its standard library at, or under it:
/// neither a grant, a mount nor the working directory may name it.
fn reserved_for_python(guest_path: &str) -> bool {
    guest_path == "/usr/local/lib" || guest_path.starts_with("/usr/local/lib/")
}

/// The refusal of a Python run whose grants, mounts or working directory name the folder its
/// standard library is mounted at; `None` when none does.
fn python_reserved_refusal(grants: &[HostGrant], cfg: &RunConfig) -> Option<String> {
    let named = grants.iter().map(|g| g.guest_path.as_str());
    let mounted = cfg.mounts.iter().map(|m| m.guest_path.as_str());
    let bad = named
        .chain(mounted)
        .chain(cfg.cwd.as_deref())
        .find(|p| reserved_for_python(p))?;
    Some(format!(
        "guest path '{bad}' is reserved for the Python runtime (/usr/local/lib)"
    ))
}

/// Mount the program's own library zip where the program looks for it: Python's standard library
/// at `/usr/local/lib`, with a home and a temporary folder named in its environment; Perl's tree
/// at `/usr/local` and an empty `/dev/null`. Other programs have none.
fn attach_program_library(
    entry: &ProgramEntry,
    verified: &[VerifiedFile],
    grants: &[HostGrant],
    cfg: &mut RunConfig,
) -> Result<(), String> {
    let Some(stdlib) = verified.iter().find(|f| f.role == "stdlib") else {
        return Ok(());
    };
    match entry.name.as_str() {
        "python" => attach_python_library(entry, stdlib, grants, cfg),
        "perl" => attach_perl_library(stdlib, grants, cfg),
        _ => Ok(()),
    }
}

fn attach_python_library(
    entry: &ProgramEntry,
    stdlib: &VerifiedFile,
    grants: &[HostGrant],
    cfg: &mut RunConfig,
) -> Result<(), String> {
    let mut parts = entry.version.split('.');
    let ver_tag = match (parts.next(), parts.next()) {
        (Some(maj), Some(min)) => format!("{maj}{min}"),
        _ => "315".to_string(),
    };
    let zip_name = format!("python{ver_tag}.zip");
    let lib_fs = MemFs::new(false, 256 * 1024 * 1024);
    lib_fs
        .add_readonly_host_file(&zip_name, stdlib.path.clone())
        .map_err(|e| e.to_string())?;
    let guest_home = if grant_overlaps_mount(grants, "/tmp") {
        "/tmp"
    } else {
        let ro_home = MemFs::new(false, 0);
        cfg.mounts.push(MountSpec::builtin(
            "/tmp/.home-wasiverse".to_string(),
            MountBackend::Inline(ro_home.into_arc()),
        ));
        "/tmp/.home-wasiverse"
    };
    cfg.mounts.push(MountSpec::builtin(
        "/usr/local/lib".to_string(),
        MountBackend::Inline(lib_fs.into_arc()),
    ));
    let shared_budget = StagedByteBudget::new(DEFAULT_MAX_STAGED_BYTES);
    if let Ok(mpl_fs) =
        ZipFs::from_inner_member_with_budget(&stdlib.path, "matplotlib/mpl-data.zip", shared_budget)
    {
        cfg.mounts.push(MountSpec::builtin(
            format!("/usr/local/lib/{zip_name}/matplotlib/mpl-data"),
            MountBackend::Inline(mpl_fs.into_arc()),
        ));
    }
    cfg.env
        .entry("HOME".to_string())
        .or_insert_with(|| guest_home.to_string());
    cfg.env
        .entry("TMPDIR".to_string())
        .or_insert_with(|| "/tmp".to_string());
    cfg.env.entry("PYTHONTZPATH".to_string()).or_default();
    Ok(())
}

fn attach_perl_library(
    stdlib: &VerifiedFile,
    grants: &[HostGrant],
    cfg: &mut RunConfig,
) -> Result<(), String> {
    let shared_budget = StagedByteBudget::new(DEFAULT_MAX_STAGED_BYTES);
    if !grant_overlaps_mount(grants, "/usr/local") {
        let zip_bytes = std::fs::read(&stdlib.path).map_err(|e| e.to_string())?;
        let perl_fs =
            ZipFs::from_bytes_with_budget(zip_bytes, shared_budget).map_err(|e| e.message)?;
        cfg.mounts.push(MountSpec::builtin(
            "/usr/local".to_string(),
            MountBackend::Inline(perl_fs.into_arc()),
        ));
    }
    if !grant_overlaps_mount(grants, "/dev") {
        let dev_fs = MemFs::new(false, 1024);
        dev_fs.add_file_bytes("null", Vec::new());
        cfg.mounts.push(MountSpec::builtin(
            "/dev".to_string(),
            MountBackend::Inline(dev_fs.into_arc()),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn python_refusal(
        grants: &[HostGrant],
        cwd: Option<&str>,
        mount: Option<&str>,
    ) -> Option<String> {
        let mut cfg = RunConfig {
            cwd: cwd.map(str::to_string),
            ..RunConfig::default()
        };
        if let Some(at) = mount {
            cfg.mounts.push(MountSpec::new(
                at.to_string(),
                false,
                MountBackend::Inline(MemFs::new(false, 0).into_arc()),
            ));
        }
        python_reserved_refusal(grants, &cfg)
    }

    #[test]
    fn a_python_run_refuses_cwd_and_a_mount_where_it_refuses_a_grant() {
        let grant = |guest: &str| HostGrant {
            host_path: PathBuf::from("/tmp"),
            guest_path: guest.to_string(),
            writable: false,
        };
        for reserved in ["/usr/local/lib", "/usr/local/lib/python315.zip"] {
            let by_grant = python_refusal(&[grant(reserved)], None, None).unwrap();
            let by_cwd = python_refusal(&[grant("/")], Some(reserved), None).unwrap();
            let by_mount = python_refusal(&[], None, Some(reserved)).unwrap();
            assert_eq!(by_cwd, by_grant);
            assert_eq!(by_mount, by_grant);
        }
        for free in ["/usr/local", "/usr/local/libx"] {
            assert_eq!(python_refusal(&[grant("/")], Some(free), None), None);
            assert_eq!(python_refusal(&[], None, Some(free)), None);
        }
    }

    #[test]
    fn an_unknown_name_lists_the_catalogue() {
        let catalog = CatalogManifest::embedded().unwrap();
        let Err(Error::UnknownProgram { name, known }) = resolve(&catalog, "nosuch") else {
            panic!("an unknown name must be refused");
        };
        assert_eq!(name, "nosuch");
        assert!(known.iter().any(|k| k == "jq") && known.iter().any(|k| k == "python"));
        assert_eq!(resolve(&catalog, "jaq").unwrap().name, "jq");
    }
}
