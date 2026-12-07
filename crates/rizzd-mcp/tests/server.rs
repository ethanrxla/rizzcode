//! rizzd's MCP server: R-180..R-189 and R-235. Raw JSON-RPC over an in-memory pipe.

mod support;

use async_trait::async_trait;
use rizzd_core::change::{ChangeProposal, ChangeStatus};
use rizzd_core::checkpoint::CheckpointInfo;
use rizzd_core::host::{AskOutcome, LogChange, ProjectServices, ProposalReceipt, ServiceError, SpecSnapshot, TestReport};
use rizzd_core::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
use rizzd_core::pending::{QuestionAnswer, QuestionKind, QuestionStore, StoredQuestion};
use rizzd_core::project::{Task, TaskStatus};
use rizzd_core::questions::{Answer, Question};
use rizzd_core::results::{TestOutcome, TestResults};
use rizzd_core::testmap::Coverage;
use rizzd_mcp::server::{SERVER_NAME, TOOL_NAMES, serve};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use support::{Peer, pipe};

const SPEC: &str = "# Wordcount\n\nRevision: 3\n";

#[derive(Default)]
struct FakeServices {
    proposals: Mutex<Vec<ChangeProposal>>,
    checkpoints: Mutex<Vec<String>>,
    questions: Mutex<Vec<Question>>,
    logged: Mutex<Vec<LogChange>>,
    fail_tests: Mutex<bool>,
    decide: Mutex<bool>,
    answers: Mutex<Vec<(String, QuestionAnswer)>>,
    /// Set: `ask_user` leaves these questions pending, with the answer or skipped.
    pending: Mutex<Option<(Option<&'static str>, Vec<&'static str>)>>,
}

fn tasks() -> Vec<Task> {
    vec![
        Task {
            id: TaskId::new("T-001"),
            title: "Count words".into(),
            requirements: vec![ReqId::new(1)],
            depends_on: vec![],
            status: TaskStatus::Done,
        },
        Task {
            id: TaskId::new("T-002"),
            title: "Count lines".into(),
            requirements: vec![ReqId::new(2)],
            depends_on: vec![TaskId::new("T-001")],
            status: TaskStatus::Todo,
        },
    ]
}

#[async_trait]
impl ProjectServices for FakeServices {
    async fn get_spec(&self) -> Result<SpecSnapshot, ServiceError> {
        Ok(SpecSnapshot { revision: 3, text: SPEC.into() })
    }
    async fn propose_change(&self, proposal: ChangeProposal) -> Result<ProposalReceipt, ServiceError> {
        self.proposals.lock().unwrap().push(proposal);
        Ok(ProposalReceipt { id: "chg-1".into(), status: ChangeStatus::AwaitingApproval })
    }
    async fn list_tasks(&self) -> Result<Vec<Task>, ServiceError> {
        Ok(tasks())
    }
    async fn run_tests(&self) -> Result<TestReport, ServiceError> {
        if *self.fail_tests.lock().unwrap() {
            return Err(ServiceError::Failed("pytest not found".into()));
        }
        let mut results = TestResults::new();
        results.record(TestName::new("test_r001_a"), TestOutcome::Passed).unwrap();
        results.record(TestName::new("test_r001_b"), TestOutcome::Passed).unwrap();
        results.record(TestName::new("test_r002_a"), TestOutcome::Failed { message: Some("0 != 2".into()) }).unwrap();
        Ok(TestReport { results, coverage: Coverage { covered: vec![ReqId::new(1)], uncovered: vec![ReqId::new(2)] } })
    }
    async fn checkpoint(&self, message: String) -> Result<CheckpointInfo, ServiceError> {
        self.checkpoints.lock().unwrap().push(message.clone());
        Ok(CheckpointInfo {
            id: CheckpointId::new("abc1234"),
            run: RunId::new("run-1"),
            stable: false,
            message,
            prompt: String::new(),
            model: "ext".into(),
            tests: None,
            flag: None,
        })
    }
    async fn ask_user(&self, question: Question) -> Result<Answer, ServiceError> {
        self.questions.lock().unwrap().push(question.clone());
        if *self.decide.lock().unwrap() {
            Ok(Answer::Decided { question_id: question.id, pick: "SQLite".into(), reason: "one file, no server".into() })
        } else {
            Ok(Answer::Given { question_id: question.id, text: "Postgres".into() })
        }
    }
    async fn log_change(&self, change: LogChange) -> Result<(), ServiceError> {
        self.logged.lock().unwrap().push(change);
        Ok(())
    }
    async fn ask_user_tracked(&self, question: Question) -> Result<AskOutcome, ServiceError> {
        let set = self.pending.lock().unwrap().clone();
        let Some((answer, pending)) = set else {
            return Ok(AskOutcome { answer: Some(self.ask_user(question).await?), pending: vec![] });
        };
        let answer = answer.map(|text| Answer::Given { question_id: question.id, text: text.into() });
        Ok(AskOutcome { answer, pending: pending.into_iter().map(String::from).collect() })
    }
    async fn list_questions(&self) -> Result<Vec<StoredQuestion>, ServiceError> {
        Ok(pending_store().pending().into_iter().cloned().collect())
    }
    async fn answer_question(&self, id: String, answer: QuestionAnswer) -> Result<StoredQuestion, ServiceError> {
        self.answers.lock().unwrap().push((id.clone(), answer.clone()));
        let mut store = pending_store();
        store.answer(&id, answer).cloned().map_err(|e| ServiceError::Failed(e.to_string()))
    }
}

