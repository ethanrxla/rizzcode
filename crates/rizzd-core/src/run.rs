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

use crate::gates::{GateDecision, GreenGate, Refusal, StepVerdict};
use crate::ids::TestName;
use crate::results::{TestOutcome, TestResults};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    TestKeepsFailing {
        test: TestName,
        attempts: u32,
    },
    ModelError {
        message: String,
    },
    /// The task's tests passed before any of them was seen failing (R-218).
    TestsPassedBeforeCode {
        tests: Vec<TestName>,
    },
    /// The drift check flagged the green diff (R-095).
    Drift {
        flags: Vec<crate::agent::DriftFlag>,
    },
    /// The spec cross-check found a contradiction (R-219).
    SpecContradiction {
        conflicts: Vec<crate::agent::SpecConflict>,
    },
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
        matches!(self, RunState::Refused { .. } | RunState::TaskDone | RunState::Stopped { .. })
    }

    fn name(&self) -> &'static str {
        match self {
            RunState::Idle => "idle",
            RunState::Gating => "gating",
            RunState::Refused { .. } => "refused",
            RunState::Red => "red",
            RunState::Green => "green",
            RunState::Checkpointing => "checkpointing",
            RunState::AwaitingUser { .. } => "awaiting_user",
            RunState::TaskDone => "task_done",
            RunState::Stopped { .. } => "stopped",
        }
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
    /// Consecutive failed runs per task test since red was observed.
    failures: BTreeMap<TestName, u32>,
}

impl RunMachine {
    pub fn new(config: RunConfig) -> Self {
        Self { config, state: RunState::Idle, steps: 0, failures: BTreeMap::new() }
    }

    pub fn state(&self) -> &RunState {
        &self.state
    }

    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// Apply one event. On error the state is unchanged.
    pub fn handle(&mut self, event: RunEventIn) -> Result<&RunState, TransitionError> {
        let bad =
            |state: &RunState, event: &RunEventIn| TransitionError { state: state.name().to_owned(), event: event_name(event).to_owned() };
        if self.state.is_terminal() {
            return Err(bad(&self.state, &event));
        }
        let next = match (&self.state, &event) {
            (_, RunEventIn::Cancel) => RunState::Stopped { reason: StopReason::Cancelled },
            (RunState::Idle, RunEventIn::Start) => RunState::Gating,
            (RunState::Gating, RunEventIn::Gate(GateDecision::Allow)) => RunState::Red,
            (RunState::Gating, RunEventIn::Gate(GateDecision::Refuse { refusal })) => RunState::Refused { refusal: refusal.clone() },
            (RunState::AwaitingUser { resume }, RunEventIn::QuestionAnswered) => (**resume).clone(),
            (RunState::Red | RunState::Green | RunState::Checkpointing, RunEventIn::QuestionAsked) => {
                RunState::AwaitingUser { resume: Box::new(self.state.clone()) }
            }
            (RunState::Red | RunState::Green | RunState::Checkpointing, RunEventIn::StepTaken) => {
                if self.steps + 1 >= self.config.max_steps {
                    RunState::Stopped { reason: StopReason::MaxSteps }
                } else {
                    self.state.clone()
                }
            }
            (RunState::Checkpointing, RunEventIn::Checkpointed { stable: true }) => RunState::TaskDone,
            (RunState::Checkpointing, RunEventIn::Checkpointed { stable: false }) => RunState::Green,
            (RunState::Red | RunState::Green, RunEventIn::Checkpointed { stable: false }) => self.state.clone(),
            (RunState::Red, RunEventIn::TestsRan { results, task_tests, earlier_tests }) => {
                if task_tests.iter().any(|t| matches!(results.outcome(t), Some(TestOutcome::Failed { .. }))) {
                    RunState::Green
                } else if GreenGate::evaluate(task_tests, earlier_tests, results) == StepVerdict::Done {
                    RunState::Checkpointing
                } else {
                    RunState::Red
                }
            }
            (RunState::Green | RunState::Checkpointing, RunEventIn::TestsRan { results, task_tests, earlier_tests }) => {
                if GreenGate::evaluate(task_tests, earlier_tests, results) == StepVerdict::Done {
                    RunState::Checkpointing
                } else {
                    match self.count_failures(results, task_tests) {
                        Some((test, attempts)) => RunState::Stopped { reason: StopReason::TestKeepsFailing { test, attempts } },
                        None => RunState::Green,
                    }
                }
            }
            _ => return Err(bad(&self.state, &event)),
        };
        // Bookkeeping that only happens on a valid transition.
        match &event {
            RunEventIn::StepTaken => self.steps += 1,
            RunEventIn::TestsRan { results, task_tests, .. } if matches!(self.state, RunState::Green | RunState::Checkpointing) => {
                self.apply_failures(results, task_tests);
            }
            _ => {}
        }
        self.state = next;
        Ok(&self.state)
    }

    /// The counts after this run, without changing them.
    fn next_failures(&self, results: &TestResults, task_tests: &[TestName]) -> BTreeMap<TestName, u32> {
        let mut counts = self.failures.clone();
        for t in task_tests {
            match results.outcome(t) {
                Some(TestOutcome::Passed) => {
                    counts.remove(t);
                }
                Some(TestOutcome::Failed { .. }) => *counts.entry(t.clone()).or_default() += 1,
                _ => {}
            }
        }
        counts
    }

    fn count_failures(&self, results: &TestResults, task_tests: &[TestName]) -> Option<(TestName, u32)> {
        let max = self.config.max_consecutive_failures;
        self.next_failures(results, task_tests).into_iter().find(|(_, n)| max > 0 && *n >= max)
    }

    fn apply_failures(&mut self, results: &TestResults, task_tests: &[TestName]) {
        self.failures = self.next_failures(results, task_tests);
    }
}

fn event_name(e: &RunEventIn) -> &'static str {
    match e {
        RunEventIn::Start => "start",
        RunEventIn::Gate(_) => "gate",
        RunEventIn::TestsRan { .. } => "tests_ran",
        RunEventIn::StepTaken => "step_taken",
        RunEventIn::Checkpointed { .. } => "checkpointed",
        RunEventIn::QuestionAsked => "question_asked",
        RunEventIn::QuestionAnswered => "question_answered",
        RunEventIn::Cancel => "cancel",
    }
}
