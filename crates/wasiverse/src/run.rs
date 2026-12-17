#![forbid(unsafe_code)]
//! `wasiverse run`: run a catalogue program, fetching it first when it is not downloaded, or a
//! `.wasm` module given by path. Every word after the program goes to the guest.

use crate::args::{
    custom_manifest_allows_cwasm, format_bytes, load_manifest, next_val, resolve_cache_config,
    resolve_store_dir, validate_cpu_profile,
};
use crate::download::fetch_program;
use crate::output::{self, errln};
use serde_json::json;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wasiverse_core::SandboxEngine;
use wasiverse_core::artifacts::{ArtifactStore, VerifiedFile};
use wasiverse_core::config::{
    Defaults, Entrypoint, HostGrant, OutputConfig, PoolConfig, RunConfig,
};
use wasiverse_core::grants::GrantJudgeContext;
use wasiverse_core::platform::default_artifacts_dir;
use wasiverse_core::process::process;
use wasiverse_core::step::{CancelHandle, HostReply, HostRequest, RunOutput, Step, sleep_bounded};
use wasiverse_manifest::{ExecModel, ProgramEntry};
use wasiverse_wasi_p1::determinism::{ClockMode, DeterminismConfig, RandomMode};
use wasiverse_wasi_p1::{
    DEFAULT_MAX_STAGED_BYTES, MemFs, MountBackend, MountSpec, StagedByteBudget, ZipFs,
};

const DEFAULT_MAX_STDIN_BYTES: usize = 64 * 1024 * 1024;

/// The environment variable that turns off the first run's download, as `--no-download` does.
const NO_DOWNLOAD_ENV: &str = "WASIVERSE_NO_DOWNLOAD";

const USAGE: &str = "Usage: wasiverse run [options] <program> [args...]
       wasiverse run [options] --wasm <path> [args...]

Runs a catalogue program (a name or an alias); a program not downloaded yet is fetched and
verified first, unless --no-download or WASIVERSE_NO_DOWNLOAD=1 is given. Every word after the
program goes to the guest. Standard input is read whole when it is a pipe or a file.

Options:
    --wasm <path>              Run a .wasm module from a file instead of a catalogue program
    --no-download              Do not fetch a program that is not downloaded
    --grant <host:guest>       Give the guest a host folder, read-only
    --grant-rw <host:guest>    Give the guest a host folder it may write
    --cwd <guest_path>         Start the guest in this folder
    --memory-mib <N>           Memory limit, MiB
    --deadline-s <F>           Wall-clock limit, seconds
    --fuel <N>                 Instruction budget
    --output-bytes <N>         Output limit, bytes
    --max-stdin-bytes <N>      Standard input limit, bytes
    --max-file-calls <N>       File-call limit
    --max-open-files <N>       Open-file limit
    --seed <hex64>             Seed the guest's random numbers
    --virtual-clock            Give the guest a clock that only it moves
    --dir <path>               The program store ($WASIVERSE_ARTIFACTS)
    --cache-dir <path>         The compiled-module cache ($WASIVERSE_CACHE)
    --system-cache             Use the system-wide compiled-module cache
    --cpu-profile <profile>    portable or native
    --manifest <path>          A catalogue file other than the built-in one
    --json                     Print one JSON object with the outputs and counters";

struct RunOpts {
    program: Option<String>,
    wasm: Option<PathBuf>,
    manifest: Option<PathBuf>,
    dir: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    system_cache: bool,
    cpu_profile: String,
    memory_bytes: Option<usize>,
    deadline: Option<Duration>,
    fuel_limit: Option<u64>,
    output_bytes: Option<usize>,
    max_stdin_bytes: usize,
    max_file_calls: Option<u64>,
    max_open_files: Option<usize>,
    grants: Vec<HostGrant>,
    cwd: Option<String>,
    seed: Option<[u8; 32]>,
    virtual_clock: bool,
    json: bool,
    help: bool,
    no_download: bool,
    guest_args: Vec<String>,
}

fn default_run_opts() -> RunOpts {
    let d = Defaults::default();
    RunOpts {
        program: None,
        wasm: None,
        manifest: None,
        dir: None,
        cache_dir: None,
        system_cache: false,
        cpu_profile: "portable".to_string(),
        memory_bytes: d.memory_bytes,
        deadline: d.deadline_s.map(Duration::from_secs_f64),
        fuel_limit: d.fuel_limit,
        output_bytes: d.output_bytes,
        max_stdin_bytes: DEFAULT_MAX_STDIN_BYTES,
        max_file_calls: d.max_file_calls,
        max_open_files: d.max_open_files,
        grants: Vec::new(),
        cwd: None,
        seed: None,
        virtual_clock: false,
        json: false,
        help: false,
        no_download: false,
        guest_args: Vec::new(),
    }
}

