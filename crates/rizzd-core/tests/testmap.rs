//! Test map, spec check, coverage and test results: R-010..R-018.

use rizzd_core::ids::{ReqId, TestName};
use rizzd_core::results::{ResultsError, TestOutcome, TestResults};
use rizzd_core::spec::{MasterSpec, Requirement};
use rizzd_core::testmap::{TestMap, TestMapError, requirement_coverage, spec_check};

fn req(n: u32) -> Requirement {
    Requirement {
        id: ReqId::new(n),
        title: format!("Requirement {n}"),
        text: "When x, the system shall y.".into(),
        done_when: Some("y happens".into()),
    }
}

fn spec(revision: u32, ids: &[u32]) -> MasterSpec {
    MasterSpec {
        title: "Toy".into(),
        revision,
        goal: Some("Do a thing.".into()),
        constraints: vec!["Stdlib only".into()],
        requirements: ids.iter().copied().map(req).collect(),
    }
}

const MAP: &str = r#"{
  "specRevision": 3,
  "requirements": {
    "R-001": ["test_r001_a", "test_r001_b"],
    "R-002": ["test_r002_a"]
  }
}"#;

fn map() -> TestMap {
    TestMap::from_json(MAP).expect("valid map")
}

fn t(name: &str) -> TestName {
    TestName::new(name)
}

fn results(entries: &[(&str, TestOutcome)]) -> TestResults {
    let mut r = TestResults::new();
    for (name, outcome) in entries {
        r.record(t(name), outcome.clone()).unwrap();
    }
    r
}

fn failed() -> TestOutcome {
    TestOutcome::Failed { message: None }
}

#[test]
fn test_r010_parses_map() {
    let m = map();
    assert_eq!(m.spec_revision, 3);
    assert_eq!(m.tests_for(ReqId::new(1)), &[t("test_r001_a"), t("test_r001_b")]);
    assert_eq!(m.all_tests().len(), 3);
}

#[test]
fn test_r010_unmapped_requirement_has_no_tests() {
    assert!(map().tests_for(ReqId::new(9)).is_empty());
}

#[test]
fn test_r010_rejects_invalid_json() {
    assert!(matches!(TestMap::from_json("{ not json"), Err(TestMapError::Invalid(_))));
    assert!(matches!(TestMap::from_json(r#"{"specRevision": 1, "requirements": {"bogus": []}}"#), Err(TestMapError::Invalid(_))));
}

#[test]
fn test_r010_rejects_a_test_mapped_twice() {
    let src = r#"{"specRevision": 1, "requirements": {"R-001": ["test_x"], "R-002": ["test_x"]}}"#;
    match TestMap::from_json(src) {
        Err(TestMapError::TestMappedTwice { test, first, second }) => {
            assert_eq!(test, t("test_x"));
            assert_eq!((first, second), (ReqId::new(1), ReqId::new(2)));
        }
        other => panic!("expected TestMappedTwice, got {other:?}"),
    }
}

#[test]
fn test_r011_reports_revision_mismatch() {
    let report = spec_check(&spec(4, &[1, 2]), &map());
    assert_eq!(report.revision_mismatch, Some((4, 3)));
    assert!(spec_check(&spec(3, &[1, 2]), &map()).revision_mismatch.is_none());
}

#[test]
fn test_r012_reports_untested_requirements_in_spec_order() {
    let report = spec_check(&spec(3, &[5, 1, 4, 2]), &map());
    assert_eq!(report.untested, vec![ReqId::new(5), ReqId::new(4)]);
}

#[test]
fn test_r013_reports_mapped_ids_the_spec_lacks() {
    let report = spec_check(&spec(3, &[2]), &map());
    assert_eq!(report.unknown, vec![ReqId::new(1)]);
}

#[test]
fn test_r014_reports_missing_goal_and_constraints() {
    let mut s = spec(3, &[1, 2]);
    s.goal = None;
    s.constraints.clear();
    let report = spec_check(&s, &map());
    assert!(report.missing_goal);
    assert!(report.missing_constraints);
}

#[test]
fn test_r015_ready_only_when_nothing_is_wrong() {
    assert!(spec_check(&spec(3, &[1, 2]), &map()).is_ready());
    assert!(!spec_check(&spec(4, &[1, 2]), &map()).is_ready(), "revision mismatch");
    assert!(!spec_check(&spec(3, &[1, 2, 3]), &map()).is_ready(), "untested");
    assert!(!spec_check(&spec(3, &[2]), &map()).is_ready(), "unknown id");
    let mut no_goal = spec(3, &[1, 2]);
    no_goal.goal = None;
    assert!(!spec_check(&no_goal, &map()).is_ready(), "no goal");
    let mut no_constraints = spec(3, &[1, 2]);
    no_constraints.constraints.clear();
    assert!(!spec_check(&no_constraints, &map()).is_ready(), "no constraints");
}

#[test]
fn test_r016_coverage_counts_requirements_whose_tests_all_pass() {
    let s = spec(3, &[1, 2, 3]);
    let r = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Passed), ("test_r002_a", failed())]);
    let c = requirement_coverage(&s, &map(), &r);
    assert_eq!(c.covered, vec![ReqId::new(1)]);
    assert_eq!(c.uncovered, vec![ReqId::new(2), ReqId::new(3)]);
    assert!((c.ratio() - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn test_r016_skipped_or_missing_tests_do_not_cover() {
    let s = spec(3, &[1]);
    let skipped = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Skipped)]);
    assert_eq!(requirement_coverage(&s, &map(), &skipped).covered, Vec::<ReqId>::new());
    let missing = results(&[("test_r001_a", TestOutcome::Passed)]);
    assert_eq!(requirement_coverage(&s, &map(), &missing).covered, Vec::<ReqId>::new());
}

