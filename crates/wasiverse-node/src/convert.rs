#![deny(unsafe_code)]
//! Conversions between Node-API values, JSON wire structures, and `wasiverse-core` /
//! `wasiverse-wasi-p1` types, plus deterministic `ERR_WASIVERSE_*` error formatting.

use napi::Status;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use wasiverse_core::config::{
    Defaults, Entrypoint, HostGrant, OutputConfig, PoolConfig, RunConfig, SessionConfig,
};
use wasiverse_core::error::CoreError;
use wasiverse_core::grants::GrantJudgeContext;
use wasiverse_core::session::{ShutdownOutcome, TurnConfig, TurnOutput};
use wasiverse_core::step::{HostReply, HostRequest, RunOutput};
use wasiverse_wasi_p1::{
    ClockMode, DEFAULT_MAX_STAGED_BYTES, DeterminismConfig, Errno, FsError, FsReply, MemFs,
    MountBackend, MountSpec, OutputKeep, OutputStream, RandomMode, StagedByteBudget,
};

/// Maximum exact JS IEEE-754 safe integer (`2^53 - 1`).
pub const MAX_JS_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

/// Build a `napi::Error` carrying a deterministic `[ERR_WASIVERSE_*]` code prefix.
pub fn coded_error(code: &str, msg: impl std::fmt::Display) -> napi::Error {
    napi::Error::new(Status::GenericFailure, format!("[{code}] {msg}"))
}

/// Map every `CoreError` variant to its stable JS `ERR_WASIVERSE_*` error code.
pub fn core_err_to_napi(err: CoreError) -> napi::Error {
    let code = match &err {
        CoreError::InvalidGrant(_) | CoreError::InvalidCwd(_) => "ERR_WASIVERSE_INVALID_GRANT",
        CoreError::DisallowedImport { .. } => "ERR_WASIVERSE_DISALLOWED_IMPORT",
        CoreError::PoolExhausted => "ERR_WASIVERSE_POOL_EXHAUSTED",
        CoreError::SessionEnded { .. } => "ERR_WASIVERSE_SESSION_ENDED",
        CoreError::SnapshotMismatch(_) => "ERR_WASIVERSE_SNAPSHOT_MISMATCH",
        CoreError::ProtocolViolation(_) => "ERR_WASIVERSE_PROTOCOL",
        _ => "ERR_WASIVERSE_RUNTIME",
    };
    coded_error(code, err)
}

