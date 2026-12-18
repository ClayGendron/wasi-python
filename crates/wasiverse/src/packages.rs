#![forbid(unsafe_code)]
//! `wasiverse packages <program>`: list the packages a program carries without starting a guest.
//! Only Python has a listing: its packages are read from the `.dist-info` folders of its
//! standard-library zip.

use crate::args::{load_manifest, next_val, resolve_store_dir};
use crate::output::{self, errln, outln};
use serde_json::json;
use std::io::Read;
use std::path::PathBuf;
use wasiverse_core::artifacts::ArtifactStore;

const USAGE: &str =
    "Usage: wasiverse packages <program> [--json] [--dir <path>] [--manifest <path>]";

/// The one program whose files carry a package listing.
const LISTED: &str = "python";

/// The most bytes one `.dist-info` member may hold.
const MEMBER_BYTES: u64 = 1 << 20;

#[derive(Debug, PartialEq, Eq)]
struct Package {
    name: String,
    version: String,
    imports: Vec<String>,
}

pub fn cmd_packages(args: &[String]) -> u8 {
    let mut json_mode = false;
    let mut dir: Option<PathBuf> = None;
    let mut manifest_path: Option<PathBuf> = None;
    let mut program: Option<&str> = None;
    let mut idx = 0;
    while idx < args.len() {
        let parsed = match args[idx].as_str() {
            "-h" | "--help" => return output::out_line(USAGE).err().unwrap_or(0),
            "--json" => {
                json_mode = true;
                Ok(())
            }
            "--dir" => next_val(args, &mut idx, "--dir").map(|v| dir = Some(PathBuf::from(v))),
            "--manifest" => next_val(args, &mut idx, "--manifest")
                .map(|v| manifest_path = Some(PathBuf::from(v))),
            word if !word.starts_with('-') && program.is_none() => {
                program = Some(word);
                Ok(())
            }
            word if !word.starts_with('-') => {
                Err(format!("unexpected argument '{word}' for packages"))
            }
            other => Err(format!("unknown option '{other}' for packages")),
        };
        if let Err(e) = parsed {
            errln!("error: {e}\n{USAGE}");
            return 2;
        }
        idx += 1;
    }
    let Some(program) = program else {
        errln!("{USAGE}");
        return 2;
    };
    let found = match load_and_list(program, dir, manifest_path) {
        Ok(found) => found,
        Err((code, message)) => {
            errln!("error: {message}");
            return code;
        }
    };
    let written = if json_mode {
        let rows: Vec<_> = found
            .iter()
            .map(|p| json!({"name": p.name, "version": p.version, "imports": p.imports}))
            .collect();
        outln!("{}", json!({ "packages": rows }))
    } else {
        let mut text = String::new();
        for p in &found {
            text.push_str(&format!("{} {}", p.name, p.version));
            if !p.imports.is_empty() {
                text.push_str(&format!(" (import {})", p.imports.join(", ")));
            }
            text.push('\n');
        }
        output::out(text.as_bytes())
    };
    written.err().unwrap_or(0)
}

fn load_and_list(
    program: &str,
    dir: Option<PathBuf>,
    manifest_path: Option<PathBuf>,
) -> Result<Vec<Package>, (u8, String)> {
    let (manifest, _) = load_manifest(manifest_path.as_deref()).map_err(|e| (1, e))?;
    check_listed(&manifest, program).map_err(|e| (2, e))?;
    let store = ArtifactStore::new(
        resolve_store_dir(dir.as_deref()).map_err(|e| (1, e))?,
        manifest,
    );
    let verified = store.verify_program_readonly("python").map_err(|e| {
        (
            3,
            format!("the Python set is not downloaded ({e}); run 'wasiverse download python'"),
        )
    })?;
    let stdlib = verified
        .iter()
        .find(|f| f.role == "stdlib")
        .ok_or_else(|| (1, "the Python set has no standard-library zip".to_string()))?;
    let file = std::fs::File::open(&stdlib.path)
        .map_err(|e| (1, format!("{} cannot be read ({e})", stdlib.path.display())))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| (1, format!("{} cannot be read ({e})", stdlib.path.display())))?;
    list_packages(&mut zip).map_err(|e| (1, format!("{}: {e}", stdlib.path.display())))
}

/// Refuse a name the catalogue does not hold, and a program that keeps no package listing.
fn check_listed(
    manifest: &wasiverse_manifest::CatalogManifest,
    program: &str,
) -> Result<(), String> {
    let names = manifest.alias_map();
    match names.get(program) {
        None => {
            let known: Vec<&str> = names.keys().copied().collect();
            Err(format!(
                "unknown name '{program}'; known names: {}",
                known.join(", ")
            ))
        }
        Some(&canonical) if canonical != LISTED => Err(format!(
            "'{program}' has no package listing; only '{LISTED}' has one today"
        )),
        Some(_) => Ok(()),
    }
}

