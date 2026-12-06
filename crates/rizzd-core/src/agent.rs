//! The agent loop: one task, from spec gate to stable checkpoint.
//!
//! Each step: ask the routed model for the next move; for every tool call,
//! work out its actions, pass them through the gate stack, run the tool only
//! if every action is allowed, and feed the result (or the refusal) back to
//! the model. `run_tests` is handled by the loop itself so the red and green
//! gates see every test run. After every step the loop writes a checkpoint;
//! a checkpoint is stable when the green gate says the task is done.

use crate::checkpoint::{CheckpointInfo, Checkpointer};
use crate::events::EventSink;
use crate::gates::Refusal;
use crate::ids::{RunId, TaskId};
use crate::mode::Mode;
use crate::model::Router;
use crate::project::Project;
use crate::questions::QuestionBroker;
use crate::run::StopReason;
use crate::spec::Requirement;
use crate::testrun::TestRunner;
use crate::tool::ToolRegistry;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

/// The tool name the loop reserves for running the project's tests.
pub const RUN_TESTS_TOOL: &str = "run_tests";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriftFlag {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DriftReport {
    pub flags: Vec<DriftFlag>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("drift check failed: {0}")]
pub struct DriftError(pub String);

/// After a task is green, compare its diff to the requirement text and flag
/// code the spec never asked for. Flags are reported, they do not block.
#[async_trait]
pub trait DriftChecker: Send + Sync {
    async fn check(&self, requirements: &[Requirement], diff: &str) -> Result<DriftReport, DriftError>;
}

/// Asks the `Review` route, offering no tools, for drift flags as JSON:
/// `{"flags": [{"path": "...", "reason": "..."}]}`. A reply that is not that
/// JSON yields one flag with path `*` saying the check was inconclusive; a
/// drift check never passes silently.
pub struct ModelDriftChecker {
    pub router: Arc<dyn Router>,
}

#[async_trait]
impl DriftChecker for ModelDriftChecker {
    async fn check(&self, requirements: &[Requirement], diff: &str) -> Result<DriftReport, DriftError> {
        let _ = (requirements, diff, &self.router);
        todo!("R-095..R-096")
    }
}

pub struct LoopDeps {
    pub project: Arc<Project>,
    pub router: Arc<dyn Router>,
    /// Tools other than `run_tests`.
    pub tools: ToolRegistry,
    pub test_runner: Arc<dyn TestRunner>,
    pub checkpointer: Arc<dyn Checkpointer>,
    pub questions: Arc<dyn QuestionBroker>,
    pub drift: Arc<dyn DriftChecker>,
    pub events: EventSink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RunOutcome {
    TaskDone { checkpoint: CheckpointInfo },
    Refused { refusal: Refusal },
    Stopped { reason: StopReason },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoopError {
    #[error("no task {0}")]
    UnknownTask(TaskId),
    #[error("checkpoint failed: {0}")]
    Checkpoint(String),
    #[error("{0}")]
    Other(String),
}

pub struct AgentLoop {
    deps: LoopDeps,
}

impl AgentLoop {
    pub fn new(deps: LoopDeps) -> Self {
        Self { deps }
    }

    pub async fn run_task(&self, run: &RunId, task: &TaskId, mode: Mode, cancel: CancellationToken) -> Result<RunOutcome, LoopError> {
        let _ = (run, task, mode, cancel, &self.deps);
        todo!("R-080..R-099")
    }
}
