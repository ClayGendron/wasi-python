#![forbid(unsafe_code)]
//! Rust conformance driver: compiles `.wat` fixtures into `.wasm` at runtime and executes
//! `conformance/cases.json` through `wasiverse-core` for four-host byte + fuel parity checks.

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use wasiverse_core::SandboxEngine;
use wasiverse_core::cache::CacheConfig;
use wasiverse_core::config::{PoolConfig, RunConfig};
use wasiverse_core::step::{HostReply, HostRequest};
use wasiverse_wasi_p1::{
    ClockMode, DeterminismConfig, Errno, FsError, MemFs, MountBackend, MountSpec, RandomMode,
};

#[derive(Deserialize)]
struct Suite {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    fixture: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    stdin_b64: Option<String>,
    fuel_limit: Option<u64>,
    #[serde(default)]
    pre_cancel: bool,
    determinism: Option<DetSpec>,
    #[serde(default)]
    mounts: Vec<MountCase>,
    host_door: Option<DoorCase>,
}

#[derive(Deserialize)]
struct DetSpec {
    seed_hex: Option<String>,
    #[serde(default)]
    virtual_clock: bool,
    realtime_start_ns: Option<u64>,
    monotonic_start_ns: Option<u64>,
    tick_per_call_ns: Option<u64>,
}

#[derive(Deserialize)]
struct MountCase {
    guest_path: String,
    #[serde(default)]
    writable: bool,
    #[serde(default)]
    files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct DoorCase {
    enabled: bool,
    mode: String,
}

fn b64_encode(input: &[u8]) -> String {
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

fn b64_decode(s: &str) -> Vec<u8> {
    let bytes: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let val = |b: u8| -> u8 {
        match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => 0,
        }
    };
    let mut out = Vec::new();
    for chunk in bytes.as_chunks::<4>().0 {
        let v0 = val(chunk[0]) as u32;
        let v1 = val(chunk[1]) as u32;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        let v2 = if p2 { 0 } else { val(chunk[2]) as u32 };
        let v3 = if p3 { 0 } else { val(chunk[3]) as u32 };
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xff) as u8);
        if !p2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !p3 {
            out.push((triple & 0xff) as u8);
        }
    }
    out
}

fn parse_seed(hex: &str) -> [u8; 32] {
    let b = hex.as_bytes();
    let nib = |c: u8| match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => panic!("bad hex"),
    };
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = (nib(b[i * 2]) << 4) | nib(b[i * 2 + 1]);
    }
    out
}

fn compile_wat_dir(src_dir: &Path, out_dir: &Path) {
    fs::create_dir_all(out_dir).expect("create wasm out dir");
    for entry in fs::read_dir(src_dir).expect("read fixtures dir").flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("wat") {
            continue;
        }
        let wasm = wat::parse_file(&path).expect("compile wat fixture");
        let stem = path.file_stem().unwrap().to_string_lossy();
        fs::write(out_dir.join(format!("{stem}.wasm")), wasm).expect("write compiled wasm");
    }
}

fn build_run_config(case: &Case) -> RunConfig {
    let mut cfg = RunConfig {
        args: if case.args.is_empty() {
            vec![case.id.clone()]
        } else {
            case.args.clone()
        },
        env: case.env.clone(),
        stdin: case
            .stdin_b64
            .as_deref()
            .map(b64_decode)
            .unwrap_or_default(),
        fuel_limit: case.fuel_limit,
        host_door_enabled: case.host_door.as_ref().is_some_and(|d| d.enabled),
        ..RunConfig::default()
    };
    if let Some(ref det) = case.determinism {
        let mut d = DeterminismConfig::default();
        if let Some(ref hex) = det.seed_hex {
            d.random = RandomMode::Seeded(parse_seed(hex));
        }
        if det.virtual_clock {
            d.clocks = ClockMode::Virtual {
                realtime_start_ns: det.realtime_start_ns.unwrap_or(1_767_225_600_000_000_000),
                monotonic_start_ns: det.monotonic_start_ns.unwrap_or(0),
                tick_per_call_ns: det.tick_per_call_ns.unwrap_or(1_000),
                advance_on_poll_sleep: true,
            };
        }
        cfg.determinism = d;
    }
    for m in &case.mounts {
        let mem = MemFs::new(m.writable, 16 * 1024 * 1024);
        for (rel, b64) in &m.files {
            mem.add_file_bytes(rel, b64_decode(b64));
        }
        cfg.mounts.push(MountSpec {
            guest_path: m.guest_path.clone(),
            writable: m.writable,
            backend: MountBackend::Inline(mem.into_arc()),
        });
    }
    cfg
}

