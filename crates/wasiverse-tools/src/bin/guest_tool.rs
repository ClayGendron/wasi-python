#![forbid(unsafe_code)]
//! Utility helper for guest build scripts and test suites: deterministic zstd-19 compression,
//! SHA-256 hashing, and strict `wasiverse_core::imports::validate_imports` inspection.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use wasiverse_core::imports::validate_imports;
use wasiverse_core::wasmtime::{Config, Engine, Module};

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let digest = h.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn cmd_zstd19(src: &Path, dst: &Path) {
    let raw = fs::read(src).expect("read input file");
    let compressed = zstd::bulk::compress(&raw, 19).expect("zstd-19 compress");
    fs::write(dst, &compressed).expect("write compressed file");
    println!(
        "{}",
        json!({
            "raw_bytes": raw.len(),
            "raw_sha256": sha256_hex(&raw),
            "zst_bytes": compressed.len(),
            "zst_sha256": sha256_hex(&compressed),
        })
    );
}

fn cmd_inspect(src: &Path, allow_door: bool) {
    let raw = fs::read(src).expect("read wasm file");
    let mut cfg = Config::new();
    cfg.wasm_exceptions(true);
    cfg.wasm_gc(false);
    let engine = Engine::new(&cfg).expect("create wasmtime engine");
    let module = Module::new(&engine, &raw).expect("compile wasm module");
    let validation = validate_imports(&module, allow_door);
    let imports: Vec<String> = module
        .imports()
        .map(|imp| format!("{}::{}", imp.module(), imp.name()))
        .collect();
    let exports: Vec<String> = module.exports().map(|exp| exp.name().to_string()).collect();
    let has_host_alloc = exports.iter().any(|e| e == "host_alloc");
    let has_door_import = imports.iter().any(|i| i == "wasiverse_host::call");
    let has_legacy_door = imports.iter().any(|i| i == "host::call");
    let valid = validation.is_ok();
    let error = validation.err().map(|e| e.to_string());
    println!(
        "{}",
        json!({
            "size_bytes": raw.len(),
            "sha256": sha256_hex(&raw),
            "valid": valid,
            "error": error,
            "import_count": imports.len(),
            "imports": imports,
            "has_host_alloc": has_host_alloc,
            "has_door_import": has_door_import,
            "has_legacy_door": has_legacy_door,
        })
    );
    if !valid {
        std::process::exit(1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("zstd19") if args.len() == 4 => {
            cmd_zstd19(Path::new(&args[2]), Path::new(&args[3]));
        }
        Some("inspect") if args.len() == 4 => {
            let allow_door = match args[3].as_str() {
                "true" => true,
                "false" => false,
                other => panic!("expected true/false, got {other}"),
            };
            cmd_inspect(Path::new(&args[2]), allow_door);
        }
        _ => {
            eprintln!("Usage: guest_tool zstd19 <in> <out> | inspect <wasm> <true|false>");
            std::process::exit(2);
        }
    }
}