/// Encode bytes to standard RFC 4648 base64 (stdlib-only, zero extra crate).
pub fn b64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((triple >> 18) & 0x3f) as usize] as char);
        out.push(T[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Decode standard RFC 4648 base64 bytes.
pub fn b64_decode(s: &str) -> napi::Result<Vec<u8>> {
    let bytes: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !bytes.len().is_multiple_of(4) {
        return Err(coded_error(
            "ERR_WASIVERSE_PROTOCOL",
            "invalid base64 length",
        ));
    }
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let v0 = b64_val(chunk[0])?;
        let v1 = b64_val(chunk[1])?;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        let v2 = if p2 { 0 } else { b64_val(chunk[2])? };
        let v3 = if p3 { 0 } else { b64_val(chunk[3])? };
        let triple = ((v0 as u32) << 18) | ((v1 as u32) << 12) | ((v2 as u32) << 6) | (v3 as u32);
        out.push(((triple >> 16) & 0xff) as u8);
        if !p2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !p3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

fn b64_val(b: u8) -> napi::Result<u8> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(coded_error(
            "ERR_WASIVERSE_PROTOCOL",
            "invalid base64 character",
        )),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsEngineOptions {
    pub pooling: Option<bool>,
    pub total_core_instances: Option<u32>,
    pub max_memory_bytes: Option<usize>,
    pub table_elements: Option<u32>,
    pub canonicalize_nans: Option<bool>,
    pub cpu_profile: Option<String>,
    pub cache_dir: Option<String>,
    pub disable_cache: Option<bool>,
    pub allow_system_cache: Option<bool>,
}

/// Where an engine's by-name calls find programs: a store folder and a catalogue file, each in
/// place of the built-in one when given.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsStoreOptions {
    pub store_dir: Option<PathBuf>,
    pub manifest_path: Option<PathBuf>,
}

pub fn parse_store_options(val: Option<&Value>) -> napi::Result<JsStoreOptions> {
    match val {
        None | Some(Value::Null) => Ok(JsStoreOptions::default()),
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| {
            coded_error(
                "ERR_WASIVERSE_RUNTIME",
                format!("invalid engine options: {e}"),
            )
        }),
    }
}

pub fn parse_engine_options(
    val: Option<Value>,
) -> napi::Result<(PoolConfig, Option<PathBuf>, bool, bool)> {
    let opts: JsEngineOptions = match val {
        None | Some(Value::Null) => JsEngineOptions::default(),
        Some(v) => serde_json::from_value(v).map_err(|e| {
            coded_error(
                "ERR_WASIVERSE_RUNTIME",
                format!("invalid engine options: {e}"),
            )
        })?,
    };
    let mut pool = PoolConfig::default();
    if let Some(p) = opts.pooling {
        pool.enabled = p;
    }
    if let Some(n) = opts.total_core_instances {
        pool.total_core_instances = n;
        if n == 1 {
            pool.max_memory_size = pool.max_memory_size.min(128 * 1024 * 1024);
            pool.memory_guaranteed_dense_image_size = pool
                .memory_guaranteed_dense_image_size
                .min(16 * 1024 * 1024);
            pool.linear_memory_keep_resident = 0;
        }
    }
    if let Some(m) = opts.max_memory_bytes {
        pool.max_memory_size = m;
    }
    if let Some(t) = opts.table_elements {
        pool.table_elements = t;
    }
    if let Some(nans) = opts.canonicalize_nans {
        pool.canonicalize_nans = nans;
    }
    if let Some(prof) = opts.cpu_profile {
        pool.cpu_profile = prof;
    }
    let cache_dir = opts.cache_dir.map(PathBuf::from);
    Ok((
        pool,
        cache_dir,
        opts.disable_cache.unwrap_or(false),
        opts.allow_system_cache.unwrap_or(false),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsGrant {
    host_path: String,
    guest_path: String,
    #[serde(default)]
    writable: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsMountSpec {
    kind: String,
    guest_path: String,
    #[serde(default)]
    writable: bool,
    mount_id: Option<u32>,
    max_bytes: Option<usize>,
    #[serde(default)]
    dirs: Vec<String>,
    #[serde(default)]
    files: Vec<(String, String)>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsDeterminism {
    seed_hex: Option<String>,
    virtual_clock: Option<bool>,
    realtime_start_ns: Option<Value>,
    monotonic_start_ns: Option<Value>,
    tick_per_call_ns: Option<Value>,
    sort_readdir: Option<bool>,
    normalize_filestat: Option<bool>,
}

fn parse_u64_flex(val: Option<Value>, default: u64, field: &str) -> napi::Result<u64> {
    let Some(v) = val else {
        return Ok(default);
    };
    match v {
        Value::Null => Ok(default),
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                return Ok(u);
            }
            if let Some(f) = n.as_f64()
                && f.is_finite()
                && f >= 0.0
                && f.fract() == 0.0
                && f <= (u64::MAX as f64)
            {
                return Ok(f as u64);
            }
            Err(coded_error(
                "ERR_WASIVERSE_RUNTIME",
                format!("{field} must be a non-negative u64 integer"),
            ))
        }
        Value::String(s) => s.parse::<u64>().map_err(|_| {
            coded_error(
                "ERR_WASIVERSE_RUNTIME",
                format!("{field} string '{s}' is not a valid u64"),
            )
        }),
        _ => Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            format!("{field} must be an integer, bigint, or decimal string"),
        )),
    }
}

fn parse_opt_u64_flex(
    val: Option<Option<Value>>,
    default: Option<u64>,
    field: &str,
) -> napi::Result<Option<u64>> {
    match val {
        None => Ok(default),
        Some(None) | Some(Some(Value::Null)) => Ok(None),
        Some(Some(v)) => parse_u64_flex(Some(v), 0, field).map(Some),
    }
}

fn parse_opt_usize_flex(
    val: Option<Option<Value>>,
    default: Option<usize>,
    field: &str,
) -> napi::Result<Option<usize>> {
    match parse_opt_u64_flex(val, default.map(|x| x as u64), field)? {
        None => Ok(None),
        Some(u) => usize::try_from(u).map(Some).map_err(|_| {
            coded_error(
                "ERR_WASIVERSE_RUNTIME",
                format!("{field} value {u} exceeds platform usize::MAX"),
            )
        }),
    }
}

fn deserialize_double_option<'de, T, D>(
    deserializer: D,
) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsRunOptions {
    args: Option<Vec<String>>,
    env: Option<BTreeMap<String, String>>,
    cwd: Option<String>,
    stdin_b64: Option<String>,
    entrypoint: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    memory_bytes: Option<Option<Value>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    deadline_ms: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    fuel_limit: Option<Option<Value>>,
    fuel_slice: Option<Value>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    output_bytes: Option<Option<Value>>,
    output_keep: Option<String>,
    stream_output: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    max_file_calls: Option<Option<Value>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    max_open_files: Option<Option<Value>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    max_host_request_bytes: Option<Option<Value>>,
    host_door_enabled: Option<bool>,
    yield_oversize_door: Option<bool>,
    determinism: Option<JsDeterminism>,
    #[serde(default)]
    grants: Vec<JsGrant>,
    #[serde(default)]
    mounts: Vec<JsMountSpec>,
    #[serde(default)]
    artifacts_dirs: Vec<String>,
    addon_dir: Option<String>,
}

fn parse_seed_hex(hex: &str) -> napi::Result<[u8; 32]> {
    if hex.len() != 64 {
        return Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            "determinism.seedHex must be 64 hexadecimal characters",
        ));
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

fn hex_nibble(b: u8) -> napi::Result<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            "determinism.seedHex contains non-hexadecimal character",
        )),
    }
}

