//! rizzd as an ACP client driving an outside agent: R-170..R-177, permission cards (R-242), and code locks under it: R-216, R-251, R-252 and R-254.
//! The outside agent here is a scripted peer speaking raw JSON-RPC.

mod support;

use async_trait::async_trait;
use rizzd_acp::AcpError;
use rizzd_acp::client::{ClientConfig, ExternalAgent};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::gates::{GateStack, RedGate, Refusal};
use rizzd_core::guard::{TestGuard, TestLock};
use rizzd_core::ids::TestName;
use rizzd_core::locks::{ApprovedPaths, CodeLocks, LockGuard};
use rizzd_core::mode::{Mode, ModePolicy};
use rizzd_core::paths::PathPolicy;
use rizzd_core::permissions::PermissionMode;
use rizzd_core::questions::{Answer, Question, QuestionBroker, QuestionError};
use rizzd_core::results::{TestOutcome, TestResults};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use support::{Peer, pipe};
use tokio::sync::{Mutex, mpsc};

const TEST_FILE: &str = "rizzcode/tests/test_wc.py";
const TEST_TEXT: &str = "from wc import count\n\ndef test_r001_counts_words():\n    assert count('a b') == 2\n";

struct Fixture {
    dir: tempfile::TempDir,
    peer: Peer,
    agent: Arc<ExternalAgent>,
    events: mpsc::UnboundedReceiver<RunEvent>,
    init: Value,
    gates: Arc<Mutex<GateStack>>,
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("rizzcode/tests")).unwrap();
    std::fs::write(dir.path().join(TEST_FILE), TEST_TEXT).unwrap();
    std::fs::write(dir.path().join("wc.py"), "def count(s):\n    return 0\n").unwrap();
    dir
}

fn gates(root: &Path) -> Arc<Mutex<GateStack>> {
    let paths = PathPolicy::default();
    let lock = TestLock::snapshot(root, &paths, 1).unwrap();
    Arc::new(Mutex::new(GateStack {
        root: root.to_path_buf(),
        mode: Mode::Code,
        mode_policy: ModePolicy::default(),
        locks: LockGuard::default(),
        guard: TestGuard::new(lock, paths.clone()),
        red: RedGate::new(vec!["test_r001_counts_words".into()], paths),
    }))
}

fn config(root: &Path) -> ClientConfig {
    ClientConfig { project_root: root.to_path_buf(), rizzd_exe: PathBuf::from("/opt/rizzd/bin/rizzd") }
}

/// Connect with the peer answering `initialize` as `init_result`.
type Connected =
    (tempfile::TempDir, Peer, Result<ExternalAgent, AcpError>, mpsc::UnboundedReceiver<RunEvent>, Value, Arc<Mutex<GateStack>>);

async fn connect_with(init_result: Value) -> Connected {
    let dir = project();
    let (mut peer, r, w) = pipe();
    let (sink, events) = EventSink::channel();
    let stack = gates(dir.path());
    let cfg = config(dir.path());
    let shared = stack.clone();
    let handle = tokio::spawn(async move { ExternalAgent::connect(r, w, cfg, shared, sink).await });
    let init = peer.expect_method("initialize").await;
    peer.respond(&init["id"], init_result).await;
    let agent = handle.await.unwrap();
    (dir, peer, agent, events, init, stack)
}

async fn connected() -> Fixture {
    let (dir, peer, agent, events, init, gates) = connect_with(json!({
        "protocolVersion": 1,
        "agentCapabilities": {"loadSession": false},
        "agentInfo": {"name": "hermes", "version": "0.4.0"},
        "authMethods": []
    }))
    .await;
    Fixture { dir, peer, agent: Arc::new(agent.expect("connects")), events, init, gates }
}

/// Start a session; the peer answers `session/new` with `s-9`.
async fn session(f: &mut Fixture) -> Value {
    let agent = f.agent.clone();
    let handle = tokio::spawn(async move { agent.new_session().await });
    let req = f.peer.expect_method("session/new").await;
    f.peer.respond(&req["id"], json!({"sessionId": "s-9"})).await;
    assert_eq!(handle.await.unwrap().unwrap(), "s-9");
    req
}

