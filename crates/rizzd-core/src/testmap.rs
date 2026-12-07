//! `rizzcode/tests.map.json`: which tests prove which requirement, and the
//! checks built on it (spec readiness, requirement coverage).
//!
//! ```json
//! { "specRevision": 3,
//!   "requirements": { "R-001": ["test_r001_reads_revision"] } }
//! ```

use crate::ids::{ReqId, TestName};
use crate::results::TestResults;
use crate::spec::MasterSpec;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestMap {
    pub spec_revision: u32,
    pub requirements: BTreeMap<ReqId, Vec<TestName>>,
}

#[derive(Debug, thiserror::Error)]
pub enum TestMapError {
    #[error("tests.map.json is not valid: {0}")]
    Invalid(String),
    #[error("{test} is mapped to both {first} and {second}")]
    TestMappedTwice { test: TestName, first: ReqId, second: ReqId },
}

impl TestMap {
    pub fn from_json(src: &str) -> Result<Self, TestMapError> {
        let map: TestMap = serde_json::from_str(src).map_err(|e| TestMapError::Invalid(e.to_string()))?;
        let mut owner: BTreeMap<&TestName, ReqId> = BTreeMap::new();
        for (id, tests) in &map.requirements {
            for t in tests {
                if let Some(first) = owner.insert(t, *id) {
                    return Err(TestMapError::TestMappedTwice { test: t.clone(), first, second: *id });
                }
            }
        }
        Ok(map)
    }

    /// Tests mapped to `id`; empty when none.
    pub fn tests_for(&self, id: ReqId) -> &[TestName] {
        self.requirements.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn all_tests(&self) -> BTreeSet<TestName> {
        self.requirements.values().flatten().cloned().collect()
    }
}

/// What `spec_check` found. The front screen shows this; `rizzd check` prints it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SpecReport {
    /// `(spec revision, map revision)` when they differ.
    pub revision_mismatch: Option<(u32, u32)>,
    /// Requirements in the spec with no mapped test, in spec order.
    pub untested: Vec<ReqId>,
    /// IDs in the map that the spec does not define, ascending.
    pub unknown: Vec<ReqId>,
    pub missing_goal: bool,
    pub missing_constraints: bool,
}

impl SpecReport {
    /// True when nothing above is wrong.
    pub fn is_ready(&self) -> bool {
        self.revision_mismatch.is_none()
            && self.untested.is_empty()
            && self.unknown.is_empty()
            && !self.missing_goal
            && !self.missing_constraints
    }
}

pub fn spec_check(spec: &MasterSpec, map: &TestMap) -> SpecReport {
    let defined: BTreeSet<ReqId> = spec.requirements.iter().map(|r| r.id).collect();
    SpecReport {
        revision_mismatch: (spec.revision != map.spec_revision).then_some((spec.revision, map.spec_revision)),
        untested: spec.requirements.iter().map(|r| r.id).filter(|id| map.tests_for(*id).is_empty()).collect(),
        unknown: map.requirements.keys().filter(|id| !defined.contains(id)).copied().collect(),
        missing_goal: spec.goal.as_deref().is_none_or(|g| g.trim().is_empty()),
        missing_constraints: spec.constraints.is_empty(),
    }
}

/// Coverage counted by requirement, not by line.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Coverage {
    /// Spec requirements whose mapped tests all passed, in spec order.
    pub covered: Vec<ReqId>,
    /// Every other spec requirement, in spec order.
    pub uncovered: Vec<ReqId>,
}

impl Coverage {
    /// `covered / (covered + uncovered)`; 0.0 when the spec has no requirements.
    pub fn ratio(&self) -> f64 {
        let total = self.covered.len() + self.uncovered.len();
        if total == 0 { 0.0 } else { self.covered.len() as f64 / total as f64 }
    }
}

pub fn requirement_coverage(spec: &MasterSpec, map: &TestMap, results: &TestResults) -> Coverage {
    let mut c = Coverage::default();
    for r in &spec.requirements {
        let tests = map.tests_for(r.id);
        if !tests.is_empty() && tests.iter().all(|t| results.passed(t)) {
            c.covered.push(r.id);
        } else {
            c.uncovered.push(r.id);
        }
    }
    c
}