fn parse_determinism(opt: Option<JsDeterminism>) -> napi::Result<DeterminismConfig> {
    let Some(d) = opt else {
        return Ok(DeterminismConfig::default());
    };
    let mut det = DeterminismConfig::default();
    if let Some(hex) = d.seed_hex {
        det.random = RandomMode::Seeded(parse_seed_hex(&hex)?);
    }
    if d.virtual_clock.unwrap_or(false) {
        det.clocks = ClockMode::Virtual {
            realtime_start_ns: parse_u64_flex(
                d.realtime_start_ns,
                1_767_225_600_000_000_000,
                "determinism.realtimeStartNs",
            )?,
            monotonic_start_ns: parse_u64_flex(
                d.monotonic_start_ns,
                0,
                "determinism.monotonicStartNs",
            )?,
            tick_per_call_ns: parse_u64_flex(
                d.tick_per_call_ns,
                1_000,
                "determinism.tickPerCallNs",
            )?,
            advance_on_poll_sleep: true,
        };
    }
    det.sort_readdir = d.sort_readdir.unwrap_or(true);
    det.normalize_filestat = d.normalize_filestat.unwrap_or(true);
    Ok(det)
}

fn parse_mounts(raw_mounts: Vec<JsMountSpec>) -> napi::Result<Vec<MountSpec>> {
    let mut run_limit = DEFAULT_MAX_STAGED_BYTES;
    for m in &raw_mounts {
        if m.writable
            && let Some(cap) = m.max_bytes
        {
            run_limit = run_limit.min(cap);
        }
    }
    let shared_budget = StagedByteBudget::new(run_limit);
    let mut out = Vec::with_capacity(raw_mounts.len());
    for m in raw_mounts {
        let backend = match m.kind.as_str() {
            "mem" => {
                let mem = MemFs::with_budget(m.writable, shared_budget.clone());
                for dir in m.dirs {
                    mem.add_dir(&dir);
                }
                for (rel, data_b64) in m.files {
                    mem.add_file_bytes(&rel, b64_decode(&data_b64)?);
                }
                MountBackend::Inline(mem.into_arc())
            }
            "host_yield" => {
                let id = m.mount_id.ok_or_else(|| {
                    coded_error(
                        "ERR_WASIVERSE_PROTOCOL",
                        "host_yield mount requires mountId",
                    )
                })?;
                MountBackend::Host { mount_id: id }
            }
            other => {
                return Err(coded_error(
                    "ERR_WASIVERSE_INVALID_GRANT",
                    format!("unsupported mount kind '{other}'"),
                ));
            }
        };
        out.push(MountSpec::new(m.guest_path, m.writable, backend));
    }
    Ok(out)
}

