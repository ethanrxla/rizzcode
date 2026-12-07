//! Questions that block only their task, at the daemon: R-221 (blocking), R-223 (status),
//! R-224 (the answer command), R-226 (over ACP), R-227 (deviating prompts), R-231 (clarifying questions), R-233 (drafted changes),
//! R-236 (questions before a drafted change) and R-237 (questions before a run).

mod support;

use async_trait::async_trait;
use rizzd::{Daemon, DaemonOptions};
use rizzd_core::agent::RunOutcome;
use rizzd_core::change::{ChangeError, ChangeProposal};
use rizzd_core::deviation::{ChangeDrafter, PromptChecker, PromptVerdict};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::host::AskOutcome;
use rizzd_core::host::TurnEnd;
use rizzd_core::ids::TaskId;
use rizzd_core::mode::Mode;
use rizzd_core::pending::{AnswerChecker, QuestionKind, QuestionStore, StoredQuestion};
use rizzd_core::project::{TASKS_PATH, TaskList, TaskStatus};
use rizzd_core::questions::{Answer, Question, QuestionCard, QuestionError, UserChannel, UserResponse};
use rizzd_core::run::StopReason;
use serde_json::json;
use std::path::Path;
use std::sync::{Arc, Mutex};
use support::*;

fn options(model: Arc<WcModel>) -> DaemonOptions {
    DaemonOptions { provider: Some(model), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) }
}

fn status_of(root: &Path, id: &str) -> TaskStatus {
    TaskList::from_json(&read(root, TASKS_PATH)).unwrap().tasks.into_iter().find(|t| t.id.as_str() == id).unwrap().status
}

fn store(root: &Path) -> QuestionStore {
    QuestionStore::load(root).unwrap()
}

/// The toy project with the words code already committed, so T-001's tests pass before any code.
fn words_project() -> tempfile::TempDir {
    let project = wc_project(false);
    let root = project.path();
    write(root, "wc.py", WC_WORDS);
    git(root, &["commit", "-q", "-am", "words already there"]);
    project
}

fn run_tests_script() -> Vec<rizzd_core::model::ChatResponse> {
    vec![call("t1", "run_tests", json!({}))]
}

fn rizzd(root: &Path) -> assert_cmd::Command {
    let mut cmd = assert_cmd::Command::cargo_bin("rizzd").unwrap();
    cmd.arg("--project").arg(root);
    cmd
}

#[tokio::test]
async fn test_r221_tests_that_pass_before_code_block_the_task() {
    let project = words_project();
    let root = project.path();
    let daemon = Daemon::open(root, options(WcModel::new(run_tests_script()))).await.unwrap();
    let outcome = daemon.run_task(&TaskId::new("T-001")).await.unwrap();
    assert_eq!(outcome, RunOutcome::Blocked { question: "Q-1".into() });
    assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked);

    let store = store(root);
    let q = store.get("Q-1").expect("Q-1 is stored");
    assert_eq!(q.task.as_ref().map(|t| t.as_str()), Some("T-001"));
    assert_eq!(q.kind, QuestionKind::TestsPassedBeforeCode);
    assert!(q.text.contains("test_r001_counts_words"), "{}", q.text);
    assert_eq!(q.options, vec!["The feature already exists: mark the task done", "Strengthen the tests through the change flow"]);
    assert_eq!(read(root, "CHANGELOG.md"), "# Changelog\n\n## [Unreleased]\n");

    let log: String = std::fs::read_dir(root.join("rizzcode/log"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    assert!(log.contains("\"question_raised\""), "{log}");
    assert!(TaskList::from_json(&read(root, TASKS_PATH)).unwrap().next_ready().is_none());
}

#[tokio::test]
async fn test_r221_the_step_limit_asks_unless_unattended() {
    let lister = || WcModel::new((0..10).map(|i| call(&format!("l{i}"), "list_dir", json!({"path": "."}))).collect());
    for unattended in [false, true] {
        let project = wc_project(false);
        let root = project.path();
        write(
            root,
            ".rizzcode/project.json",
            &json!({"test_command": [python(), "-m", "pytest", "-q", "-p", "no:cacheprovider", "--junitxml={junit}"], "max_steps": 2})
                .to_string(),
        );
        git(root, &["commit", "-q", "-am", "two steps"]);
        let mut daemon = Daemon::open(root, options(lister())).await.unwrap();
        daemon.set_unattended(unattended);
        let outcome = daemon.run_task(&TaskId::new("T-001")).await.unwrap();
        if unattended {
            assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::MaxSteps });
            assert!(store(root).questions.is_empty());
        } else {
            assert_eq!(outcome, RunOutcome::Blocked { question: "Q-1".into() });
            let q = store(root).get("Q-1").unwrap().clone();
            assert_eq!(q.kind, QuestionKind::StepLimit);
            assert_eq!(q.options, vec!["Extend: run the task again", "Stop the task"]);
            assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked);
        }
    }
}

