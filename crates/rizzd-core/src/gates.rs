//! The gates: spec gate, red gate, green gate, and the stack that applies
//! them (with the mode policy and the test guard) to every planned action.

use crate::guard::{EditKind, TestGuard};
use crate::ids::{ReqId, TestName};
use crate::mode::{Action, Mode, ModePolicy};
use crate::paths::PathPolicy;
use crate::project::Task;
use crate::results::TestResults;
use crate::spec::MasterSpec;
use crate::testmap::TestMap;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum GateDecision {
    Allow,
    Refuse { refusal: Refusal },
}

impl GateDecision {
    pub fn refuse(refusal: Refusal) -> Self {
        GateDecision::Refuse { refusal }
    }

    pub fn is_allowed(&self) -> bool {
        matches!(self, GateDecision::Allow)
    }

    pub fn refusal(&self) -> Option<&Refusal> {
        match self {
            GateDecision::Allow => None,
            GateDecision::Refuse { refusal } => Some(refusal),
        }
    }
}

/// Why a gate said no. The `Display` text is what the model and the user see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Refusal {
    /// The spec has no goal or no constraint.
    SpecNotReady,
    /// The task names no requirement.
    NoRequirement,
    UnknownRequirement {
        id: ReqId,
    },
    NoDoneCondition {
        id: ReqId,
    },
    NoTests {
        id: ReqId,
    },
    /// A source edit before any of the task's tests was seen failing.
    NoRedTest,
    ModeForbids {
        mode: Mode,
        action: String,
    },
    /// An existing test or test-config file would change without approval.
    TestProtected {
        path: PathBuf,
    },
    /// A new test file carries a marker that skips or narrows tests.
    SkipMarker {
        path: PathBuf,
        marker: String,
    },
    OutsideRoot {
        path: PathBuf,
    },
    /// A spec or test change that has not been approved.
    ChangeNotApproved,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("R-049")
    }
}

/// Spec gate: may a Code-mode run start on this task?
pub struct SpecGate;

impl SpecGate {
    pub fn check(task: &Task, spec: &MasterSpec, map: &TestMap) -> GateDecision {
        let _ = (task, spec, map);
        todo!("R-040..R-044")
    }
}

/// Red gate: no source edit until one of the task's tests has been seen
/// failing in this run.
#[derive(Debug, Clone)]
pub struct RedGate {
    task_tests: Vec<TestName>,
    paths: PathPolicy,
    red_observed: bool,
}

impl RedGate {
    pub fn new(task_tests: Vec<TestName>, paths: PathPolicy) -> Self {
        Self { task_tests, paths, red_observed: false }
    }

    /// Feed a test run. Once any task test is `Failed`, red stays observed
    /// for the rest of the run.
    pub fn observe(&mut self, results: &TestResults) {
        let _ = (results, &self.task_tests);
        todo!("R-045")
    }

    pub fn is_red_observed(&self) -> bool {
        todo!("R-045")
    }

    /// Decide a write or delete of `rel_path`.
    pub fn check_write(&self, rel_path: &Path) -> GateDecision {
        let _ = (rel_path, &self.paths, self.red_observed);
        todo!("R-045..R-046")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum StepVerdict {
    Done,
    NotDone {
        /// Tests that ran and did not pass (failed or skipped), ascending.
        failing: Vec<TestName>,
        /// Tests with no result in this run, ascending.
        missing: Vec<TestName>,
    },
}

/// Green gate: a step is done only when its tests and all earlier tests pass.
pub struct GreenGate;

impl GreenGate {
    pub fn evaluate(task_tests: &[TestName], earlier_tests: &[TestName], results: &TestResults) -> StepVerdict {
        let _ = (task_tests, earlier_tests, results);
        todo!("R-047..R-048")
    }
}

/// The gates every planned action passes through, in order: mode policy,
/// then for writes and deletes the test guard, then the red gate.
pub struct GateStack {
    pub root: PathBuf,
    pub mode: Mode,
    pub mode_policy: ModePolicy,
    pub guard: TestGuard,
    pub red: RedGate,
}

impl GateStack {
    /// `content` is the new file text for a write, when known.
    pub fn check(&self, action: &Action, content: Option<&str>) -> GateDecision {
        let _ = (action, content, EditKind::Modify);
        todo!("R-050")
    }
}