fn list_packages<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
) -> Result<Vec<Package>, String> {
    let mut folders: Vec<String> = Vec::new();
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        if let Some((top, _)) = entry.name().split_once('/')
            && top.ends_with(".dist-info")
        {
            if entry.size() > MEMBER_BYTES {
                return Err(format!(
                    "{} holds {} bytes, over 1 MiB",
                    entry.name(),
                    entry.size()
                ));
            }
            if !folders.iter().any(|f| f == top) {
                folders.push(top.to_string());
            }
        }
    }
    folders.sort();
    let mut found = Vec::new();
    for folder in &folders {
        let metadata = read_member(zip, &format!("{folder}/METADATA"))?
            .ok_or_else(|| format!("{folder} has no METADATA"))?;
        let name = header(&metadata, "Name");
        let version = header(&metadata, "Version");
        let (Some(name), Some(version)) = (name, version) else {
            return Err(format!(
                "{folder} has no Name or no Version in its METADATA"
            ));
        };
        let top_level = read_member(zip, &format!("{folder}/top_level.txt"))?.unwrap_or_default();
        let mut imports: Vec<String> = top_level.split_whitespace().map(str::to_string).collect();
        imports.sort();
        imports.dedup();
        for text in std::iter::once(&name)
            .chain([&version])
            .chain(imports.iter())
        {
            if text.chars().any(is_line_breaker) {
                return Err(format!("{folder}: {text:?} holds a control character"));
            }
        }
        found.push(Package {
            name,
            version,
            imports,
        });
    }
    found.sort_by(|a, b| {
        (normalized(&a.name), &a.name, &a.version).cmp(&(normalized(&b.name), &b.name, &b.version))
    });
    Ok(found)
}

fn read_member<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<String>, String> {
    let mut member = match zip.by_name(name) {
        Ok(m) => m,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(format!("{name}: {e}")),
    };
    let mut text = String::new();
    member
        .by_ref()
        .take(MEMBER_BYTES)
        .read_to_string(&mut text)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(Some(text))
}

/// The first value of a header in a METADATA file's header block.
fn header(metadata: &str, key: &str) -> Option<String> {
    metadata
        .lines()
        .take_while(|l| !l.is_empty())
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k.eq_ignore_ascii_case(key)).then(|| v.trim().to_string())
        })
        .filter(|v| !v.is_empty())
}

fn is_line_breaker(c: char) -> bool {
    matches!(c, '\u{00}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{2028}' | '\u{2029}')
}

fn normalized(name: &str) -> String {
    let mut out = String::new();
    let mut last_sep = false;
    for c in name.chars() {
        if matches!(c, '-' | '_' | '.') {
            if !last_sep {
                out.push('-');
            }
            last_sep = true;
        } else {
            out.extend(c.to_lowercase());
            last_sep = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    fn zip_of(members: &[(&str, &str)]) -> zip::ZipArchive<Cursor<Vec<u8>>> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in members {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        zip::ZipArchive::new(w.finish().unwrap()).unwrap()
    }

    #[test]
    fn packages_are_read_from_dist_info_and_sorted_by_normalized_name() {
        let mut zip = zip_of(&[
            (
                "numpy-2.4.0.dist-info/METADATA",
                "Name: numpy\nVersion: 2.4.0\n\nbody",
            ),
            ("numpy-2.4.0.dist-info/top_level.txt", "numpy\n"),
            (
                "Jinja2-3.1.dist-info/METADATA",
                "Metadata-Version: 2.1\nName: Jinja2\nVersion: 3.1\n",
            ),
            ("Jinja2-3.1.dist-info/top_level.txt", "jinja2\n"),
            (
                "typing_extensions-4.dist-info/METADATA",
                "Name: typing_extensions\nVersion: 4\n",
            ),
            ("numpy/__init__.py", ""),
        ]);
        let found = list_packages(&mut zip).unwrap();
        let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Jinja2", "numpy", "typing_extensions"]);
        assert_eq!(found[1].imports, ["numpy"]);
        assert!(found[2].imports.is_empty());
    }

    #[test]
    fn a_dist_info_without_a_version_is_refused() {
        let mut zip = zip_of(&[("x-1.dist-info/METADATA", "Name: x\n")]);
        assert!(list_packages(&mut zip).is_err());
    }
}
