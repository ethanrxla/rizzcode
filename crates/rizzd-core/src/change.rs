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
    /// The change drafter could not draft a proposal (R-234).
    #[error("the change could not be drafted: {0}")]
    Draft(String),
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
        let block = |diff: &str| {
            let mut d = diff.to_owned();
            if !d.ends_with('\n') {
                d.push('\n');
            }
            format!("```diff\n{d}```\n")
        };
        format!(
            "## r{} -> r{}: {}\n\nSpec:\n\n{}\nTests:\n\n{}",
            self.from_revision,
            self.to_revision,
            self.reason.trim(),
            block(&self.spec_diff),
            block(&self.test_diff)
        )
    }
}

#[derive(Debug, Clone)]
pub struct ChangeFlow {
    proposal: ChangeProposal,
    status: ChangeStatus,
}

impl ChangeFlow {
    pub fn propose(proposal: ChangeProposal) -> Result<Self, ChangeError> {
        if proposal.reason.trim().is_empty() {
            return Err(ChangeError::MissingReason);
        }
        if proposal.spec_diff.trim().is_empty() {
            return Err(ChangeError::MissingSpecDiff);
        }
        if proposal.test_diff.trim().is_empty() {
            return Err(ChangeError::MissingTestDiff);
        }
        Ok(Self { proposal, status: ChangeStatus::AwaitingApproval })
    }

    pub fn proposal(&self) -> &ChangeProposal {
        &self.proposal
    }

    pub fn status(&self) -> ChangeStatus {
        self.status
    }

    pub fn approve_spec(&mut self) {
        self.status = match self.status {
            ChangeStatus::AwaitingApproval => ChangeStatus::SpecApproved,
            ChangeStatus::TestsApproved => ChangeStatus::Approved,
            other => other,
        };
    }

    pub fn approve_tests(&mut self) {
        self.status = match self.status {
            ChangeStatus::AwaitingApproval => ChangeStatus::TestsApproved,
            ChangeStatus::SpecApproved => ChangeStatus::Approved,
            other => other,
        };
    }

    /// True only once both diffs are approved.
    pub fn may_change_code(&self) -> bool {
        matches!(self.status, ChangeStatus::Approved | ChangeStatus::Applied)
    }

    /// Bump the revision by one and return the version log entry.
    pub fn apply(&mut self, current_revision: u32) -> Result<VersionLogEntry, ChangeError> {
        match self.status {
            ChangeStatus::Applied => return Err(ChangeError::AlreadyApplied),
            ChangeStatus::Approved => {}
            _ => return Err(ChangeError::NotApproved),
        }
        self.status = ChangeStatus::Applied;
        Ok(VersionLogEntry {
            from_revision: current_revision,
            to_revision: current_revision + 1,
            reason: self.proposal.reason.trim().to_owned(),
            spec_diff: self.proposal.spec_diff.clone(),
            test_diff: self.proposal.test_diff.clone(),
        })
    }
}