#[tokio::test]
async fn test_r223_status_lists_blocked_tasks_and_pending_questions() {
    let project = words_project();
    let root = project.path().to_path_buf();
    let daemon = Daemon::open(&root, options(WcModel::new(run_tests_script()))).await.unwrap();
    daemon.run_task(&TaskId::new("T-001")).await.unwrap();
    drop(daemon);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "blocked"]);
    let before = git(&root, &["status", "--porcelain"]);

    let r = root.clone();
    let out = tokio::task::spawn_blocking(move || rizzd(&r).arg("status").output().unwrap()).await.unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines.contains(&"blocked: T-001 Count words (Q-1)"), "{stdout}");
    let q = lines.iter().find(|l| l.starts_with("question Q-1 (T-001): ")).unwrap_or_else(|| panic!("{stdout}"));
    assert!(q.contains("passed before any code was written"), "{q}");
    assert!(lines.contains(&"  0. The feature already exists: mark the task done"), "{stdout}");
    assert!(lines.contains(&"  1. Strengthen the tests through the change flow"), "{stdout}");
    assert_eq!(git(&root, &["status", "--porcelain"]), before);
}

#[tokio::test]
async fn test_r224_the_answer_command() {
    let project = words_project();
    let root = project.path().to_path_buf();
    let daemon = Daemon::open(&root, options(WcModel::new(run_tests_script()))).await.unwrap();
    daemon.run_task(&TaskId::new("T-001")).await.unwrap();
    drop(daemon);
    // A second, unrelated two-option question.
    let mut s = store(&root);
    s.add(None, QuestionKind::SpecConflict, "R-001 and R-002 disagree.".into(), None);
    s.save(&root).unwrap();

    let r = root.clone();
    tokio::task::spawn_blocking(move || {
        rizzd(&r)
            .args(["answer", "Q-1", "--pick", "0"])
            .assert()
            .code(0)
            .stdout(predicates::str::contains("answered Q-1: The feature already exists: mark the task done"));
        rizzd(&r).args(["answer", "Q-1", "--pick", "0"]).assert().code(1);
        rizzd(&r).args(["answer", "Q-9", "yes"]).assert().code(1);
        rizzd(&r).args(["answer", "Q-2", "--pick", "5"]).assert().code(1);
        let empty = tempfile::tempdir().unwrap();
        rizzd(empty.path()).args(["answer", "Q-1", "yes"]).assert().code(2);
    })
    .await
    .unwrap();
    assert_eq!(status_of(&root, "T-001"), TaskStatus::Done);
    let pending: Vec<String> = store(&root).pending().iter().map(|q| q.id.clone()).collect();
    assert_eq!(pending, vec!["Q-2".to_owned()]);
}

async fn prompt(daemon: &Daemon, session: &rizzd_core::ids::SessionKey, text: &str) -> (TurnEnd, String) {
    let (sink, mut rx) = EventSink::channel();
    let end = daemon.host().prompt(session, Mode::Code, text.into(), sink).await.unwrap();
    let mut messages = String::new();
    while let Ok(e) = rx.try_recv() {
        if let RunEvent::Message { text } = e {
            messages.push_str(&text);
            messages.push('\n');
        }
    }
    (end, messages)
}

