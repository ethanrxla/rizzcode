//! rizzd as an ACP agent: R-160..R-167.

mod support;

use async_trait::async_trait;
use rizzd_acp::agent::serve;
use rizzd_core::comments::{AnchoredComment, CommentAction};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::gates::Refusal;
use rizzd_core::host::{HostError, SessionHost, TurnEnd};
use rizzd_core::ids::SessionKey;
use rizzd_core::mode::Mode;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use support::{Peer, pipe};
use tokio::sync::Notify;

#[derive(Default)]
struct FakeHost {
    cwds: Mutex<Vec<PathBuf>>,
    prompts: Mutex<Vec<(SessionKey, Mode, String)>>,
    events: Mutex<Vec<RunEvent>>,
    end: Mutex<Option<TurnEnd>>,
    cancelled: Mutex<Vec<SessionKey>>,
    cancel_signal: Notify,
    commented: Mutex<Vec<(String, Vec<AnchoredComment>)>>,
}

#[async_trait]
impl SessionHost for FakeHost {
    async fn new_session(&self, cwd: PathBuf) -> Result<SessionKey, HostError> {
        self.cwds.lock().unwrap().push(cwd);
        Ok(SessionKey::new("s-1"))
    }

    async fn prompt(&self, session: &SessionKey, mode: Mode, text: String, events: EventSink) -> Result<TurnEnd, HostError> {
        if session.as_str() != "s-1" {
            return Err(HostError::UnknownSession(session.clone()));
        }
        self.prompts.lock().unwrap().push((session.clone(), mode, text.clone()));
        for e in self.events.lock().unwrap().clone() {
            events.emit(e);
        }
        if text == "wait" {
            self.cancel_signal.notified().await;
            return Ok(TurnEnd::Cancelled);
        }
        Ok(self.end.lock().unwrap().clone().unwrap_or(TurnEnd::Completed))
    }

    async fn cancel(&self, session: &SessionKey) {
        self.cancelled.lock().unwrap().push(session.clone());
        self.cancel_signal.notify_one();
    }

    async fn prompt_with_comments(
        &self,
        session: &SessionKey,
        mode: Mode,
        text: String,
        comments: Vec<AnchoredComment>,
        events: EventSink,
    ) -> Result<TurnEnd, HostError> {
        if !comments.is_empty() {
            self.commented.lock().unwrap().push((text.clone(), comments));
        }
        self.prompt(session, mode, text, events).await
    }
}

async fn start() -> (Peer, Arc<FakeHost>) {
    let host = Arc::new(FakeHost::default());
    let (peer, r, w) = pipe();
    let h: Arc<dyn SessionHost> = host.clone();
    tokio::spawn(async move {
        let _ = serve(h, r, w).await;
    });
    (peer, host)
}

async fn initialized() -> (Peer, Arc<FakeHost>) {
    let (mut peer, host) = start().await;
    let r = peer.request(0, "initialize", json!({"protocolVersion": 1, "clientCapabilities": {}})).await;
    assert!(r.get("result").is_some(), "{r}");
    (peer, host)
}

async fn with_session() -> (Peer, Arc<FakeHost>) {
    let (mut peer, host) = initialized().await;
    let r = peer.request(1, "session/new", json!({"cwd": "/work/wc", "mcpServers": []})).await;
    assert_eq!(r["result"]["sessionId"], "s-1", "{r}");
    (peer, host)
}

fn prompt(text: &str) -> Value {
    json!({"sessionId": "s-1", "prompt": [{"type": "text", "text": text}]})
}

#[tokio::test]
async fn test_r160_answers_initialize() {
    let (mut peer, _host) = start().await;
    let r = peer.request(0, "initialize", json!({"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": true}}})).await;
    let result = &r["result"];
    assert_eq!(result["protocolVersion"], 1);
    assert_eq!(result["agentInfo"]["name"], "rizzd");
    assert!(result["agentCapabilities"].is_object());
    assert_ne!(result["agentCapabilities"]["loadSession"], json!(true));
}

