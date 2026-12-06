//! The change flow: the spec and the tests change together, approved by the
//! user, before any code changes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeProposal {
    pub id: String,
    pub reason: String,
    /// Unified diff of `rizzcode/spec/master-spec.md`.
    pub spec_diff: String,
    /// Unified diff of the test files and `rizzcode/tests.map.json`.
    pub test_diff: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeStatus {
    AwaitingApproval,
    SpecApproved,
    TestsApproved,
    Approved,
    Applied,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChangeError {
    #[error("a change needs a reason")]
    MissingReason,
    #[error("a change needs a spec diff: the spec and tests change together")]
    MissingSpecDiff,
    #[error("a change needs a test diff: the spec and tests change together")]
    MissingTestDiff,
    #[error("the spec diff and the test diff must both be approved first")]
    NotApproved,
    #[error("this change was already applied")]
    AlreadyApplied,
}

/// One line of the spec version log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionLogEntry {
    pub from_revision: u32,
    pub to_revision: u32,
    pub reason: String,
    pub spec_diff: String,
    pub test_diff: String,
}

impl VersionLogEntry {
    /// A `## r<from> -> r<to>: <reason>` heading, then a `diff` fenced block
    /// for the spec and one for the tests.
    pub fn to_markdown(&self) -> String {
        todo!("R-064")
    }
}

#[derive(Debug, Clone)]
pub struct ChangeFlow {
    proposal: ChangeProposal,
    status: ChangeStatus,
}

impl ChangeFlow {
    pub fn propose(proposal: ChangeProposal) -> Result<Self, ChangeError> {
        let _ = proposal;
        todo!("R-060")
    }

    pub fn proposal(&self) -> &ChangeProposal {
        &self.proposal
    }

    pub fn status(&self) -> ChangeStatus {
        todo!("R-061")
    }

    pub fn approve_spec(&mut self) {
        todo!("R-061")
    }

    pub fn approve_tests(&mut self) {
        todo!("R-061")
    }

    /// True only once both diffs are approved.
    pub fn may_change_code(&self) -> bool {
        let _ = self.status;
        todo!("R-062")
    }

    /// Bump the revision by one and return the version log entry.
    pub fn apply(&mut self, current_revision: u32) -> Result<VersionLogEntry, ChangeError> {
        let _ = current_revision;
        todo!("R-063")
    }
}
