#![forbid(unsafe_code)]
//! `wasiverse catalog` subcommand printing tier-sorted programs, aliases, roles, and sizes, and
//! `wasiverse manual` printing the compiled-in manual of one catalogue name.

use crate::args::{format_bytes, load_manifest, next_val};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use wasiverse_manifest::{CatalogManifest, ExecModel};

pub fn cmd_catalog(args: &[String]) -> u8 {
    let mut json_mode = false;
    let mut manifest_path: Option<PathBuf> = None;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "-h" | "--help" => {
                eprintln!("Usage: wasiverse catalog [--json] [--manifest <path>]");
                return 0;
            }
            "--json" => json_mode = true,
            "--manifest" => match next_val(args, &mut idx, "--manifest") {
                Ok(v) => manifest_path = Some(PathBuf::from(v)),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            other => {
                eprintln!("error: unknown option '{other}' for catalog");
                return 2;
            }
        }
        idx += 1;
    }
    let (manifest, _) = match load_manifest(manifest_path.as_deref()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    if json_mode {
        print_catalog_json(&manifest);
    } else {
        print_catalog_table(&manifest, false);
    }
    0
}

/// Print the tier-sorted catalog table to stdout (or stderr when printing a usage hint).
pub fn print_catalog_table(manifest: &CatalogManifest, to_stderr: bool) {
    let mut lines = Vec::new();
    lines.push(format!(
        "{:<10} {:<4} {:<10} {:<10} {:<10} {:<24} {}",
        "PROGRAM", "TIER", "MODEL", "DOWNLOAD", "UNPACKED", "ALIASES", "ROLES"
    ));
    for p in manifest.programs_by_tier() {
        let model = match p.exec_model {
            ExecModel::Command => "command",
            ExecModel::Reactor => "reactor",
        };
        let dl = format_bytes(p.total_download_bytes());
        let unp = format_bytes(p.total_unpacked_bytes());
        let aliases = if p.aliases.is_empty() {
            "-".to_string()
        } else {
            p.aliases.join(",")
        };
        let mut roles: Vec<&str> = p.files.iter().map(|f| f.role.as_str()).collect();
        roles.sort_unstable();
        roles.dedup();
        let role_str = if roles.is_empty() {
            "-".to_string()
        } else {
            roles.join(",")
        };
        lines.push(format!(
            "{:<10} {:<4} {:<10} {:<10} {:<10} {:<24} {}",
            p.name, p.tier, model, dl, unp, aliases, role_str
        ));
    }
    let body = lines.join("\n");
    if to_stderr {
        eprintln!("{body}");
    } else {
        println!("{body}");
    }
}

fn print_catalog_json(manifest: &CatalogManifest) {
    let items: Vec<serde_json::Value> = manifest
        .programs_by_tier()
        .into_iter()
        .map(|p| {
            let mut roles: Vec<&str> = p.files.iter().map(|f| f.role.as_str()).collect();
            roles.sort_unstable();
            roles.dedup();
            json!({
                "name": p.name,
                "tier": p.tier,
                "version": p.version,
                "licence": p.licence,
                "exec_model": match p.exec_model {
                    ExecModel::Command => "command",
                    ExecModel::Reactor => "reactor",
                },
                "aliases": p.aliases,
                "roles": roles,
                "download_bytes": p.total_download_bytes(),
                "unpacked_bytes": p.total_unpacked_bytes(),
                "has_host_door": p.has_host_door,
                "supports_sessions": p.supports_sessions,
                "supports_snapshots": p.supports_snapshots,
                "description": p.description,
            })
        })
        .collect();
    let payload = json!({
        "schema_version": manifest.schema_version,
        "release_tag": manifest.release_tag,
        "wasmtime_version": manifest.wasmtime_version,
        "programs": items,
    });
    println!("{}", serde_json::to_string_pretty(&payload).unwrap());
}

/// Print the manual of any catalogue name; an unknown name lists every name and exits 2.
pub fn cmd_manual(args: &[String]) -> u8 {
    let name = match args {
        [flag] if flag == "-h" || flag == "--help" => {
            eprintln!("Usage: wasiverse manual <name>");
            return 0;
        }
        [name] => name.as_str(),
        _ => {
            eprintln!("Usage: wasiverse manual <name>");
            return 2;
        }
    };
    let manifest = match CatalogManifest::embedded() {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: failed to parse embedded manifest: {e}");
            return 1;
        }
    };
    match manifest.manual(name) {
        Some(text) => {
            let mut out = std::io::stdout().lock();
            if out
                .write_all(text.as_bytes())
                .and_then(|()| out.flush())
                .is_err()
            {
                return 1;
            }
            0
        }
        None => {
            let names: Vec<&str> = manifest.alias_map().keys().copied().collect();
            eprintln!(
                "error: unknown name '{name}'; known names: {}",
                names.join(", ")
            );
            2
        }
    }
}