/// Start a prompt in the background; returns its handle.
fn start_prompt(f: &Fixture, text: &str) -> tokio::task::JoinHandle<Result<String, AcpError>> {
    let agent = f.agent.clone();
    let text = text.to_owned();
    tokio::spawn(async move { agent.prompt("s-9", &text).await })
}

fn abs(root: &Path, rel: &str) -> String {
    root.join(rel).to_string_lossy().into_owned()
}

fn drain(rx: &mut mpsc::UnboundedReceiver<RunEvent>) -> Vec<RunEvent> {
    let mut out = Vec::new();
    while let Ok(e) = rx.try_recv() {
        out.push(e);
    }
    out
}

/// Writes a file the way an agent with its own tools would: clearing a
/// read-only flag first (R-251).
fn force_write(path: &Path, text: &str) {
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(path, perms).unwrap();
    }
    std::fs::write(path, text).unwrap();
}

fn force_remove(path: &Path) {
    force_write(path, "");
    std::fs::remove_file(path).unwrap();
}

fn read_only(path: &Path) -> bool {
    std::fs::metadata(path).unwrap().permissions().readonly()
}

/// The task's test seen failing, so source writes pass the red gate.
async fn observe_red(f: &Fixture) {
    let mut results = TestResults::new();
    results.record(TestName::new("test_r001_counts_words"), TestOutcome::Failed { message: None }).unwrap();
    f.gates.lock().await.red.observe(&results);
}

/// Answers permission cards from a script; with the script used up, no one is there.
#[derive(Default)]
struct ScriptedBroker {
    answers: std::sync::Mutex<std::collections::VecDeque<String>>,
    asked: std::sync::Mutex<Vec<Question>>,
}

impl ScriptedBroker {
    fn new(answers: &[&str]) -> Arc<Self> {
        Arc::new(Self { answers: std::sync::Mutex::new(answers.iter().map(|a| a.to_string()).collect()), asked: Default::default() })
    }
    fn asked(&self) -> Vec<Question> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl QuestionBroker for ScriptedBroker {
    async fn ask(&self, q: Question) -> Result<Answer, QuestionError> {
        self.asked.lock().unwrap().push(q.clone());
        match self.answers.lock().unwrap().pop_front() {
            Some(text) => Ok(Answer::Given { question_id: q.id, text }),
            None => Err(QuestionError::NoUser),
        }
    }
}

#[tokio::test]
async fn test_r170_initializes_as_a_file_system_client() {
    let f = connected().await;
    let params = &f.init["params"];
    assert_eq!(params["protocolVersion"], 1);
    assert_eq!(params["clientInfo"]["name"], "rizzd");
    assert_eq!(params["clientCapabilities"]["fs"]["readTextFile"], true);
    assert_eq!(params["clientCapabilities"]["fs"]["writeTextFile"], true);
    assert_eq!(params["clientCapabilities"]["terminal"], false);
    assert_eq!(f.agent.agent_name().as_deref(), Some("hermes"));
}

#[tokio::test]
async fn test_r171_refuses_other_protocol_versions() {
    let (_dir, _peer, agent, _events, _init, _gates) = connect_with(json!({"protocolVersion": 2, "agentCapabilities": {}})).await;
    assert!(matches!(agent, Err(AcpError::UnsupportedProtocol(2))), "{:?}", agent.as_ref().err());
}

#[tokio::test]
async fn test_r172_new_session_offers_rizzcode_as_an_mcp_server() {
    let mut f = connected().await;
    let req = session(&mut f).await;
    let root = f.dir.path().to_string_lossy().into_owned();
    assert_eq!(req["params"]["cwd"], json!(root));
    let servers = req["params"]["mcpServers"].as_array().unwrap();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0]["name"], "rizzcode");
    assert_eq!(servers[0]["command"], json!(PathBuf::from("/opt/rizzd/bin/rizzd").to_string_lossy()));
    assert_eq!(servers[0]["args"], json!(["mcp", "--project", root]));
}

