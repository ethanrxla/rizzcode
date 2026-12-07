//! Code locks in a daemon run (R-215), the lock commands (R-217) at a terminal (R-253),
//! unclosed markers (R-255) and locking a selected block (R-256).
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
    let err = daemon.run_task(&TaskId::new("T-001")).await.expect_err("an invalid lock file fails the run");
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

    let (code, shown) = at_terminal(root, &["lock", "vendor/", "src\\billing.rs"], "y");
    assert_eq!(code, 0, "{shown}");
    assert!(shown.contains("locked vendor/"), "{shown}");
    assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));
    assert_eq!(at_terminal(root, &["lock", "vendor/"], "y").0, 0);
    assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));

    write(root, "wc.py", &format!("# rizzcode:{}\nRATE = 3\n# rizzcode:{}\n", "lock", "unlock"));
    let out = rizzd(root).arg("locks").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(stdout.lines().collect::<Vec<_>>(), vec!["path src/billing.rs", "path vendor/", "block wc.py:1-3"]);

    let (code, shown) = at_terminal(root, &["unlock", "vendor/"], "y");
    assert_eq!(code, 0, "{shown}");
    assert!(shown.contains("unlocked vendor/"), "{shown}");
    assert_eq!(patterns(root), json!(["src/billing.rs"]));
    let (code, shown) = at_terminal(root, &["unlock", "nothing/"], "y");
    assert_eq!(code, 1, "{shown}");
    assert!(shown.contains("not locked: nothing/"), "{shown}");

    write(root, LOCKS_PATH, "not json");
    rizzd(root).arg("locks").assert().code(2).stderr(predicate::str::is_empty().not());
}

#[test]
fn test_r253_lock_commands_need_the_user_at_a_terminal() {
    let project = wc_project(false);
    let root = project.path();
    let approved = root.join(".rizzcode/approved.json");

    for args in [&["lock", "vendor/"][..], &["unlock", "vendor/"], &["approve", "app.py"]] {
        rizzd(root).args(args).write_stdin("y\n").assert().code(2).stderr(predicate::str::contains("terminal"));
        assert!(!root.join(LOCKS_PATH).exists(), "{args:?} wrote the lock file");
        assert!(!approved.exists(), "{args:?} wrote approved.json");
    }

    let (code, shown) = at_terminal(root, &["lock", "vendor/"], "n");
    assert_eq!(code, 1, "{shown}");
    assert!(shown.contains("Lock vendor/?"), "{shown}");
    assert!(!root.join(LOCKS_PATH).exists());

    let (code, shown) = at_terminal(root, &["approve", "app.py"], "y");
    assert_eq!(code, 0, "{shown}");
    let written: serde_json::Value = serde_json::from_str(&read(root, ".rizzcode/approved.json")).unwrap();
    assert_eq!(written, json!({"specRevision": 1, "paths": ["app.py"]}));
    let (code, shown) = at_terminal(root, &["approve", "--clear"], "y");
    assert_eq!(code, 0, "{shown}");
    assert!(!approved.exists());
}

#[test]
fn test_r255_locks_warns_about_an_unclosed_marker() {
    let project = wc_project(false);
    let root = project.path();
    write(root, "wc.py", &format!("# rizzcode:{0}\nA = 1\n# rizzcode:{1}\nB = 2\n# rizzcode:{0}\nC = 3\n", "lock", "unlock"));
    let out = rizzd(root).arg("locks").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines.contains(&"block wc.py:1-3"), "{stdout}");
    assert!(lines.contains(&"block wc.py:5-6"), "{stdout}");
    assert!(lines.contains(&"warning: wc.py:5: rizzcode:lock has no rizzcode:unlock, so it locks the rest of the file"), "{stdout}");
}

const APP: &str = "import os\n\ndef rate():\n    return 3\n    # end\nprint(rate())\n";

fn marker(opener: &str, word: &str, closer: &str) -> String {
    format!("{opener} rizzcode:{word}{closer}")
}

