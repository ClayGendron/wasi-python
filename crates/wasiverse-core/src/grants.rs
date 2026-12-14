#![forbid(unsafe_code)]
//! Host grant judge enforcing OS file-identity overlap refusal across every computable user
//! cache directory, artifact store directory, active snapshot directory, and missing-ancestor
//! protected directory.

use crate::config::HostGrant;
use crate::error::CoreError;
use crate::platform::{FileIdentity, WalkedPath, all_computable_cache_dirs, walk_host_path};
use crate::process::process;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Protected host directory entry with its walked identity chain and optional missing suffix.
#[derive(Debug, Clone)]
pub struct ProtectedDir {
    pub label: String,
    pub path: PathBuf,
    pub walked: WalkedPath,
}

/// RAII guard unregistering active writable grant identities from `ProcessState` when a call ends.
pub struct ActiveGrantGuard {
    writable_ids: Vec<FileIdentity>,
}

impl Drop for ActiveGrantGuard {
    fn drop(&mut self) {
        if let Ok(mut reg) = process().live_dirs.lock() {
            for id in &self.writable_ids {
                reg.unregister_writable(*id);
            }
        }
    }
}

/// Context of protected host directories that no writable guest grant may overlap (at, inside,
/// or above — including missing ancestors that a guest could mkdir and populate).
#[derive(Debug, Clone, Default)]
pub struct GrantJudgeContext {
    pub explicit_cache_dir: Option<PathBuf>,
    pub artifacts_dirs: Vec<PathBuf>,
    pub snapshot_dirs: Vec<PathBuf>,
    pub extra_protected_dirs: Vec<(String, PathBuf)>,
}

/// Validate host grants and register writable grant identities for the lifetime of the returned guard.
///
/// Even when `ctx.explicit_cache_dir` is `None`, EVERY cache directory computable by this user's
/// processes (`$WASIVERSE_CACHE`, platform defaults, and passwd-database homes) is judged so a
/// guest given a writable grant cannot plant a `.cwasm` file loaded by a subsequent process.
pub fn judge_host_grants(
    grants: &[HostGrant],
    ctx: &GrantJudgeContext,
) -> Result<ActiveGrantGuard, CoreError> {
    let mut protected: Vec<ProtectedDir> = Vec::new();

    let mut push_protected = |label: String, path: PathBuf| -> Result<(), CoreError> {
        match walk_host_path(&path, false, true) {
            Ok(walked) => {
                protected.push(ProtectedDir {
                    label,
                    path,
                    walked,
                });
                Ok(())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::InvalidGrant(format!(
                "cannot verify protected directory {label}: {e}"
            ))),
        }
    };

    for cache_path in all_computable_cache_dirs(ctx.explicit_cache_dir.as_deref()) {
        let label = format!("the module cache ({})", cache_path.display());
        push_protected(label, cache_path)?;
    }

    for art in &ctx.artifacts_dirs {
        let label = format!("the runtime artifacts directory ({})", art.display());
        push_protected(label, art.clone())?;
    }

    for snap in &ctx.snapshot_dirs {
        let label = format!("the snapshot directory ({})", snap.display());
        push_protected(label, snap.clone())?;
    }

    for (label, p) in &ctx.extra_protected_dirs {
        push_protected(label.clone(), p.clone())?;
    }

    let active_snapshot_chains: Vec<(FileIdentity, Vec<FileIdentity>)> = process()
        .live_dirs
        .lock()
        .map(|reg| reg.active_snapshot_chains())
        .unwrap_or_default();

    let mut writable_ids = Vec::new();
    for grant in grants {
        let walked = walk_host_path(&grant.host_path, true, false).map_err(|e| {
            CoreError::InvalidGrant(format!(
                "grant '{}' -> '{}': {e}",
                grant.host_path.display(),
                grant.guest_path
            ))
        })?;
        if !walked.existing_path.is_dir() {
            return Err(CoreError::InvalidGrant(format!(
                "grant '{}' is not a directory",
                grant.host_path.display()
            )));
        }
        if !grant.writable {
            continue;
        }

        let grant_id = walked.chain[0];
        let grant_ancestors: BTreeSet<FileIdentity> = walked.chain.iter().copied().collect();

        // Overlap in EITHER direction:
        // - grant is at or inside an active snapshot dir (`grant_ancestors` contains snapshot leaf)
        // - grant is above an active snapshot dir (`snap_chain` contains `grant_id`)
        if active_snapshot_chains
            .iter()
            .any(|(snap_leaf, snap_chain)| {
                grant_ancestors.contains(snap_leaf) || snap_chain.contains(&grant_id)
            })
        {
            return Err(CoreError::InvalidGrant(format!(
                "writable grant '{}' overlaps an active snapshot directory",
                grant.host_path.display()
            )));
        }

        for prot in &protected {
            if paths_overlap(&walked, &prot.walked) {
                return Err(CoreError::InvalidGrant(format!(
                    "writable grant '{}' overlaps {}",
                    grant.host_path.display(),
                    prot.label
                )));
            }
        }
        writable_ids.push(grant_id);
    }

    if let Ok(mut reg) = process().live_dirs.lock() {
        for id in &writable_ids {
            reg.register_writable(*id);
        }
    }

    Ok(ActiveGrantGuard { writable_ids })
}