#[test]
fn test_r016_ratio_is_zero_for_an_empty_spec() {
    let c = requirement_coverage(&spec(3, &[]), &map(), &TestResults::new());
    assert_eq!(c.ratio(), 0.0);
}

#[test]
fn test_r017_rejects_duplicate_results() {
    let mut r = TestResults::new();
    r.record(t("test_a"), TestOutcome::Passed).unwrap();
    assert_eq!(r.record(t("test_a"), failed()), Err(ResultsError::DuplicateTest(t("test_a"))));
}

#[test]
fn test_r017_only_passed_counts_as_passing() {
    let r = results(&[("test_c", failed()), ("test_a", TestOutcome::Passed), ("test_b", TestOutcome::Skipped), ("test_d", failed())]);
    assert!(r.passed(&t("test_a")));
    assert!(!r.passed(&t("test_b")));
    assert!(!r.passed(&t("test_c")));
    assert!(!r.passed(&t("test_missing")));
    assert_eq!(r.failing(), vec![t("test_c"), t("test_d")]);
    assert_eq!(r.len(), 4);
    assert_eq!(r.outcome(&t("test_b")), Some(&TestOutcome::Skipped));
}

const PYTEST_JUNIT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<testsuites name="pytest tests">
  <testsuite name="pytest" errors="1" failures="1" skipped="1" tests="4">
    <testcase classname="rizzcode.tests.test_wc" name="test_r001_counts_words" time="0.001" />
    <testcase classname="rizzcode.tests.test_wc" name="test_r002_empty_is_zero" time="0.001">
      <failure message="assert 1 == 0">def test_r002_empty_is_zero(): ...</failure>
    </testcase>
    <testcase classname="rizzcode.tests.test_wc" name="test_r003_chars" time="0.001">
      <error message="ImportError: wc">Traceback</error>
    </testcase>
    <testcase classname="rizzcode.tests.test_wc" name="test_r004_later" time="0.000">
      <skipped type="pytest.skip" message="not yet">skip</skipped>
    </testcase>
  </testsuite>
</testsuites>"#;

#[test]
fn test_r018_parses_junit_report() {
    let r = TestResults::from_junit_xml(PYTEST_JUNIT).expect("valid report");
    assert_eq!(r.len(), 4);
    assert_eq!(r.outcome(&t("test_r001_counts_words")), Some(&TestOutcome::Passed));
    assert_eq!(r.outcome(&t("test_r002_empty_is_zero")), Some(&TestOutcome::Failed { message: Some("assert 1 == 0".into()) }));
    assert!(matches!(r.outcome(&t("test_r003_chars")), Some(TestOutcome::Failed { .. })));
    assert_eq!(r.outcome(&t("test_r004_later")), Some(&TestOutcome::Skipped));
}

#[test]
fn test_r018_accepts_bare_testsuite_root() {
    let xml = r#"<testsuite name="x" tests="1"><testcase name="test_only" classname="a"/></testsuite>"#;
    let r = TestResults::from_junit_xml(xml).expect("valid report");
    assert!(r.passed(&t("test_only")));
}

#[test]
fn test_r018_rejects_non_junit_input() {
    assert!(matches!(TestResults::from_junit_xml("hello"), Err(ResultsError::BadReport(_))));
    assert!(matches!(TestResults::from_junit_xml("<html><body/></html>"), Err(ResultsError::BadReport(_))));
}