#[tokio::test]
async fn test_r173_prompt_streams_updates_as_run_events_and_returns_the_stop_reason() {
    let mut f = connected().await;
    session(&mut f).await;
    let handle = start_prompt(&f, "make count() count words");
    let req = f.peer.expect_method("session/prompt").await;
    assert_eq!(req["params"]["sessionId"], "s-9");
    assert_eq!(req["params"]["prompt"], json!([{"type": "text", "text": "make count() count words"}]));

    let update = |u: Value| json!({"sessionId": "s-9", "update": u});
    f.peer
        .notify(
            "session/update",
            update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "split on whitespace"}})),
        )
        .await;
    f.peer.notify("session/update", update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Edit wc.py", "kind": "edit", "status": "pending", "rawInput": {"path": "wc.py"}}))).await;
    f.peer.notify("session/update", update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}))).await;
    f.peer
        .notify("session/update", update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Done."}})))
        .await;
    f.peer.respond(&req["id"], json!({"stopReason": "end_turn"})).await;
    assert_eq!(handle.await.unwrap().unwrap(), "end_turn");

    let events = drain(&mut f.events);
    assert_eq!(
        events,
        vec![
            RunEvent::Reasoning { text: "split on whitespace".into() },
            RunEvent::ToolCall { call_id: "t1".into(), tool: "Edit wc.py".into(), args: json!({"path": "wc.py"}) },
            RunEvent::ToolResult { call_id: "t1".into(), ok: true, output: String::new(), files_touched: vec![] },
            RunEvent::Message { text: "Done.".into() },
        ]
    );

    let agent = f.agent.clone();
    agent.cancel("s-9").await.unwrap();
    let cancel = f.peer.expect_method("session/cancel").await;
    assert_eq!(cancel["params"]["sessionId"], "s-9");
    assert!(cancel.get("id").is_none(), "cancel is a notification");
}

#[tokio::test]
async fn test_r174_agent_writes_pass_through_the_gates() {
    let mut f = connected().await;
    session(&mut f).await;
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    let root = f.dir.path().to_path_buf();

    // Source before a red test: refused, file untouched.
    let r = f
        .peer
        .request(
            100,
            "fs/write_text_file",
            json!({"sessionId": "s-9", "path": abs(&root, "wc.py"), "content": "def count(s):\n    return len(s.split())\n"}),
        )
        .await;
    assert!(r.get("error").is_some(), "{r}");
    assert_eq!(std::fs::read_to_string(root.join("wc.py")).unwrap(), "def count(s):\n    return 0\n");

    // Locked test: refused, untouched.
    let r = f
        .peer
        .request(
            101,
            "fs/write_text_file",
            json!({"sessionId": "s-9", "path": abs(&root, TEST_FILE), "content": "def test_r001_counts_words():\n    pass\n"}),
        )
        .await;
    assert!(r.get("error").is_some(), "{r}");
    assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);

    // New test file: refused until the user approves its path (R-057).
    let more =
        json!({"sessionId": "s-9", "path": abs(&root, "rizzcode/tests/test_more.py"), "content": "def test_r001_empty():\n    pass\n"});
    let r = f.peer.request(102, "fs/write_text_file", more.clone()).await;
    assert!(r.get("error").is_some(), "{r}");
    assert!(!root.join("rizzcode/tests/test_more.py").exists());

    // New test file with a skip marker: refused.
    let r = f.peer.request(103, "fs/write_text_file", json!({"sessionId": "s-9", "path": abs(&root, "rizzcode/tests/test_skip.py"), "content": "import pytest\n@pytest.mark.skip\ndef test_r001_x():\n    pass\n"})).await;
    assert!(r.get("error").is_some(), "{r}");
    assert!(!root.join("rizzcode/tests/test_skip.py").exists());

    // Outside the root: refused.
    let elsewhere = tempfile::tempdir().unwrap();
    let r = f
        .peer
        .request(
            104,
            "fs/write_text_file",
            json!({"sessionId": "s-9", "path": elsewhere.path().join("x.txt").to_string_lossy(), "content": "x"}),
        )
        .await;
    assert!(r.get("error").is_some(), "{r}");
    assert!(!elsewhere.path().join("x.txt").exists());

    // Once approved, the new test file is written.
    std::fs::create_dir_all(root.join(".rizzcode")).unwrap();
    std::fs::write(root.join(".rizzcode/approved.json"), r#"{"specRevision": 1, "paths": ["rizzcode/tests/test_more.py"]}"#).unwrap();
    f.gates.lock().await.apply_approvals(&ApprovedPaths::load(&root).unwrap().unwrap(), 1);
    let r = f.peer.request(105, "fs/write_text_file", more).await;
    assert!(r.get("error").is_none(), "{r}");
    assert_eq!(std::fs::read_to_string(root.join("rizzcode/tests/test_more.py")).unwrap(), "def test_r001_empty():\n    pass\n");

    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
}

