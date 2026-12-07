//! Code locks: paths the user locks in `.rizzcode/locks.json` and blocks
//! between lock and unlock comment markers (R-212..R-214). The lock guard
//! sits in the gate stack after the mode policy (R-215).
//!
//! The marker words are only ever spelled out inside string literals here, so
//! that this file holds no marker line of its own.

use crate::gates::{GateDecision, Refusal};
use crate::guard::EditKind;
use crate::paths::{glob_match, normalize};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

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
    /// `{"paths": [<patterns>]}`; a missing `paths` means none.
    pub fn from_json(src: &str) -> Result<Self, LocksError> {
        let value: serde_json::Value = serde_json::from_str(src).map_err(|e| LocksError::Invalid(e.to_string()))?;
        let object = value.as_object().ok_or_else(|| LocksError::Invalid("expected an object".into()))?;
        let patterns = match object.get("paths") {
            None => Vec::new(),
            Some(serde_json::Value::Array(items)) => items
                .iter()
                .map(|v| v.as_str().map(pattern).ok_or_else(|| LocksError::Invalid("`paths` holds a value that is not a string".into())))
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(LocksError::Invalid("`paths` is not a list".into())),
        };
        Ok(Self { patterns })
    }

    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(&serde_json::json!({ "paths": self.patterns })).expect("patterns serialize");
        s.push('\n');
        s
    }

    /// Read `<root>/.rizzcode/locks.json`; a missing file gives no patterns.
    pub fn load(root: &Path) -> Result<Self, LocksError> {
        match std::fs::read_to_string(root.join(LOCKS_PATH)) {
            Ok(src) => Self::from_json(&src),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(LocksError::Io(e.to_string())),
        }
    }

    /// Write the patterns to `<root>/.rizzcode/locks.json`.
    pub fn save(&self, root: &Path) -> Result<(), LocksError> {
        let path = root.join(LOCKS_PATH);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| LocksError::Io(e.to_string()))?;
        }
        std::fs::write(path, self.to_json()).map_err(|e| LocksError::Io(e.to_string()))
    }

    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }

    /// True for the lock file itself and for any path a pattern names.
    pub fn is_locked(&self, rel_path: &Path) -> bool {
        let path = normalize(rel_path);
        path == LOCKS_PATH
            || self.patterns.iter().any(|p| match p.strip_suffix('/') {
                Some(folder) => path != folder && glob_match(&format!("{folder}/**"), &path),
                None => glob_match(p, &path),
            })
    }

    /// Add a pattern, keeping them sorted; false when it was already there.
    pub fn add(&mut self, pattern_text: &str) -> bool {
        let p = pattern(pattern_text);
        let added = !self.patterns.contains(&p);
        if added {
            self.patterns.push(p);
        }
        self.patterns.sort();
        self.patterns.dedup();
        added
    }

    /// Remove a pattern; false when it was not there.
    pub fn remove(&mut self, pattern_text: &str) -> bool {
        let p = pattern(pattern_text);
        let before = self.patterns.len();
        self.patterns.retain(|q| *q != p);
        self.patterns.len() != before
    }
}

/// A pattern as stored: `\` read as `/`, no leading `./`, a trailing `/` kept.
fn pattern(text: &str) -> String {
    let folder = text.ends_with('/') || text.ends_with('\\');
    let mut p = normalize(Path::new(text));
    if folder && !p.ends_with('/') {
        p.push('/');
    }
    p
}

/// One locked block: lines `first_line..=last_line`, counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedBlock {
    pub first_line: usize,
    pub last_line: usize,
    /// The block's lines joined with `\n`.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Lock,
    Unlock,
}

const COMMENT_OPENERS: &[&str] = &["<!--", "//", "/*", "#", "--", ";", "%"];

/// The marker on a comment line, if it is a marker line (R-213).
fn marker(line: &str) -> Option<Marker> {
    let text = line.trim_start();
    let rest = COMMENT_OPENERS.iter().find_map(|o| text.strip_prefix(o))?.trim_start();
    let word = rest.strip_prefix("rizzcode:")?;
    [("unlock", Marker::Unlock), ("lock", Marker::Lock)].into_iter().find_map(|(w, m)| {
        let after = word.strip_prefix(w)?;
        (after.is_empty() || after.starts_with(char::is_whitespace)).then_some(m)
    })
}

