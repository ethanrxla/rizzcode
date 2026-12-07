//! rizzd's MCP server: R-180..R-189. Raw JSON-RPC over an in-memory pipe.

mod support;

use async_trait::async_trait;
use rizzd_core::change::{ChangeProposal, ChangeStatus};
use rizzd_core::checkpoint::CheckpointInfo;
use rizzd_core::host::{LogChange, ProjectServices, ProposalReceipt, ServiceError, SpecSnapshot, TestReport};
use rizzd_core::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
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
            Ok(Answer::Decided { question_id: question.id, pick: "SQLite".into(), reason: "one file".into() })
        } else {
            Ok(Answer::Given { question_id: question.id, text: "Postgres".into() })
        }
    }
    async fn log_change(&self, change: LogChange) -> Result<(), ServiceError> {
        self.logged.lock().unwrap().push(change);
        Ok(())
    }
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
async fn test_r181_lists_exactly_the_seven_project_tools() {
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
async fn test_r187_ask_user_returns_the_answer_text() {
    let (mut peer, s) = initialized().await;
    let r = call(&mut peer, 1, "ask_user", json!({"question": "Which database?", "options": ["Postgres", "SQLite"]})).await;
    assert_eq!(structured(&r), json!({"answer": "Postgres"}));
    let q = s.questions.lock().unwrap()[0].clone();
    assert_eq!(q.text, "Which database?");
    assert_eq!(q.options, vec!["Postgres".to_owned(), "SQLite".to_owned()]);

    *s.decide.lock().unwrap() = true;
    let r = call(&mut peer, 2, "ask_user", json!({"question": "Which database?"})).await;
    assert_eq!(structured(&r), json!({"answer": "SQLite"}), "a decided answer is its pick");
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