/// Judge a single snapshot directory against active writable grants and register it while active.
pub fn check_snapshot_dir_against_writable_grants(
    snapshot_dir: &Path,
) -> Result<SnapshotDirGuard, CoreError> {
    let walked = walk_host_path(snapshot_dir, true, true).map_err(|e| {
        CoreError::SnapshotMismatch(format!(
            "cannot verify snapshot directory '{}': {e}",
            snapshot_dir.display()
        ))
    })?;
    let snap_chain: BTreeSet<FileIdentity> = walked.chain.iter().copied().collect();
    let mut reg = process().live_dirs.lock().unwrap();
    for wid in reg.active_writable_ids() {
        if snap_chain.contains(&wid) {
            return Err(CoreError::InvalidGrant(format!(
                "snapshot directory '{}' overlaps an active writable guest grant",
                snapshot_dir.display()
            )));
        }
    }
    let dir_id = walked.chain[0];
    reg.register_snapshot_dir(dir_id, walked.chain);
    Ok(SnapshotDirGuard { dir_id })
}

/// RAII guard unregistering an active snapshot directory on drop.
pub struct SnapshotDirGuard {
    dir_id: FileIdentity,
}

impl Drop for SnapshotDirGuard {
    fn drop(&mut self) {
        if let Ok(mut reg) = process().live_dirs.lock() {
            reg.unregister_snapshot_dir(self.dir_id);
        }
    }
}

/// Determine whether a writable grant (`grant`) overlaps a protected directory (`protected`),
/// including:
/// 1. `grant` is the same directory as `protected`, or sits inside `protected` (`protected`'s leaf
///    identity appears in `grant.chain`), when `protected` exists.
/// 2. `grant` is an ancestor of `protected` (`grant`'s leaf identity appears in `protected.chain`),
///    including when `protected` does not yet exist on disk (`protected.missing` non-empty) so a
///    writable guest could create the missing directory tree.
/// 3. Case-folded suffix overlap when both share a missing ancestor.
fn paths_overlap(grant: &WalkedPath, protected: &WalkedPath) -> bool {
    let Some(&grant_leaf) = grant.chain.first() else {
        return false;
    };
    let Some(&prot_leaf) = protected.chain.first() else {
        return false;
    };

    // Case 1: grant is at or above protected's deepest existing ancestor (so guest can reach or create protected).
    if protected.chain.contains(&grant_leaf) {
        return true;
    }

    // Case 2: protected exists fully and is an ancestor of grant (grant sits inside protected).
    if protected.missing.is_empty() && grant.chain.contains(&prot_leaf) {
        return true;
    }

    // Case 3: protected has a missing tail; check case-folded prefix match under same existing parent.
    if !protected.missing.is_empty() && grant.chain.contains(&prot_leaf) {
        let prot_first = protected.missing[0].to_lowercase();
        if let Ok(rel) = grant.existing_path.strip_prefix(&protected.existing_path)
            && let Some(first_comp) = rel.components().next()
            && first_comp.as_os_str().to_string_lossy().to_lowercase() == prot_first
        {
            return true;
        }
    }

    false
}