fn parse_grant_spec(spec: &str, writable: bool) -> Result<HostGrant, String> {
    let Some((host, guest)) = spec.rsplit_once(':') else {
        return Err(format!(
            "invalid grant '{spec}' (expected '<host_dir>:<guest_path>')"
        ));
    };
    if host.is_empty() || !guest.starts_with('/') {
        return Err(format!(
            "invalid grant '{spec}' (host path must be non-empty and guest path must start with '/')"
        ));
    }
    Ok(HostGrant {
        host_path: PathBuf::from(host),
        guest_path: guest.to_string(),
        writable,
    })
}

fn parse_hex_seed(hex: &str) -> Result<[u8; 32], String> {
    if hex.len() != 64 {
        return Err("--seed must be exactly 64 hexadecimal characters (32 bytes)".to_string());
    }
    let mut out = [0u8; 32];
    let bytes = hex.as_bytes();
    for i in 0..32 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err("--seed contains non-hexadecimal character".to_string()),
    }
}

fn apply_limit_flag(
    flag: &str,
    args: &[String],
    idx: &mut usize,
    opts: &mut RunOpts,
) -> Result<bool, String> {
    match flag {
        "--memory-mib" => {
            let mib: usize = next_val(args, idx, "--memory-mib")?
                .parse()
                .map_err(|_| "--memory-mib must be a positive integer")?;
            let bytes = mib
                .checked_mul(1024 * 1024)
                .ok_or_else(|| "--memory-mib overflow".to_string())?;
            if bytes == 0 || bytes > 4usize << 30 {
                return Err("--memory-mib must be between 1 and 4096".to_string());
            }
            opts.memory_bytes = Some(bytes);
        }
        "--deadline-s" => {
            let secs: f64 = next_val(args, idx, "--deadline-s")?
                .parse()
                .map_err(|_| "--deadline-s must be a positive number")?;
            if !secs.is_finite() || secs <= 0.0 {
                return Err("--deadline-s must be finite and positive".to_string());
            }
            opts.deadline = Some(Duration::from_secs_f64(secs));
        }
        "--fuel" => {
            let fuel: u64 = next_val(args, idx, "--fuel")?
                .parse()
                .map_err(|_| "--fuel must be a non-negative integer")?;
            opts.fuel_limit = Some(fuel);
        }
        "--output-bytes" => {
            let n: usize = next_val(args, idx, "--output-bytes")?
                .parse()
                .map_err(|_| "--output-bytes must be a non-negative integer")?;
            opts.output_bytes = Some(n);
        }
        "--max-stdin-bytes" => {
            let n: usize = next_val(args, idx, "--max-stdin-bytes")?
                .parse()
                .map_err(|_| "--max-stdin-bytes must be a non-negative integer")?;
            opts.max_stdin_bytes = n;
        }
        "--max-file-calls" => {
            let n: u64 = next_val(args, idx, "--max-file-calls")?
                .parse()
                .map_err(|_| "--max-file-calls must be a non-negative integer")?;
            opts.max_file_calls = Some(n);
        }
        "--max-open-files" => {
            let n: usize = next_val(args, idx, "--max-open-files")?
                .parse()
                .map_err(|_| "--max-open-files must be a positive integer")?;
            if n == 0 {
                return Err("--max-open-files must be positive".to_string());
            }
            opts.max_open_files = Some(n);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse_run_args(args: &[String]) -> Result<RunOpts, String> {
    let mut opts = default_run_opts();
    let mut idx = 0;
    while idx < args.len() {
        let arg = args[idx].as_str();
        if arg == "--" {
            opts.guest_args.extend_from_slice(&args[idx + 1..]);
            break;
        }
        if apply_limit_flag(arg, args, &mut idx, &mut opts)? {
            idx += 1;
            continue;
        }
        match arg {
            "-h" | "--help" => opts.help = true,
            "--system-cache" => opts.system_cache = true,
            "--virtual-clock" => opts.virtual_clock = true,
            "--json" => opts.json = true,
            "--no-download" => opts.no_download = true,
            "--program" => opts.program = Some(next_val(args, &mut idx, "--program")?),
            "--wasm" => opts.wasm = Some(PathBuf::from(next_val(args, &mut idx, "--wasm")?)),
            "--manifest" => {
                opts.manifest = Some(PathBuf::from(next_val(args, &mut idx, "--manifest")?))
            }
            "--dir" => opts.dir = Some(PathBuf::from(next_val(args, &mut idx, "--dir")?)),
            "--cache-dir" => {
                opts.cache_dir = Some(PathBuf::from(next_val(args, &mut idx, "--cache-dir")?))
            }
            "--cpu-profile" => {
                opts.cpu_profile =
                    validate_cpu_profile(&next_val(args, &mut idx, "--cpu-profile")?)?
            }
            "--grant" => {
                let g = parse_grant_spec(&next_val(args, &mut idx, "--grant")?, false)?;
                opts.grants.push(g);
            }
            "--grant-rw" => {
                let g = parse_grant_spec(&next_val(args, &mut idx, "--grant-rw")?, true)?;
                opts.grants.push(g);
            }
            "--cwd" => opts.cwd = Some(next_val(args, &mut idx, "--cwd")?),
            "--seed" => opts.seed = Some(parse_hex_seed(&next_val(args, &mut idx, "--seed")?)?),
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("unknown option '{other}' for run"));
            }
            word => {
                // The first word that is not an option names the program, unless --wasm or
                // --program already did; it and every word after it go to the guest otherwise.
                if opts.program.is_none() && opts.wasm.is_none() {
                    opts.program = Some(word.to_string());
                    opts.guest_args.extend_from_slice(&args[idx + 1..]);
                } else {
                    opts.guest_args.extend_from_slice(&args[idx..]);
                }
                break;
            }
        }
        idx += 1;
    }
    Ok(opts)
}

pub fn cmd_run(args: &[String]) -> u8 {
    let opts = match parse_run_args(args) {
        Ok(o) => o,
        Err(e) => {
            errln!("error: {e}\n{USAGE}");
            return 2;
        }
    };
    if opts.help {
        return output::out_line(USAGE).err().unwrap_or(0);
    }
    if opts.program.is_some() == opts.wasm.is_some() {
        errln!("error: name one program, or one module with --wasm <path>\n{USAGE}");
        return 2;
    }
    let cache_cfg = match resolve_cache_config(opts.cache_dir.as_deref(), opts.system_cache) {
        Ok(c) => c,
        Err(e) => {
            errln!("error: {e}");
            return 1;
        }
    };
    let mut pool_cfg = PoolConfig::on_demand();
    pool_cfg.cpu_profile = opts.cpu_profile.clone();
    pool_cfg.canonicalize_nans = opts.seed.is_some() || opts.virtual_clock;
    let engine = match SandboxEngine::new(pool_cfg, cache_cfg) {
        Ok(e) => e,
        Err(e) => {
            errln!("error: engine init failed: {e}");
            return 1;
        }
    };
    if let Some(wasm_path) = opts.wasm.as_deref() {
        run_arbitrary_wasm(&engine, &opts, wasm_path)
    } else {
        run_catalog_program(&engine, &opts, opts.program.as_deref().unwrap())
    }
}

fn read_bounded_stdin(max_bytes: usize) -> Result<Vec<u8>, String> {
    if std::io::stdin().is_terminal() {
        return Ok(Vec::new());
    }
    let mut buf = Vec::new();
    let limit = (max_bytes as u64).saturating_add(1);
    std::io::stdin()
        .take(limit)
        .read_to_end(&mut buf)
        .map_err(|e| format!("failed reading stdin: {e}"))?;
    if buf.len() > max_bytes {
        return Err(format!(
            "stdin exceeds --max-stdin-bytes limit ({max_bytes} bytes)"
        ));
    }
    Ok(buf)
}

fn build_run_config(
    opts: &RunOpts,
    argv0: String,
    entrypoint: Entrypoint,
) -> Result<RunConfig, String> {
    let mut cfg = RunConfig {
        entrypoint,
        args: std::iter::once(argv0)
            .chain(opts.guest_args.iter().cloned())
            .collect(),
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
        cwd: opts.cwd.clone(),
        ..RunConfig::default()
    };
    if opts.seed.is_some() || opts.virtual_clock {
        let mut det = DeterminismConfig::default();
        if let Some(seed) = opts.seed {
            det.random = RandomMode::Seeded(seed);
        }
        if opts.virtual_clock {
            det.clocks = ClockMode::Virtual {
                realtime_start_ns: 1_767_225_600_000_000_000,
                monotonic_start_ns: 0,
                tick_per_call_ns: 1_000,
                advance_on_poll_sleep: true,
            };
        }
        det.sort_readdir = true;
        det.normalize_filestat = true;
        cfg.determinism = det;
    }
    cfg.stdin = read_bounded_stdin(opts.max_stdin_bytes)?;
    Ok(cfg)
}

fn cli_host_reply(
    seq: u64,
    req: HostRequest,
    deadline_at: Option<Instant>,
    cancel: &CancelHandle,
) -> HostReply {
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
        HostRequest::Sleep { duration_ns } => {
            sleep_bounded(duration_ns, deadline_at, cancel);
            HostReply::Slept { seq }
        }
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

fn run_with_real_sleep(
    engine: &SandboxEngine,
    pre: wasiverse_core::wasmtime::InstancePre<wasiverse_core::step::StoreState>,
    cfg: RunConfig,
) -> Result<RunOutput, wasiverse_core::error::CoreError> {
    let deadline_at = cfg.deadline.and_then(|d| Instant::now().checked_add(d));
    let mut machine = engine.start_step_machine(pre, cfg)?;
    let cancel = machine.cancel_handle();
    let mut reply: Option<HostReply> = None;
    loop {
        match machine.step(reply.take())? {
            Step::NeedsHost { seq, request, .. } => {
                reply = Some(cli_host_reply(seq, request, deadline_at, &cancel));
            }
            Step::Yielded { .. } => {}
            Step::Done(out) => return Ok(out),
        }
    }
}

fn run_arbitrary_wasm(engine: &SandboxEngine, opts: &RunOpts, wasm_path: &Path) -> u8 {
    let wasm_bytes = match std::fs::read(wasm_path) {
        Ok(b) => b,
        Err(e) => {
            errln!("error: cannot read '{}': {e}", wasm_path.display());
            return 1;
        }
    };
    let pre = match engine.prepare_arbitrary_wasm(&wasm_bytes, false) {
        Ok(p) => p,
        Err(e) => {
            errln!("error: {e}");
            return 1;
        }
    };
    let mut judge_ctx = GrantJudgeContext::default();
    if let Some(d) = opts.dir.as_deref() {
        judge_ctx.artifacts_dirs.push(d.to_path_buf());
    } else if let Some(d) = default_artifacts_dir() {
        judge_ctx.artifacts_dirs.push(d);
    }
    let (grant_mounts, _grant_guard) = match engine.prepare_host_grants(&opts.grants, &judge_ctx) {
        Ok(g) => g,
        Err(e) => {
            errln!("error: {e}");
            return 1;
        }
    };
    let mut cfg = match build_run_config(opts, wasm_path.display().to_string(), Entrypoint::Command)
    {
        Ok(c) => c,
        Err(e) => {
            errln!("error: {e}");
            return 2;
        }
    };
    cfg.mounts.extend(grant_mounts);
    match run_with_real_sleep(engine, pre, cfg) {
        Ok(out) => emit_run_output(opts, &wasm_path.display().to_string(), out),
        Err(e) => {
            errln!("error: {e}");
            1
        }
    }
}

fn run_catalog_program(engine: &SandboxEngine, opts: &RunOpts, program_name: &str) -> u8 {
    let (manifest, is_custom_manifest) = match load_manifest(opts.manifest.as_deref()) {
        Ok(m) => m,
        Err(e) => {
            errln!("error: {e}");
            return 1;
        }
    };
    let Some(entry) = manifest.resolve_program(program_name).cloned() else {
        errln!("error: unknown catalog program '{program_name}'");
        return 2;
    };
    let store_dir = match resolve_store_dir(opts.dir.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            errln!("error: {e}");
            return 1;
        }
    };
    let store = ArtifactStore::new(store_dir.clone(), manifest);
    let verified = match store.verify_program_readonly(&entry.name) {
        Ok(v) => v,
        Err(_) if is_absent(&store, &entry) => {
            match first_run_download(engine, opts, &store, &entry.name, is_custom_manifest) {
                Ok(v) => v,
                Err(reason) => {
                    errln!(
                        "error: {name} is not downloaded and could not be fetched ({reason}); \
                         run 'wasiverse download {name}', or \
                         'wasiverse download --from <folder> {name}' without a network",
                        name = entry.name
                    );
                    return 3;
                }
            }
        }
        Err(e) => {
            errln!(
                "error: {name} is in the store but does not match its pins ({e}); \
                 run 'wasiverse download {name}' to fetch it again",
                name = entry.name
            );
            return 3;
        }
    };
    let Some(guest) = entry.primary_guest_file().and_then(|p| {
        verified
            .iter()
            .find(|f| f.role == p.role && f.sha256 == p.sha256)
    }) else {
        errln!(
            "error: program '{}' has no guest binary; run 'wasiverse download {}'",
            entry.name,
            entry.name
        );
        return 3;
    };
    let (module, _) = match engine.load_or_compile_wasm_file(&guest.path, Some(&guest.sha256)) {
        Ok(m) => m,
        Err(e) => {
            errln!("error: loading '{}' failed: {e}", guest.path.display());
            return 1;
        }
    };
    let pre = match engine.prepare_module(&module, entry.has_host_door) {
        Ok(p) => p,
        Err(e) => {
            errln!("error: preparing module failed: {e}");
            return 1;
        }
    };
    let mut judge_ctx = GrantJudgeContext::default();
    judge_ctx.artifacts_dirs.push(store_dir);
    let (grant_mounts, _grant_guard) = match engine.prepare_host_grants(&opts.grants, &judge_ctx) {
        Ok(g) => g,
        Err(e) => {
            errln!("error: {e}");
            return 1;
        }
    };
    let ep = select_entrypoint(entry.exec_model, &guest.role);
    let argv0 = if entry.name == "python" {
        "/usr/local/bin/python.wasm".to_string()
    } else {
        program_name.to_string()
    };
    let mut cfg = match build_run_config(opts, argv0, ep) {
        Ok(c) => c,
        Err(e) => {
            errln!("error: {e}");
            return 2;
        }
    };
    if let Err(e) = attach_program_stdlib(&entry, &verified, &opts.grants, &mut cfg) {
        errln!("error: mounting stdlib for '{}': {e}", entry.name);
        return 1;
    }
    cfg.mounts.extend(grant_mounts);
    match run_with_real_sleep(engine, pre, cfg) {
        Ok(out) => emit_run_output(opts, &entry.name, out),
        Err(e) => {
            errln!("error: {e}");
            1
        }
    }
}

/// Whether a file of the program is missing from the store, rather than present with other
/// bytes: only a missing program is fetched by a run. A changed file is reported, not replaced.
fn is_absent(store: &ArtifactStore, entry: &ProgramEntry) -> bool {
    entry
        .files
        .iter()
        .filter(|f| f.role != "cwasm")
        .any(|f| !store.local_path_for(entry, f).exists())
}

/// Fetch a program a run needs, saying so on standard error first; the reason it could not be
/// fetched otherwise. `--no-download` and `$WASIVERSE_NO_DOWNLOAD=1` forbid it.
fn first_run_download(
    engine: &SandboxEngine,
    opts: &RunOpts,
    store: &ArtifactStore,
    name: &str,
    is_custom_manifest: bool,
) -> Result<Vec<VerifiedFile>, String> {
    let env_off = std::env::var(NO_DOWNLOAD_ENV).is_ok_and(|v| !v.is_empty() && v != "0");
    if opts.no_download || env_off {
        return Err("downloads are turned off".to_string());
    }
    let allow_cwasm = !is_custom_manifest
        || custom_manifest_allows_cwasm(opts.cache_dir.as_deref(), opts.system_cache, false)
            .unwrap_or(false);
    let cache = allow_cwasm.then(|| engine.module_cache());
    let (count, bytes) = store
        .files_to_fetch(name, cache, &opts.cpu_profile)
        .map_err(|e| e.to_string())?;
    let (base, _) = wasiverse_core::download::effective_base_url(None, &store.manifest().base_url);
    let host = wasiverse_core::download::url_host(&base);
    let files = if count == 1 { "file" } else { "files" };
    errln!(
        "wasiverse: {name} is not downloaded; fetching {count} {files}, {} from {host}",
        format_bytes(bytes)
    );
    let verified = fetch_program(store, name, None, None, cache, &opts.cpu_profile)?;
    errln!("wasiverse: verified {name}");
    Ok(verified)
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
/// neither a grant nor the working directory may name it.
fn reserved_for_python(guest_path: &str) -> bool {
    guest_path == "/usr/local/lib" || guest_path.starts_with("/usr/local/lib/")
}

fn attach_program_stdlib(
    entry: &ProgramEntry,
    verified: &[VerifiedFile],
    grants: &[HostGrant],
    cfg: &mut RunConfig,
) -> Result<(), String> {
    let Some(stdlib) = verified.iter().find(|f| f.role == "stdlib") else {
        return Ok(());
    };
    match entry.name.as_str() {
        "python" => {
            let named = grants.iter().map(|g| g.guest_path.as_str());
            if let Some(bad) = named
                .chain(cfg.cwd.as_deref())
                .find(|p| reserved_for_python(p))
            {
                return Err(format!(
                    "guest path '{bad}' is reserved for the Python runtime (/usr/local/lib)"
                ));
            }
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
            let has_tmp_overlap = grant_overlaps_mount(grants, "/tmp");
            let guest_home = if has_tmp_overlap {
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
            if let Ok(mpl_fs) = ZipFs::from_inner_member_with_budget(
                &stdlib.path,
                "matplotlib/mpl-data.zip",
                shared_budget,
            ) {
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
        }
        "perl" => {
            let shared_budget = StagedByteBudget::new(DEFAULT_MAX_STAGED_BYTES);
            if !grant_overlaps_mount(grants, "/usr/local") {
                let zip_bytes = std::fs::read(&stdlib.path).map_err(|e| e.to_string())?;
                let perl_fs = ZipFs::from_bytes_with_budget(zip_bytes, shared_budget)
                    .map_err(|e| e.message)?;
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
        }
        _ => {}
    }
    Ok(())
}

fn select_entrypoint(exec_model: ExecModel, guest_role: &str) -> Entrypoint {
    if exec_model == ExecModel::Reactor && matches!(guest_role, "snapshot" | "reactor") {
        Entrypoint::ReactorRun
    } else {
        Entrypoint::Command
    }
}

fn emit_run_output(opts: &RunOpts, label: &str, out: RunOutput) -> u8 {
    let exit_code = out.termination.exit_code();
    let trapped = out.termination.trapped_string();
    let cli_exit = exit_code.unwrap_or(125);
    if opts.json {
        let st = process().stats.snapshot();
        let payload = json!({
            "program": label,
            "exit_code": exit_code,
            "trapped": trapped,
            "stdout": String::from_utf8_lossy(&out.stdout),
            "stderr": String::from_utf8_lossy(&out.stderr),
            "fuel_used": out.fuel_used,
            "peak_memory_bytes": out.peak_memory_bytes,
            "stats": {
                "compiled": st.compiled,
                "loaded": st.loaded,
                "written": st.written,
                "snapshots_made": st.snapshots_made,
                "snapshots_restored": st.snapshots_restored,
                "sessions_open": st.sessions_open,
                "tool_threads_running": st.tool_threads_running,
            }
        });
        let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
        if let Err(code) = output::out_line(&text) {
            return code;
        }
    } else {
        // The guest's output is the command's output: a write that fails ends the command with
        // its own status, never in silence.
        if let Err(code) = output::out(&out.stdout) {
            return code;
        }
        if let Err(code) = output::err(&out.stderr) {
            return code;
        }
        if let Some(reason) = trapped {
            errln!("wasiverse: guest trapped ({reason})");
        }
    }
    cli_exit
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasiverse_manifest::CatalogManifest;

    fn python_attach(grants: &[HostGrant], cwd: Option<&str>) -> Result<(), String> {
        let catalog = CatalogManifest::embedded().unwrap();
        let entry = catalog.resolve_program("python").unwrap().clone();
        let stdlib = VerifiedFile {
            program: "python".to_string(),
            role: "stdlib".to_string(),
            // Any readable file stands in: only the refusals are under test.
            path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
            sha256: String::new(),
            size_bytes: 0,
        };
        let mut cfg = RunConfig {
            cwd: cwd.map(str::to_string),
            ..RunConfig::default()
        };
        attach_program_stdlib(&entry, &[stdlib], grants, &mut cfg)
    }

    #[test]
    fn a_python_run_refuses_cwd_where_it_refuses_a_grant() {
        let grant = |guest: &str| HostGrant {
            host_path: PathBuf::from("/tmp"),
            guest_path: guest.to_string(),
            writable: false,
        };
        for reserved in ["/usr/local/lib", "/usr/local/lib/python315.zip"] {
            let by_grant = python_attach(&[grant(reserved)], None).unwrap_err();
            let by_cwd = python_attach(&[grant("/")], Some(reserved)).unwrap_err();
            assert_eq!(by_cwd, by_grant);
        }
        assert!(python_attach(&[grant("/")], Some("/usr/local")).is_ok());
        assert!(python_attach(&[grant("/")], Some("/usr/local/libx")).is_ok());
    }
}
