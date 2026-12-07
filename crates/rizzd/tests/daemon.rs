//! The daemon: R-200..R-202.

mod support;

use rizzd::{Daemon, DaemonError, DaemonOptions};
use rizzd_core::agent::RunOutcome;
use rizzd_core::gates::Refusal;
use rizzd_core::ids::{ReqId, TaskId};
use rizzd_core::project::{ProjectError, TASKS_PATH, TaskList, TaskStatus};
use std::sync::Arc;
use support::*;

fn options(model: Arc<WcModel>) -> DaemonOptions {
    DaemonOptions { provider: Some(model), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) }
}

fn statuses(root: &std::path::Path) -> Vec<(String, TaskStatus)> {
    TaskList::from_json(&read(root, TASKS_PATH)).unwrap().tasks.into_iter().map(|t| (t.id.as_str().to_owned(), t.status)).collect()
}

#[tokio::test]
async fn test_r200_open_needs_a_project_and_a_git_repository() {
    let empty = tempfile::tempdir().unwrap();
    let err = Daemon::open(empty.path(), DaemonOptions::default()).await.err().expect("no project");
    assert!(matches!(err, DaemonError::Project(ProjectError::Missing(_))), "{err:?}");

    let project = wc_project(false);
    std::fs::remove_dir_all(project.path().join(".git")).unwrap();
    let err = Daemon::open(project.path(), options(WcModel::new(vec![]))).await.err().expect("not a repo");
    assert!(matches!(&err, DaemonError::Setup(m) if m.contains("git")), "{err:?}");

    let project = wc_project(false);
    let daemon = Daemon::open(project.path(), options(WcModel::new(vec![]))).await.expect("opens");
    let spec = daemon.services().get_spec().await.unwrap();
    assert_eq!(spec.revision, 1);
    assert_eq!(spec.text, SPEC);
}

#[tokio::test]
async fn test_r201_a_finished_task_is_marked_done_and_changelogged() {
    let project = wc_project(false);
    let root = project.path();
    let model = WcModel::new(honest_script()[..4].to_vec());
    let daemon = Daemon::open(root, options(model.clone())).await.unwrap();

    let outcome = daemon.run_task(&TaskId::new("T-001")).await.unwrap();
    let checkpoint = match outcome {
        RunOutcome::TaskDone { checkpoint } => checkpoint,
        other => panic!("expected TaskDone, got {other:?}"),
    };
    assert!(checkpoint.stable);
    assert_eq!(statuses(root), vec![("T-001".into(), TaskStatus::Done), ("T-002".into(), TaskStatus::Todo)]);
    let changelog = read(root, "CHANGELOG.md");
    let line = changelog.lines().find(|l| l.contains("(R-001)")).unwrap_or_else(|| panic!("{changelog}"));
    assert!(line.starts_with(&format!("- {TODAY} ")), "{line}");
    assert!(line.ends_with(&format!("[checkpoint {}]", &checkpoint.id.as_str()[..7])), "{line}");
    assert_eq!(read(root, "wc.py"), WC_WORDS);

    // The run's events are logged.
    let logs: Vec<_> = std::fs::read_dir(root.join("rizzcode/log"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    assert_eq!(logs.len(), 1, "{logs:?}");
    let log = std::fs::read_to_string(&logs[0]).unwrap();
    assert!(log.contains("\"run_started\"") && log.contains("\"run_finished\""), "{log}");
}

#[tokio::test]
async fn test_r201_a_refused_task_changes_nothing() {
    let project = wc_project(true);
    let root = project.path();
    let model = WcModel::new(vec![]);
    let daemon = Daemon::open(root, options(model.clone())).await.unwrap();
    let outcome = daemon.run_task(&TaskId::new("T-003")).await.unwrap();
    assert_eq!(outcome, RunOutcome::Refused { refusal: Refusal::NoTests { id: ReqId::new(3) } });
    assert!(statuses(root).iter().all(|(_, s)| *s == TaskStatus::Todo));
    assert_eq!(read(root, "CHANGELOG.md"), "# Changelog\n\n## [Unreleased]\n");
    assert!(model.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn test_r202_run_ready_works_in_dependency_order_and_stops_at_the_first_miss() {
    let project = wc_project(true);
    let root = project.path();
    let model = WcModel::new(honest_script());
    let daemon = Daemon::open(root, options(model)).await.unwrap();
    let ran = daemon.run_ready().await.unwrap();
    let ids: Vec<&str> = ran.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(ids, vec!["T-001", "T-002", "T-003"]);
    assert!(matches!(ran[0].1, RunOutcome::TaskDone { .. }));
    assert!(matches!(ran[1].1, RunOutcome::TaskDone { .. }));
    assert_eq!(ran[2].1, RunOutcome::Refused { refusal: Refusal::NoTests { id: ReqId::new(3) } });
    assert_eq!(
        statuses(root),
        vec![("T-001".into(), TaskStatus::Done), ("T-002".into(), TaskStatus::Done), ("T-003".into(), TaskStatus::Todo)]
    );
}

#[tokio::test]
async fn test_r202_a_blocked_task_does_not_stop_the_others() {
    let project = wc_project(false);
    let root = project.path();
    write(root, "wc.py", WC_WORDS);
    write(
        root,
        TASKS_PATH,
        r#"{"tasks": [{"id": "T-001", "title": "Count words", "requirements": ["R-001"]}, {"id": "T-002", "title": "Count lines", "requirements": ["R-002"]}]}"#,
    );
    git(root, &["commit", "-q", "-am", "words already there, T-002 independent"]);
    let script = vec![
        // T-001: its tests already pass.
        call("t1", "run_tests", serde_json::json!({})),
        // T-002: red, then the lines code, then green.
        call("t2", "run_tests", serde_json::json!({})),
        call("w1", "write_file", serde_json::json!({"path": "wc.py", "content": WC_DONE})),
        call("t3", "run_tests", serde_json::json!({})),
    ];
    let daemon = Daemon::open(root, options(WcModel::new(script))).await.unwrap();
    let ran = daemon.run_ready().await.unwrap();
    let ids: Vec<&str> = ran.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(ids, vec!["T-001", "T-002"]);
    assert!(matches!(ran[0].1, RunOutcome::Blocked { .. }), "{:?}", ran[0].1);
    assert!(matches!(ran[1].1, RunOutcome::TaskDone { .. }), "{:?}", ran[1].1);
    assert_eq!(statuses(root), vec![("T-001".into(), TaskStatus::Blocked), ("T-002".into(), TaskStatus::Done)]);
}