fn parse_deadline_ms(
    opt: Option<Option<f64>>,
    default_s: Option<f64>,
) -> napi::Result<Option<Duration>> {
    match opt {
        None => Ok(default_s.map(Duration::from_secs_f64)),
        Some(None) => Ok(None),
        Some(Some(ms)) if ms.is_finite() && ms > 0.0 => {
            Ok(Some(Duration::from_secs_f64(ms / 1000.0)))
        }
        Some(Some(_)) => Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            "deadlineMs must be finite and positive",
        )),
    }
}

fn parse_output_keep(raw: Option<&str>) -> napi::Result<OutputKeep> {
    match raw.unwrap_or("head") {
        "head" => Ok(OutputKeep::Head),
        "tail" => Ok(OutputKeep::Tail),
        other => Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            format!("invalid outputKeep '{other}'"),
        )),
    }
}

pub fn parse_run_options(
    val: Option<Value>,
) -> napi::Result<(RunConfig, Vec<HostGrant>, GrantJudgeContext)> {
    let opts: JsRunOptions = match val {
        None | Some(Value::Null) => JsRunOptions::default(),
        Some(v) => serde_json::from_value(v).map_err(|e| {
            coded_error("ERR_WASIVERSE_RUNTIME", format!("invalid run options: {e}"))
        })?,
    };
    let d = Defaults::default();
    let deadline = parse_deadline_ms(opts.deadline_ms, d.deadline_s)?;
    let keep = parse_output_keep(opts.output_keep.as_deref())?;
    let entrypoint = match opts.entrypoint.as_deref().unwrap_or("command") {
        "command" => Entrypoint::Command,
        "reactor" => Entrypoint::ReactorRun,
        other => Entrypoint::NamedExport(other.to_string()),
    };
    let memory_bytes = parse_opt_usize_flex(opts.memory_bytes, d.memory_bytes, "memoryBytes")?;
    let fuel_limit = parse_opt_u64_flex(opts.fuel_limit, d.fuel_limit, "fuelLimit")?;
    let fuel_slice = parse_u64_flex(opts.fuel_slice, d.fuel_slice, "fuelSlice")?;
    let output_bytes = parse_opt_usize_flex(opts.output_bytes, d.output_bytes, "outputBytes")?;
    let max_file_calls = parse_opt_u64_flex(opts.max_file_calls, d.max_file_calls, "maxFileCalls")?;
    let max_open_files =
        parse_opt_usize_flex(opts.max_open_files, d.max_open_files, "maxOpenFiles")?;
    let max_host_request_bytes = parse_opt_usize_flex(
        opts.max_host_request_bytes,
        d.max_host_request_bytes,
        "maxHostRequestBytes",
    )?;
    let cfg = RunConfig {
        args: opts.args.unwrap_or_else(|| vec!["guest.wasm".to_string()]),
        env: opts.env.unwrap_or_default(),
        stdin: match opts.stdin_b64 {
            Some(s) => b64_decode(&s)?,
            None => Vec::new(),
        },
        entrypoint,
        memory_bytes,
        deadline,
        fuel_limit,
        fuel_slice,
        output: OutputConfig {
            limit_bytes: output_bytes,
            keep,
            stream_to_host: opts.stream_output.unwrap_or(false),
        },
        max_file_calls,
        max_open_files,
        max_host_request_bytes,
        host_door_enabled: opts.host_door_enabled.unwrap_or(false),
        yield_oversize_door: opts.yield_oversize_door.unwrap_or(false),
        determinism: parse_determinism(opts.determinism)?,
        mounts: parse_mounts(opts.mounts)?,
        cwd: opts.cwd,
        ..RunConfig::default()
    };
    let grants = opts
        .grants
        .into_iter()
        .map(|g| HostGrant {
            host_path: PathBuf::from(g.host_path),
            guest_path: g.guest_path,
            writable: g.writable,
        })
        .collect();
    let mut artifacts_dirs: Vec<PathBuf> =
        opts.artifacts_dirs.into_iter().map(PathBuf::from).collect();
    if let Some(default_art) = wasiverse_core::platform::default_artifacts_dir()
        && !artifacts_dirs.contains(&default_art)
    {
        artifacts_dirs.push(default_art);
    }
    let mut extra_protected_dirs = Vec::new();
    if let Some(addon_dir) = opts.addon_dir {
        extra_protected_dirs.push(("node addon".to_string(), PathBuf::from(addon_dir)));
    }
    let judge_ctx = GrantJudgeContext {
        artifacts_dirs,
        extra_protected_dirs,
        ..GrantJudgeContext::default()
    };
    Ok((cfg, grants, judge_ctx))
}