#[tokio::test]
async fn test_r226_questions_over_acp() {
    let project = words_project();
    let root = project.path();
    let daemon = Daemon::open(root, options(WcModel::new(run_tests_script()))).await.unwrap();
    let session = daemon.host().new_session(root.to_path_buf()).await.unwrap();

    let (end, messages) = prompt(&daemon, &session, "run T-001").await;
    match end {
        TurnEnd::NeedsUser { question } => assert!(question.contains("Q-1"), "{question}"),
        other => panic!("expected NeedsUser, got {other:?}"),
    }
    assert!(messages.contains("Q-1"), "{messages}");
    assert!(messages.contains("passed before any code was written"), "{messages}");
    assert!(messages.contains("0. The feature already exists: mark the task done"), "{messages}");

    let (end, _) = prompt(&daemon, &session, "Q-1: 0").await;
    assert_eq!(end, TurnEnd::Completed);
    assert_eq!(status_of(root, "T-001"), TaskStatus::Done);
}

struct FixedVerdict(bool, &'static str, Vec<&'static str>);

impl FixedVerdict {
    fn new(in_spec: bool, summary: &'static str) -> Self {
        FixedVerdict(in_spec, summary, vec![])
    }
}

#[async_trait]
impl PromptChecker for FixedVerdict {
    async fn check(&self, _spec_text: &str, _prompt: &str) -> PromptVerdict {
        PromptVerdict { in_spec: self.0, summary: self.1.into(), open: self.2.iter().map(|p| p.to_string()).collect() }
    }
}

#[tokio::test]
async fn test_r227_a_deviating_prompt_raises_a_question_instead_of_running() {
    let project = wc_project(false);
    let root = project.path();
    let model = WcModel::new(honest_script()[..4].to_vec());
    let mut daemon = Daemon::open(root, options(model.clone())).await.unwrap();
    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(false, "adds a --json flag")));
    let session = daemon.host().new_session(root.to_path_buf()).await.unwrap();

    let (end, messages) = prompt(&daemon, &session, "add a --json flag").await;
    assert!(matches!(end, TurnEnd::NeedsUser { .. }), "{end:?}");
    assert!(model.requests.lock().unwrap().is_empty(), "no task runs");
    assert!(messages.contains("deviat") && messages.contains("adds a --json flag"), "{messages}");
    let s = store(root);
    let q = s.pending().into_iter().next().expect("a pending question");
    assert_eq!(q.kind, QuestionKind::Deviation);
    assert!(q.task.is_none());
    assert_eq!(q.context.as_deref(), Some("add a --json flag"));

    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(true, "")));
    let (end, _) = prompt(&daemon, &session, "keep going").await;
    assert_eq!(end, TurnEnd::Completed);
    assert_eq!(status_of(root, "T-001"), TaskStatus::Done);
}

#[derive(Default)]
struct FakeDrafter {
    seen: Mutex<Vec<(String, String)>>,
}

#[async_trait]
impl ChangeDrafter for FakeDrafter {
    async fn draft(&self, _spec_text: &str, question: &StoredQuestion, answer: &str) -> Result<ChangeProposal, ChangeError> {
        self.seen.lock().unwrap().push((question.context.clone().unwrap_or_default(), answer.to_owned()));
        Ok(ChangeProposal {
            id: String::new(),
            reason: "Print the counts as JSON on request".into(),
            spec_diff: "+### R-003 JSON output".into(),
            test_diff: "+def test_r003_json():".into(),
        })
    }
}

#[tokio::test]
async fn test_r233_an_answered_deviation_drafts_a_change_for_approval() {
    let project = wc_project(false);
    let root = project.path().to_path_buf();
    let spec_before = read(&root, "rizzcode/spec/master-spec.md");
    let drafter = Arc::new(FakeDrafter::default());
    let mut daemon = Daemon::open(&root, options(WcModel::new(vec![]))).await.unwrap();
    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(false, "adds a --json flag")));
    daemon.set_change_drafter(drafter.clone());
    let session = daemon.host().new_session(root.clone()).await.unwrap();
    prompt(&daemon, &session, "add a --json flag").await;
    let (end, _) = prompt(&daemon, &session, "Q-1: Print the counts as one JSON object").await;
    assert_eq!(end, TurnEnd::Completed);

    assert_eq!(
        drafter.seen.lock().unwrap().clone(),
        vec![("add a --json flag".to_owned(), "Print the counts as one JSON object".to_owned())]
    );
    let change: serde_json::Value = serde_json::from_str(&read(&root, "rizzcode/changes/chg-1.json")).unwrap();
    assert_eq!(change["reason"], "Print the counts as JSON on request");
    assert_eq!(change["spec_diff"], "+### R-003 JSON output");
    assert_eq!(change["test_diff"], "+def test_r003_json():");
    assert_eq!(change["status"], "awaiting_approval");
    assert_eq!(read(&root, "rizzcode/spec/master-spec.md"), spec_before);

    let receipt = daemon
        .services()
        .propose_change(ChangeProposal { id: String::new(), reason: "from MCP".into(), spec_diff: "+a".into(), test_diff: "+b".into() })
        .await
        .unwrap();
    assert!(root.join(format!("rizzcode/changes/{}.json", receipt.id)).exists(), "{}", receipt.id);
    drop(daemon);

    let r = root.clone();
    let out = tokio::task::spawn_blocking(move || rizzd(&r).arg("status").output().unwrap()).await.unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.lines().any(|l| l.starts_with("change chg-1: awaiting approval: ")), "{stdout}");
}