pub fn locked_blocks(text: &str) -> Vec<LockedBlock> {
    let lines: Vec<&str> = text.lines().collect();
    let close =
        |first: usize, last: usize| LockedBlock { first_line: first + 1, last_line: last + 1, text: lines[first..=last].join("\n") };
    let mut blocks = Vec::new();
    let mut open: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        match (open, marker(line)) {
            (None, Some(Marker::Lock)) => open = Some(i),
            (Some(first), Some(Marker::Unlock)) => {
                blocks.push(close(first, i));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(first) = open {
        blocks.push(close(first, lines.len() - 1));
    }
    blocks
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

    /// `old` is the file's text before the edit, `new` after it. A modify
    /// whose new text is not known (a permission check) is judged only by
    /// its path; what it did to the file's blocks is checked afterwards.
    pub fn check_edit(&self, rel_path: &Path, kind: EditKind, old: Option<&str>, new: Option<&str>) -> GateDecision {
        let path = PathBuf::from(normalize(rel_path));
        if self.locks.is_locked(&path) {
            return GateDecision::refuse(Refusal::Locked { path, lines: None });
        }
        let before = old.map(locked_blocks).unwrap_or_default();
        if before.is_empty() {
            return GateDecision::Allow;
        }
        let after = match (kind, new) {
            (EditKind::Delete, _) => Vec::new(),
            (_, Some(new)) => locked_blocks(new),
            (_, None) => return GateDecision::Allow,
        };
        match first_broken(&before, &after) {
            Some(block) => GateDecision::refuse(Refusal::Locked { path, lines: Some((block.first_line, block.last_line)) }),
            None => GateDecision::Allow,
        }
    }
}

/// The first block of `before` that does not appear, unchanged and in order,
/// among the blocks of `after`.
fn first_broken<'a>(before: &'a [LockedBlock], after: &[LockedBlock]) -> Option<&'a LockedBlock> {
    let mut rest = after.iter();
    before.iter().find(|b| !rest.any(|a| a.text == b.text))
}

/// Every file under `root`, as sorted root-relative `/` paths, skipping what
/// the test lock snapshot skips (`.git/`, `target/`, `node_modules/`,
/// `.venv/` and whatever `.gitignore` ignores).
pub fn project_files(root: &Path) -> io::Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in crate::guard::walk(root) {
        let entry = entry.map_err(io::Error::other)?;
        if entry.file_type().is_some_and(|t| t.is_file()) {
            let rel = entry.path().strip_prefix(root).map_err(io::Error::other)?;
            files.push(normalize(rel));
        }
    }
    files.sort();
    Ok(files)
}

/// Where the user's approvals live, relative to the project root (R-250).
pub const APPROVED_PATH: &str = ".rizzcode/approved.json";

/// The paths the user approved for one spec revision (R-250).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ApprovedPaths {
    #[serde(rename = "specRevision")]
    pub spec_revision: u32,
    pub paths: Vec<String>,
}

impl ApprovedPaths {
    /// Read `.rizzcode/approved.json`; `None` when it does not exist.
    pub fn load(root: &Path) -> Result<Option<Self>, LocksError> {
        let _ = root;
        todo!("R-250: scaffold, implemented after the r4 lock")
    }
}

/// The text to put back after an agent broke a lock (R-252).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reverted {
    pub text: String,
    /// True when the whole old text came back and the agent's edits were not kept.
    pub whole_file: bool,
}

/// Put back the old locked blocks in `new`, keeping the agent's other edits,
/// or the whole old text when the markers differ (R-252).
pub fn revert_locked(old: &str, new: &str) -> Reverted {
    let _ = (old, new);
    todo!("R-252: scaffold, implemented after the r4 lock")
}

/// The line of each lock marker with no unlock marker after it (R-255).
pub fn unclosed_locks(text: &str) -> Vec<usize> {
    let _ = text;
    todo!("R-255: scaffold, implemented after the r4 lock")
}
