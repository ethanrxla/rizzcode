//! The command line: R-205..R-208.

mod support;

use assert_cmd::Command;
use predicates::prelude::*;
use rizzd_core::checkpoint::{CheckpointInput, Checkpointer};
use rizzd_core::guard::TestLock;
use rizzd_core::ids::RunId;
use rizzd_core::project::TEST_LOCK_PATH;
use rizzd_git::GitCheckpointer;
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use support::*;

fn rizzd(root: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("rizzd").unwrap();
    cmd.arg("--project").arg(root);
    cmd
}

#[test]
fn test_r205_check_reports_readiness_in_its_exit_code() {
    let ready = wc_project(false);
    rizzd(ready.path()).arg("check").assert().code(0).stdout(predicate::str::contains("spec r1: ready"));

    let not_ready = wc_project(true);
    rizzd(not_ready.path()).arg("check").assert().code(1).stdout(predicate::str::contains("R-003"));

    let empty = tempfile::tempdir().unwrap();
    rizzd(empty.path()).arg("check").assert().code(2).stderr(predicate::str::is_empty().not());
}

#[test]
fn test_r206_tests_lock_and_verify() {
    let project = wc_project(false);
    let root = project.path();
    std::fs::remove_file(root.join(TEST_LOCK_PATH)).unwrap();
    rizzd(root).args(["tests", "lock"]).assert().code(0);
    let lock = TestLock::from_json(&read(root, TEST_LOCK_PATH)).unwrap();
    assert_eq!(lock.spec_revision, 1);
    assert!(lock.files.contains_key(TEST_FILE));
    assert!(lock.files.contains_key("pytest.ini"));

    rizzd(root).args(["tests", "verify"]).assert().code(0);
    write(root, TEST_FILE, &TESTS.replace("== 3", "== 0"));
    rizzd(root).args(["tests", "verify"]).assert().code(1).stdout(predicate::str::contains(TEST_FILE));
}

#[tokio::test]
async fn test_r207_restore_returns_to_the_last_stable_checkpoint() {
    let project = wc_project(false);
    let root = project.path().to_path_buf();
    let run = RunId::new("run-7");
    rizzd(&root).args(["restore", "--run", "run-7"]).assert().code(1);

    let cp = GitCheckpointer::open(&root).unwrap();
    write(&root, "wc.py", WC_WORDS);
    let input = |stable: bool| CheckpointInput {
        message: "words".into(),
        prompt: "count words".into(),
        model: "wc-model".into(),
        tests: Some((1, 1)),
        stable,
        flag: None,
        chat_state: serde_json::json!([]),
    };
    cp.checkpoint(&run, input(true)).await.unwrap();
    write(&root, "wc.py", "garbage\n");
    cp.checkpoint(&run, input(false)).await.unwrap();
    write(&root, "notes.txt", "the user's notes\n");

    let root2 = root.clone();
    let out = tokio::task::spawn_blocking(move || rizzd(&root2).args(["restore", "--run", "run-7"]).output().unwrap()).await.unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.lines().any(|l| l == "kept notes.txt"), "{stdout}");
    assert_eq!(read(&root, "wc.py"), WC_WORDS);
    assert_eq!(read(&root, "notes.txt"), "the user's notes\n");
    assert_eq!(git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
}

/// Spawn `rizzd <sub>` and exchange one JSON-RPC request over its stdio.
fn stdio_roundtrip(root: &std::path::Path, sub: &str, request: serde_json::Value) -> serde_json::Value {
    let exe = assert_cmd::cargo::cargo_bin("rizzd");
    let mut child = std::process::Command::new(exe)
        .arg("--project")
        .arg(root)
        .arg(sub)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{request}").unwrap();
    stdin.flush().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "rizzd {sub} exits 0 when stdin closes");
    serde_json::from_str(&line).unwrap_or_else(|e| panic!("rizzd {sub} replied {line:?}: {e}"))
}

#[test]
fn test_r208_acp_and_mcp_serve_on_stdio() {
    let project = wc_project(false);
    let r = stdio_roundtrip(
        project.path(),
        "acp",
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {}}}),
    );
    assert_eq!(r["result"]["agentInfo"]["name"], "rizzd", "{r}");
    let r = stdio_roundtrip(
        project.path(),
        "mcp",
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}),
    );
    assert_eq!(r["result"]["serverInfo"]["name"], "rizzd", "{r}");
}