/// A user who gives one response to every card.
struct Responds(UserResponse);

#[async_trait]
impl UserChannel for Responds {
    async fn present(&self, _card: QuestionCard) -> Result<UserResponse, QuestionError> {
        Ok(self.0.clone())
    }
}

struct OpenPoints(Vec<&'static str>);

#[async_trait]
impl AnswerChecker for OpenPoints {
    async fn open_points(&self, _question: &Question, _answer: &str) -> Vec<String> {
        self.0.iter().map(|p| p.to_string()).collect()
    }
}

fn which_database() -> Question {
    Question {
        id: String::new(),
        text: "Which database?".into(),
        context: Some("storing counts".into()),
        options: vec!["Postgres".into(), "SQLite".into()],
    }
}

async fn daemon_with(root: &Path, user: UserResponse, open: Vec<&'static str>) -> Daemon {
    let options =
        DaemonOptions { provider: Some(WcModel::new(vec![])), channel: Some(Arc::new(Responds(user))), today: Some(TODAY.into()) };
    let mut daemon = Daemon::open(root, options).await.unwrap();
    daemon.set_answer_checker(Arc::new(OpenPoints(open)));
    daemon
}

#[tokio::test]
async fn test_r231_a_skipped_question_stays_pending() {
    let project = wc_project(false);
    let root = project.path();
    let daemon = daemon_with(root, UserResponse::Skip, vec![]).await;
    let outcome = daemon.services().ask_user_tracked(which_database()).await.unwrap();
    assert_eq!(outcome, AskOutcome { answer: None, pending: vec!["Q-1".into()] });
    let s = store(root);
    let q = s.get("Q-1").expect("Q-1 is stored");
    assert_eq!(q.kind, QuestionKind::Clarification);
    assert_eq!(q.text, "Which database?");
    assert_eq!(q.options, vec!["Postgres", "SQLite"]);
    assert!(q.answer.is_none());
    assert!(q.task.is_none());
}

#[tokio::test]
async fn test_r231_open_points_of_a_partial_answer_become_questions() {
    let project = wc_project(false);
    let root = project.path();
    let daemon = daemon_with(root, UserResponse::Answer { text: "Postgres".into() }, vec!["Which version of Postgres?"]).await;
    let outcome = daemon.services().ask_user_tracked(which_database()).await.unwrap();
    assert!(matches!(&outcome.answer, Some(Answer::Given { text, .. }) if text == "Postgres"), "{outcome:?}");
    assert_eq!(outcome.pending, vec!["Q-1".to_owned()]);
    let s = store(root);
    let q = s.get("Q-1").unwrap();
    assert_eq!(q.kind, QuestionKind::Clarification);
    assert_eq!(q.text, "Which version of Postgres?");
    let context = q.context.clone().unwrap_or_default();
    assert!(context.contains("Which database?") && context.contains("Postgres"), "{context}");

    let project = wc_project(false);
    let root = project.path();
    let daemon = daemon_with(root, UserResponse::Answer { text: "Postgres 17".into() }, vec![]).await;
    let outcome = daemon.services().ask_user_tracked(which_database()).await.unwrap();
    assert!(outcome.pending.is_empty());
    assert!(store(root).questions.is_empty(), "a full answer leaves nothing pending");
}

/// Reports its open points on the first check only, so a test sees exactly one batch.
struct OpenOnce(Mutex<Vec<&'static str>>);

#[async_trait]
impl AnswerChecker for OpenOnce {
    async fn open_points(&self, _question: &Question, _answer: &str) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap()).into_iter().map(|p| p.to_string()).collect()
    }
}

