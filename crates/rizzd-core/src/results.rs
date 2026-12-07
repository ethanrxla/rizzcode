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
        if self.outcomes.contains_key(&name) {
            return Err(ResultsError::DuplicateTest(name));
        }
        self.outcomes.insert(name, outcome);
        Ok(())
    }

    pub fn outcome(&self, name: &TestName) -> Option<&TestOutcome> {
        self.outcomes.get(name)
    }

    /// True only for `Passed`. Skipped and missing tests do not pass.
    pub fn passed(&self, name: &TestName) -> bool {
        matches!(self.outcomes.get(name), Some(TestOutcome::Passed))
    }

    /// Names whose outcome is `Failed`, ascending.
    pub fn failing(&self) -> Vec<TestName> {
        self.outcomes.iter().filter(|(_, o)| matches!(o, TestOutcome::Failed { .. })).map(|(n, _)| n.clone()).collect()
    }

    pub fn len(&self) -> usize {
        self.outcomes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every result, ascending by name.
    pub fn iter(&self) -> impl Iterator<Item = (&TestName, &TestOutcome)> {
        self.outcomes.iter()
    }

    /// How many tests passed.
    pub fn passed_count(&self) -> usize {
        self.outcomes.values().filter(|o| matches!(o, TestOutcome::Passed)).count()
    }

    /// Parse a JUnit XML report (pytest `--junitxml`, cargo-nextest, jest-junit).
    /// Each `<testcase name=..>` becomes one result: a `<failure>` or `<error>`
    /// child is `Failed` (its `message` attribute kept), `<skipped>` is
    /// `Skipped`, otherwise `Passed`. Accepts `<testsuites>` or a bare
    /// `<testsuite>` root.
    pub fn from_junit_xml(xml: &str) -> Result<Self, ResultsError> {
        junit::parse(xml)
    }
}

mod junit {
    use super::{ResultsError, TestOutcome, TestResults};
    use crate::ids::TestName;
    use quick_xml::Reader;
    use quick_xml::events::{BytesStart, Event};

    fn attr(e: &BytesStart<'_>, key: &str) -> Result<Option<String>, ResultsError> {
        for a in e.attributes() {
            let a = a.map_err(|err| ResultsError::BadReport(err.to_string()))?;
            if a.key.into_inner() == key {
                let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map_err(|err| ResultsError::BadReport(err.to_string()))?;
                return Ok(Some(v.into_owned()));
            }
        }
        Ok(None)
    }

    /// The test case being read: its name and outcome so far.
    struct Case {
        name: String,
        outcome: TestOutcome,
    }

    pub(super) fn parse(xml: &str) -> Result<TestResults, ResultsError> {
        let mut reader = Reader::from_str(xml);
        let mut results = TestResults::new();
        let mut saw_root = false;
        let mut depth = 0usize;
        let mut case: Option<Case> = None;

        let finish = |results: &mut TestResults, c: Case| results.record(TestName::new(c.name), c.outcome);

        loop {
            let ev = reader.read_event().map_err(|e| ResultsError::BadReport(e.to_string()))?;
            match ev {
                Event::Start(ref e) | Event::Empty(ref e) => {
                    let empty = matches!(ev, Event::Empty(_));
                    let qname = e.name();
                    let tag: &str = qname.into_inner();
                    if depth == 0 {
                        if tag != "testsuites" && tag != "testsuite" {
                            return Err(ResultsError::BadReport(format!("root element <{tag}>")));
                        }
                        saw_root = true;
                    }
                    match tag {
                        "testcase" => {
                            let name = attr(e, "name")?.ok_or_else(|| ResultsError::BadReport("testcase without a name".into()))?;
                            let c = Case { name, outcome: TestOutcome::Passed };
                            if empty {
                                finish(&mut results, c)?;
                            } else {
                                case = Some(c);
                            }
                        }
                        "failure" | "error" => {
                            if let Some(c) = case.as_mut() {
                                c.outcome = TestOutcome::Failed { message: attr(e, "message")? };
                            }
                        }
                        "skipped" => {
                            if let Some(c) = case.as_mut()
                                && !matches!(c.outcome, TestOutcome::Failed { .. })
                            {
                                c.outcome = TestOutcome::Skipped;
                            }
                        }
                        _ => {}
                    }
                    if !empty {
                        depth += 1;
                    }
                }
                Event::End(ref e) => {
                    depth = depth.saturating_sub(1);
                    if e.name().into_inner() == "testcase"
                        && let Some(c) = case.take()
                    {
                        finish(&mut results, c)?;
                    }
                }
                Event::Text(ref t) if depth == 0 && !t.trim().is_empty() => {
                    return Err(ResultsError::BadReport("text outside the root element".into()));
                }
                Event::Eof => break,
                _ => {}
            }
        }
        if !saw_root {
            return Err(ResultsError::BadReport("no <testsuites> or <testsuite> element".into()));
        }
        Ok(results)
    }
}
