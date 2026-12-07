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
        let dir = root.join("rizzcode").join("log");
        std::fs::create_dir_all(&dir)?;
        Ok(Self { path: dir.join(format!("{}.jsonl", run.as_str())) })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&self, event: &RunEvent) -> io::Result<()> {
        use std::io::Write;
        let logged = LoggedEvent { ts: now_rfc3339(), event: event.clone() };
        let mut line = serde_json::to_string(&logged).map_err(io::Error::other)?;
        line.push('\n');
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&self.path)?;
        file.write_all(line.as_bytes())
    }

    /// Every event, oldest first.
    pub fn read(&self) -> io::Result<Vec<LoggedEvent>> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)))
            .collect()
    }
}

/// Now, as RFC 3339 UTC with seconds: `2026-12-05T14:03:09Z`.
pub fn now_rfc3339() -> String {
    let secs = unix_now();
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", t / 3600, t % 3600 / 60, t % 60)
}

/// Today's UTC date as `YYYY-MM-DD`.
pub fn today_utc() -> String {
    let (y, m, d) = civil_from_days(unix_now().div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or_default()
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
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
    const UNRELEASED: &str = "## [Unreleased]";
    let reqs = entry.requirements.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(", ");
    let short: String = checkpoint.id.as_str().chars().take(7).collect();
    let line = format!("- {} {} ({reqs}) [checkpoint {short}]\n", entry.date, entry.summary.trim());

    if existing.trim().is_empty() {
        return format!("# Changelog\n\n{UNRELEASED}\n\n{line}");
    }

    // Byte offset of each line start, with the line text.
    let mut lines = Vec::new();
    let mut at = 0;
    for l in existing.split_inclusive('\n') {
        lines.push((at, l.trim_end_matches(['\n', '\r'])));
        at += l.len();
    }

    let mut out = String::with_capacity(existing.len() + line.len() + 32);
    if let Some(i) = lines.iter().position(|(_, l)| l.trim_end() == UNRELEASED) {
        // First non-blank line after the heading.
        match lines[i + 1..].iter().find(|(_, l)| !l.trim().is_empty()) {
            Some(&(pos, next)) => {
                out.push_str(&existing[..pos]);
                out.push_str(&line);
                if !next.starts_with("- ") {
                    out.push('\n');
                }
                out.push_str(&existing[pos..]);
            }
            None => {
                out.push_str(existing.trim_end());
                out.push_str("\n\n");
                out.push_str(&line);
            }
        }
    } else if let Some(&(pos, _)) = lines.iter().find(|(_, l)| l.starts_with("## ")) {
        out.push_str(&existing[..pos]);
        out.push_str(&format!("{UNRELEASED}\n\n{line}\n"));
        out.push_str(&existing[pos..]);
    } else {
        out.push_str(existing.trim_end());
        out.push_str(&format!("\n\n{UNRELEASED}\n\n{line}"));
    }
    out
}

/// Promote a stable checkpoint into `<root>/CHANGELOG.md`.
pub fn promote_to_changelog(root: &Path, checkpoint: &CheckpointInfo, entry: &ChangelogEntry) -> Result<(), ChangelogError> {
    if !checkpoint.stable {
        return Err(ChangelogError::NotStable(checkpoint.id.to_string()));
    }
    let path = root.join("CHANGELOG.md");
    let io = |e: io::Error| ChangelogError::Io(format!("{}: {e}", path.display()));
    let existing = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(io(e)),
    };
    std::fs::write(&path, insert_changelog_entry(&existing, entry, checkpoint)).map_err(io)
}

/// Append to `rizzcode/log/spec-versions.md`, creating it if needed.
pub fn append_version_log(root: &Path, entry: &VersionLogEntry) -> io::Result<()> {
    use std::io::Write;
    let dir = root.join("rizzcode").join("log");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("spec-versions.md");
    let fresh = !path.exists();
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
    let mut text = String::new();
    if fresh {
        text.push_str("# Spec versions\n\n");
    } else {
        text.push('\n');
    }
    text.push_str(&entry.to_markdown());
    file.write_all(text.as_bytes())
}
