//! Code locks: paths the user locks in `.rizzcode/locks.json` and blocks
//! between lock and unlock comment markers (R-212..R-214). The lock guard
//! sits in the gate stack after the mode policy (R-215).

use crate::gates::GateDecision;
use crate::guard::EditKind;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const LOCKS_PATH: &str = ".rizzcode/locks.json";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocksError {
    #[error("{LOCKS_PATH} is not a valid lock file: {0}")]
    Invalid(String),
    #[error("{LOCKS_PATH}: {0}")]
    Io(String),
}

/// The patterns in `.rizzcode/locks.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CodeLocks {
    patterns: Vec<String>,
}

impl CodeLocks {
    pub fn from_json(_src: &str) -> Result<Self, LocksError> {
        unimplemented!("R-212")
    }

    pub fn to_json(&self) -> String {
        unimplemented!("R-212")
    }

    /// Read `<root>/.rizzcode/locks.json`; a missing file gives no patterns.
    pub fn load(_root: &Path) -> Result<Self, LocksError> {
        unimplemented!("R-212")
    }

    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }

    pub fn is_locked(&self, _rel_path: &Path) -> bool {
        unimplemented!("R-212")
    }

    /// Add a pattern, keeping them sorted; false when it was already there.
    pub fn add(&mut self, _pattern: &str) -> bool {
        unimplemented!("R-217")
    }

    /// Remove a pattern; false when it was not there.
    pub fn remove(&mut self, _pattern: &str) -> bool {
        unimplemented!("R-217")
    }
}

/// One locked block: lines `first_line..=last_line`, counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedBlock {
    pub first_line: usize,
    pub last_line: usize,
    /// The block's lines joined with `\n`.
    pub text: String,
}

pub fn locked_blocks(_text: &str) -> Vec<LockedBlock> {
    unimplemented!("R-213")
}

/// Refuses edits to locked paths and edits that break locked blocks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LockGuard {
    locks: CodeLocks,
}

impl LockGuard {
    pub fn new(locks: CodeLocks) -> Self {
        Self { locks }
    }

    pub fn locks(&self) -> &CodeLocks {
        &self.locks
    }

    /// `old` is the file's text before the edit, `new` after it.
    pub fn check_edit(&self, _rel_path: &Path, _kind: EditKind, _old: Option<&str>, _new: Option<&str>) -> GateDecision {
        unimplemented!("R-214")
    }
}