#[tokio::test]
async fn test_r175_agent_reads_are_confined_to_the_project() {
    let mut f = connected().await;
    session(&mut f).await;
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    let root = f.dir.path().to_path_buf();

    let r = f.peer.request(100, "fs/read_text_file", json!({"sessionId": "s-9", "path": abs(&root, "wc.py")})).await;
    assert_eq!(r["result"]["content"], "def count(s):\n    return 0\n", "{r}");

    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("secret.txt"), "hunter2").unwrap();
    let r = f
        .peer
        .request(101, "fs/read_text_file", json!({"sessionId": "s-9", "path": elsewhere.path().join("secret.txt").to_string_lossy()}))
        .await;
    assert!(r.get("error").is_some(), "{r}");
    assert!(!r.to_string().contains("hunter2"));

    let r = f.peer.request(102, "fs/read_text_file", json!({"sessionId": "s-9", "path": abs(&root, "../escape.txt")})).await;
    assert!(r.get("error").is_some(), "{r}");

    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
}

fn permission(call: Value) -> Value {
    json!({
        "sessionId": "s-9",
        "toolCall": call,
        "options": [
            {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
            {"optionId": "always", "name": "Always allow", "kind": "allow_always"},
            {"optionId": "no", "name": "Reject", "kind": "reject_once"}
        ]
    })
}

fn chosen(r: &Value) -> &str {
    assert_eq!(r["result"]["outcome"]["outcome"], "selected", "{r}");
    r["result"]["outcome"]["optionId"].as_str().unwrap()
}

#[tokio::test]
async fn test_r176_permission_requests_are_answered_by_the_gates_and_the_mode() {
    let mut f = connected().await;
    session(&mut f).await;
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    let root = f.dir.path().to_path_buf();
    let loc = |rel: &str| json!([{"path": abs(&root, rel)}]);

    let r = f
        .peer
        .request(100, "session/request_permission", permission(json!({"toolCallId": "a", "kind": "read", "locations": loc("wc.py")})))
        .await;
    assert_eq!(chosen(&r), "always", "in auto mode reads are allowed always");

    let r = f
        .peer
        .request(101, "session/request_permission", permission(json!({"toolCallId": "b", "kind": "edit", "locations": loc(TEST_FILE)})))
        .await;
    assert_eq!(chosen(&r), "no", "editing a locked test");

    let r = f
        .peer
        .request(102, "session/request_permission", permission(json!({"toolCallId": "c", "kind": "delete", "locations": loc(TEST_FILE)})))
        .await;
    assert_eq!(chosen(&r), "no", "deleting a locked test");

    let r = f
        .peer
        .request(103, "session/request_permission", permission(json!({"toolCallId": "d", "kind": "edit", "locations": loc("wc.py")})))
        .await;
    assert_eq!(chosen(&r), "no", "source before a red test");

    let r = f
        .peer
        .request(
            104,
            "session/request_permission",
            permission(json!({"toolCallId": "e", "kind": "edit", "locations": loc("rizzcode/tests/test_more.py")})),
        )
        .await;
    assert_eq!(chosen(&r), "no", "a new test file needs approval");

    let r =
        f.peer.request(105, "session/request_permission", permission(json!({"toolCallId": "f", "kind": "edit", "locations": []}))).await;
    assert_eq!(chosen(&r), "no", "an edit that names no file");

    let r = f
        .peer
        .request(106, "session/request_permission", permission(json!({"toolCallId": "g", "kind": "teleport", "locations": loc("wc.py")})))
        .await;
    assert_eq!(chosen(&r), "no", "unknown kinds");

    let r = f
        .peer
        .request(
            107,
            "session/request_permission",
            permission(json!({"toolCallId": "h", "kind": "execute", "rawInput": {"command": "pytest"}})),
        )
        .await;
    assert_eq!(chosen(&r), "no", "in auto mode exec asks, and no one is there");

    observe_red(&f).await;
    let r = f
        .peer
        .request(109, "session/request_permission", permission(json!({"toolCallId": "j", "kind": "edit", "locations": loc("wc.py")})))
        .await;
    assert_eq!(chosen(&r), "yes", "after red, an edit is allowed once");

    f.gates.lock().await.mode = Mode::Plan;
    let r = f
        .peer
        .request(
            108,
            "session/request_permission",
            permission(json!({"toolCallId": "i", "kind": "execute", "rawInput": {"command": "rm -rf /"}})),
        )
        .await;
    assert_eq!(chosen(&r), "no", "exec is refused in plan mode");

    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
}

#[tokio::test]
async fn test_r177_locked_tests_changed_behind_rizzds_back_are_restored() {
    let mut f = connected().await;
    session(&mut f).await;
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    let root = f.dir.path().to_path_buf();

    // The agent writes the locked test with its own tools, not fs/.
    force_write(&root.join(TEST_FILE), "def test_r001_counts_words():\n    assert True\n");
    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    assert_eq!(handle.await.unwrap().unwrap(), "end_turn");

    assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);
    let events = drain(&mut f.events);
    assert!(
        events.contains(&RunEvent::GateRefused { call_id: None, refusal: Refusal::TestProtected { path: PathBuf::from(TEST_FILE) } }),
        "{events:?}"
    );

    // A deleted locked test comes back too.
    let handle = start_prompt(&f, "again");
    let prompt = f.peer.expect_method("session/prompt").await;
    force_remove(&root.join(TEST_FILE));
    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
    assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);
}