/// One pending question, Q-1 about T-001.
fn pending_store() -> QuestionStore {
    let mut store = QuestionStore::default();
    store.add(
        Some(TaskId::new("T-001")),
        QuestionKind::TestsPassedBeforeCode,
        "These tests passed before any code was written.".into(),
        None,
    );
    store
}

async fn start() -> (Peer, Arc<FakeServices>) {
    let services = Arc::new(FakeServices::default());
    let (peer, r, w) = pipe();
    let s: Arc<dyn ProjectServices> = services.clone();
    tokio::spawn(async move {
        let _ = serve(s, r, w).await;
    });
    (peer, services)
}

async fn initialized() -> (Peer, Arc<FakeServices>) {
    let (mut peer, services) = start().await;
    let r = peer
        .request(
            0,
            "initialize",
            json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "hermes", "version": "0.4.0"}}),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    peer.notify("notifications/initialized", json!({})).await;
    (peer, services)
}

async fn call(peer: &mut Peer, id: u64, tool: &str, args: Value) -> Value {
    let r = peer.request(id, "tools/call", json!({"name": tool, "arguments": args})).await;
    assert!(r.get("error").is_none(), "{tool}: {r}");
    r["result"].clone()
}

/// The structured result, after checking the text block carries the same JSON.
fn structured(result: &Value) -> Value {
    assert_ne!(result["isError"], json!(true), "{result}");
    let s = result["structuredContent"].clone();
    let text = result["content"].as_array().unwrap().iter().find(|c| c["type"] == "text").expect("a text block");
    let parsed: Value = serde_json::from_str(text["text"].as_str().unwrap()).expect("text block is JSON");
    assert_eq!(parsed, s);
    s
}

#[tokio::test]
async fn test_r180_handshake_names_rizzd_and_offers_tools() {
    let (mut peer, _s) = start().await;
    let r = peer
        .request(
            0,
            "initialize",
            json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "codex", "version": "1"}}),
        )
        .await;
    let result = &r["result"];
    assert_eq!(result["protocolVersion"], "2025-11-25");
    assert_eq!(result["serverInfo"]["name"], SERVER_NAME);
    assert!(result["capabilities"]["tools"].is_object(), "{r}");

    let (mut older, _s) = start().await;
    let r = older
        .request(
            0,
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "codex", "version": "1"}}),
        )
        .await;
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18", "{r}");
}

