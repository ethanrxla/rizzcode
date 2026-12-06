//! The structured run log and the CHANGELOG.md writer.

use crate::change::VersionLogEntry;
use crate::checkpoint::CheckpointInfo;
use crate::events::RunEvent;
use crate::ids::{ReqId, RunId};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoggedEvent {
    /// RFC 3339, UTC.
    pub ts: String,
    pub event: RunEvent,
}

/// `rizzcode/log/<run>.jsonl`: one `LoggedEvent` per line.
#[derive(Debug, Clone)]
pub struct RunLog {
    path: PathBuf,
}

impl RunLog {
    /// Creates `rizzcode/log/` if needed. Opening an existing log appends to it.
    pub fn open(root: &Path, run: &RunId) -> io::Result<Self> {
        let _ = (root, run);
        todo!("R-130")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&self, event: &RunEvent) -> io::Result<()> {
        let _ = event;
        todo!("R-130")
    }

    /// Every event, oldest first.
    pub fn read(&self) -> io::Result<Vec<LoggedEvent>> {
        todo!("R-131")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangelogEntry {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub summary: String,
    pub requirements: Vec<ReqId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChangelogError {
    #[error("checkpoint {0} is not stable; only stable checkpoints go in the changelog")]
    NotStable(String),
    #[error("{0}")]
    Io(String),
}

/// Insert `entry` into CHANGELOG.md text, under `## [Unreleased]`, above any
/// entries already there. Text with no such heading gets one; empty text gets
/// `# Changelog` first. Everything else is kept byte for byte.
///
/// The entry line is:
/// `- <date> <summary> (<R-ids, comma-space separated>) [checkpoint <first 7 chars of id>]`
pub fn insert_changelog_entry(existing: &str, entry: &ChangelogEntry, checkpoint: &CheckpointInfo) -> String {
    let _ = (existing, entry, checkpoint);
    todo!("R-132..R-133")
}

/// Promote a stable checkpoint into `<root>/CHANGELOG.md`.
pub fn promote_to_changelog(root: &Path, checkpoint: &CheckpointInfo, entry: &ChangelogEntry) -> Result<(), ChangelogError> {
    let _ = (root, checkpoint, entry);
    todo!("R-134")
}

/// Append to `rizzcode/log/spec-versions.md`, creating it if needed.
pub fn append_version_log(root: &Path, entry: &VersionLogEntry) -> io::Result<()> {
    let _ = (root, entry);
    todo!("R-135")
}
