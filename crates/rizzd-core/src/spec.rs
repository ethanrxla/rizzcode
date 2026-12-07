//! The master spec: `rizzcode/spec/master-spec.md`.
//!
//! Format (see R-001..R-008):
//!
//! ```markdown
//! # <Project> master spec
//! Revision: 3
//!
//! ## Goal
//! One paragraph.
//!
//! ## Constraints
//! - one bullet per constraint
//!
//! ## Requirements
//! ### R-001 Short title
//! When <trigger>, the system shall <response>.
//! Done when: <observable condition>.
//! ```
//!
//! Any other `##` section (Design, Notes, ...) is ignored by the parser.

use crate::ids::ReqId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasterSpec {
    /// Text of the first `# ` heading.
    pub title: String,
    pub revision: u32,
    /// Text of the `## Goal` section, trimmed; `None` when absent or empty.
    pub goal: Option<String>,
    /// One entry per `- ` bullet in `## Constraints`.
    pub constraints: Vec<String>,
    /// In file order.
    pub requirements: Vec<Requirement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Requirement {
    pub id: ReqId,
    pub title: String,
    /// The EARS text: the requirement's non-empty body lines, other than the
    /// `Done when:` line, joined with single spaces.
    pub text: String,
    /// Text after `Done when:`, trimmed.
    pub done_when: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpecError {
    #[error("the spec has no `Revision:` line")]
    MissingRevision,
    #[error("`Revision:` is not a whole number: {0:?}")]
    BadRevision(String),
    #[error("{0} has no \"shall\": write it in EARS form")]
    NotEars(ReqId),
    #[error("{0} is defined twice")]
    DuplicateId(ReqId),
    #[error("line {line}: requirement heading must read `### R-<n> <title>`: {text:?}")]
    BadHeading { line: usize, text: String },
}

impl MasterSpec {
    pub fn parse(src: &str) -> Result<Self, SpecError> {
        #[derive(PartialEq)]
        enum Section {
            None,
            Goal,
            Constraints,
            Requirements,
            Other,
        }

        let mut title = None;
        let mut revision = None;
        let mut goal_lines: Vec<&str> = Vec::new();
        let mut constraints = Vec::new();
        // (id, title, body lines)
        let mut reqs: Vec<(ReqId, String, Vec<&str>)> = Vec::new();
        let mut section = Section::None;

        for (i, raw) in src.lines().enumerate() {
            let line = raw.trim_end();
            if title.is_none()
                && let Some(t) = line.strip_prefix("# ")
            {
                title = Some(t.trim().to_owned());
                continue;
            }
            if revision.is_none()
                && let Some(r) = line.trim_start().strip_prefix("Revision:")
            {
                let r = r.trim();
                revision = Some(r.parse::<u32>().map_err(|_| SpecError::BadRevision(r.to_owned()))?);
                continue;
            }
            if let Some(h) = line.strip_prefix("## ") {
                section = match h.trim() {
                    "Goal" => Section::Goal,
                    "Constraints" => Section::Constraints,
                    "Requirements" => Section::Requirements,
                    _ => Section::Other,
                };
                continue;
            }
            match section {
                Section::Goal => goal_lines.push(line),
                Section::Constraints => {
                    if let Some(c) = line.trim_start().strip_prefix("- ") {
                        constraints.push(c.trim().to_owned());
                    }
                }
                Section::Requirements => {
                    if line.starts_with("###") {
                        let (id, t) = parse_heading(line).ok_or_else(|| SpecError::BadHeading { line: i + 1, text: line.to_owned() })?;
                        reqs.push((id, t, Vec::new()));
                    } else if let Some(r) = reqs.last_mut() {
                        r.2.push(line);
                    }
                }
                Section::None | Section::Other => {}
            }
        }

        let revision = revision.ok_or(SpecError::MissingRevision)?;
        let goal = goal_lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        let goal = (!goal.is_empty()).then_some(goal);

        let mut seen = std::collections::BTreeSet::new();
        let mut requirements = Vec::with_capacity(reqs.len());
        for (id, title, body) in reqs {
            if !seen.insert(id) {
                return Err(SpecError::DuplicateId(id));
            }
            let mut text = Vec::new();
            let mut done_when = None;
            for l in body.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
                match l.strip_prefix("Done when:") {
                    Some(d) => done_when = Some(d.trim().to_owned()),
                    None => text.push(l),
                }
            }
            let text = text.join(" ");
            if !text.to_lowercase().contains("shall") {
                return Err(SpecError::NotEars(id));
            }
            requirements.push(Requirement { id, title, text, done_when });
        }

        Ok(MasterSpec { title: title.unwrap_or_default(), revision, goal, constraints, requirements })
    }

    pub fn requirement(&self, id: ReqId) -> Option<&Requirement> {
        self.requirements.iter().find(|r| r.id == id)
    }
}

/// `### R-<n> <title>` -> (id, title).
fn parse_heading(line: &str) -> Option<(ReqId, String)> {
    let rest = line.strip_prefix("### ")?.trim();
    let (id, title) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let id = ReqId::parse(id).ok()?;
    let title = title.trim();
    (!title.is_empty()).then(|| (id, title.to_owned()))
}
