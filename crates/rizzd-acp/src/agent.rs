//! rizzd as an ACP agent.
//!
//! | ACP | rizzd |
//! | --- | --- |
//! | `initialize` | `protocolVersion: 1`, `agentInfo.name: "rizzd"`, `loadSession: false` |
//! | `session/new` | `SessionHost::new_session`; modes plan/code/review, current `plan` |
//! | `session/set_mode` | switch the session's mode |
//! | `session/prompt` | `SessionHost::prompt` with the session's mode; events streamed |
//! | `session/cancel` | `SessionHost::cancel`; the prompt ends `cancelled` |
//!
//! Event mapping for `session/update`:
//!
//! | RunEvent | sessionUpdate |
//! | --- | --- |
//! | `Reasoning` | `agent_thought_chunk` |
//! | `Message` | `agent_message_chunk` |
//! | `ToolCall` | `tool_call` (status `in_progress`, `rawInput` = args) |
//! | `ToolResult` | `tool_call_update` (status `completed` or `failed`) |
//! | `GateRefused` | `agent_message_chunk` with the refusal text |
//! | `Question` | `agent_message_chunk` with the question card text |
//!
//! Turn ends map to stop reasons: `Completed` and `NeedsUser` -> `end_turn`,
//! `Cancelled` -> `cancelled`, `Refused` -> `refusal`.

use crate::AcpError;
use agent_client_protocol::v1::schema::{
    CancelNotification, InitializeRequest, InitializeResponse, NewSessionRequest, NewSessionResponse, PromptRequest, PromptResponse,
    SessionNotification, SetSessionModeRequest, SetSessionModeResponse,
};
use agent_client_protocol::{Agent, ByteStreams, Error as RpcError};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::host::{HostError, SessionHost, TurnEnd};
use rizzd_core::ids::SessionKey;
use rizzd_core::mode::Mode;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

const MODES: [(Mode, &str, &str); 3] = [
    (Mode::Plan, "Plan", "Write and change the spec and tests. No source edits."),
    (Mode::Code, "Code", "Build the next task, test first, through the gates."),
    (Mode::Review, "Review", "Read and annotate. No edits."),
];

struct State {
    host: Arc<dyn SessionHost>,
    /// Each open session's current mode.
    sessions: Mutex<HashMap<String, Mode>>,
}

impl State {
    fn mode_of(&self, session: &str) -> Option<Mode> {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(session).copied()
    }
}