#[test]
fn test_r256_lock_and_unlock_a_selected_block() {
    let project = wc_project(false);
    let root = project.path();
    write(root, "app.py", "import os\n\n    a = 1\n    b = 2\n    c = 3\nprint(a)\n");
    let original = read(root, "app.py");

    let (code, shown) = at_terminal(root, &["lock", "app.py:3-5"], "y");
    assert_eq!(code, 0, "{shown}");
    assert!(shown.contains("locked app.py:3-7"), "{shown}");
    let locked = read(root, "app.py");
    let lines: Vec<&str> = locked.lines().collect();
    assert_eq!(lines.len(), 8, "{locked}");
    assert_eq!(lines[2], format!("    {}", marker("#", "lock", "")));
    assert_eq!(&lines[3..6], &["    a = 1", "    b = 2", "    c = 3"]);
    assert_eq!(lines[6], format!("    {}", marker("#", "unlock", "")));
    let blocks = rizzd_core::locks::locked_blocks(&locked);
    assert_eq!(blocks.iter().map(|b| (b.first_line, b.last_line)).collect::<Vec<_>>(), vec![(3, 7)]);

    let (code, shown) = at_terminal(root, &["unlock", "app.py:4-4"], "y");
    assert_eq!(code, 0, "{shown}");
    assert!(shown.contains("unlocked app.py:3-7"), "{shown}");
    assert_eq!(read(root, "app.py"), original);

    let (code, shown) = at_terminal(root, &["unlock", "app.py:1-2"], "y");
    assert_eq!(code, 1, "{shown}");
    assert!(shown.contains("not locked: app.py:1-2"), "{shown}");
}

#[test]
fn test_r256_markers_use_the_file_comment_syntax_and_line_endings() {
    let project = wc_project(false);
    let root = project.path();
    let cases = [
        ("main.rs", "fn a() {}\nfn b() {}\n", "//", ""),
        ("page.html", "<p>a</p>\n<p>b</p>\n", "<!--", " -->"),
        ("style.css", "a {}\nb {}\n", "/*", " */"),
    ];
    for (file, text, opener, closer) in cases {
        write(root, file, text);
        let (code, shown) = at_terminal(root, &["lock", &format!("{file}:1-2")], "y");
        assert_eq!(code, 0, "{file}: {shown}");
        let lines: Vec<String> = read(root, file).lines().map(str::to_owned).collect();
        assert_eq!(lines.first(), Some(&marker(opener, "lock", closer)), "{file}");
        assert_eq!(lines.last(), Some(&marker(opener, "unlock", closer)), "{file}");
        assert_eq!(lines.len(), 4, "{file}");
    }

    write(root, "crlf.py", "a = 1\r\nb = 2\r\n");
    assert_eq!(at_terminal(root, &["lock", "crlf.py:2-2"], "y").0, 0);
    assert_eq!(read(root, "crlf.py"), format!("a = 1\r\n{}\r\nb = 2\r\n{}\r\n", marker("#", "lock", ""), marker("#", "unlock", "")));
}

#[test]
fn test_r256_bad_block_requests_change_nothing() {
    let project = wc_project(false);
    let root = project.path();
    write(root, "data.bin", "abc\n");
    write(root, "app.py", APP);
    assert_eq!(at_terminal(root, &["lock", "app.py:3-4"], "y").0, 0);
    let app = read(root, "app.py");

    for target in ["data.bin:1-1", "app.py:5-99", "app.py:0-1", "app.py:4-2", "missing.py:1-1", "app.py:2-4"] {
        let (code, shown) = at_terminal(root, &["lock", target], "y");
        assert_eq!(code, 2, "lock {target}: {shown}");
        assert_eq!(read(root, "app.py"), app, "lock {target} changed app.py");
        assert_eq!(read(root, "data.bin"), "abc\n");
        assert!(!root.join("missing.py").exists());
    }

    rizzd(root).args(["lock", "app.py:1-1"]).write_stdin("y\n").assert().code(2).stderr(predicate::str::contains("terminal"));
    assert_eq!(read(root, "app.py"), app);
}

#[test]
fn test_r256_a_folder_is_locked_as_a_folder() {
    let project = wc_project(false);
    let root = project.path();
    write(root, "vendor/lib.py", "x = 1\n");
    let (code, shown) = at_terminal(root, &["lock", "vendor"], "y");
    assert_eq!(code, 0, "{shown}");
    assert_eq!(patterns(root), json!(["vendor/"]));
}

#[test]
fn test_r256_agents_get_no_lock_tool() {
    let builtin: Vec<String> = rizzd_core::tool::ToolRegistry::with_file_tools().specs().into_iter().map(|s| s.name).collect();
    for name in builtin.iter().map(String::as_str).chain(rizzd_mcp::server::TOOL_NAMES.iter().copied()) {
        assert!(!name.contains("lock"), "agents can call {name}");
    }
}
