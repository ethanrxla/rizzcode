//! Progress report: how far the code is along its spec (R-210).
//!
//! Every requirement in spec order is `Done`, `Failing` or `Untested`, judged
//! by the same rule as requirement coverage, with the next ready task.
//! `rizzd status` prints it (R-211).

use crate::ids::{ReqId, TaskId, TestName};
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
    /// Tasks marked done whose requirements are not all `Done`, in file order (R-210).
    pub regressed: Vec<TaskId>,
    /// `TaskList::next_ready`, or `None`.
    pub next_task: Option<Task>,
}

impl Progress {
    /// How many requirements are `Done`.
    pub fn done(&self) -> usize {
        self.requirements.iter().filter(|r| r.state == RequirementState::Done).count()
    }

    /// How many requirements the spec has.
    pub fn total(&self) -> usize {
        self.requirements.len()
    }

    /// True when every requirement is `Done`.
    pub fn is_complete(&self) -> bool {
        self.done() == self.total()
    }
}

pub fn progress_report(spec: &MasterSpec, map: &TestMap, results: &TestResults, tasks: &TaskList) -> Progress {
    let requirements = spec
        .requirements
        .iter()
        .map(|r| {
            let mapped = map.tests_for(r.id);
            let not_passing: Vec<TestName> = mapped.iter().filter(|t| !results.passed(t)).cloned().collect();
            let state = if mapped.is_empty() {
                RequirementState::Untested
            } else if not_passing.is_empty() {
                RequirementState::Done
            } else {
                RequirementState::Failing { tests: not_passing }
            };
            RequirementProgress { id: r.id, title: r.title.clone(), state }
        })
        .collect();
    // Regressed tasks (R-210, r4): scaffold, implemented after the r4 lock.
    Progress { revision: spec.revision, requirements, regressed: Vec::new(), next_task: tasks.next_ready().cloned() }
}