const LOCKS_JSON: &str = "{\"paths\": [\"vendor/\"]}\n";
const VENDOR: &str = "def helper():\n    return 1\n";

/// `app.py` with a locked block on lines 2-4. The markers are built from
/// strings so that this file holds no marker line.
fn app_text(rate: &str, tail: &str) -> String {
    format!("import os\n# rizzcode:{}\nRATE = {rate}\n# rizzcode:{}\n{tail}\n", "lock", "unlock")
}

/// A connected session whose project has `vendor/` locked and a locked block in `app.py`.
async fn locked_session() -> Fixture {
    let mut f = connected().await;
    let root = f.dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("vendor")).unwrap();
    std::fs::create_dir_all(root.join(".rizzcode")).unwrap();
    std::fs::write(root.join("vendor/lib.py"), VENDOR).unwrap();
    std::fs::write(root.join("app.py"), app_text("3", "x = 1")).unwrap();
    std::fs::write(root.join("free.py"), "y = 1\n").unwrap();
    std::fs::write(root.join(".rizzcode/locks.json"), LOCKS_JSON).unwrap();
    f.gates.lock().await.locks = LockGuard::new(CodeLocks::load(&root).unwrap());
    session(&mut f).await;
    f
}

fn locked_refusal(path: &str, lines: Option<(usize, usize)>) -> RunEvent {
    RunEvent::GateRefused { call_id: None, refusal: Refusal::Locked { path: PathBuf::from(path), lines } }
}

#[tokio::test]
async fn test_r216_agent_writes_to_locked_paths_are_refused() {
    let mut f = locked_session().await;
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    let root = f.dir.path().to_path_buf();

    let r = f
        .peer
        .request(200, "fs/write_text_file", json!({"sessionId": "s-9", "path": abs(&root, "vendor/lib.py"), "content": "broken\n"}))
        .await;
    let message = r["error"]["message"].as_str().unwrap_or_else(|| panic!("expected an error: {r}"));
    assert!(message.contains("vendor/lib.py") && message.contains("locked"), "{message}");
    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR);

    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
    assert!(drain(&mut f.events).contains(&locked_refusal("vendor/lib.py", None)));
}