#[tokio::test]
async fn test_r236_open_points_are_asked_before_a_change_is_drafted() {
    let project = wc_project(false);
    let root = project.path().to_path_buf();
    let drafter = Arc::new(FakeDrafter::default());
    let mut daemon = Daemon::open(&root, options(WcModel::new(vec![]))).await.unwrap();
    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(false, "adds a --json flag")));
    daemon.set_change_drafter(drafter.clone());
    daemon.set_answer_checker(Arc::new(OpenOnce(Mutex::new(vec!["Which keys?", "Pretty-printed or one line?"]))));
    let session = daemon.host().new_session(root.clone()).await.unwrap();
    prompt(&daemon, &session, "add a --json flag").await;

    let (_, messages) = prompt(&daemon, &session, "Q-1: Print the counts as JSON").await;
    let s = store(&root);
    let pending: Vec<&str> = s.pending().iter().map(|q| q.id.as_str()).collect();
    assert_eq!(pending, vec!["Q-2", "Q-3"]);
    for (id, text) in [("Q-2", "Which keys?"), ("Q-3", "Pretty-printed or one line?")] {
        let q = s.get(id).unwrap();
        assert_eq!(q.kind, QuestionKind::Clarification);
        assert_eq!(q.text, text);
        assert!(q.context.clone().unwrap_or_default().contains("Q-1"), "{:?}", q.context);
        assert!(messages.contains(id) && messages.contains(text), "{messages}");
    }
    assert!(drafter.seen.lock().unwrap().is_empty(), "nothing is drafted while points are open");
    assert!(!root.join("rizzcode/changes").exists() || std::fs::read_dir(root.join("rizzcode/changes")).unwrap().next().is_none());

    prompt(&daemon, &session, "Q-2: words and lines").await;
    assert!(drafter.seen.lock().unwrap().is_empty(), "still one point open");
    assert!(!root.join("rizzcode/changes/chg-1.json").exists());

    prompt(&daemon, &session, "Q-3: one line").await;
    let seen = drafter.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "drafted exactly once: {seen:?}");
    let answer = &seen[0].1;
    for part in ["Print the counts as JSON", "words and lines", "one line"] {
        assert!(answer.contains(part), "{answer}");
    }
    assert!(root.join("rizzcode/changes/chg-1.json").exists());
}

#[tokio::test]
async fn test_r237_open_points_are_asked_before_a_run() {
    let project = wc_project(false);
    let root = project.path();
    let model = WcModel::new(honest_script()[..4].to_vec());
    let mut daemon = Daemon::open(root, options(model.clone())).await.unwrap();
    daemon.set_prompt_checker(Arc::new(FixedVerdict(true, "", vec!["Count blank lines as lines?", "Count a trailing newline?"])));
    let session = daemon.host().new_session(root.to_path_buf()).await.unwrap();

    let (end, messages) = prompt(&daemon, &session, "count lines").await;
    assert!(matches!(end, TurnEnd::NeedsUser { .. }), "{end:?}");
    assert!(model.requests.lock().unwrap().is_empty(), "no task runs and no code is written");
    let s = store(root);
    for (id, text) in [("Q-1", "Count blank lines as lines?"), ("Q-2", "Count a trailing newline?")] {
        let q = s.get(id).unwrap_or_else(|| panic!("{id} is stored"));
        assert_eq!(q.kind, QuestionKind::Clarification);
        assert_eq!(q.text, text);
        assert_eq!(q.task.as_ref().map(|t| t.as_str()), Some("T-001"));
        assert!(messages.contains(id) && messages.contains(text), "one message lists both: {messages}");
    }
    assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked);

    prompt(&daemon, &session, "Q-1: yes").await;
    assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked, "one question is still open");
    prompt(&daemon, &session, "Q-2: no").await;
    assert_eq!(status_of(root, "T-001"), TaskStatus::Todo);
    assert!(model.requests.lock().unwrap().is_empty(), "answering does not start the run");
}
