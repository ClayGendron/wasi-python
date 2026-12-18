#![forbid(unsafe_code)]
//! The packages a program carries, read without starting a guest. Only Python has a listing: its
//! packages are read from the `.dist-info` folders of its standard-library zip.

use crate::error::Error;
use std::io::Read;
use wasiverse_catalog::ArtifactStore;
use wasiverse_manifest::CatalogManifest;

/// The one program whose files carry a package listing.
pub(crate) const LISTED: &str = "python";

/// The most bytes one `.dist-info` member may hold.
const MEMBER_BYTES: u64 = 1 << 20;

/// One package a program carries: its name and version as its metadata gives them, and the
/// top-level names it can be imported by, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub imports: Vec<String>,
}

/// The packages `program` (a name or an alias) carries, by name, read from the store without
/// writing. An unknown name and a program with no listing are refused before any file is read;
/// a Python set not in the store is [`Error::NotInstalled`].
pub fn packages(store: &ArtifactStore, program: &str) -> Result<Vec<Package>, Error> {
    check_listed(store.manifest(), program)?;
    let verified = store
        .verify_program_readonly(LISTED)
        .map_err(|_| Error::NotInstalled {
            program: LISTED.to_string(),
        })?;
    let failed = |reason: String| Error::Prepare {
        program: LISTED.to_string(),
        step: crate::PrepareStep::Library,
        reason,
    };
    let stdlib = verified
        .iter()
        .find(|f| f.role == "stdlib")
        .ok_or_else(|| failed("the Python set has no standard-library zip".to_string()))?;
    let shown = stdlib.path.display();
    let file = std::fs::File::open(&stdlib.path)
        .map_err(|e| failed(format!("{shown} cannot be read ({e})")))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| failed(format!("{shown} cannot be read ({e})")))?;
    list_packages(&mut zip).map_err(|e| failed(format!("{shown}: {e}")))
}

/// Refuse a name the catalogue does not hold, and a program that keeps no package listing.
pub fn check_listed(manifest: &CatalogManifest, program: &str) -> Result<(), Error> {
    let names = manifest.alias_map();
    match names.get(program) {
        None => Err(Error::UnknownProgram {
            name: program.to_string(),
            known: names.keys().map(|k| k.to_string()).collect(),
            listed: crate::error::KnownNames::NamesAndAliases,
        }),
        Some(&canonical) if canonical != LISTED => Err(Error::NotSupported {
            program: program.to_string(),
            feature: crate::error::Feature::Packages,
        }),
        Some(_) => Ok(()),
    }
}

pub(crate) fn list_packages<R: Read + std::io::Seek>(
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
