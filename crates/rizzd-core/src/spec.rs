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
        let _ = src;
        todo!("R-001..R-008")
    }

    pub fn requirement(&self, id: ReqId) -> Option<&Requirement> {
        let _ = id;
        todo!("R-008")
    }
}
