//! Progress report: how far the code is along its spec (R-210).
//!
//! Every requirement in spec order is `Done`, `Failing` or `Untested`, judged
//! by the same rule as requirement coverage, with the next ready task.
//! `rizzd status` prints it (R-211).

use crate::ids::{ReqId, TestName};
use crate::project::{Task, TaskList};
use crate::results::TestResults;
use crate::spec::MasterSpec;
use crate::testmap::TestMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RequirementState {
    /// Tests are mapped to it and every one passed.
    Done,
    /// Tests are mapped to it and these did not pass (failed, skipped or
    /// absent from the run), in map order.
    Failing { tests: Vec<TestName> },
    /// No test is mapped to it.
    Untested,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequirementProgress {
    pub id: ReqId,
    pub title: String,
    pub state: RequirementState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// The spec's revision.
    pub revision: u32,
    /// Every requirement, in spec order.
    pub requirements: Vec<RequirementProgress>,
    /// `TaskList::next_ready`, or `None`.
    pub next_task: Option<Task>,
}

impl Progress {
    /// How many requirements are `Done`.
    pub fn done(&self) -> usize {
        unimplemented!("R-210")
    }

    /// How many requirements the spec has.
    pub fn total(&self) -> usize {
        unimplemented!("R-210")
    }
}

pub fn progress_report(_spec: &MasterSpec, _map: &TestMap, _results: &TestResults, _tasks: &TaskList) -> Progress {
    unimplemented!("R-210")
}