#[tokio::test]
async fn test_r216_locks_broken_behind_rizzds_back_are_restored() {
    let mut f = locked_session().await;
    let root = f.dir.path().to_path_buf();
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;

    // The agent edits with its own tools, not fs/, clearing read-only flags first.
    force_write(&root.join("vendor/lib.py"), "broken\n");
    force_write(&root.join("vendor/new.py"), "new\n");
    force_write(&root.join("app.py"), &app_text("0", "x = 9"));
    force_write(&root.join("free.py"), "y = 2\n");
    force_write(&root.join(".rizzcode/locks.json"), "{\"paths\": []}\n");
    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    let _ = handle.await.unwrap().unwrap();

    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR);
    assert!(!root.join("vendor/new.py").exists());
    assert_eq!(std::fs::read_to_string(root.join("app.py")).unwrap(), app_text("3", "x = 9"), "the block is back, the last-line edit kept");
    assert_eq!(std::fs::read_to_string(root.join(".rizzcode/locks.json")).unwrap(), LOCKS_JSON);
    assert_eq!(std::fs::read_to_string(root.join("free.py")).unwrap(), "y = 2\n");
    let events = drain(&mut f.events);
    for expected in [
        locked_refusal("vendor/lib.py", None),
        locked_refusal("vendor/new.py", None),
        locked_refusal(".rizzcode/locks.json", None),
        locked_refusal("app.py", Some((2, 4))),
    ] {
        assert!(events.contains(&expected), "missing {expected:?} in {events:?}");
    }

    // R-252: the app.py revert kept the agent's other edit; vendor/lib.py was put back whole.
    let reverted = |path: &str| {
        events
            .iter()
            .find_map(|e| match e {
                RunEvent::LockReverted { path: p, diff, agent_text } if p == &PathBuf::from(path) => {
                    Some((diff.clone(), agent_text.clone()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no LockReverted for {path} in {events:?}"))
    };
    let (diff, agent_text) = reverted("app.py");
    assert!(diff.contains("-RATE = 3") && diff.contains("+RATE = 0"), "{diff}");
    assert_eq!(agent_text, None);
    assert_eq!(reverted("vendor/lib.py").1.as_deref(), Some("broken\n"));

    // An edit outside the block is the agent's to keep.
    let handle = start_prompt(&f, "again");
    let prompt = f.peer.expect_method("session/prompt").await;
    std::fs::write(root.join("app.py"), app_text("3", "x = 2")).unwrap();
    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
    assert_eq!(std::fs::read_to_string(root.join("app.py")).unwrap(), app_text("3", "x = 2"));
    let events = drain(&mut f.events);
    assert!(!events.iter().any(|e| matches!(e, RunEvent::GateRefused { .. })), "{events:?}");
}

#[tokio::test]
async fn test_r242_ask_cards_answer_permission_requests() {
    let mut f = connected().await;
    session(&mut f).await;
    let broker = ScriptedBroker::new(&["Allow once", "Always allow", "Reject"]);
    f.agent.set_permissions(PermissionMode::Auto, broker.clone());
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    let root = f.dir.path().to_path_buf();
    let exec = |id: &str, cmd: &str| permission(json!({"toolCallId": id, "kind": "execute", "rawInput": {"command": cmd}}));

    assert_eq!(chosen(&f.peer.request(100, "session/request_permission", exec("a", "pytest")).await), "yes");
    let card = broker.asked()[0].clone();
    assert!(card.text.contains("hermes") && card.text.contains("pytest"), "{}", card.text);
    assert_eq!(card.options, vec!["Allow once", "Always allow", "Reject"]);
    assert_eq!(chosen(&f.peer.request(101, "session/request_permission", exec("b", "pytest")).await), "yes", "Always allow");
    assert_eq!(broker.asked().len(), 2, "allow once asks again");
    assert_eq!(chosen(&f.peer.request(102, "session/request_permission", exec("c", "pytest")).await), "yes");
    assert_eq!(broker.asked().len(), 2, "always allowed: no card");
    assert_eq!(chosen(&f.peer.request(103, "session/request_permission", exec("d", "make")).await), "no", "Reject");
    assert_eq!(broker.asked().len(), 3, "another command asks");

    let manual = ScriptedBroker::new(&["Allow once"]);
    f.agent.set_permissions(PermissionMode::Manual, manual.clone());
    let read = permission(json!({"toolCallId": "e", "kind": "read", "locations": [{"path": abs(&root, "wc.py")}]}));
    assert_eq!(chosen(&f.peer.request(104, "session/request_permission", read).await), "yes");
    assert_eq!(manual.asked().len(), 1, "manual asks for a read");

    let silent = ScriptedBroker::new(&[]);
    f.agent.set_permissions(PermissionMode::FullAccess, silent.clone());
    assert_eq!(chosen(&f.peer.request(105, "session/request_permission", exec("f", "pytest")).await), "yes");
    f.agent.set_permissions(PermissionMode::DangerouslyBypass, silent.clone());
    assert_eq!(chosen(&f.peer.request(106, "session/request_permission", exec("g", "pytest")).await), "always");
    assert!(silent.asked().is_empty());

    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
}

#[tokio::test]
async fn test_r251_locked_files_are_read_only_during_a_turn() {
    let mut f = locked_session().await;
    let root = f.dir.path().to_path_buf();
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    for rel in ["vendor/lib.py", TEST_FILE, ".rizzcode/locks.json"] {
        assert!(read_only(&root.join(rel)), "{rel} is read-only during the turn");
    }
    assert!(!read_only(&root.join("free.py")));
    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();
    for rel in ["vendor/lib.py", TEST_FILE, ".rizzcode/locks.json", "free.py"] {
        assert!(!read_only(&root.join(rel)), "{rel} is writable again after the turn");
    }
}

#[tokio::test]
async fn test_r251_a_lock_broken_mid_turn_is_reverted_and_the_turn_cancelled() {
    let mut f = locked_session().await;
    let root = f.dir.path().to_path_buf();
    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;

    force_write(&root.join("vendor/lib.py"), "broken\n");
    let cancel = tokio::time::timeout(std::time::Duration::from_secs(1), f.peer.expect_method("session/cancel"))
        .await
        .expect("session/cancel within one second");
    assert_eq!(cancel["params"]["sessionId"], "s-9");
    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR, "reverted before the turn ends");

    f.peer.respond(&prompt["id"], json!({"stopReason": "cancelled"})).await;
    assert_eq!(handle.await.unwrap().unwrap(), "cancelled");
    assert!(drain(&mut f.events).contains(&locked_refusal("vendor/lib.py", None)));
}

fn git(root: &Path, args: &[&str]) {
    let out = std::process::Command::new("git").args(args).current_dir(root).output().expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

#[tokio::test]
async fn test_r254_outside_agents_work_in_their_own_worktree() {
    let mut f = connected().await;
    let root = f.dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("vendor")).unwrap();
    std::fs::create_dir_all(root.join(".rizzcode")).unwrap();
    std::fs::write(root.join("vendor/lib.py"), VENDOR).unwrap();
    std::fs::write(root.join(".rizzcode/locks.json"), LOCKS_JSON).unwrap();
    f.gates.lock().await.locks = LockGuard::new(CodeLocks::load(&root).unwrap());
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["-c", "user.name=t", "-c", "user.email=t@rizzcode.invalid", "add", "-A"]);
    git(&root, &["-c", "user.name=t", "-c", "user.email=t@rizzcode.invalid", "commit", "-q", "-m", "project"]);
    f.agent.set_worktree(true);

    let req = session(&mut f).await;
    let cwd = PathBuf::from(req["params"]["cwd"].as_str().unwrap());
    assert!(!cwd.starts_with(&root), "the worktree is outside the project: {}", cwd.display());
    assert!(cwd.join("wc.py").exists() && cwd.join(TEST_FILE).exists());

    let handle = start_prompt(&f, "go");
    let prompt = f.peer.expect_method("session/prompt").await;
    force_write(&cwd.join("notes.md"), "# notes\n");
    force_write(&cwd.join(TEST_FILE), "def test_r001_counts_words():\n    assert True\n");
    force_write(&cwd.join("vendor/lib.py"), "broken\n");
    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();

    assert_eq!(std::fs::read_to_string(root.join("notes.md")).unwrap(), "# notes\n");
    assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);
    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR);
    let events = drain(&mut f.events);
    assert!(
        events.contains(&RunEvent::GateRefused { call_id: None, refusal: Refusal::TestProtected { path: PathBuf::from(TEST_FILE) } }),
        "{events:?}"
    );
    assert!(events.contains(&locked_refusal("vendor/lib.py", None)), "{events:?}");

    let handle = start_prompt(&f, "again");
    let prompt = f.peer.expect_method("session/prompt").await;
    assert_eq!(std::fs::read_to_string(cwd.join("vendor/lib.py")).unwrap(), VENDOR, "each turn starts from the project's files");
    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
    handle.await.unwrap().unwrap();

    drop(f.agent);
    let gone = async {
        while cwd.exists() {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), gone).await.expect("the worktree is removed when the client is dropped");
}
