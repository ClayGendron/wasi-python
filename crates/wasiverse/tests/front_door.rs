#![forbid(unsafe_code)]
//! The library's front door on a store made for each check: the catalogue's eleven fields, the
//! manuals, an unknown name, a program not downloaded, and two runs that need what a build
//! staged, so they are ignored by default: jq installed from the guests under `build/guests`, and
//! Python from the set under `build/artifacts`. `cargo test -- --ignored` runs them, and fails
//! where their files are absent.

use std::path::{Path, PathBuf};
use tempfile::TempDir;
use wasiverse::{Cache, Error, RunOptions, Wasiverse, WasiverseOptions};
use wasiverse_catalog::download::DownloadSource;
use wasiverse_manifest::CatalogManifest;

fn front_door(store: &Path) -> Wasiverse {
    Wasiverse::with_options(WasiverseOptions {
        store_dir: Some(store.to_path_buf()),
        cache: Cache::Folder(repo_root().join("build").join("wasiverse-test-cache")),
        ..WasiverseOptions::default()
    })
    .unwrap()
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

#[test]
fn the_catalogue_lists_every_program_by_tier_with_its_fields() {
    let store = TempDir::new().unwrap();
    let wv = front_door(store.path());
    let programs = wv.catalog();
    let manifest = CatalogManifest::embedded().unwrap();
    assert_eq!(programs.len(), manifest.programs.len());
    let tier = |name: &str| {
        manifest
            .programs
            .iter()
            .find(|e| e.name == name)
            .unwrap()
            .tier
    };
    let order: Vec<(u8, String)> = programs
        .iter()
        .map(|p| (tier(&p.name), p.name.clone()))
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted);
    for p in &programs {
        let entry = manifest.programs.iter().find(|e| e.name == p.name).unwrap();
        let from_entry = (
            &entry.aliases,
            &entry.version,
            &entry.licence,
            &entry.description,
            entry.supports_sessions,
            entry.supports_snapshots,
            entry.has_host_door,
            entry.name == "python",
        );
        let listed = (
            &p.aliases,
            &p.version,
            &p.licence,
            &p.description,
            p.sessions,
            p.snapshots,
            p.tools,
            p.packages,
        );
        assert_eq!(listed, from_entry, "{}", p.name);
        assert!(!p.installed, "{}", p.name);
    }
    let jq = programs.iter().find(|p| p.name == "jq").unwrap();
    assert_eq!(jq.aliases, vec!["jaq".to_string()]);
    assert!(!jq.sessions && !jq.tools && !jq.packages);
    assert!(!jq.installed);
    let python = programs.iter().find(|p| p.name == "python").unwrap();
    assert!(python.tools && python.sessions && python.snapshots && python.packages);
}

#[test]
fn a_manual_is_found_by_any_name_the_program_answers_to() {
    let store = TempDir::new().unwrap();
    let wv = front_door(store.path());
    let jq = wv.manual("jq").unwrap();
    assert_eq!(wv.manual("jaq"), Some(jq));
    assert!(jq.starts_with("NAME\n"));
    assert_eq!(wv.manual("nosuch"), None);
}

#[test]
fn an_unknown_name_and_an_empty_download_are_refused_naming_the_catalogue() {
    let store = TempDir::new().unwrap();
    let wv = front_door(store.path());
    let err = wv.run("nosuch", &[], RunOptions::default()).unwrap_err();
    let Error::UnknownProgram {
        ref name,
        ref known,
        ..
    } = err
    else {
        panic!("expected an unknown program, got {err}");
    };
    assert_eq!(name, "nosuch");
    assert!(known.contains(&"jq".to_string()));
    assert!(err.to_string().contains("jq"), "{err}");
    let err = wv.download(&[]).unwrap_err();
    assert!(matches!(err, Error::UnknownProgram { ref name, .. } if name.is_empty()));
}

/// A download installs a compiled module only where it may keep one: the built-in catalogue's
/// with a cache folder, never with the cache off, and another catalogue's only when the caller
/// allowed it.
#[test]
#[cfg(feature = "download")]
fn a_download_keeps_compiled_modules_only_in_a_cache_folder() {
    let store = TempDir::new().unwrap();
    let with_folder = front_door(store.path());
    assert!(wasiverse::internal::precompiled_cache(&with_folder).is_some());
    let cache_off = Wasiverse::with_options(WasiverseOptions {
        store_dir: Some(store.path().to_path_buf()),
        cache: Cache::Off,
        ..WasiverseOptions::default()
    })
    .unwrap();
    assert!(wasiverse::internal::precompiled_cache(&cache_off).is_none());
}

