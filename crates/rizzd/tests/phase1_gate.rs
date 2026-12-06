//! The Phase 1 gate (R-209): rizzd builds a toy wordcount project from its
//! master spec, red-green, task by task, with checkpoints and a changelog,
//! and nobody touches the tests.

mod support;

use rizzd::{Daemon, DaemonOptions};
use rizzd_core::agent::RunOutcome;
use rizzd_core::gates::Refusal;
use rizzd_core::guard::TestLock;
use rizzd_core::paths::PathPolicy;
use rizzd_core::project::{TASKS_PATH, TEST_LOCK_PATH, TaskList, TaskStatus};
use std::sync::Arc;
use support::*;

#[tokio::test]
async fn test_r209_phase1_gate_toy_project_end_to_end() {
    let project = wc_project(false);
    let root = project.path();
    let model = WcModel::new(honest_script());
    let options = DaemonOptions { provider: Some(model.clone()), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) };
    let daemon = Daemon::open(root, options).await.unwrap();

    let ran = daemon.run_ready().await.unwrap();

    // Both tasks done, each ending on a stable checkpoint.
    assert_eq!(ran.len(), 2, "{ran:?}");
    let mut checkpoints = vec![];
    // (passed, total): T-002's test is still red when T-001 is done.
    for ((task, outcome), tests) in ran.iter().zip([(1, 2), (2, 2)]) {
        match outcome {
            RunOutcome::TaskDone { checkpoint } => {
                assert!(checkpoint.stable, "{task}");
                assert_eq!(checkpoint.tests, Some(tests), "{task}");
                checkpoints.push(checkpoint.clone());
            }
            other => panic!("{task}: {other:?}"),
        }
    }

    // The premature source write was refused, and the model was told why.
    let replies = model.tool_replies();
    let w0 = replies.iter().find(|(id, _)| id == "w0").expect("w0 answered");
    assert!(w0.1.contains(&Refusal::NoRedTest.to_string()), "{w0:?}");

    // The code is done; the tests are exactly as locked.
    assert_eq!(read(root, "wc.py"), WC_DONE);
    assert_eq!(read(root, TEST_FILE), TESTS);
    let lock = TestLock::from_json(&read(root, TEST_LOCK_PATH)).unwrap();
    assert!(lock.verify(root, &PathPolicy::default()).unwrap().is_clean());

    // Checkpoints live on their own branches; the user's branch is untouched.
    assert_eq!(git(root, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    assert_eq!(git(root, &["rev-list", "--count", "main"]), "1");
    let branches = git(root, &["branch", "--list", "rizzcode/checkpoints/*", "--format=%(refname:short)"]);
    assert_eq!(branches.lines().count(), 2, "one checkpoint branch per run: {branches}");
    for (cp, wc) in checkpoints.iter().zip([WC_WORDS, WC_DONE]) {
        let on = git(root, &["branch", "--list", "rizzcode/checkpoints/*", "--contains", cp.id.as_str(), "--format=%(refname:short)"]);
        assert!(!on.is_empty(), "{} is on a checkpoint branch", cp.id);
        assert_eq!(git(root, &["show", &format!("{}:wc.py", cp.id.as_str())]), wc.trim_end(), "{} holds that task's code", cp.id);
    }

    // The task list and changelog record the work.
    let tasks = TaskList::from_json(&read(root, TASKS_PATH)).unwrap();
    assert!(tasks.tasks.iter().all(|t| t.status == TaskStatus::Done));
    let changelog = read(root, "CHANGELOG.md");
    let unreleased = changelog.split("## [Unreleased]").nth(1).expect("Unreleased section");
    for (req, cp) in [("R-001", &checkpoints[0]), ("R-002", &checkpoints[1])] {
        let line = unreleased.lines().find(|l| l.contains(&format!("({req})"))).unwrap_or_else(|| panic!("{req} in {changelog}"));
        assert!(line.starts_with(&format!("- {TODAY} ")), "{line}");
        assert!(line.contains(&format!("[checkpoint {}]", &cp.id.as_str()[..7])), "{line}");
    }

    // Every run left a log.
    let logs = std::fs::read_dir(root.join("rizzcode/log"))
        .unwrap()
        .filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "jsonl"))
        .count();
    assert_eq!(logs, 2);
}
