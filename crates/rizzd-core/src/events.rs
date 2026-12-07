//! What a run reports as it goes. The run log, the ACP agent and the CLI all
//! consume these.

use crate::gates::Refusal;
use crate::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
use crate::mode::Mode;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunEvent {
    RunStarted {
        run: RunId,
        task: TaskId,
        mode: Mode,
    },
    Reasoning {
        text: String,
    },
    Message {
        text: String,
    },
    ToolCall {
        call_id: String,
        tool: String,
        args: serde_json::Value,
    },
    ToolResult {
        call_id: String,
        ok: bool,
        output: String,
        files_touched: Vec<PathBuf>,
    },
    GateRefused {
        call_id: Option<String>,
        refusal: Refusal,
    },
    TestsRan {
        passed: usize,
        failed: usize,
        failing: Vec<TestName>,
    },
    Checkpointed {
        id: CheckpointId,
        stable: bool,
    },
    DriftFlagged {
        path: String,
        reason: String,
    },
    ModelSwitched {
        from: String,
        to: String,
        reason: String,
    },
    Question {
        id: String,
        text: String,
    },
    Answered {
        id: String,
        answer: String,
    },
    ChangeLogged {
        summary: String,
        requirements: Vec<ReqId>,
    },
    RunFinished {
        outcome: String,
    },
    /// Something the user should know that does not stop the run (R-098, R-255, R-219).
    Warning {
        text: String,
    },
    /// The spec cross-check found a conflict (R-219).
    SpecConflict {
        requirement: ReqId,
        with: Option<ReqId>,
        reason: String,
        contradiction: bool,
    },
    /// An approved path's lock is lifted for one edit (R-250).
    LockLifted {
        path: PathBuf,
        lines: Option<(usize, usize)>,
    },
    /// The lock is back after that edit (R-250).
    Relocked {
        path: PathBuf,
    },
    /// A file an agent changed against a lock was reverted (R-252).
    LockReverted {
        path: PathBuf,
        diff: String,
        agent_text: Option<String>,
    },
    /// A question that blocks a task was stored (R-221).
    QuestionRaised {
        id: String,
        task: Option<TaskId>,
        text: String,
    },
}

/// Where a run sends its events. Cheap to clone; sending never blocks and
/// never fails (events to a closed receiver are dropped).
#[derive(Debug, Clone)]
pub struct EventSink {
    tx: Option<mpsc::UnboundedSender<RunEvent>>,
}

impl EventSink {
    pub fn channel() -> (EventSink, mpsc::UnboundedReceiver<RunEvent>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (EventSink { tx: Some(tx) }, rx)
    }

    /// A sink that drops everything.
    pub fn discard() -> EventSink {
        EventSink { tx: None }
    }

    pub fn emit(&self, event: RunEvent) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(event);
        }
    }
}
