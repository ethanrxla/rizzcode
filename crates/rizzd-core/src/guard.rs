//! The test guard: agents can't edit, skip or delete an existing test to get
//! green. Test files are hashed into a lock; changes to locked files go
//! through the change flow.

use crate::gates::GateDecision;
use crate::paths::PathPolicy;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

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
        let _ = (root, paths, spec_revision);
        todo!("R-051")
    }

    /// Compare the lock with the files on disk now. Each list is ascending.
    pub fn verify(&self, root: &Path, paths: &PathPolicy) -> io::Result<LockDiff> {
        let _ = (root, paths);
        todo!("R-052")
    }

    pub fn to_json(&self) -> String {
        todo!("R-051")
    }

    pub fn from_json(src: &str) -> Result<Self, serde_json::Error> {
        let _ = src;
        todo!("R-051")
    }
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
    let _ = content;
    todo!("R-055")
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
        let _ = rel_path;
        todo!("R-054")
    }

    /// `new_content` is the file text after a create or modify, when known.
    pub fn check_edit(&self, rel_path: &Path, kind: EditKind, new_content: Option<&str>) -> GateDecision {
        let _ = (rel_path, kind, new_content, &self.lock, &self.paths, &self.approved);
        todo!("R-053..R-056")
    }
}