#[tokio::test]
async fn test_r181_lists_exactly_the_nine_project_tools() {
    let (mut peer, _s) = initialized().await;
    let r = peer.request(1, "tools/list", json!({})).await;
    let tools = r["result"]["tools"].as_array().unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort();
    let mut expected = TOOL_NAMES.to_vec();
    expected.sort();
    assert_eq!(names, expected);
    for t in tools {
        assert_eq!(t["inputSchema"]["type"], "object", "{t}");
        assert!(!t["description"].as_str().unwrap_or("").is_empty(), "{t}");
    }
    let schema = |n: &str| tools.iter().find(|t| t["name"] == n).unwrap()["inputSchema"].clone();
    let mut required: Vec<String> = serde_json::from_value(schema("update_spec")["required"].clone()).unwrap();
    required.sort();
    assert_eq!(required, vec!["reason", "spec_diff", "test_diff"]);
    let required: Vec<String> = serde_json::from_value(schema("ask_user")["required"].clone()).unwrap();
    assert_eq!(required, vec!["question"]);
    let required: Vec<String> = serde_json::from_value(schema("answer_question")["required"].clone()).unwrap();
    assert_eq!(required, vec!["id"]);
    assert_eq!(TOOL_NAMES.len(), 9);
}

#[tokio::test]
async fn test_r182_get_spec_returns_the_current_revision() {
    let (mut peer, _s) = initialized().await;
    let r = call(&mut peer, 1, "get_spec", json!({})).await;
    assert_eq!(structured(&r), json!({"revision": 3, "text": SPEC}));
}

#[tokio::test]
async fn test_r183_update_spec_only_proposes_a_change() {
    let (mut peer, s) = initialized().await;
    let r =
        call(&mut peer, 1, "update_spec", json!({"reason": "count bytes too", "spec_diff": "+R-004", "test_diff": "+def test_r004"})).await;
    assert_eq!(structured(&r), json!({"id": "chg-1", "status": "awaiting_approval"}));
    let proposals = s.proposals.lock().unwrap().clone();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].reason, "count bytes too");
    assert_eq!(proposals[0].spec_diff, "+R-004");
    assert_eq!(proposals[0].test_diff, "+def test_r004");
}

#[tokio::test]
async fn test_r184_list_tasks_returns_the_task_list() {
    let (mut peer, _s) = initialized().await;
    let r = call(&mut peer, 1, "list_tasks", json!({})).await;
    assert_eq!(structured(&r), json!({"tasks": serde_json::to_value(tasks()).unwrap()}));
}

#[tokio::test]
async fn test_r185_run_tests_reports_counts_and_requirement_coverage() {
    let (mut peer, _s) = initialized().await;
    let r = call(&mut peer, 1, "run_tests", json!({})).await;
    assert_eq!(
        structured(&r),
        json!({"passed": 2, "failed": 1, "failing": ["test_r002_a"], "coverage": {"covered": ["R-001"], "uncovered": ["R-002"], "ratio": 0.5}})
    );
}

#[tokio::test]
async fn test_r186_checkpoint_and_log_change_reach_the_project() {
    let (mut peer, s) = initialized().await;
    let r = call(&mut peer, 1, "checkpoint", json!({"message": "wc counts words"})).await;
    assert_eq!(structured(&r), json!({"id": "abc1234", "stable": false}));
    assert_eq!(s.checkpoints.lock().unwrap().clone(), vec!["wc counts words".to_owned()]);

    let r = call(&mut peer, 2, "log_change", json!({"summary": "Count words", "requirements": ["R-001"]})).await;
    assert_eq!(structured(&r), json!({"logged": true}));
    assert_eq!(s.logged.lock().unwrap().clone(), vec![LogChange { summary: "Count words".into(), requirements: vec![ReqId::new(1)] }]);
}

#[tokio::test]
async fn test_r187_ask_user_returns_the_answer_and_the_reason() {
    let (mut peer, s) = initialized().await;
    let r = call(&mut peer, 1, "ask_user", json!({"question": "Which database?", "options": ["Postgres", "SQLite"]})).await;
    assert_eq!(structured(&r), json!({"answer": "Postgres"}));
    let q = s.questions.lock().unwrap()[0].clone();
    assert_eq!(q.text, "Which database?");
    assert_eq!(q.options, vec!["Postgres".to_owned(), "SQLite".to_owned()]);

    *s.decide.lock().unwrap() = true;
    let r = call(&mut peer, 2, "ask_user", json!({"question": "Which database?"})).await;
    assert_eq!(structured(&r), json!({"answer": "SQLite", "reason": "one file, no server"}), "a decided answer is its pick and reason");
    assert!(s.questions.lock().unwrap()[1].options.is_empty());
}

