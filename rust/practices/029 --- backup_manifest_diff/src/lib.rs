//! Diffing two backup manifests. Each manifest lists files with a content hash;
//! comparing an old and a new manifest tells you what was added, removed, and
//! modified, so an incremental backup only copies what actually changed.

use std::collections::HashMap;

/// One file recorded in a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub hash: u64,
}

impl Entry {
    pub fn new(path: &str, hash: u64) -> Self {
        Entry {
            path: path.to_string(),
            hash,
        }
    }
}

/// The changes between two manifests.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub modified: Vec<String>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.modified.is_empty()
    }
}

/// Compute the diff from `old` to `new`. Output paths are sorted so results are
/// stable regardless of manifest order.
pub fn diff(old: &[Entry], new: &[Entry]) -> Diff {
    let old_by_path: HashMap<&str, u64> = old.iter().map(|e| (e.path.as_str(), e.hash)).collect();
    let new_by_path: HashMap<&str, u64> = new.iter().map(|e| (e.path.as_str(), e.hash)).collect();

    let mut added: Vec<String> = new
        .iter()
        .filter(|e| !old_by_path.contains_key(e.path.as_str()))
        .map(|e| e.path.clone())
        .collect();

    let mut removed: Vec<String> = old
        .iter()
        .filter(|e| !new_by_path.contains_key(e.path.as_str()))
        .map(|e| e.path.clone())
        .collect();

    let mut modified: Vec<String> = new
        .iter()
        .filter(|e| matches!(old_by_path.get(e.path.as_str()), Some(&h) if h != e.hash))
        .map(|e| e.path.clone())
        .collect();

    added.sort();
    removed.sort();
    modified.sort();
    Diff {
        added,
        removed,
        modified,
    }
}