#[tokio::test]
async fn test_r161_new_session_starts_in_plan_mode() {
    let (mut peer, host) = initialized().await;
    let r = peer.request(1, "session/new", json!({"cwd": "/work/wc", "mcpServers": []})).await;
    let result = &r["result"];
    assert_eq!(result["sessionId"], "s-1");
    assert_eq!(result["modes"]["currentModeId"], "plan");
    let ids: Vec<&str> = result["modes"]["availableModes"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["plan", "code", "review"]);
    assert_eq!(host.cwds.lock().unwrap().clone(), vec![PathBuf::from("/work/wc")]);
}

#[tokio::test]
async fn test_r162_set_mode_changes_the_mode_prompts_run_in() {
    let (mut peer, host) = with_session().await;
    peer.request(2, "session/prompt", prompt("first")).await;
    let r = peer.request(3, "session/set_mode", json!({"sessionId": "s-1", "modeId": "code"})).await;
    assert!(r.get("error").is_none(), "{r}");
    peer.request(4, "session/prompt", prompt("second")).await;
    let modes: Vec<Mode> = host.prompts.lock().unwrap().iter().map(|p| p.1).collect();
    assert_eq!(modes, vec![Mode::Plan, Mode::Code]);
    let bad = peer.request(5, "session/set_mode", json!({"sessionId": "s-1", "modeId": "yolo"})).await;
    assert_eq!(bad["error"]["code"], -32602, "{bad}");
}