fn reply_for_case(door_mode: &str, seq: u64, req: HostRequest) -> HostReply {
    match req {
        HostRequest::ToolCall { frame } => {
            if door_mode == "prefix_pong" {
                let mut resp = b"pong:".to_vec();
                resp.extend_from_slice(&frame);
                HostReply::ToolCall {
                    seq,
                    response: Some(resp),
                }
            } else {
                HostReply::ToolCall {
                    seq,
                    response: None,
                }
            }
        }
        HostRequest::ToolCallOversize { .. } => HostReply::ToolCall {
            seq,
            response: None,
        },
        HostRequest::OutputFlush { .. } => HostReply::OutputFlushed {
            seq,
            broken_pipe: false,
        },
        HostRequest::Sleep { .. } => HostReply::Slept { seq },
        HostRequest::ClockTimeGet { .. } => HostReply::ClockTime {
            seq,
            result: Err(Errno::NoSys),
        },
        HostRequest::RandomGet { .. } => HostReply::RandomBytes {
            seq,
            result: Err(Errno::NoSys),
        },
        HostRequest::Fs(_) => HostReply::Fs {
            seq,
            result: Err(FsError::errno(Errno::NoSys)),
        },
    }
}

fn run_case(engine: &SandboxEngine, wasm_dir: &Path, case: &Case) -> Value {
    let stem = Path::new(&case.fixture)
        .file_stem()
        .unwrap()
        .to_string_lossy();
    let wasm = fs::read(wasm_dir.join(format!("{stem}.wasm"))).expect("read compiled wasm");
    let cfg = build_run_config(case);
    let door_mode = case
        .host_door
        .as_ref()
        .map(|d| d.mode.clone())
        .unwrap_or_default();
    let pre = engine
        .prepare_arbitrary_wasm(&wasm, cfg.host_door_enabled)
        .expect("prepare wasm");
    let mut machine = engine.start_step_machine(pre, cfg).expect("start machine");
    if case.pre_cancel {
        machine.cancel_handle().cancel();
    }
    let mut reply = None;
    let out = loop {
        match machine.step(reply.take()).expect("step machine") {
            wasiverse_core::step::Step::Done(done) => break done,
            wasiverse_core::step::Step::Yielded { .. } => {}
            wasiverse_core::step::Step::NeedsHost { seq, request, .. } => {
                reply = Some(reply_for_case(&door_mode, seq, request));
            }
        }
    };
    json!({
        "id": case.id,
        "exit_code": out.termination.exit_code(),
        "trapped": out.termination.trapped_string(),
        "stdout_b64": b64_encode(&out.stdout),
        "stderr_b64": b64_encode(&out.stderr),
        "fuel_used": out.fuel_used,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut compile_src: Option<PathBuf> = None;
    let mut wasm_dir: Option<PathBuf> = None;
    let mut cases_path: Option<PathBuf> = None;
    let mut idx = 1;
    while idx < args.len() {
        match args[idx].as_str() {
            "--compile-dir" => {
                idx += 1;
                compile_src = Some(PathBuf::from(&args[idx]));
            }
            "--wasm-dir" => {
                idx += 1;
                wasm_dir = Some(PathBuf::from(&args[idx]));
            }
            "--cases" => {
                idx += 1;
                cases_path = Some(PathBuf::from(&args[idx]));
            }
            other => panic!("unknown arg: {other}"),
        }
        idx += 1;
    }
    let out_dir = wasm_dir.expect("--wasm-dir is required");
    if let Some(src) = compile_src {
        compile_wat_dir(&src, &out_dir);
    }
    if let Some(cp) = cases_path {
        let suite: Suite = serde_json::from_str(&fs::read_to_string(&cp).expect("read cases.json"))
            .expect("parse cases.json");
        let engine = SandboxEngine::new(
            PoolConfig::on_demand(),
            CacheConfig {
                dir: None,
                ..CacheConfig::default()
            },
        )
        .expect("create engine");
        let results: Vec<Value> = suite
            .cases
            .iter()
            .map(|c| run_case(&engine, &out_dir, c))
            .collect();
        println!("{}", serde_json::to_string_pretty(&results).unwrap());
    }
}