#[tokio::test]
async fn test_r188_service_errors_are_tool_errors() {
    let (mut peer, s) = initialized().await;
    *s.fail_tests.lock().unwrap() = true;
    let r = call(&mut peer, 1, "run_tests", json!({})).await;
    assert_eq!(r["isError"], true, "{r}");
    assert!(r["content"][0]["text"].as_str().unwrap().contains("pytest not found"), "{r}");
}

#[tokio::test]
async fn test_r189_bad_calls_are_errors_not_crashes() {
    let (mut peer, s) = initialized().await;
    let is_error = |r: &Value| r.get("error").is_some() || r["result"]["isError"] == json!(true);

    let r = peer.request(1, "tools/call", json!({"name": "rm_rf", "arguments": {}})).await;
    assert!(is_error(&r), "unknown tool: {r}");
    let r = peer.request(2, "tools/call", json!({"name": "update_spec", "arguments": {"reason": "no diffs"}})).await;
    assert!(is_error(&r), "missing arguments: {r}");
    assert!(s.proposals.lock().unwrap().is_empty());

    // Still serving.
    let r = call(&mut peer, 3, "get_spec", json!({})).await;
    assert_eq!(structured(&r)["revision"], 3);
}

#[tokio::test]
async fn test_r235_questions_over_mcp() {
    let (mut peer, s) = initialized().await;
    let r = call(&mut peer, 1, "list_questions", json!({})).await;
    let listed = structured(&r);
    let q = &listed["questions"][0];
    assert_eq!(listed["questions"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(q["id"], "Q-1");
    assert_eq!(q["task"], "T-001");
    assert_eq!(q["kind"], "tests_passed_before_code");
    assert_eq!(q["text"], "These tests passed before any code was written.");
    assert_eq!(q["options"], json!(["The feature already exists: mark the task done", "Strengthen the tests through the change flow"]));

    let r = call(&mut peer, 2, "answer_question", json!({"id": "Q-1", "pick": 0})).await;
    assert_eq!(structured(&r), json!({"id": "Q-1", "answer": "The feature already exists: mark the task done"}));
    assert_eq!(s.answers.lock().unwrap()[0], ("Q-1".to_owned(), QuestionAnswer::Pick(0)));

    let is_error = |r: &Value| r.get("error").is_some() || r["result"]["isError"] == json!(true);
    let r = peer.request(3, "tools/call", json!({"name": "answer_question", "arguments": {"id": "Q-1"}})).await;
    assert!(is_error(&r), "no answer and no pick: {r}");
    let r = peer.request(4, "tools/call", json!({"name": "answer_question", "arguments": {"id": "Q-9", "answer": "yes"}})).await;
    assert!(is_error(&r), "unknown question: {r}");
}

#[tokio::test]
async fn test_r231_ask_user_reports_what_is_still_pending() {
    let (mut peer, s) = initialized().await;
    *s.pending.lock().unwrap() = Some((None, vec!["Q-1"]));
    let r = call(&mut peer, 1, "ask_user", json!({"question": "Which database?"})).await;
    let out = structured(&r);
    assert!(out.get("answer").is_none(), "{out}");
    assert_eq!(out["pending"], json!(["Q-1"]));
    let note = out["note"].as_str().unwrap_or_default().to_lowercase();
    assert!(note.contains("not answered") && note.contains("do not decide"), "{note}");

    *s.pending.lock().unwrap() = Some((Some("Postgres"), vec!["Q-2"]));
    let r = call(&mut peer, 2, "ask_user", json!({"question": "Which database, and which version?"})).await;
    let out = structured(&r);
    assert_eq!(out["answer"], "Postgres");
    assert_eq!(out["pending"], json!(["Q-2"]));
}
