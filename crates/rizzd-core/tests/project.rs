//! Test runner and project files: R-110..R-114, and R-079, R-240 (run limits and the permission mode in project.json).

use rizzd_core::ids::{ReqId, TaskId, TestName};
use rizzd_core::permissions::PermissionMode;
use rizzd_core::project::{Project, ProjectConfig, ProjectError, TaskList, TaskStatus};
use rizzd_core::results::TestOutcome;
use rizzd_core::testrun::{CommandTestRunner, TestRunError, TestRunner};
use std::fs;
use std::path::Path;

/// A Python one-liner that writes a JUnit report to argv[1] and exits 1.
const WRITE_REPORT: &str = "import sys; open(sys.argv[1], 'w').write('<testsuite tests=\"2\"><testcase name=\"test_r001_a\" classname=\"t\"/><testcase name=\"test_r001_b\" classname=\"t\"><failure message=\"boom\"/></testcase></testsuite>'); sys.exit(1)";

fn python() -> String {
    std::env::var("RIZZD_TEST_PYTHON").unwrap_or_else(|_| "python".into())
}

#[tokio::test]
async fn test_r110_runs_the_command_and_reads_its_junit_report() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CommandTestRunner { program: python(), args: vec!["-c".into(), WRITE_REPORT.into(), "{junit}".into()] };
    let results = runner.run(dir.path()).await.expect("a failing run with a report is not an error");
    assert!(results.passed(&TestName::new("test_r001_a")));
    assert_eq!(results.outcome(&TestName::new("test_r001_b")), Some(&TestOutcome::Failed { message: Some("boom".into()) }));
}

#[tokio::test]
async fn test_r110_runs_in_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    let script = "import os, sys; open(sys.argv[1], 'w').write('<testsuite><testcase name=\"test_' + ('here' if os.path.exists('marker.txt') else 'elsewhere') + '\"/></testsuite>')";
    fs::write(dir.path().join("marker.txt"), "").unwrap();
    let runner = CommandTestRunner { program: python(), args: vec!["-c".into(), script.into(), "{junit}".into()] };
    let results = runner.run(dir.path()).await.unwrap();
    assert!(results.passed(&TestName::new("test_here")));
}

#[tokio::test]
async fn test_r111_no_report_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CommandTestRunner {
        program: python(),
        args: vec!["-c".into(), "import sys; sys.stderr.write('collection error'); sys.exit(4)".into()],
    };
    match runner.run(dir.path()).await {
        Err(TestRunError::NoReport { exit_code, stderr }) => {
            assert_eq!(exit_code, Some(4));
            assert!(stderr.contains("collection error"));
        }
        other => panic!("expected NoReport, got {other:?}"),
    }
    let missing = CommandTestRunner { program: "rizzd-no-such-program-xyz".into(), args: vec![] };
    assert!(matches!(missing.run(dir.path()).await, Err(TestRunError::Spawn(_))));
}

const SPEC: &str = "# Toy master spec\nRevision: 2\n\n## Goal\nToy.\n\n## Constraints\n- None\n\n## Requirements\n### R-001 One\nWhen x, the system shall y.\nDone when: y.\n";
const MAP: &str = r#"{"specRevision": 2, "requirements": {"R-001": ["test_r001_a"]}}"#;
const TASKS: &str = r#"{"tasks": [
  {"id": "T-001", "title": "First", "requirements": ["R-001"]},
  {"id": "T-002", "title": "Second", "requirements": ["R-001"], "depends_on": ["T-001"], "status": "todo"},
  {"id": "T-003", "title": "Third", "requirements": ["R-001"], "status": "done"}
]}"#;

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

fn project_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "rizzcode/spec/master-spec.md", SPEC);
    write(dir.path(), "rizzcode/tests.map.json", MAP);
    write(dir.path(), "rizzcode/tasks.json", TASKS);
    dir
}

#[test]
fn test_r112_loads_a_project() {
    let dir = project_dir();
    let p = Project::load(dir.path()).unwrap();
    assert_eq!(p.root, dir.path());
    assert_eq!(p.spec.revision, 2);
    assert_eq!(p.spec_text, SPEC);
    assert_eq!(p.test_map.tests_for(ReqId::new(1)), &[TestName::new("test_r001_a")]);
    assert_eq!(p.tasks.tasks.len(), 3);
    assert_eq!(p.config, ProjectConfig::default(), "project.json is optional");
    assert!(p.lock.is_none(), "the lock is optional");
}

