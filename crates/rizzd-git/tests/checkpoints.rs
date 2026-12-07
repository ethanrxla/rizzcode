//! Git checkpoints: R-140..R-149. Uses the `git` CLI for setup and checks.

use rizzd_core::checkpoint::{CheckpointError, CheckpointInput, Checkpointer};
use rizzd_core::ids::RunId;
use rizzd_git::{CHAT_STATE_PATH, GitCheckpointer};
use serde_json::json;
use std::fs;
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().expect("git on PATH");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim_end().to_owned()
}

fn git_ok(dir: &Path, args: &[&str]) -> bool {
    Command::new("git").arg("-C").arg(dir).args(args).output().unwrap().status.success()
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    git(d, &["config", "user.email", "test@example.invalid"]);
    git(d, &["config", "user.name", "Test"]);
    git(d, &["config", "core.autocrlf", "false"]);
    fs::write(d.join("a.txt"), "one\n").unwrap();
    fs::write(d.join(".gitignore"), "ignored/\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-q", "-m", "init"]);
    dir
}

fn input(message: &str, stable: bool, chat: serde_json::Value) -> CheckpointInput {
    CheckpointInput {
        message: message.into(),
        prompt: "count words\nin text".into(),
        model: "qwen".into(),
        tests: Some((2, 3)),
        stable,
        flag: None,
        chat_state: chat,
    }
}

fn run() -> RunId {
    RunId::new("run-1")
}

#[test]
fn test_r140_opens_only_a_git_work_tree() {
    let plain = tempfile::tempdir().unwrap();
    assert!(matches!(GitCheckpointer::open(plain.path()), Err(CheckpointError::Git(_))));
    let r = repo();
    assert!(GitCheckpointer::open(r.path()).is_ok());
}

#[tokio::test]
async fn test_r141_one_branch_per_run() {
    assert_eq!(GitCheckpointer::branch_for(&run()), "rizzcode/checkpoints/run-1");
    let r = repo();
    let cp = GitCheckpointer::open(r.path()).unwrap();
    let info = cp.checkpoint(&run(), input("step 1", false, json!([]))).await.unwrap();
    assert_eq!(git(r.path(), &["rev-parse", "refs/heads/rizzcode/checkpoints/run-1"]), info.id.as_str());
    assert_eq!(info.run, run());
}

#[tokio::test]
async fn test_r142_checkpoints_leave_head_index_and_files_alone() {
    let r = repo();
    let d = r.path();
    fs::write(d.join("a.txt"), "one, edited\n").unwrap();
    fs::write(d.join("b.txt"), "staged\n").unwrap();
    git(d, &["add", "b.txt"]);
    fs::write(d.join("c.txt"), "untracked\n").unwrap();
    let head = git(d, &["rev-parse", "HEAD"]);
    let status = git(d, &["status", "--porcelain"]);

    GitCheckpointer::open(d).unwrap().checkpoint(&run(), input("step", false, json!([]))).await.unwrap();

    assert_eq!(git(d, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(d, &["symbolic-ref", "--short", "HEAD"]), "main");
    assert_eq!(git(d, &["status", "--porcelain"]), status);
    assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "one, edited\n");
    assert!(!d.join(".rizzcode-checkpoint").exists());
}

#[tokio::test]
async fn test_r143_captures_the_working_tree_and_chat_state() {
    let r = repo();
    let d = r.path();
    fs::write(d.join("a.txt"), "one, edited\n").unwrap();
    fs::write(d.join("c.txt"), "untracked\n").unwrap();
    fs::create_dir_all(d.join("ignored")).unwrap();
    fs::write(d.join("ignored/x.txt"), "secret\n").unwrap();
    let chat = json!([{"role": "user", "content": "count words"}]);
    let info = GitCheckpointer::open(d).unwrap().checkpoint(&run(), input("step", false, chat.clone())).await.unwrap();
    let id = info.id.as_str();
    assert_eq!(git(d, &["show", &format!("{id}:a.txt")]), "one, edited");
    assert_eq!(git(d, &["show", &format!("{id}:c.txt")]), "untracked");
    assert!(!git_ok(d, &["cat-file", "-e", &format!("{id}:ignored/x.txt")]), "ignored files stay out");
    let stored: serde_json::Value = serde_json::from_str(&git(d, &["show", &format!("{id}:{CHAT_STATE_PATH}")])).unwrap();
    assert_eq!(stored, chat);
}

#[tokio::test]
async fn test_r144_records_metadata_and_chains_checkpoints() {
    let r = repo();
    let d = r.path();
    let head = git(d, &["rev-parse", "HEAD"]);
    let cp = GitCheckpointer::open(d).unwrap();
    let first = cp.checkpoint(&run(), input("first step", true, json!([]))).await.unwrap();
    let mut second_input = input("second step", false, json!([]));
    second_input.flag = Some("wrong".into());
    second_input.tests = None;
    let second = cp.checkpoint(&run(), second_input).await.unwrap();

    assert_eq!(git(d, &["rev-parse", &format!("{}^", first.id)]), head);
    assert_eq!(git(d, &["rev-parse", &format!("{}^", second.id)]), first.id.as_str());

    let body = git(d, &["log", "-1", "--format=%B", first.id.as_str()]);
    assert!(body.starts_with("first step\n"), "{body}");
    for trailer in ["Rizz-Run: run-1", "Rizz-Stable: true", "Rizz-Model: qwen", "Rizz-Tests: 2/3", "Rizz-Prompt: count words\\nin text"] {
        assert!(body.contains(trailer), "{trailer} in {body}");
    }
    let body2 = git(d, &["log", "-1", "--format=%B", second.id.as_str()]);
    assert!(body2.contains("Rizz-Stable: false") && body2.contains("Rizz-Flag: wrong"));
    assert!(!body2.contains("Rizz-Tests:"));
}

