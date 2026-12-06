//! The run state machine for one task.
//!
//! ```text
//! Idle --Start--> Gating --Gate(Allow)--> Red --Tests(task test fails)--> Green
//!                   |                      ^                               |
//!                   +--Gate(Refuse)--> Refused        Tests(all pass) -----+--> Checkpointing
//! Checkpointing --Checkpointed(stable)--> TaskDone
//! Checkpointing --Checkpointed(not stable)--> Green
//! any live state --QuestionAsked--> AwaitingUser --QuestionAnswered--> back
//! any live state --Cancel / step limit / test keeps failing--> Stopped
//! ```

use crate::gates::{GateDecision, Refusal};
use crate::ids::TestName;
use crate::results::TestResults;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunConfig {
    /// Model steps allowed per task before the run stops.
    pub max_steps: u32,
    /// Consecutive failing runs of one task test, after red was observed,
    /// before the run stops and comes back to the user.
    pub max_consecutive_failures: u32,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self { max_steps: 40, max_consecutive_failures: 3 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum StopReason {
    Cancelled,
    MaxSteps,
    TestKeepsFailing { test: TestName, attempts: u32 },
    ModelError { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RunState {
    Idle,
    Gating,
    Refused { refusal: Refusal },
    Red,
    Green,
    Checkpointing,
    AwaitingUser { resume: Box<RunState> },
    TaskDone,
    Stopped { reason: StopReason },
}

impl RunState {
    /// `Refused`, `TaskDone` and `Stopped` are terminal.
    pub fn is_terminal(&self) -> bool {
        todo!("R-070")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunEventIn {
    Start,
    Gate(GateDecision),
    /// A test run. `task_tests` are the task's tests; `earlier_tests` the
    /// tests of tasks already done.
    TestsRan {
        results: TestResults,
        task_tests: Vec<TestName>,
        earlier_tests: Vec<TestName>,
    },
    /// One model step finished (counted against `max_steps`).
    StepTaken,
    Checkpointed {
        stable: bool,
    },
    QuestionAsked,
    QuestionAnswered,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{event} is not valid in state {state}")]
pub struct TransitionError {
    pub state: String,
    pub event: String,
}

#[derive(Debug, Clone)]
pub struct RunMachine {
    config: RunConfig,
    state: RunState,
    steps: u32,
}

impl RunMachine {
    pub fn new(config: RunConfig) -> Self {
        Self { config, state: RunState::Idle, steps: 0 }
    }

    pub fn state(&self) -> &RunState {
        &self.state
    }

    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// Apply one event. On error the state is unchanged.
    pub fn handle(&mut self, event: RunEventIn) -> Result<&RunState, TransitionError> {
        let _ = (event, &self.config);
        todo!("R-070..R-078")
    }
}