#[test]
fn test_r112_reads_config_and_lock_when_present() {
    let dir = project_dir();
    write(dir.path(), ".rizzcode/project.json", r#"{"max_steps": 7}"#);
    write(dir.path(), "rizzcode/tests.lock.json", r#"{"specRevision": 2, "files": {"rizzcode/tests/test_a.py": "abc"}}"#);
    let p = Project::load(dir.path()).unwrap();
    assert_eq!(p.config.max_steps, 7);
    assert_eq!(p.config.max_consecutive_failures, ProjectConfig::default().max_consecutive_failures);
    assert_eq!(p.lock.unwrap().files.len(), 1);
}

#[test]
fn test_r112_names_the_missing_or_broken_file() {
    let dir = project_dir();
    fs::remove_file(dir.path().join("rizzcode/spec/master-spec.md")).unwrap();
    match Project::load(dir.path()) {
        Err(ProjectError::Missing(p)) => assert!(p.ends_with("rizzcode/spec/master-spec.md"), "{p:?}"),
        other => panic!("expected Missing, got {other:?}"),
    }
    let dir = project_dir();
    write(dir.path(), "rizzcode/spec/master-spec.md", "# no revision\n");
    assert!(matches!(Project::load(dir.path()), Err(ProjectError::Spec { .. })));
    let dir = project_dir();
    write(dir.path(), "rizzcode/tasks.json", "[oops");
    assert!(matches!(Project::load(dir.path()), Err(ProjectError::Invalid { .. })));
}

#[test]
fn test_r113_task_list_round_trips_and_updates_status() {
    let mut list = TaskList::from_json(TASKS).unwrap();
    let t1 = list.get(&TaskId::new("T-001")).unwrap();
    assert_eq!(t1.status, TaskStatus::Todo, "status defaults to todo");
    assert!(t1.depends_on.is_empty());
    list.set_status(&TaskId::new("T-001"), TaskStatus::Done).unwrap();
    assert_eq!(TaskList::from_json(&list.to_json()).unwrap(), list);
    assert!(matches!(list.set_status(&TaskId::new("T-404"), TaskStatus::Done), Err(ProjectError::UnknownTask(_))));
}

#[test]
fn test_r113_save_tasks_persists_status() {
    let dir = project_dir();
    let mut p = Project::load(dir.path()).unwrap();
    p.tasks.set_status(&TaskId::new("T-001"), TaskStatus::Done).unwrap();
    p.save_tasks().unwrap();
    let again = Project::load(dir.path()).unwrap();
    assert_eq!(again.tasks.get(&TaskId::new("T-001")).unwrap().status, TaskStatus::Done);
}

#[test]
fn test_r114_next_ready_respects_dependencies_and_order() {
    let mut list = TaskList::from_json(TASKS).unwrap();
    assert_eq!(list.next_ready().map(|t| t.id.as_str()), Some("T-001"));
    list.set_status(&TaskId::new("T-001"), TaskStatus::InProgress).unwrap();
    assert_eq!(list.next_ready().map(|t| t.id.as_str()), None, "T-002 waits for T-001");
    list.set_status(&TaskId::new("T-001"), TaskStatus::Done).unwrap();
    assert_eq!(list.next_ready().map(|t| t.id.as_str()), Some("T-002"));
    list.set_status(&TaskId::new("T-002"), TaskStatus::Done).unwrap();
    assert_eq!(list.next_ready(), None);
}

#[test]
fn test_r079_run_limits_default_to_40_steps_and_3_failures() {
    let dir = project_dir();
    let p = Project::load(dir.path()).unwrap();
    assert_eq!((p.config.max_steps, p.config.max_consecutive_failures), (40, 3));
    write(dir.path(), ".rizzcode/project.json", r#"{"max_steps": 2}"#);
    assert_eq!(Project::load(dir.path()).unwrap().config.max_steps, 2);
}

#[test]
fn test_r240_permission_modes_parse_and_load() {
    for (id, mode) in [
        ("manual", PermissionMode::Manual),
        ("auto", PermissionMode::Auto),
        ("full_access", PermissionMode::FullAccess),
        ("dangerously_bypass", PermissionMode::DangerouslyBypass),
    ] {
        assert_eq!(id.parse::<PermissionMode>().unwrap(), mode);
        assert_eq!(mode.id(), id);
        assert_eq!(mode.to_string(), id);
    }
    assert!("yolo".parse::<PermissionMode>().is_err());

    let dir = project_dir();
    assert_eq!(Project::load(dir.path()).unwrap().config.permission_mode, PermissionMode::Auto);
    assert_eq!(ProjectConfig::default().permission_mode, PermissionMode::Auto);
    write(dir.path(), ".rizzcode/project.json", r#"{"permission_mode": "full_access"}"#);
    assert_eq!(Project::load(dir.path()).unwrap().config.permission_mode, PermissionMode::FullAccess);
    write(dir.path(), ".rizzcode/project.json", r#"{"permission_mode": "yolo"}"#);
    assert!(matches!(Project::load(dir.path()), Err(ProjectError::Invalid { .. })));
}
