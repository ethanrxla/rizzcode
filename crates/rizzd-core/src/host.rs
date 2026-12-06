//! The two faces rizzd shows the outside world, as traits so the protocol
//! crates can be tested against fakes:
//!
//! - `SessionHost`: what an ACP client (an editor, T3 Code) drives.
//! - `ProjectServices`: what rizzd's MCP server exposes to other agents.

use crate::change::{ChangeError, ChangeProposal, ChangeStatus};
use crate::checkpoint::CheckpointInfo;
use crate::events::EventSink;
use crate::gates::Refusal;
use crate::ids::{ReqId, SessionKey};
use crate::mode::Mode;
use crate::project::Task;
use crate::questions::{Answer, Question};
use crate::results::TestResults;
use crate::testmap::Coverage;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "end", rename_all = "snake_case")]
pub enum TurnEnd {
    Completed,
    Cancelled,
    /// A gate refused the work; the refusal has been reported as a message.
    Refused {
        refusal: Refusal,
    },
    /// The run needs the user: the question has been reported as a message
    /// and the next prompt in this session is the answer.
    NeedsUser {
        question: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HostError {
    #[error("no session {0}")]
    UnknownSession(SessionKey),
    #[error("{0}")]
    Failed(String),
}

#[async_trait]
pub trait SessionHost: Send + Sync {
    async fn new_session(&self, cwd: PathBuf) -> Result<SessionKey, HostError>;
    async fn prompt(&self, session: &SessionKey, mode: Mode, text: String, events: EventSink) -> Result<TurnEnd, HostError>;
    async fn cancel(&self, session: &SessionKey);
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecSnapshot {
    pub revision: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalReceipt {
    pub id: String,
    pub status: ChangeStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestReport {
    pub results: TestResults,
    pub coverage: Coverage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogChange {
    pub summary: String,
    pub requirements: Vec<ReqId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Change(#[from] ChangeError),
    #[error("{0}")]
    Failed(String),
}

#[async_trait]
pub trait ProjectServices: Send + Sync {
    async fn get_spec(&self) -> Result<SpecSnapshot, ServiceError>;
    /// Never edits the spec: opens a change for the user to approve.
    async fn propose_change(&self, proposal: ChangeProposal) -> Result<ProposalReceipt, ServiceError>;
    async fn list_tasks(&self) -> Result<Vec<Task>, ServiceError>;
    async fn run_tests(&self) -> Result<TestReport, ServiceError>;
    async fn checkpoint(&self, message: String) -> Result<CheckpointInfo, ServiceError>;
    async fn ask_user(&self, question: Question) -> Result<Answer, ServiceError>;
    async fn log_change(&self, change: LogChange) -> Result<(), ServiceError>;
}
