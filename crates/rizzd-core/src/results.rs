//! Test results, keyed by bare test name.

use crate::ids::TestName;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum TestOutcome {
    Passed,
    Failed { message: Option<String> },
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TestResults {
    outcomes: BTreeMap<TestName, TestOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResultsError {
    #[error("{0} appears twice in one test run")]
    DuplicateTest(TestName),
    #[error("not a JUnit XML report: {0}")]
    BadReport(String),
}

impl TestResults {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, name: TestName, outcome: TestOutcome) -> Result<(), ResultsError> {
        let _ = (name, outcome);
        todo!("R-017")
    }

    pub fn outcome(&self, name: &TestName) -> Option<&TestOutcome> {
        let _ = name;
        todo!("R-017")
    }

    /// True only for `Passed`. Skipped and missing tests do not pass.
    pub fn passed(&self, name: &TestName) -> bool {
        let _ = name;
        todo!("R-017")
    }

    /// Names whose outcome is `Failed`, ascending.
    pub fn failing(&self) -> Vec<TestName> {
        todo!("R-017")
    }

    pub fn len(&self) -> usize {
        todo!("R-017")
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Parse a JUnit XML report (pytest `--junitxml`, cargo-nextest, jest-junit).
    /// Each `<testcase name=..>` becomes one result: a `<failure>` or `<error>`
    /// child is `Failed` (its `message` attribute kept), `<skipped>` is
    /// `Skipped`, otherwise `Passed`. Accepts `<testsuites>` or a bare
    /// `<testsuite>` root.
    pub fn from_junit_xml(xml: &str) -> Result<Self, ResultsError> {
        let _ = xml;
        todo!("R-018")
    }
}