/// A session's own bounds, in milliseconds: left out, the default; `null`, none (`shutdownMs`
/// takes no `null`).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsSessionBounds {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    idle_ms: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    lifetime_ms: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    shutdown_ms: Option<Option<f64>>,
}

fn session_bound(
    name: &str,
    given: Option<Option<f64>>,
    default: Option<Duration>,
) -> napi::Result<Option<Duration>> {
    match given {
        None => Ok(default),
        Some(None) => Ok(None),
        Some(Some(ms)) if ms.is_finite() && ms > 0.0 => {
            Ok(Some(Duration::from_secs_f64(ms / 1000.0)))
        }
        Some(Some(_)) => Err(coded_error(
            "ERR_WASIVERSE_RUNTIME",
            format!("{name} must be finite and positive, or null for no bound"),
        )),
    }
}

fn parse_session_bounds(val: Option<&Value>, cfg: &mut SessionConfig) -> napi::Result<()> {
    let bounds: JsSessionBounds = match val {
        None | Some(Value::Null) => JsSessionBounds::default(),
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| {
            coded_error(
                "ERR_WASIVERSE_RUNTIME",
                format!("invalid session options: {e}"),
            )
        })?,
    };
    cfg.idle_timeout = session_bound("idleMs", bounds.idle_ms, cfg.idle_timeout)?;
    cfg.lifetime = session_bound("lifetimeMs", bounds.lifetime_ms, cfg.lifetime)?;
    cfg.shutdown_timeout = match bounds.shutdown_ms {
        None => cfg.shutdown_timeout,
        Some(Some(ms)) if ms.is_finite() && ms >= 0.0 => Duration::from_secs_f64(ms / 1000.0),
        Some(_) => {
            return Err(coded_error(
                "ERR_WASIVERSE_RUNTIME",
                "shutdownMs must be finite and not negative",
            ));
        }
    };
    Ok(())
}

