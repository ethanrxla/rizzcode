//! The gates: spec gate, red gate, green gate, and the stack that applies
//! them (with the mode policy and the test guard) to every planned action.

use crate::guard::{EditKind, TestGuard};
use crate::ids::{ReqId, TestName};
use crate::locks::LockGuard;
use crate::mode::{Action, Mode, ModePolicy};
use crate::paths::{PathClass, PathPolicy};
use crate::project::Task;
use crate::results::{TestOutcome, TestResults};
use crate::spec::MasterSpec;
use crate::testmap::TestMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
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
    /// A path the user locked, or a locked block (its first and last lines).
    Locked {
        path: PathBuf,
        lines: Option<(usize, usize)>,
    },
    /// A new test file whose path the user has not approved (R-057).
    TestNotApproved {
        path: PathBuf,
    },
    /// An outside tool that is not on the Plan/Review allowlist (R-244).
    ToolNotAllowed {
        tool: String,
        mode: Mode,
    },
    /// An edit outside the lines an edit comment names (R-258).
    OutOfScope {
        path: PathBuf,
        lines: (usize, usize),
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::SpecNotReady => {
                f.write_str("The master spec is not ready: it needs a goal and at least one constraint before any code is written.")
            }
            Refusal::NoRequirement => f.write_str("This task names no requirement, so there is nothing to build or test against."),
            Refusal::UnknownRequirement { id } => write!(f, "This task names {id}, which the master spec does not define."),
            Refusal::NoDoneCondition { id } => write!(f, "{id} has no `Done when:` condition, so nobody can tell when it is done."),
            Refusal::NoTests { id } => write!(f, "{id} has no tests in rizzcode/tests.map.json; write and map a failing test first."),
            Refusal::NoRedTest => f.write_str(
                "Refused: no source edits until one of this task's tests has been seen failing. \
                 Run the tests (or write a failing test) first.",
            ),
            Refusal::ModeForbids { mode, action } => write!(f, "{} mode does not allow this: {action}.", mode.id()),
            Refusal::TestProtected { path } => write!(
                f,
                "{} is a locked test file. Tests are not edited to get green; propose a spec and test change instead.",
                path.display()
            ),
            Refusal::SkipMarker { path, marker } => {
                write!(f, "{} would add `{marker}`, which skips or narrows tests. Tests may not be skipped.", path.display())
            }
            Refusal::OutsideRoot { path } => write!(f, "{} is outside the project root.", path.display()),
            Refusal::ChangeNotApproved => f.write_str("This spec or test change has not been approved by the user."),
            Refusal::Locked { path, lines: None } => write!(
                f,
                "{} is locked by the user: agents may not create, change or delete it. Ask the user to unlock it if it must change.",
                path.display()
            ),
            Refusal::Locked { path, lines: Some((first, last)) } => write!(
                f,
                "{} lines {first}-{last} are a block the user locked: keep those lines exactly as they are (moving the whole block is fine). \
                 Ask the user to unlock it if it must change.",
                path.display()
            ),
            Refusal::TestNotApproved { path } => write!(
                f,
                "{} would be a new test file. New tests go through the change flow: propose them and wait for the user's approval.",
                path.display()
            ),
            Refusal::ToolNotAllowed { tool, mode } => {
                write!(f, "{tool} is not on the allow list for {} mode in .rizzcode/mcp.json; the user can allow it.", mode.id())
            }
            Refusal::OutOfScope { path, lines: (first, last) } => {
                write!(f, "This edit is limited to {} lines {first}-{last}: change only those lines.", path.display())
            }
        }
    }
}

/// Spec gate: may a Code-mode run start on this task?
pub struct SpecGate;

impl SpecGate {
    pub fn check(task: &Task, spec: &MasterSpec, map: &TestMap) -> GateDecision {
        if spec.goal.as_deref().is_none_or(|g| g.trim().is_empty()) || spec.constraints.is_empty() {
            return GateDecision::refuse(Refusal::SpecNotReady);
        }
        if task.requirements.is_empty() {
            return GateDecision::refuse(Refusal::NoRequirement);
        }
        for &id in &task.requirements {
            let Some(req) = spec.requirement(id) else {
                return GateDecision::refuse(Refusal::UnknownRequirement { id });
            };
            if req.done_when.as_deref().is_none_or(|d| d.trim().is_empty()) {
                return GateDecision::refuse(Refusal::NoDoneCondition { id });
            }
            if map.tests_for(id).is_empty() {
                return GateDecision::refuse(Refusal::NoTests { id });
            }
        }
        GateDecision::Allow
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
        if self.task_tests.iter().any(|t| matches!(results.outcome(t), Some(TestOutcome::Failed { .. }))) {
            self.red_observed = true;
        }
    }

