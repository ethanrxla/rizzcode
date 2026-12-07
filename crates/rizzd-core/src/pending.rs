//! Questions that block one task, kept in `rizzcode/questions.json` (R-221..R-225).

use crate::ids::TaskId;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Where the question store lives, relative to the project root.
pub const QUESTIONS_PATH: &str = "rizzcode/questions.json";

/// Why a question was raised (see the question kinds table in the spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    TestsPassedBeforeCode,
    StepLimit,
    Drift,
    SpecConflict,
    Deviation,
    /// An agent's question the user skipped, or a point an answer left open (R-231).
    Clarification,
}

/// What an answer does to the question's task (R-225).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerEffect {
    MarkDone,
    Unblock,
    StayBlocked,
    DraftChange,
}

impl QuestionKind {
    /// The kind's options, in index order.
    pub fn options(self) -> Vec<String> {
        todo!("R-225: scaffold, implemented after the r4 lock")
    }

    /// What `answer` (an option's text or free text) does to the task.
    pub fn effect(self, answer: &str) -> AnswerEffect {
        let _ = answer;
        todo!("R-225: scaffold, implemented after the r4 lock")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredQuestion {
    pub id: String,
    pub task: Option<TaskId>,
    pub kind: QuestionKind,
    pub text: String,
    pub context: Option<String>,
    pub options: Vec<String>,
    pub answer: Option<String>,
}

/// An answer: free text, or the index of one of the question's options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionAnswer {
    Text(String),
    Pick(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QuestionStoreError {
    #[error("rizzcode/questions.json is not valid: {0}")]
    Invalid(String),
    #[error("no question {0}")]
    Unknown(String),
    #[error("{0} is already answered")]
    AlreadyAnswered(String),
    #[error("pick {index} is out of range: the question has {len} options")]
    BadPick { index: usize, len: usize },
    #[error("cannot read or write rizzcode/questions.json: {0}")]
    Io(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionStore {
    pub questions: Vec<StoredQuestion>,
}

impl QuestionStore {
    /// Read `rizzcode/questions.json`; a missing file is no questions.
    pub fn load(root: &Path) -> Result<Self, QuestionStoreError> {
        let _ = root;
        todo!("R-222: scaffold, implemented after the r4 lock")
    }

    pub fn save(&self, root: &Path) -> Result<(), QuestionStoreError> {
        let _ = root;
        todo!("R-222: scaffold, implemented after the r4 lock")
    }

    /// Add a question with the kind's options; returns its new ID.
    pub fn add(&mut self, task: Option<TaskId>, kind: QuestionKind, text: String, context: Option<String>) -> String {
        let _ = (task, kind, text, context);
        todo!("R-222: scaffold, implemented after the r4 lock")
    }

    pub fn get(&self, id: &str) -> Option<&StoredQuestion> {
        self.questions.iter().find(|q| q.id == id)
    }

    /// Unanswered questions, in file order.
    pub fn pending(&self) -> Vec<&StoredQuestion> {
        todo!("R-222: scaffold, implemented after the r4 lock")
    }

    /// Record an answer; a pick records the option's text.
    pub fn answer(&mut self, id: &str, answer: QuestionAnswer) -> Result<&StoredQuestion, QuestionStoreError> {
        let _ = (id, answer);
        todo!("R-222: scaffold, implemented after the r4 lock")
    }
}

/// Finds the points of a question that an answer leaves open (R-231, R-232).
#[async_trait::async_trait]
pub trait AnswerChecker: Send + Sync {
    async fn open_points(&self, question: &crate::questions::Question, answer: &str) -> Vec<String>;
}

/// Asks the Plan route, offering no tools, for `{"open": [...]}` (R-232).
pub struct ModelAnswerChecker {
    pub router: std::sync::Arc<dyn crate::model::Router>,
}

#[async_trait::async_trait]
impl AnswerChecker for ModelAnswerChecker {
    async fn open_points(&self, question: &crate::questions::Question, answer: &str) -> Vec<String> {
        let _ = (question, answer, &self.router);
        todo!("R-232: scaffold, implemented after the r4 lock")
    }
}