pub fn parse_session_options(
    val: Option<Value>,
) -> napi::Result<(SessionConfig, Vec<HostGrant>, GrantJudgeContext)> {
    let bounds = val.clone();
    let (run, grants, judge_ctx) = parse_run_options(val)?;
    let mut cfg = SessionConfig {
        args: run.args,
        env: run.env,
        memory_bytes: run.memory_bytes,
        default_deadline: run.deadline,
        default_fuel_limit: run.fuel_limit,
        fuel_slice: run.fuel_slice,
        default_output: run.output,
        max_file_calls: run.max_file_calls,
        max_open_files: run.max_open_files,
        max_host_request_bytes: run.max_host_request_bytes,
        host_door_enabled: run.host_door_enabled,
        yield_oversize_door: run.yield_oversize_door,
        determinism: run.determinism,
        mounts: run.mounts,
        cwd: run.cwd,
        ..SessionConfig::default()
    };
    parse_session_bounds(bounds.as_ref(), &mut cfg)?;
    Ok((cfg, grants, judge_ctx))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsTurnOptions {
    stdin_b64: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    deadline_ms: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    fuel_limit: Option<Option<Value>>,
    fuel_slice: Option<Value>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    output_bytes: Option<Option<Value>>,
    output_keep: Option<String>,
    stream_output: Option<bool>,
}

pub fn parse_turn_options(code: String, val: Option<Value>) -> napi::Result<TurnConfig> {
    let opts: JsTurnOptions = match val {
        None | Some(Value::Null) => JsTurnOptions::default(),
        Some(v) => serde_json::from_value(v).map_err(|e| {
            coded_error(
                "ERR_WASIVERSE_RUNTIME",
                format!("invalid turn options: {e}"),
            )
        })?,
    };
    let override_deadline = opts.deadline_ms.is_some();
    let override_fuel = opts.fuel_limit.is_some();
    let override_output = opts.output_bytes.is_some();
    let d = Defaults::default();
    let deadline = if override_deadline {
        parse_deadline_ms(opts.deadline_ms, d.deadline_s)?
    } else {
        None
    };
    let keep = parse_output_keep(opts.output_keep.as_deref())?;
    let fuel_limit = if override_fuel {
        parse_opt_u64_flex(opts.fuel_limit, d.fuel_limit, "fuelLimit")?
    } else {
        None
    };
    let fuel_slice = parse_u64_flex(opts.fuel_slice, d.fuel_slice, "fuelSlice")?;
    let output_bytes = if override_output {
        parse_opt_usize_flex(opts.output_bytes, d.output_bytes, "outputBytes")?
    } else {
        None
    };
    Ok(TurnConfig {
        code: code.into_bytes(),
        stdin: match opts.stdin_b64 {
            Some(s) => b64_decode(&s)?,
            None => Vec::new(),
        },
        fuel_limit,
        fuel_slice,
        deadline,
        output: OutputConfig {
            limit_bytes: output_bytes,
            keep,
            stream_to_host: opts.stream_output.unwrap_or(false),
        },
        override_fuel,
        override_deadline,
        override_output,
    })
}

pub fn host_request_to_json(seq: u64, req: HostRequest) -> Value {
    match req {
        HostRequest::Fs(fs_req) => json!({
            "kind": "fs",
            "seq": seq,
            "request": fs_req,
        }),
        HostRequest::ToolCall { frame } => json!({
            "kind": "tool_call",
            "seq": seq,
            "frameB64": b64_encode(&frame),
        }),
        HostRequest::ToolCallOversize { len } => json!({
            "kind": "tool_call_oversize",
            "seq": seq,
            "len": len,
        }),
        HostRequest::OutputFlush { stream, bytes } => json!({
            "kind": "output_flush",
            "seq": seq,
            "stream": match stream {
                OutputStream::Stdout => "stdout",
                OutputStream::Stderr => "stderr",
            },
            "bytesB64": b64_encode(&bytes),
        }),
        HostRequest::Sleep { duration_ns } => json!({
            "kind": "sleep",
            "seq": seq,
            "durationNs": duration_ns,
        }),
        HostRequest::ClockTimeGet {
            clock_id,
            precision,
        } => json!({
            "kind": "clock_time_get",
            "seq": seq,
            "clockId": clock_id,
            "precision": precision,
        }),
        HostRequest::RandomGet { len } => json!({
            "kind": "random_get",
            "seq": seq,
            "len": len,
        }),
    }
}

pub fn json_to_host_reply(val: Value) -> napi::Result<HostReply> {
    let kind = val
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| coded_error("ERR_WASIVERSE_PROTOCOL", "reply missing string 'kind'"))?;
    let seq = val
        .get("seq")
        .and_then(Value::as_u64)
        .ok_or_else(|| coded_error("ERR_WASIVERSE_PROTOCOL", "reply missing integer 'seq'"))?;
    match kind {
        "fs" => {
            if let Some(err_val) = val.get("error").filter(|v| !v.is_null()) {
                let fs_err: FsError = serde_json::from_value(err_val.clone()).map_err(|e| {
                    coded_error("ERR_WASIVERSE_PROTOCOL", format!("invalid fs error: {e}"))
                })?;
                Ok(HostReply::Fs {
                    seq,
                    result: Err(fs_err),
                })
            } else {
                let rep_val = val.get("reply").cloned().unwrap_or(Value::Null);
                let fs_rep: FsReply = serde_json::from_value(rep_val).map_err(|e| {
                    coded_error("ERR_WASIVERSE_PROTOCOL", format!("invalid fs reply: {e}"))
                })?;
                Ok(HostReply::Fs {
                    seq,
                    result: Ok(fs_rep),
                })
            }
        }
        "tool_call" => {
            let response = match val.get("responseB64").and_then(Value::as_str) {
                Some(b64) => Some(b64_decode(b64)?),
                None => None,
            };
            Ok(HostReply::ToolCall { seq, response })
        }
        "output_flushed" => Ok(HostReply::OutputFlushed {
            seq,
            broken_pipe: val
                .get("brokenPipe")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }),
        "slept" => Ok(HostReply::Slept { seq }),
        "clock_time" => {
            let result = if let Some(ns) = val.get("ns").and_then(Value::as_u64) {
                Ok(ns)
            } else {
                Err(Errno::NoSys)
            };
            Ok(HostReply::ClockTime { seq, result })
        }
        "random_bytes" => {
            let result = if let Some(b64) = val.get("bytesB64").and_then(Value::as_str) {
                Ok(b64_decode(b64)?)
            } else {
                Err(Errno::NoSys)
            };
            Ok(HostReply::RandomBytes { seq, result })
        }
        other => Err(coded_error(
            "ERR_WASIVERSE_PROTOCOL",
            format!("unknown host reply kind '{other}'"),
        )),
    }
}