/// Serve one ACP connection until the reader closes.
pub async fn serve<R, W>(host: Arc<dyn SessionHost>, reader: R, writer: W) -> Result<(), AcpError>
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let state = Arc::new(State { host, sessions: Mutex::new(HashMap::new()) });
    let (s_new, s_mode, s_prompt, s_cancel) = (state.clone(), state.clone(), state.clone(), state);
    let transport = ByteStreams::new(writer.compat_write(), reader.compat());

    Agent
        .v1()
        .name("rizzd")
        .on_receive_request(
            async move |_req: InitializeRequest, responder, _cx| {
                responder.respond(typed::<InitializeResponse>(json!({
                    "protocolVersion": crate::PROTOCOL_VERSION,
                    "agentCapabilities": {"loadSession": false},
                    "agentInfo": {"name": "rizzd", "version": env!("CARGO_PKG_VERSION")},
                    "authMethods": []
                }))?)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |req: NewSessionRequest, responder, _cx| {
                let key = match s_new.host.new_session(req.cwd.clone()).await {
                    Ok(key) => key,
                    Err(e) => return responder.respond_with_error(host_error(e)),
                };
                s_new.sessions.lock().unwrap_or_else(|e| e.into_inner()).insert(key.as_str().to_owned(), Mode::Plan);
                let modes: Vec<Value> =
                    MODES.iter().map(|(m, name, description)| json!({"id": m.id(), "name": name, "description": description})).collect();
                let response: NewSessionResponse = typed(json!({
                    "sessionId": key.as_str(),
                    "modes": {"currentModeId": Mode::Plan.id(), "availableModes": modes}
                }))?;
                responder.respond(response)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |req: SetSessionModeRequest, responder, _cx| {
                let session = req.session_id.to_string();
                let Ok(mode) = req.mode_id.to_string().parse::<Mode>() else {
                    return responder.respond_with_error(
                        RpcError::invalid_params().data(json!({"modeId": req.mode_id.to_string(), "expected": ["plan", "code", "review"]})),
                    );
                };
                let mut sessions = s_mode.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let Some(current) = sessions.get_mut(&session) else {
                    drop(sessions);
                    return responder.respond_with_error(no_session(&session));
                };
                *current = mode;
                drop(sessions);
                let response: SetSessionModeResponse = typed(json!({}))?;
                responder.respond(response)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |req: PromptRequest, responder, cx| {
                let session = req.session_id.to_string();
                let Some(mode) = s_prompt.mode_of(&session) else {
                    return responder.respond_with_error(no_session(&session));
                };
                let text = prompt_text(&req);
                let state = s_prompt.clone();
                let conn = cx.clone();
                // Run the turn outside the dispatch loop so `session/cancel` can arrive meanwhile.
                cx.spawn(async move {
                    let key = SessionKey::new(session.clone());
                    let (sink, mut rx) = EventSink::channel();
                    let forward = |event: RunEvent| {
                        if let Some(update) = update_for(&event)
                            && let Ok(n) = typed::<SessionNotification>(json!({"sessionId": session, "update": update}))
                        {
                            let _ = conn.send_notification(n);
                        }
                    };
                    let turn = state.host.prompt(&key, mode, text, sink);
                    tokio::pin!(turn);
                    let result = loop {
                        tokio::select! {
                            biased;
                            Some(event) = rx.recv() => forward(event),
                            result = &mut turn => break result,
                        }
                    };
                    // Updates go out before the response that ends the turn.
                    while let Ok(event) = rx.try_recv() {
                        forward(event);
                    }
                    let _ = match result {
                        Ok(end) => match typed::<PromptResponse>(json!({"stopReason": stop_reason(&end)})) {
                            Ok(r) => responder.respond(r),
                            Err(e) => responder.respond_with_error(e),
                        },
                        Err(e) => responder.respond_with_error(host_error(e)),
                    };
                    Ok(())
                })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |n: CancelNotification, _cx| {
                s_cancel.host.cancel(&SessionKey::new(n.session_id.to_string())).await;
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .connect_to(transport)
        .await
        .map_err(|e| AcpError::Protocol(e.to_string()))
}

/// Build a schema type from its JSON wire form.
pub(crate) fn typed<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, RpcError> {
    serde_json::from_value(v).map_err(RpcError::into_internal_error)
}

fn no_session(session: &str) -> RpcError {
    agent_client_protocol::v1::schema::Error::session_not_found(session.to_owned()).into()
}

fn host_error(e: HostError) -> RpcError {
    match e {
        HostError::UnknownSession(key) => no_session(key.as_str()),
        HostError::Failed(message) => RpcError::internal_error().data(json!({"message": message})),
    }
}

/// The prompt's text blocks, joined by blank lines.
fn prompt_text(req: &PromptRequest) -> String {
    let blocks = serde_json::to_value(&req.prompt).unwrap_or(Value::Null);
    blocks
        .as_array()
        .map(|a| a.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n\n"))
        .unwrap_or_default()
}

fn stop_reason(end: &TurnEnd) -> &'static str {
    match end {
        TurnEnd::Completed | TurnEnd::NeedsUser { .. } => "end_turn",
        TurnEnd::Cancelled => "cancelled",
        TurnEnd::Refused { .. } => "refusal",
    }
}

fn text_chunk(kind: &str, text: &str) -> Value {
    json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}})
}

/// The tool call kind ACP clients use to pick an icon.
fn tool_kind(tool: &str) -> &'static str {
    match tool {
        "read_file" | "list_dir" => "read",
        "write_file" => "edit",
        "run_tests" => "execute",
        _ => "other",
    }
}

/// The `session/update` payload for a run event, if it has one.
fn update_for(event: &RunEvent) -> Option<Value> {
    Some(match event {
        RunEvent::Reasoning { text } => text_chunk("agent_thought_chunk", text),
        RunEvent::Message { text } => text_chunk("agent_message_chunk", text),
        RunEvent::GateRefused { refusal, .. } => text_chunk("agent_message_chunk", &refusal.to_string()),
        RunEvent::Question { text, .. } => text_chunk("agent_message_chunk", text),
        RunEvent::ToolCall { call_id, tool, args } => {
            let title = match args.get("path").and_then(Value::as_str) {
                Some(path) => format!("{tool} {path}"),
                None => tool.clone(),
            };
            json!({
                "sessionUpdate": "tool_call",
                "toolCallId": call_id,
                "title": title,
                "kind": tool_kind(tool),
                "status": "in_progress",
                "rawInput": args
            })
        }
        RunEvent::ToolResult { call_id, ok, output, .. } => json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": call_id,
            "status": if *ok { "completed" } else { "failed" },
            "content": [{"type": "content", "content": {"type": "text", "text": output}}]
        }),
        _ => return None,
    })
}