    pub fn is_red_observed(&self) -> bool {
        self.red_observed
    }

    pub fn task_tests(&self) -> &[TestName] {
        &self.task_tests
    }

    /// Decide a write or delete of `rel_path`.
    pub fn check_write(&self, rel_path: &Path) -> GateDecision {
        if self.paths.classify(rel_path) == PathClass::Source && !self.red_observed {
            GateDecision::refuse(Refusal::NoRedTest)
        } else {
            GateDecision::Allow
        }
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
        let all: BTreeSet<&TestName> = task_tests.iter().chain(earlier_tests).collect();
        let mut failing = Vec::new();
        let mut missing = Vec::new();
        for t in all {
            match results.outcome(t) {
                Some(TestOutcome::Passed) => {}
                Some(_) => failing.push(t.clone()),
                None => missing.push(t.clone()),
            }
        }
        if failing.is_empty() && missing.is_empty() { StepVerdict::Done } else { StepVerdict::NotDone { failing, missing } }
    }
}

/// The gates every planned action passes through, in order: mode policy,
/// then for writes and deletes the lock guard and the test guard, then the
/// red gate.
pub struct GateStack {
    pub root: PathBuf,
    pub mode: Mode,
    pub mode_policy: ModePolicy,
    pub locks: LockGuard,
    pub guard: TestGuard,
    pub red: RedGate,
}

impl GateStack {
    /// `content` is the new file text for a write, when known.
    pub fn check(&self, action: &Action, content: Option<&str>) -> GateDecision {
        let path = match action {
            Action::Read { path } | Action::Write { path } | Action::Delete { path } => Some(path),
            _ => None,
        };
        if let Some(path) = path
            && !is_inside_root(path)
        {
            return GateDecision::refuse(Refusal::OutsideRoot { path: path.clone() });
        }
        let decision = self.mode_policy.check(self.mode, action);
        if !decision.is_allowed() {
            return decision;
        }
        let (path, kind) = match action {
            Action::Write { path } => (path, if self.root.join(path).exists() { EditKind::Modify } else { EditKind::Create }),
            Action::Delete { path } => (path, EditKind::Delete),
            _ => return GateDecision::Allow,
        };
        let old = std::fs::read_to_string(self.root.join(path)).ok();
        let decision = self.locks.check_edit(path, kind, old.as_deref(), content);
        if !decision.is_allowed() {
            return decision;
        }
        let decision = self.guard.check_edit(path, kind, content);
        if !decision.is_allowed() {
            return decision;
        }
        self.red.check_write(path)
    }
}

impl GateStack {
    /// Let the test guard and the lock guard allow edits to the approved
    /// paths, when the approvals are for `spec_revision` (R-250).
    pub fn apply_approvals(&mut self, approved: &crate::locks::ApprovedPaths, spec_revision: u32) {
        let _ = (approved, spec_revision);
        todo!("R-250: scaffold, implemented after the r4 lock")
    }

    /// The lock refusal an allowed edit would have got without its approval,
    /// so the caller can report `LockLifted` and `Relocked` (R-250).
    pub fn lifted_lock(&self, action: &Action, content: Option<&str>) -> Option<Refusal> {
        let _ = (action, content);
        todo!("R-250: scaffold, implemented after the r4 lock")
    }
}

/// True for a relative path with no `..`, root or drive component.
pub fn is_inside_root(rel_path: &Path) -> bool {
    use std::path::Component;
    let text = rel_path.to_string_lossy();
    if text.starts_with('/') || text.starts_with('\\') || text.as_bytes().get(1) == Some(&b':') {
        return false;
    }
    rel_path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) && !text.split(['/', '\\']).any(|seg| seg == "..")
}
