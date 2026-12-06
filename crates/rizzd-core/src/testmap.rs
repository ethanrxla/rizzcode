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
        let _ = src;
        todo!("R-010")
    }

    /// Tests mapped to `id`; empty when none.
    pub fn tests_for(&self, id: ReqId) -> &[TestName] {
        let _ = id;
        todo!("R-010")
    }

    pub fn all_tests(&self) -> BTreeSet<TestName> {
        todo!("R-010")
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
        todo!("R-015")
    }
}

pub fn spec_check(spec: &MasterSpec, map: &TestMap) -> SpecReport {
    let _ = (spec, map);
    todo!("R-011..R-015")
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
        todo!("R-016")
    }
}

pub fn requirement_coverage(spec: &MasterSpec, map: &TestMap, results: &TestResults) -> Coverage {
    let _ = (spec, map, results);
    todo!("R-016")
}
