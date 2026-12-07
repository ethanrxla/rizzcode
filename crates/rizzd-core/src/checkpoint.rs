//! Checkpoints: code and chat state after every agent step.

use crate::ids::{CheckpointId, RunId};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckpointInput {
    /// First line of the checkpoint commit.
    pub message: String,
    pub prompt: String,
    pub model: String,
    /// `(passed, total)` for the step's test run, if one ran.
    pub tests: Option<(usize, usize)>,
    /// True when every task test and earlier test passed.
    pub stable: bool,
    pub flag: Option<String>,
    /// The conversation at this step, restored with the code.
    pub chat_state: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointInfo {
    pub id: CheckpointId,
    pub run: RunId,
    pub stable: bool,
    pub message: String,
    pub prompt: String,
    pub model: String,
    pub tests: Option<(usize, usize)>,
    pub flag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Restored {
    pub checkpoint: CheckpointInfo,
    pub chat_state: serde_json::Value,
    /// Files no checkpoint of the run holds, kept by the restore, ascending (R-147).
    pub kept: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CheckpointError {
    #[error("run {0} has no stable checkpoint")]
    NoStableCheckpoint(RunId),
    #[error("no checkpoint {0}")]
    NotFound(CheckpointId),
    #[error("git: {0}")]
    Git(String),
    #[error("{0}")]
    Io(String),
}

#[async_trait]
pub trait Checkpointer: Send + Sync {
    async fn checkpoint(&self, run: &RunId, input: CheckpointInput) -> Result<CheckpointInfo, CheckpointError>;
    /// Newest first.
    async fn list(&self, run: &RunId) -> Result<Vec<CheckpointInfo>, CheckpointError>;
    async fn restore(&self, id: &CheckpointId) -> Result<Restored, CheckpointError>;
    async fn restore_last_stable(&self, run: &RunId) -> Result<Restored, CheckpointError>;
    /// Unified diff of the project files from `from` to `to`.
    async fn diff(&self, from: &CheckpointId, to: &CheckpointId) -> Result<String, CheckpointError>;
}