#[tokio::test]
async fn test_r145_lists_newest_first_with_metadata() {
    let r = repo();
    let cp = GitCheckpointer::open(r.path()).unwrap();
    let a = cp.checkpoint(&run(), input("first", true, json!([]))).await.unwrap();
    let b = cp.checkpoint(&run(), input("second", false, json!([]))).await.unwrap();
    cp.checkpoint(&RunId::new("other"), input("elsewhere", true, json!([]))).await.unwrap();
    let list = cp.list(&run()).await.unwrap();
    assert_eq!(list, vec![b.clone(), a.clone()]);
    assert_eq!(list[1].message, "first");
    assert!(list[1].stable);
    assert_eq!(list[1].prompt, "count words\nin text");
    assert_eq!(list[1].tests, Some((2, 3)));
    assert!(cp.list(&RunId::new("never")).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_r146_restore_brings_back_files_and_chat() {
    let r = repo();
    let d = r.path();
    let cp = GitCheckpointer::open(d).unwrap();
    fs::write(d.join("a.txt"), "v1\n").unwrap();
    let first = cp.checkpoint(&run(), input("v1", false, json!(["v1 chat"]))).await.unwrap();
    fs::write(d.join("a.txt"), "v2\n").unwrap();
    let head = git(d, &["rev-parse", "HEAD"]);
    let restored = cp.restore(&first.id).await.unwrap();
    assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "v1\n");
    assert_eq!(restored.chat_state, json!(["v1 chat"]));
    assert_eq!(restored.checkpoint.id, first.id);
    assert_eq!(git(d, &["rev-parse", "HEAD"]), head);
    assert!(!d.join(".rizzcode-checkpoint").exists());
}

#[tokio::test]
async fn test_r147_restore_last_stable_rolls_code_and_chat_back() {
    let r = repo();
    let d = r.path();
    let cp = GitCheckpointer::open(d).unwrap();
    fs::write(d.join("a.txt"), "v1\n").unwrap();
    fs::write(d.join("keep.txt"), "in the stable checkpoint\n").unwrap();
    let stable = cp.checkpoint(&run(), input("green", true, json!(["stable chat"]))).await.unwrap();
    fs::write(d.join("a.txt"), "v2 broken\n").unwrap();
    fs::write(d.join("new.txt"), "agent made this later\n").unwrap();
    fs::remove_file(d.join("keep.txt")).unwrap();
    cp.checkpoint(&run(), input("red again", false, json!(["later chat"]))).await.unwrap();
    fs::write(d.join("mine.txt"), "the user's own file, never checkpointed\n").unwrap();

    let restored = cp.restore_last_stable(&run()).await.unwrap();
    assert_eq!(restored.checkpoint.id, stable.id);
    assert_eq!(restored.chat_state, json!(["stable chat"]));
    assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "v1\n");
    assert_eq!(fs::read_to_string(d.join("keep.txt")).unwrap(), "in the stable checkpoint\n");
    assert!(!d.join("new.txt").exists(), "files from later checkpoints are removed");
    assert!(d.join("mine.txt").exists(), "files no checkpoint knows about are kept");
    assert_eq!(restored.kept, vec!["mine.txt".to_owned()]);
}

#[tokio::test]
async fn test_r148_no_stable_checkpoint_changes_nothing() {
    let r = repo();
    let d = r.path();
    let cp = GitCheckpointer::open(d).unwrap();
    fs::write(d.join("a.txt"), "v1\n").unwrap();
    cp.checkpoint(&run(), input("red", false, json!([]))).await.unwrap();
    fs::write(d.join("a.txt"), "v2\n").unwrap();
    assert_eq!(cp.restore_last_stable(&run()).await.err(), Some(CheckpointError::NoStableCheckpoint(run())));
    assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "v2\n");
}

#[tokio::test]
async fn test_r149_diffs_project_files_between_checkpoints() {
    let r = repo();
    let d = r.path();
    let cp = GitCheckpointer::open(d).unwrap();
    fs::write(d.join("a.txt"), "v1\n").unwrap();
    let one = cp.checkpoint(&run(), input("one", false, json!(["a"]))).await.unwrap();
    fs::write(d.join("a.txt"), "v2\n").unwrap();
    let two = cp.checkpoint(&run(), input("two", true, json!(["b"]))).await.unwrap();
    let diff = cp.diff(&one.id, &two.id).await.unwrap();
    assert!(diff.contains("a.txt"));
    assert!(diff.contains("-v1") && diff.contains("+v2"), "{diff}");
    assert!(!diff.contains(".rizzcode-checkpoint"), "chat state is not project code");
}
