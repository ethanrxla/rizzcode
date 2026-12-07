//! The test guard: agents can't edit, skip or delete an existing test to get
//! green. Test files are hashed into a lock; changes to locked files go
//! through the change flow.

use crate::gates::{GateDecision, Refusal};
use crate::paths::{PathClass, PathPolicy};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// `rizzcode/tests.lock.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestLock {
    pub spec_revision: u32,
    /// Root-relative path with `/` separators -> lowercase hex SHA-256 of the
    /// file's bytes. Covers every `Test` and `TestConfig` file except the lock
    /// itself.
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LockDiff {
    pub modified: Vec<String>,
    pub deleted: Vec<String>,
    pub added: Vec<String>,
}

impl LockDiff {
    pub fn is_clean(&self) -> bool {
        self.modified.is_empty() && self.deleted.is_empty() && self.added.is_empty()
    }
}

impl TestLock {
    /// Hash every test and test-config file under `root`. Skips `.git/`,
    /// `target/`, `node_modules/`, `.venv/` and anything `.gitignore` ignores.
    pub fn snapshot(root: &Path, paths: &PathPolicy, spec_revision: u32) -> io::Result<Self> {
        Ok(Self { spec_revision, files: hash_protected(root, paths)? })
    }

    /// Compare the lock with the files on disk now. Each list is ascending.
    pub fn verify(&self, root: &Path, paths: &PathPolicy) -> io::Result<LockDiff> {
        let now = hash_protected(root, paths)?;
        let mut diff = LockDiff::default();
        for (path, hash) in &self.files {
            match now.get(path) {
                None => diff.deleted.push(path.clone()),
                Some(h) if h != hash => diff.modified.push(path.clone()),
                Some(_) => {}
            }
        }
        diff.added = now.keys().filter(|p| !self.files.contains_key(*p)).cloned().collect();
        Ok(diff)
    }

    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("a lock always serializes");
        s.push('\n');
        s
    }

    pub fn from_json(src: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(src)
    }

    /// Whether `rel_path` (with `/` separators) is in the lock.
    pub fn contains(&self, rel_path: &str) -> bool {
        self.files.contains_key(rel_path)
    }
}

/// Directories never walked, whatever `.gitignore` says.
const SKIPPED_DIRS: &[&str] = &[".git", "target", "node_modules", ".venv"];

/// Walk `root`, skipping `SKIPPED_DIRS` and whatever `.gitignore` ignores.
pub(crate) fn walk(root: &Path) -> ignore::Walk {
    ignore::WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .parents(false)
        .filter_entry(|e| !(e.file_type().is_some_and(|t| t.is_dir()) && SKIPPED_DIRS.iter().any(|d| e.file_name() == *d)))
        .build()
}

/// Every protected (test or test-config) file under `root` except the lock
/// itself, as root-relative `/` path -> SHA-256 hex.
fn hash_protected(root: &Path, paths: &PathPolicy) -> io::Result<BTreeMap<String, String>> {
    use sha2::{Digest, Sha256};
    let mut files = BTreeMap::new();
    for entry in walk(root) {
        let entry = entry.map_err(io::Error::other)?;
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let rel = entry.path().strip_prefix(root).map_err(io::Error::other)?;
        let rel_str = crate::paths::normalize(rel);
        if rel_str == crate::project::TEST_LOCK_PATH {
            continue;
        }
        if matches!(paths.classify(rel), PathClass::Test | PathClass::TestConfig) {
            let bytes = std::fs::read(entry.path())?;
            files.insert(rel_str, hex::encode(Sha256::digest(&bytes)));
        }
    }
    Ok(files)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    Create,
    Modify,
    Delete,
}

/// Markers that skip, ignore, expect-fail or narrow tests, matched as plain
/// substrings.
pub const SKIP_MARKERS: &[&str] = &[
    "#[ignore",
    "@pytest.mark.skip",
    "@pytest.mark.xfail",
    "pytest.skip(",
    "@unittest.skip",
    "@unittest.expectedFailure",
    "it.skip(",
    "describe.skip(",
    "test.skip(",
    "xit(",
    "xdescribe(",
    ".only(",
    "t.Skip(",
];

/// The markers from `SKIP_MARKERS` found in `content`, in `SKIP_MARKERS` order.
pub fn skip_markers(content: &str) -> Vec<&'static str> {
    SKIP_MARKERS.iter().copied().filter(|m| content.contains(m)).collect()
}

#[derive(Debug, Clone)]
pub struct TestGuard {
    lock: TestLock,
    paths: PathPolicy,
    approved: BTreeSet<String>,
}

impl TestGuard {
    pub fn new(lock: TestLock, paths: PathPolicy) -> Self {
        Self { lock, paths, approved: BTreeSet::new() }
    }

    /// Allow one locked path to change: called only when the change flow has
    /// an approved test diff touching it.
    pub fn approve(&mut self, rel_path: &str) {
        self.approved.insert(crate::paths::normalize(Path::new(rel_path)));
    }

    pub fn lock(&self) -> &TestLock {
        &self.lock
    }

    /// `new_content` is the file text after a create or modify, when known.
    pub fn check_edit(&self, rel_path: &Path, kind: EditKind, new_content: Option<&str>) -> GateDecision {
        if !matches!(self.paths.classify(rel_path), PathClass::Test | PathClass::TestConfig) {
            return GateDecision::Allow;
        }
        let rel = crate::paths::normalize(rel_path);
        if self.lock.contains(&rel) && !self.approved.contains(&rel) {
            return GateDecision::refuse(Refusal::TestProtected { path: PathBuf::from(rel) });
        }
        if kind != EditKind::Delete
            && let Some(marker) = new_content.and_then(|c| skip_markers(c).into_iter().next())
        {
            return GateDecision::refuse(Refusal::SkipMarker { path: PathBuf::from(rel), marker: marker.to_owned() });
        }
        GateDecision::Allow
    }
}
