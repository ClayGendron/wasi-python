#![forbid(unsafe_code)]
//! `wasiverse compile` subcommand compiling verified catalog modules or cross-compiling to `--out`.

use crate::args::{
    load_manifest, next_val, resolve_cache_config, resolve_store_dir, validate_cpu_profile,
};
use serde_json::json;
use std::path::{Path, PathBuf};
use wasiverse_core::artifacts::ArtifactStore;
use wasiverse_core::config::PoolConfig;
use wasiverse_core::platform::write_atomic_private_file;
use wasiverse_core::{SandboxEngine, host_target_triple};
use wasiverse_manifest::sha256_hex;

struct CompileOpts {
    program: Option<String>,
    wasm: Option<PathBuf>,
    manifest: Option<PathBuf>,
    dir: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    system_cache: bool,
    cpu_profile: String,
    target: Option<String>,
    out: Option<PathBuf>,
    json: bool,
    help: bool,
}

fn parse_compile_args(args: &[String]) -> Result<CompileOpts, String> {
    let mut opts = CompileOpts {
        program: None,
        wasm: None,
        manifest: None,
        dir: None,
        cache_dir: None,
        system_cache: false,
        cpu_profile: "portable".to_string(),
        target: None,
        out: None,
        json: false,
        help: false,
    };
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "-h" | "--help" => opts.help = true,
            "--system-cache" => opts.system_cache = true,
            "--json" => opts.json = true,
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
            "--target" => opts.target = Some(next_val(args, &mut idx, "--target")?),
            "--out" => opts.out = Some(PathBuf::from(next_val(args, &mut idx, "--out")?)),
            other => return Err(format!("unknown option '{other}' for compile")),
        }
        idx += 1;
    }
    Ok(opts)
}

pub fn cmd_compile(args: &[String]) -> u8 {
    let opts = match parse_compile_args(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    if opts.help {
        eprintln!(
            "Usage: wasiverse compile (--program <name> | --wasm <path>) [--dir <path>] [--cache-dir <path>] [--system-cache] [--cpu-profile portable|native] [--target <triple>] [--out <path>] [--manifest <path>] [--json]"
        );
        return 0;
    }
    if opts.program.is_some() == opts.wasm.is_some() {
        eprintln!("error: specify exactly one of --program <name> or --wasm <path>");
        return 2;
    }
    if let Some(wasm_path) = opts.wasm.as_deref() {
        let Some(out_path) = opts.out.as_deref() else {
            eprintln!(
                "error: --wasm requires explicit --out <path> (arbitrary modules are never written into the guarded cache)"
            );
            return 2;
        };
        return compile_to_out(&opts, wasm_path, out_path);
    }
    compile_catalog_program(&opts)
}

fn compile_catalog_program(opts: &CompileOpts) -> u8 {
    let program_name = opts.program.as_deref().unwrap();
    let (manifest, _) = match load_manifest(opts.manifest.as_deref()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let store_dir = match resolve_store_dir(opts.dir.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let Some(entry) = manifest.resolve_program(program_name).cloned() else {
        eprintln!("error: unknown catalog program '{program_name}'");
        return 2;
    };
    let store = ArtifactStore::new(store_dir, manifest);
    let verified = match store.verify_program_readonly(&entry.name) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let Some(guest) = entry.primary_guest_file().and_then(|p| {
        verified
            .iter()
            .find(|f| f.role == p.role && f.sha256 == p.sha256)
    }) else {
        eprintln!("error: program '{program_name}' has no staged wasm file");
        return 1;
    };
    if let Some(out_path) = opts.out.as_deref() {
        return compile_to_out(opts, &guest.path, out_path);
    }
    let cache_cfg = match resolve_cache_config(opts.cache_dir.as_deref(), opts.system_cache) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let mut pool_cfg = PoolConfig::on_demand();
    pool_cfg.cpu_profile = opts.cpu_profile.clone();
    let engine = match SandboxEngine::new(pool_cfg, cache_cfg) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("error: engine init failed: {e}");
            return 1;
        }
    };
    if let Err(e) = engine.load_or_compile_wasm_file(&guest.path, Some(&guest.sha256)) {
        eprintln!("error: compile failed: {e}");
        return 1;
    }
    let compat = engine.module_cache().engine_compat_hash();
    if opts.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "program": program_name,
                "guest_sha256": guest.sha256,
                "cpu_profile": opts.cpu_profile,
                "engine_compat_hash": compat,
                "cache_dir": engine.module_cache().cache_dir(),
            }))
            .unwrap()
        );
    } else {
        println!("compiled {program_name} into cache (compat={compat})");
    }
    0
}

fn compile_to_out(opts: &CompileOpts, wasm_path: &Path, out_path: &Path) -> u8 {
    let target = match opts.target.as_deref() {
        Some(t) => t.to_string(),
        None => match host_target_triple() {
            Some(t) => t.to_string(),
            None => {
                eprintln!("error: cannot determine target triple; pass --target <triple>");
                return 2;
            }
        },
    };
    let wasm_bytes = match std::fs::read(wasm_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: cannot read '{}': {e}", wasm_path.display());
            return 1;
        }
    };
    let mut pool_cfg = PoolConfig::on_demand();
    pool_cfg.cpu_profile = opts.cpu_profile.clone();
    let cwasm = match SandboxEngine::precompile_for_target(&pool_cfg, &target, &wasm_bytes) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: precompile for '{target}' failed: {e}");
            return 1;
        }
    };
    let compat = match SandboxEngine::engine_compat_hash_for_target(&pool_cfg, &target) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("error: engine_compat_hash failed: {e}");
            return 1;
        }
    };
    if let Err(e) = write_atomic_private_file(out_path, &cwasm) {
        eprintln!("error: writing '{}' failed: {e}", out_path.display());
        return 1;
    }
    let cwasm_sha = sha256_hex(&cwasm);
    if opts.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "out": out_path,
                "target": target,
                "cpu_profile": opts.cpu_profile,
                "size_bytes": cwasm.len(),
                "sha256": cwasm_sha,
                "engine_compat_hash": compat,
            }))
            .unwrap()
        );
    } else {
        println!(
            "wrote {} ({} bytes, sha256={}, compat={})",
            out_path.display(),
            cwasm.len(),
            cwasm_sha,
            compat
        );
    }
    0
}
