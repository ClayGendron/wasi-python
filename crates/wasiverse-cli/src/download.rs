#![forbid(unsafe_code)]
//! `wasiverse download` subcommand enforcing pinned SHA-256 verification and read-only fast-path.

use crate::args::{
    custom_manifest_allows_cwasm, load_manifest, next_val, resolve_cache_config,
    resolve_selected_programs, resolve_store_dir, validate_cpu_profile,
};
use crate::catalog::print_catalog_table;
use serde_json::json;
use std::path::PathBuf;
use wasiverse_core::SandboxEngine;
use wasiverse_core::artifacts::ArtifactStore;
use wasiverse_core::config::PoolConfig;

struct DownloadOpts {
    programs: Option<String>,
    all: bool,
    dir: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    system_cache: bool,
    compile: bool,
    cpu_profile: String,
    base_url: Option<String>,
    manifest: Option<PathBuf>,
    allow_unattested_test_manifest: bool,
    json: bool,
    help: bool,
}

fn parse_download_args(args: &[String]) -> Result<DownloadOpts, String> {
    let mut opts = DownloadOpts {
        programs: None,
        all: false,
        dir: None,
        cache_dir: None,
        system_cache: false,
        compile: false,
        cpu_profile: "portable".to_string(),
        base_url: None,
        manifest: None,
        allow_unattested_test_manifest: false,
        json: false,
        help: false,
    };
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "-h" | "--help" => opts.help = true,
            "--all" => opts.all = true,
            "--system-cache" => opts.system_cache = true,
            "--compile" => opts.compile = true,
            "--allow-unattested-test-manifest" => opts.allow_unattested_test_manifest = true,
            "--json" => opts.json = true,
            "--programs" => opts.programs = Some(next_val(args, &mut idx, "--programs")?),
            "--dir" => opts.dir = Some(PathBuf::from(next_val(args, &mut idx, "--dir")?)),
            "--cache-dir" => {
                opts.cache_dir = Some(PathBuf::from(next_val(args, &mut idx, "--cache-dir")?))
            }
            "--cpu-profile" => {
                opts.cpu_profile =
                    validate_cpu_profile(&next_val(args, &mut idx, "--cpu-profile")?)?
            }
            "--base-url" => opts.base_url = Some(next_val(args, &mut idx, "--base-url")?),
            "--manifest" => {
                opts.manifest = Some(PathBuf::from(next_val(args, &mut idx, "--manifest")?))
            }
            other => return Err(format!("unknown option '{other}' for download")),
        }
        idx += 1;
    }
    Ok(opts)
}

pub fn cmd_download(args: &[String]) -> u8 {
    let opts = match parse_download_args(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    if opts.help {
        eprintln!(
            "Usage: wasiverse download (--programs <csv> | --all) [--dir <path>] [--cache-dir <path>] [--system-cache] [--compile] [--cpu-profile portable|native] [--base-url <url>] [--manifest <path>] [--allow-unattested-test-manifest] [--json]"
        );
        return 0;
    }
    let (manifest, is_custom_manifest) = match load_manifest(opts.manifest.as_deref()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    if opts.programs.is_none() && !opts.all {
        eprintln!("Specify --programs <csv> or --all to download from the catalog:\n");
        print_catalog_table(&manifest, true);
        return 2;
    }
    run_download(opts, manifest, is_custom_manifest)
}

fn run_download(
    opts: DownloadOpts,
    manifest: wasiverse_manifest::CatalogManifest,
    is_custom_manifest: bool,
) -> u8 {
    let selected = match resolve_selected_programs(&manifest, opts.programs.as_deref(), opts.all) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    let allow_cwasm = if is_custom_manifest {
        match custom_manifest_allows_cwasm(
            opts.cache_dir.as_deref(),
            opts.system_cache,
            opts.allow_unattested_test_manifest,
        ) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("error: {e}");
                return 2;
            }
        }
    } else {
        true
    };
    let store_dir = match resolve_store_dir(opts.dir.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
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
    let store = ArtifactStore::new(store_dir, manifest);
    execute_downloads(&opts, &selected, &store, &engine, allow_cwasm)
}

fn execute_downloads(
    opts: &DownloadOpts,
    selected: &[String],
    store: &ArtifactStore,
    engine: &SandboxEngine,
    allow_cwasm: bool,
) -> u8 {
    let cache_opt = if allow_cwasm {
        Some(engine.module_cache())
    } else {
        None
    };
    let mut rows = Vec::new();
    for name in selected {
        let verified = match store.download_program(
            name,
            opts.base_url.as_deref(),
            cache_opt,
            &opts.cpu_profile,
        ) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("error: download '{name}' failed: {e}");
                return 1;
            }
        };
        if opts.compile {
            for vf in &verified {
                if matches!(vf.role.as_str(), "snapshot" | "plain" | "reactor" | "wasm")
                    && let Err(e) = engine.load_or_compile_wasm_file(&vf.path, Some(&vf.sha256))
                {
                    eprintln!("error: compile '{}' failed: {e}", vf.path.display());
                    return 1;
                }
            }
        }
        rows.push(json!({
            "program": name,
            "files": verified.iter().map(|vf| json!({
                "role": vf.role,
                "path": vf.path,
                "sha256": vf.sha256,
                "size_bytes": vf.size_bytes,
            })).collect::<Vec<_>>(),
        }));
    }
    if opts.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "downloaded": rows })).unwrap()
        );
    } else {
        for name in selected {
            println!("verified {name}");
        }
    }
    0
}
