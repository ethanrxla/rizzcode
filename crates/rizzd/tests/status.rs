//! The status command: R-211, with regressed tasks (r4).

mod support;

use assert_cmd::Command;
use predicates::prelude::*;
use support::*;

fn rizzd(root: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("rizzd").unwrap();
    cmd.arg("--project").arg(root);
    cmd
}

/// Run `rizzd status`, check that it changed nothing git can see, and return
/// its exit code and stdout.
fn status(root: &std::path::Path) -> (i32, String) {
    let before = git(root, &["status", "--porcelain"]);
    let out = rizzd(root).arg("status").output().unwrap();
    assert_eq!(git(root, &["status", "--porcelain"]), before, "rizzd status changed the project");
    (out.status.code().expect("exited"), String::from_utf8(out.stdout).expect("utf-8 stdout"))
}

fn set_tasks_done(root: &std::path::Path, done: &[&str]) {
    let mut tasks: serde_json::Value = serde_json::from_str(&read(root, "rizzcode/tasks.json")).unwrap();
    for t in tasks["tasks"].as_array_mut().unwrap() {
        if done.contains(&t["id"].as_str().unwrap()) {
            t["status"] = "done".into();
        }
    }
    write(root, "rizzcode/tasks.json", &tasks.to_string());
}

#[test]
fn test_r211_status_reports_each_requirement_and_the_next_task() {
    let project = wc_project(false);
    let root = project.path();

    let (code, out) = status(root);
    assert_eq!(code, 1, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        vec![
            "✗ R-001 Count words (failing: test_r001_counts_words)",
            "✗ R-002 Count lines (failing: test_r002_counts_lines)",
            "spec r1: 0/2 requirements done",
            "next: T-001 Count words",
        ]
    );

    write(root, "wc.py", WC_WORDS);
    set_tasks_done(root, &["T-001"]);
    let (code, out) = status(root);
    assert_eq!(code, 1, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        vec![
            "✓ R-001 Count words",
            "✗ R-002 Count lines (failing: test_r002_counts_lines)",
            "spec r1: 1/2 requirements done",
            "next: T-002 Count lines",
        ]
    );

    write(root, "wc.py", WC_DONE);
    set_tasks_done(root, &["T-001", "T-002"]);
    let (code, out) = status(root);
    assert_eq!(code, 0, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines, vec!["✓ R-001 Count words", "✓ R-002 Count lines", "spec r1: 2/2 requirements done", "next: none"]);
}

#[test]
fn test_r211_status_shows_done_tasks_whose_tests_fail_as_regressed() {
    let project = wc_project(false);
    let root = project.path();
    set_tasks_done(root, &["T-001", "T-002"]);
    let (code, out) = status(root);
    assert_eq!(code, 1, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        vec![
            "✗ R-001 Count words (failing: test_r001_counts_words)",
            "✗ R-002 Count lines (failing: test_r002_counts_lines)",
            "spec r1: 0/2 requirements done",
            "regressed: T-001 Count words",
            "regressed: T-002 Count lines",
            "next: T-001 Count words",
        ]
    );
}

#[test]
fn test_r211_status_marks_untested_requirements() {
    let project = wc_project(true);
    let (code, out) = status(project.path());
    assert_eq!(code, 1, "{out}");
    assert!(out.lines().any(|l| l == "? R-003 Count bytes (no test)"), "{out}");
    assert!(out.lines().any(|l| l == "spec r1: 0/3 requirements done"), "{out}");
}

#[test]
fn test_r211_status_exits_2_when_it_cannot_report() {
    let empty = tempfile::tempdir().unwrap();
    rizzd(empty.path()).arg("status").assert().code(2).stderr(predicate::str::is_empty().not());

    let project = wc_project(false);
    let root = project.path();
    write(root, ".rizzcode/project.json", r#"{"test_command": ["rizzd-test-no-such-program"]}"#);
    rizzd(root).arg("status").assert().code(2).stderr(predicate::str::contains("rizzd-test-no-such-program"));
}
