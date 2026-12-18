#![forbid(unsafe_code)]
//! A store pinned to a folder of programs this machine built: each file found there by name
//! stands in for the catalogue's pin, a file not found keeps its pin, and every file is still
//! checked against its pin when it is installed.

use std::path::Path;
use tempfile::TempDir;
use wasiverse_catalog::download::DownloadSource;
use wasiverse_catalog::{ArtifactFile, ArtifactStore, CatalogManifest, ProgramEntry, sha256_hex};

fn file(role: &str, local_path: &str, asset_name: &str, content: &[u8]) -> ArtifactFile {
    let mut f = ArtifactFile {
        role: role.into(),
        local_path: local_path.into(),
        asset_name: asset_name.into(),
        sha256: sha256_hex(content),
        size_bytes: content.len() as u64,
        compressed_sha256: None,
        compressed_size_bytes: None,
        platform: None,
        cpu_profile: None,
        engine_compat_hash: None,
        guest_role: None,
    };
    if asset_name.ends_with(".zst") {
        let packed = zstd::encode_all(content, 3).unwrap();
        f.compressed_sha256 = Some(sha256_hex(&packed));
        f.compressed_size_bytes = Some(packed.len() as u64);
    }
    f
}

/// A catalogue of one program, `demo`, pinned to the bytes "pinned …".
fn catalogue() -> CatalogManifest {
    let mut manifest = CatalogManifest::embedded().unwrap();
    let mut demo: ProgramEntry = manifest.resolve_program("awk").unwrap().clone();
    demo.name = "demo".into();
    demo.aliases = Vec::new();
    demo.files = vec![
        file(
            "plain",
            "demo/demo.wasm",
            "demo.wasm.zst",
            b"pinned program",
        ),
        file(
            "notices",
            "demo/demo-notices.zip",
            "demo-notices.zip",
            b"pinned notices",
        ),
    ];
    manifest.programs = vec![demo];
    manifest
}

/// A folder holding `demo`'s files as another build made them: the program's bytes differ from
/// the pin, and its notices are absent.
fn built_folder(dir: &Path) {
    let program = b"this machine's program";
    std::fs::write(dir.join("demo.wasm"), program).unwrap();
    std::fs::write(
        dir.join("demo.wasm.zst"),
        zstd::encode_all(&program[..], 3).unwrap(),
    )
    .unwrap();
}

#[test]
fn a_file_found_in_the_folder_is_pinned_to_its_bytes_and_one_not_found_keeps_its_pin() {
    let built = TempDir::new().unwrap();
    built_folder(built.path());
    let store = TempDir::new().unwrap();
    let pinned = ArtifactStore::new(store.path().to_path_buf(), catalogue());
    let ours = pinned.clone().pinned_to_folder(built.path());

    let before = &pinned.manifest().programs[0].files;
    let after = &ours.manifest().programs[0].files;
    let program = b"this machine's program";
    let packed = std::fs::read(built.path().join("demo.wasm.zst")).unwrap();
    assert_eq!(after[0].sha256, sha256_hex(program));
    assert_eq!(after[0].size_bytes, program.len() as u64);
    assert_eq!(after[0].compressed_sha256, Some(sha256_hex(&packed)));
    assert_eq!(after[0].compressed_size_bytes, Some(packed.len() as u64));
    assert_eq!(after[1], before[1]);
    assert_ne!(after[0].sha256, before[0].sha256);
}

#[test]
fn a_store_installs_the_built_file_only_once_pinned_to_its_folder() {
    let built = TempDir::new().unwrap();
    built_folder(built.path());
    std::fs::write(built.path().join("demo-notices.zip"), b"pinned notices").unwrap();

    let refusing = TempDir::new().unwrap();
    let pinned = ArtifactStore::new(refusing.path().to_path_buf(), catalogue());
    let err = pinned
        .download_program_from(
            "demo",
            DownloadSource::Folder(built.path()),
            None,
            "portable",
            &mut |_, _| {},
        )
        .unwrap_err();
    assert!(err.to_string().contains("mismatch"), "{err}");

    let accepting = TempDir::new().unwrap();
    let ours = ArtifactStore::new(accepting.path().to_path_buf(), catalogue())
        .pinned_to_folder(built.path());
    let files = ours
        .download_program_from(
            "demo",
            DownloadSource::Folder(built.path()),
            None,
            "portable",
            &mut |_, _| {},
        )
        .unwrap();
    assert_eq!(files.len(), 2);
    ours.verify_program_readonly("demo").unwrap();
    // The store pinned to the catalogue still refuses the file it did not pin.
    let strict = ArtifactStore::new(accepting.path().to_path_buf(), catalogue());
    assert!(strict.verify_program_readonly("demo").is_err());
}
