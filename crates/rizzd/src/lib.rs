//! rizzd: wiring and the command line.
//!
//! `Daemon` loads a project and builds the real parts (table router, git
//! checkpointer, command test runner, interactive question broker, MCP hub)
//! behind the `rizzd-core` traits.

pub mod cli;

use rizzd_core::agent::{LoopError, RunOutcome};
use rizzd_core::host::{ProjectServices, SessionHost};
use rizzd_core::ids::TaskId;
use rizzd_core::model::ModelProvider;
use rizzd_core::project::ProjectError;
use rizzd_core::questions::UserChannel;
use std::path::Path;
use std::sync::Arc;

#[derive(Default, Clone)]
pub struct DaemonOptions {
    /// Use this provider for every route instead of `.rizzcode/router.json`.
    pub provider: Option<Arc<dyn ModelProvider>>,
    /// Where question cards go. Defaults to the terminal.
    pub channel: Option<Arc<dyn UserChannel>>,
    /// `YYYY-MM-DD` for changelog entries. Defaults to today (UTC).
    pub today: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Loop(#[from] LoopError),
    #[error("{0}")]
    Setup(String),
}

pub struct Daemon {}

impl Daemon {
    /// Load the project at `root`. A missing spec is `DaemonError::Project`;
    /// a root that is not a git repository is `DaemonError::Setup` naming git.
    pub async fn open(root: &Path, options: DaemonOptions) -> Result<Self, DaemonError> {
        let _ = (root, options);
        todo!("R-200")
    }

    /// Run one task in Code mode, logging its events to
    /// `rizzcode/log/<run>.jsonl`. On `TaskDone` the task is marked `Done` in
    /// `rizzcode/tasks.json` and its stable checkpoint is promoted into
    /// `CHANGELOG.md` with the task's title as the summary and its
    /// requirements. Any other outcome changes neither file.
    pub async fn run_task(&self, task: &TaskId) -> Result<RunOutcome, DaemonError> {
        let _ = task;
        todo!("R-201")
    }

    /// Run `next_ready` tasks one after another until none is ready or a run
    /// ends other than `TaskDone`.
    pub async fn run_ready(&self) -> Result<Vec<(TaskId, RunOutcome)>, DaemonError> {
        todo!("R-202")
    }

    pub fn services(&self) -> Arc<dyn ProjectServices> {
        todo!("R-200")
    }

    pub fn host(&self) -> Arc<dyn SessionHost> {
        todo!("R-200")
    }
}
