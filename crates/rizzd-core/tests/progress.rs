//! Progress report: R-210.

use rizzd_core::ids::{ReqId, TaskId, TestName};
use rizzd_core::progress::{RequirementState, progress_report};
use rizzd_core::project::{Task, TaskList, TaskStatus};
use rizzd_core::results::{TestOutcome, TestResults};
use rizzd_core::spec::{MasterSpec, Requirement};
use rizzd_core::testmap::{TestMap, requirement_coverage};

fn req(n: u32, title: &str) -> Requirement {
    Requirement { id: ReqId::new(n), title: title.into(), text: "When x, the system shall y.".into(), done_when: Some("y happens".into()) }
}

/// Spec order R-002, R-001, R-003: the report must follow it, not the IDs.
fn spec() -> MasterSpec {
    MasterSpec {
        title: "Toy".into(),
        revision: 4,
        goal: Some("Do a thing.".into()),
        constraints: vec!["Stdlib only".into()],
        requirements: vec![req(2, "Second"), req(1, "First"), req(3, "Third")],
    }
}

fn map() -> TestMap {
    TestMap::from_json(r#"{"specRevision": 4, "requirements": {"R-001": ["test_r001_a", "test_r001_b"], "R-002": ["test_r002_a"]}}"#)
        .expect("valid map")
}

fn t(name: &str) -> TestName {
    TestName::new(name)
}

fn results(outcomes: &[(&str, TestOutcome)]) -> TestResults {
    let mut r = TestResults::new();
    for (name, outcome) in outcomes {
        r.record(t(name), outcome.clone()).unwrap();
    }
    r
}

fn task(id: &str, reqs: &[u32], deps: &[&str], status: TaskStatus) -> Task {
    Task {
        id: TaskId::new(id),
        title: format!("Task {id}"),
        requirements: reqs.iter().copied().map(ReqId::new).collect(),
        depends_on: deps.iter().copied().map(TaskId::new).collect(),
        status,
    }
}

fn tasks(t1: TaskStatus, t2: TaskStatus) -> TaskList {
    TaskList { tasks: vec![task("T-001", &[1], &[], t1), task("T-002", &[2], &["T-001"], t2)] }
}

#[test]
fn test_r210_lists_each_requirement_in_spec_order_with_its_state() {
    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Skipped), ("test_r002_a", TestOutcome::Passed)]);
    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Todo, TaskStatus::Todo));

    let rows: Vec<(ReqId, &str, &RequirementState)> = report.requirements.iter().map(|r| (r.id, r.title.as_str(), &r.state)).collect();
    assert_eq!(
        rows,
        vec![
            (ReqId::new(2), "Second", &RequirementState::Done),
            (ReqId::new(1), "First", &RequirementState::Failing { tests: vec![t("test_r001_b")] }),
            (ReqId::new(3), "Third", &RequirementState::Untested),
        ]
    );
    assert_eq!(report.revision, 4);
    assert_eq!((report.done(), report.total()), (1, 3));
}

#[test]
fn test_r210_done_requirements_match_requirement_coverage() {
    let spec = spec();
    let map = map();
    for run in [
        results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Skipped), ("test_r002_a", TestOutcome::Passed)]),
        results(&[
            ("test_r001_a", TestOutcome::Passed),
            ("test_r001_b", TestOutcome::Passed),
            ("test_r002_a", TestOutcome::Failed { message: None }),
        ]),
        results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]),
        TestResults::new(),
    ] {
        let report = progress_report(&spec, &map, &run, &TaskList::default());
        let done: Vec<ReqId> = report.requirements.iter().filter(|r| r.state == RequirementState::Done).map(|r| r.id).collect();
        assert_eq!(done, requirement_coverage(&spec, &map, &run).covered);
    }
}

#[test]
fn test_r210_a_test_absent_from_the_run_is_failing() {
    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]);
    let report = progress_report(&spec(), &map(), &run, &TaskList::default());
    let first = report.requirements.iter().find(|r| r.id == ReqId::new(1)).unwrap();
    assert_eq!(first.state, RequirementState::Failing { tests: vec![t("test_r001_b")] });

    let run = results(&[
        ("test_r001_a", TestOutcome::Failed { message: Some("boom".into()) }),
        ("test_r001_b", TestOutcome::Passed),
        ("test_r002_a", TestOutcome::Passed),
    ]);
    let report = progress_report(&spec(), &map(), &run, &TaskList::default());
    let first = report.requirements.iter().find(|r| r.id == ReqId::new(1)).unwrap();
    assert_eq!(first.state, RequirementState::Failing { tests: vec![t("test_r001_a")] });

    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]);
    let report = progress_report(&spec(), &map(), &run, &TaskList::default());
    assert_eq!((report.done(), report.total()), (2, 3));
}

#[test]
fn test_r210_names_the_next_ready_task() {
    let run = TestResults::new();
    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Todo, TaskStatus::Todo));
    assert_eq!(report.next_task.as_ref().map(|t| t.id.as_str()), Some("T-001"));

    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Todo));
    let next = report.next_task.expect("T-002 is ready");
    assert_eq!((next.id.as_str(), next.title.as_str()), ("T-002", "Task T-002"));

    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Done));
    assert_eq!(report.next_task, None);
}

#[test]
fn test_r210_a_done_task_whose_tests_fail_is_regressed() {
    let run = results(&[
        ("test_r001_a", TestOutcome::Passed),
        ("test_r001_b", TestOutcome::Failed { message: None }),
        ("test_r002_a", TestOutcome::Passed),
    ]);
    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Done));
    assert_eq!(report.regressed, vec![TaskId::new("T-001")]);
    assert_eq!(report.next_task.map(|t| t.id), Some(TaskId::new("T-001")), "a regressed task no longer counts as done");

    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]);
    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Done));
    assert!(report.regressed.is_empty());
    assert_eq!(report.next_task, None);
}
