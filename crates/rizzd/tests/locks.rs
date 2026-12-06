//! Code locks in a daemon run (R-215) and the lock commands (R-217).
//! Marker lines are built from strings so that this file holds no marker line.

mod support;

use assert_cmd::Command;
use predicates::prelude::*;
use rizzd::{Daemon, DaemonOptions};
use rizzd_core::agent::RunOutcome;
use rizzd_core::ids::TaskId;
use serde_json::json;
use std::sync::Arc;
use support::*;

const LOCKS_PATH: &str = ".rizzcode/locks.json";

fn options(model: Arc<WcModel>) -> DaemonOptions {
    DaemonOptions { provider: Some(model), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) }
}

/// `wc.py` with `count_lines` inside a locked block (lines 5-8).
fn with_block(count_words_body: &str) -> String {
    format!(
        "def count_words(text):\n    {count_words_body}\n\n\n# rizzcode:{}\ndef count_lines(text):\n    return 0\n# rizzcode:{}\n",
        "lock", "unlock"
    )
}

fn commit(root: &std::path::Path) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "locks"]);
}

#[tokio::test]
async fn test_r215_a_run_keeps_locked_paths_and_blocks() {
    let project = wc_project(false);
    let root = project.path();
    write(root, "wc.py", &with_block("return 0"));
    write(root, LOCKS_PATH, r#"{"paths": ["README.md"]}"#);
    commit(root);

    let model = WcModel::new(vec![
        call("t1", "run_tests", json!({})),
        call("r1", "write_file", json!({"path": "README.md", "content": "# wc\n"})),
        call("w1", "write_file", json!({"path": "wc.py", "content": WC_WORDS})),
        call("w2", "write_file", json!({"path": "wc.py", "content": with_block("return len(text.split())")})),
        call("t2", "run_tests", json!({})),
    ]);
    let daemon = Daemon::open(root, options(model.clone())).await.unwrap();
    let outcome = daemon.run_task(&TaskId::new("T-001")).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
    assert_eq!(read(root, "wc.py"), with_block("return len(text.split())"));
    assert!(!root.join("README.md").exists());

    let replies = model.tool_replies();
    let reply =
        |id: &str| replies.iter().find(|(c, _)| c == id).map(|(_, r)| r.clone()).unwrap_or_else(|| panic!("no reply to {id}: {replies:?}"));
    assert!(reply("r1").contains("README.md"), "{}", reply("r1"));
    assert!(reply("w1").contains("lines"), "{}", reply("w1"));
}

#[tokio::test]
async fn test_r215_an_invalid_lock_file_stops_the_run_before_the_model() {
    let project = wc_project(false);
    let root = project.path();
    write(root, LOCKS_PATH, "not json");
    commit(root);
    let model = WcModel::new(vec![call("t1", "run_tests", json!({}))]);
    let daemon = Daemon::open(root, options(model.clone())).await.unwrap();
    let err = daemon.run_task(&TaskId::new("T-001")).await.err().expect("an invalid lock file fails the run");
    assert!(err.to_string().contains("locks.json"), "{err}");
    assert!(model.requests.lock().unwrap().is_empty());
}

fn rizzd(root: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("rizzd").unwrap();
    cmd.arg("--project").arg(root);
    cmd
}

fn patterns(root: &std::path::Path) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(&read(root, LOCKS_PATH)).unwrap()["paths"].clone()
}

#[test]
fn test_r217_lock_unlock_and_list() {
    let project = wc_project(false);
    let root = project.path();

    rizzd(root).args(["lock", "vendor/", "src\\billing.rs"]).assert().code(0).stdout(predicate::str::contains("locked vendor/"));
    assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));
    rizzd(root).args(["lock", "vendor/"]).assert().code(0);
    assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));

    write(root, "wc.py", &format!("# rizzcode:{}\nRATE = 3\n# rizzcode:{}\n", "lock", "unlock"));
    let out = rizzd(root).arg("locks").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(stdout.lines().collect::<Vec<_>>(), vec!["path src/billing.rs", "path vendor/", "block wc.py:1-3"]);

    rizzd(root).args(["unlock", "vendor/"]).assert().code(0).stdout(predicate::str::contains("unlocked vendor/"));
    assert_eq!(patterns(root), json!(["src/billing.rs"]));
    rizzd(root).args(["unlock", "nothing/"]).assert().code(1).stdout(predicate::str::contains("not locked: nothing/"));

    write(root, LOCKS_PATH, "not json");
    rizzd(root).arg("locks").assert().code(2).stderr(predicate::str::is_empty().not());
}