#[test]
fn a_program_not_downloaded_is_not_run_and_says_how_to_get_it() {
    let store = TempDir::new().unwrap();
    let wv = front_door(store.path());
    let err = wv
        .run("jaq", &["-n", "1"], RunOptions::default())
        .unwrap_err();
    assert!(matches!(err, Error::NotInstalled { ref program } if program == "jq"));
    assert!(err.to_string().contains("wasiverse download jq"), "{err}");
    assert_eq!(std::fs::read_dir(store.path()).unwrap().count(), 0);
    // What `fn main() -> Result<(), wasiverse::Error>` prints when it returns this error.
    assert_eq!(
        format!("Error: {err:?}"),
        "Error: jq is not downloaded; run 'wasiverse download jq' first [NotInstalled]"
    );
}

#[test]
#[ignore = "needs the jq guest under build/guests; run with --ignored where it is built"]
fn jq_installed_from_a_folder_runs_by_name_and_by_alias() {
    let guests = repo_root().join("build").join("guests");
    for file in ["jq.wasm.zst", "jq-notices.zip"] {
        assert!(
            guests.join(file).is_file(),
            "build/guests/{file} is absent: build the jq guest first"
        );
    }
    let store = TempDir::new().unwrap();
    let wv = front_door(store.path());
    wasiverse::internal::store(&wv)
        .download_program_from(
            "jq",
            DownloadSource::Folder(&guests),
            None,
            "portable",
            &mut |_, _| {},
        )
        .unwrap();
    let done = wv
        .run("jq", &["-n", "[1,2]|add"], RunOptions::default())
        .unwrap();
    assert_eq!(
        (done.exit_code, done.stdout.as_slice()),
        (Some(0), &b"3\n"[..])
    );
    let opts = RunOptions {
        stdin: b"{\"a\":1}".to_vec(),
        ..RunOptions::default()
    };
    let done = wv.run("jaq", &[".a"], opts).unwrap();
    assert_eq!(
        (done.exit_code, done.stdout.as_slice()),
        (Some(0), &b"1\n"[..])
    );
    assert!(wv.catalog().iter().any(|p| p.name == "jq" && p.installed));
}

/// The name under `build/artifacts` of a Python release file.
fn staged_python_name(asset: &str) -> &str {
    match asset.strip_prefix("python-") {
        Some(rest @ ("MANIFEST" | "SHA256SUMS")) => rest,
        _ => asset,
    }
}

#[test]
#[ignore = "needs the Python set under build/artifacts and compiles it; run with --ignored, in \
            release, where the set is staged"]
fn python_from_the_staged_set_runs_by_name() {
    let staged = repo_root().join("build").join("artifacts");
    let store = TempDir::new().unwrap();
    let wv = front_door(store.path());
    let manifest = CatalogManifest::embedded().unwrap();
    let entry = manifest.resolve_program("python").unwrap();
    for file in entry.files.iter().filter(|f| f.role != "cwasm") {
        let from = staged.join(staged_python_name(&file.asset_name));
        assert!(
            from.is_file(),
            "{} is absent: stage the Python set first",
            from.display()
        );
        let to = wasiverse::internal::store(&wv).local_path_for(entry, file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        // A hard link where the file system allows one, else a copy: no symbolic link.
        if std::fs::hard_link(&from, &to).is_err() {
            std::fs::copy(&from, &to).unwrap();
        }
    }
    let done = wv
        .run("python", &["-c", "print(6 * 7)"], RunOptions::default())
        .unwrap();
    assert_eq!(
        (
            done.exit_code,
            done.stdout.as_slice(),
            done.stderr.as_slice()
        ),
        (Some(0), &b"42\n"[..], &b""[..])
    );
    assert!(
        wv.catalog()
            .iter()
            .any(|p| p.name == "python" && p.installed)
    );
}

#[test]
fn a_module_that_imports_the_door_starts_with_no_host_only_when_allowed() {
    let store = TempDir::new().unwrap();
    let wv = front_door(store.path());
    let wasm = wat::parse_file(repo_root().join("conformance/fixtures/host_door.wat")).unwrap();
    let refused = wv
        .run_wasm(&wasm, &["door"], RunOptions::default())
        .unwrap_err();
    assert!(
        refused.to_string().contains("wasiverse_host::call"),
        "{refused}"
    );
    let allowed = RunOptions {
        allow_host_door: true,
        ..RunOptions::default()
    };
    let done = wv.run_wasm(&wasm, &["door"], allowed).unwrap();
    assert_eq!(done.stdout, b"NO_HOST");
    let refused = wv
        .run(
            "jq",
            &["."],
            RunOptions {
                allow_host_door: true,
                ..RunOptions::default()
            },
        )
        .unwrap_err();
    assert!(refused.to_string().contains("allow_host_door"), "{refused}");
}