#[tokio::test]
async fn test_r163_streams_the_run_as_session_updates() {
    let (mut peer, host) = with_session().await;
    *host.events.lock().unwrap() = vec![
        RunEvent::Reasoning { text: "need a failing test first".into() },
        RunEvent::ToolCall { call_id: "c1".into(), tool: "run_tests".into(), args: json!({}) },
        RunEvent::ToolResult { call_id: "c1".into(), ok: true, output: "1 failed".into(), files_touched: vec![] },
        RunEvent::ToolCall { call_id: "c2".into(), tool: "write_file".into(), args: json!({"path": "wc.py"}) },
        RunEvent::ToolResult { call_id: "c2".into(), ok: false, output: "disk full".into(), files_touched: vec![] },
        RunEvent::GateRefused { call_id: None, refusal: Refusal::NoRedTest },
        RunEvent::Message { text: "Red, then green.".into() },
    ];
    let r = peer.request(2, "session/prompt", prompt("count words")).await;
    assert_eq!(r["result"]["stopReason"], "end_turn");

    let updates: Vec<Value> = peer
        .take_notifications("session/update")
        .into_iter()
        .map(|n| {
            assert_eq!(n["params"]["sessionId"], "s-1");
            n["params"]["update"].clone()
        })
        .collect();
    let kinds: Vec<&str> = updates.iter().map(|u| u["sessionUpdate"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        vec![
            "agent_thought_chunk",
            "tool_call",
            "tool_call_update",
            "tool_call",
            "tool_call_update",
            "agent_message_chunk",
            "agent_message_chunk"
        ]
    );
    assert_eq!(updates[0]["content"], json!({"type": "text", "text": "need a failing test first"}));
    assert_eq!(updates[1]["toolCallId"], "c1");
    assert!(updates[1]["title"].as_str().unwrap().contains("run_tests"));
    assert_eq!(updates[1]["status"], "in_progress");
    assert_eq!(updates[3]["rawInput"], json!({"path": "wc.py"}));
    assert_eq!(updates[2]["status"], "completed");
    assert_eq!(updates[4]["status"], "failed");
    assert_eq!(updates[5]["content"]["text"], Refusal::NoRedTest.to_string());
    assert_eq!(updates[6]["content"]["text"], "Red, then green.");
    assert_eq!(host.prompts.lock().unwrap()[0].2, "count words");
}

#[tokio::test]
async fn test_r164_turn_ends_map_to_stop_reasons() {
    let (mut peer, host) = with_session().await;
    *host.end.lock().unwrap() = Some(TurnEnd::Refused { refusal: Refusal::NoRequirement });
    assert_eq!(peer.request(2, "session/prompt", prompt("go")).await["result"]["stopReason"], "refusal");
    *host.end.lock().unwrap() = Some(TurnEnd::NeedsUser { question: "Which database?".into() });
    assert_eq!(peer.request(3, "session/prompt", prompt("go")).await["result"]["stopReason"], "end_turn");
    *host.end.lock().unwrap() = Some(TurnEnd::Completed);
    assert_eq!(peer.request(4, "session/prompt", prompt("go")).await["result"]["stopReason"], "end_turn");
}

#[tokio::test]
async fn test_r165_cancel_ends_the_prompt_as_cancelled() {
    let (mut peer, host) = with_session().await;
    peer.send(json!({"jsonrpc": "2.0", "id": 2, "method": "session/prompt", "params": prompt("wait")})).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    peer.notify("session/cancel", json!({"sessionId": "s-1"})).await;
    let r = peer.response_to(2).await;
    assert_eq!(r["result"]["stopReason"], "cancelled");
    assert_eq!(host.cancelled.lock().unwrap().clone(), vec![SessionKey::new("s-1")]);
}

#[tokio::test]
async fn test_r166_unknown_sessions_are_errors() {
    let (mut peer, _host) = with_session().await;
    let r = peer.request(2, "session/prompt", json!({"sessionId": "nope", "prompt": [{"type": "text", "text": "hi"}]})).await;
    assert!(r.get("error").is_some(), "{r}");
    let r = peer.request(3, "session/set_mode", json!({"sessionId": "nope", "modeId": "code"})).await;
    assert!(r.get("error").is_some(), "{r}");
}

#[tokio::test]
async fn test_r167_unknown_methods_are_method_not_found() {
    let (mut peer, _host) = initialized().await;
    let r = peer.request(9, "session/teleport", json!({})).await;
    assert_eq!(r["error"]["code"], -32601, "{r}");
}

fn with_comments(text: &str, comments: Value) -> Value {
    json!({"sessionId": "s-1", "prompt": [{"type": "text", "text": text}], "_meta": {"rizzcode": {"comments": comments}}})
}

#[tokio::test]
async fn test_r259_comments_ride_along_with_a_prompt() {
    let (mut peer, host) = with_session().await;
    let comments = json!([
        {"path": "/work/wc/wc.py", "lines": [1, 2], "text": "use split()"},
        {"path": "app.py", "lines": [3, 5], "text": "round to cents", "action": "edit"}
    ]);
    let r = peer.request(2, "session/prompt", with_comments("count words", comments)).await;
    assert_eq!(r["result"]["stopReason"], "end_turn", "{r}");
    let commented = host.commented.lock().unwrap().clone();
    assert_eq!(
        commented,
        vec![(
            "count words".to_owned(),
            vec![
                AnchoredComment {
                    path: PathBuf::from("wc.py"),
                    first: 1,
                    last: 2,
                    text: "use split()".into(),
                    action: CommentAction::Queue
                },
                AnchoredComment {
                    path: PathBuf::from("app.py"),
                    first: 3,
                    last: 5,
                    text: "round to cents".into(),
                    action: CommentAction::Edit
                },
            ]
        )]
    );

    // Without comments the prompt reaches the host as before.
    peer.request(3, "session/prompt", prompt("plain")).await;
    assert_eq!(host.prompts.lock().unwrap().last().unwrap().2, "plain");
    assert_eq!(host.commented.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn test_r259_bad_comments_are_invalid_params() {
    let (mut peer, host) = with_session().await;
    let bad = [
        json!([{"path": "/etc/passwd", "lines": [1, 1], "text": "x"}]),
        json!([{"path": "wc.py", "lines": [0, 1], "text": "x"}]),
        json!([{"path": "wc.py", "lines": [5, 2], "text": "x"}]),
        json!([{"path": "wc.py", "lines": [1, 2], "text": "x", "action": "delete"}]),
        json!([
            {"path": "wc.py", "lines": [1, 2], "text": "x", "action": "edit"},
            {"path": "app.py", "lines": [1, 2], "text": "y", "action": "edit"}
        ]),
    ];
    for (i, comments) in bad.into_iter().enumerate() {
        let r = peer.request(10 + i as u64, "session/prompt", with_comments("go", comments.clone())).await;
        assert_eq!(r["error"]["code"], -32602, "{comments}: {r}");
    }
    assert!(host.prompts.lock().unwrap().is_empty(), "nothing ran");
}