pub fn fuel_to_js_value(fuel: Option<u64>) -> Value {
    match fuel {
        None => Value::Null,
        Some(n) => json!(n.min(MAX_JS_SAFE_INTEGER)),
    }
}

pub fn run_output_to_json(out: RunOutput) -> Value {
    json!({
        "exitCode": out.termination.exit_code(),
        "trapped": out.termination.trapped_string(),
        "stdoutB64": b64_encode(&out.stdout),
        "stderrB64": b64_encode(&out.stderr),
        "stdoutTruncated": out.stdout_truncated,
        "stderrTruncated": out.stderr_truncated,
        "stdoutDroppedBytes": out.stdout_dropped_bytes,
        "stderrDroppedBytes": out.stderr_dropped_bytes,
        "fuelUsed": fuel_to_js_value(out.fuel_used),
        "peakMemoryBytes": out.peak_memory_bytes,
        "fileRecord": out.file_record,
    })
}

pub fn turn_output_to_json(out: TurnOutput) -> Value {
    json!({
        "exitCode": out.termination.exit_code(),
        "trapped": out.termination.trapped_string(),
        "stdoutB64": b64_encode(&out.stdout),
        "stderrB64": b64_encode(&out.stderr),
        "stdoutTruncated": out.stdout_truncated,
        "stderrTruncated": out.stderr_truncated,
        "stdoutDroppedBytes": out.stdout_dropped_bytes,
        "stderrDroppedBytes": out.stderr_dropped_bytes,
        "fuelUsed": fuel_to_js_value(out.fuel_used),
        "peakMemoryBytes": out.peak_memory_bytes,
        "fileRecord": out.file_record,
        "endedSession": out.ended_session,
    })
}

pub fn shutdown_outcome_str(outcome: Option<&ShutdownOutcome>) -> Option<&'static str> {
    match outcome {
        None => None,
        Some(ShutdownOutcome::Clean) => Some("clean"),
        Some(ShutdownOutcome::Skipped) => Some("skipped"),
        Some(ShutdownOutcome::Trapped(_)) => Some("trapped"),
    }
}
