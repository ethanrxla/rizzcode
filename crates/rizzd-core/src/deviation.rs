//! Prompts that deviate from the spec, and drafting spec changes from answers (R-227, R-228, R-233, R-234).

use crate::change::{ChangeError, ChangeProposal};
use crate::model::Router;
use crate::pending::StoredQuestion;
use async_trait::async_trait;
use std::sync::Arc;

/// Whether a prompt asks only for work the spec already covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptVerdict {
    pub in_spec: bool,
    /// What the deviation is, when there is one.
    pub summary: String,
    /// Points the prompt leaves open, to be asked before any run (R-237).
    pub open: Vec<String>,
}

#[async_trait]
pub trait PromptChecker: Send + Sync {
    async fn check(&self, spec_text: &str, prompt: &str) -> PromptVerdict;
}

/// Asks the Plan route, offering no tools, for `{"in_spec", "summary", "open"}` (R-228).
pub struct ModelPromptChecker {
    pub router: Arc<dyn Router>,
}

#[async_trait]
impl PromptChecker for ModelPromptChecker {
    async fn check(&self, spec_text: &str, prompt: &str) -> PromptVerdict {
        let _ = (spec_text, prompt, &self.router);
        todo!("R-228: scaffold, implemented after the r4 lock")
    }
}

/// Drafts a spec change (reason, spec diff, test diff) from an answered question.
#[async_trait]
pub trait ChangeDrafter: Send + Sync {
    async fn draft(&self, spec_text: &str, question: &StoredQuestion, answer: &str) -> Result<ChangeProposal, ChangeError>;
}

/// Asks the Plan route, offering no tools, for `{"reason", "spec_diff", "test_diff"}` (R-234).
pub struct ModelChangeDrafter {
    pub router: Arc<dyn Router>,
}

#[async_trait]
impl ChangeDrafter for ModelChangeDrafter {
    async fn draft(&self, spec_text: &str, question: &StoredQuestion, answer: &str) -> Result<ChangeProposal, ChangeError> {
        let _ = (spec_text, question, answer, &self.router);
        todo!("R-234: scaffold, implemented after the r4 lock")
    }
}
