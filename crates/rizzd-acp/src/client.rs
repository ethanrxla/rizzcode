//! rizzd as an ACP client driving an outside agent.

use crate::AcpError;
use crate::agent::typed;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    CancelNotification, NewSessionRequest, PromptRequest, ReadTextFileRequest, ReadTextFileResponse, RequestPermissionRequest,
    RequestPermissionResponse, SessionNotification, WriteTextFileRequest, WriteTextFileResponse,
};
use agent_client_protocol::{Agent, ByteStreams, Client, Error as RpcError, UntypedMessage};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::gates::{GateDecision, GateStack, Refusal};
use rizzd_core::guard::EditKind;
use rizzd_core::locks::{LockGuard, locked_blocks, project_files};
use rizzd_core::mode::Action;
use rizzd_core::permissions::PermissionMode;
use rizzd_core::questions::QuestionBroker;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{Mutex, oneshot};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

/// JSON-RPC error code for a request rizzd refuses on policy grounds.
const REFUSED: i32 = -32000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    /// Absolute project root: the session's `cwd`.
    pub project_root: PathBuf,
    /// The rizzd executable, offered to the agent as the `rizzcode` MCP
    /// server (`<rizzd_exe> mcp --project <project_root>`).
    pub rizzd_exe: PathBuf,
}

/// A connected outside agent (Hermes, Claude Code, Codex).
///
/// On connect rizzd sends `initialize` with `protocolVersion: 1`,
/// `clientInfo.name: "rizzd"`, and `clientCapabilities` with
/// `fs.readTextFile` and `fs.writeTextFile` true and `terminal` false.
/// While connected it answers the agent's requests:
///
/// - `fs/read_text_file`: paths outside the project root are refused.
/// - `fs/write_text_file`: the write passes through the gate stack as
///   `Action::Write`; refused writes get a JSON-RPC error and leave the file
///   untouched.
/// - `session/request_permission`: the tool call's `kind` and `locations` map
///   to actions (`edit`/`move` -> Write, `delete` -> Delete, `execute` ->
///   Exec, `read`/`search`/`fetch`/`think` -> Read). rizzd picks an
///   `allow_once` option only if every action is allowed, else a
///   `reject_once` option; a request with no locations for an edit, or an
///   unknown kind, is rejected.
///
/// Agent `session/update` notifications become `RunEvent`s on `events`:
/// `agent_thought_chunk` -> `Reasoning`, `agent_message_chunk` -> `Message`,
/// `tool_call` -> `ToolCall { call_id: toolCallId, tool: title, args: rawInput
/// or {} }`, and a `tool_call_update` whose status is `completed` or `failed`
/// -> `ToolResult { ok: status == completed, output: its text content joined,
/// files_touched: [] }`. Other updates are dropped.
pub struct ExternalAgent {
    config: ClientConfig,
    gates: Arc<Mutex<GateStack>>,
    events: EventSink,
    conn: ConnectionTo<Agent>,
    agent_name: Option<String>,
    /// Locked test files' contents when the session started.
    snapshot: std::sync::Mutex<BTreeMap<String, Vec<u8>>>,
    /// Contents of the files the user locked, or that held locked blocks,
    /// when the session started (R-216).
    lock_snapshot: std::sync::Mutex<BTreeMap<String, Vec<u8>>>,
    /// The permission mode and the broker for permission cards (R-176, R-242).
    permissions: std::sync::Mutex<(PermissionMode, Option<Arc<dyn QuestionBroker>>)>,
    /// Whether sessions work in their own git worktree (R-254).
    worktree: std::sync::atomic::AtomicBool,
    /// Dropping this ends the connection.
    _stop: oneshot::Sender<()>,
    /// The agent process, when rizzd started it; killed on drop.
    child: Option<tokio::process::Child>,
}

/// What the request handlers share.
#[derive(Clone)]
struct Ctx {
    root: PathBuf,
    gates: Arc<Mutex<GateStack>>,
    events: EventSink,
}

impl ExternalAgent {
    pub async fn connect<R, W>(
        reader: R,
        writer: W,
        config: ClientConfig,
        gates: Arc<Mutex<GateStack>>,
        events: EventSink,
    ) -> Result<Self, AcpError>
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let ctx = Ctx { root: config.project_root.clone(), gates: gates.clone(), events: events.clone() };
        let (conn_tx, conn_rx) = oneshot::channel();
        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        let transport = ByteStreams::new(writer.compat_write(), reader.compat());
        let (c_update, c_read, c_write, c_perm) = (ctx.clone(), ctx.clone(), ctx.clone(), ctx);

        tokio::spawn(async move {
            let _ = Client
                .v1()
                .name("rizzd")
                .on_receive_notification(
                    async move |n: SessionNotification, _cx| {
                        if let Some(event) = event_for(&n) {
                            c_update.events.emit(event);
                        }
                        Ok(())
                    },
                    agent_client_protocol::on_receive_notification!(),
                )
                .on_receive_request(
                    async move |req: ReadTextFileRequest, responder, _cx| match c_read.read(&req).await {
                        Ok(content) => match typed::<ReadTextFileResponse>(json!({"content": content})) {
                            Ok(r) => responder.respond(r),
                            Err(e) => responder.respond_with_error(e),
                        },
                        Err(e) => responder.respond_with_error(e),
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .on_receive_request(
                    async move |req: WriteTextFileRequest, responder, _cx| match c_write.write(&req).await {
                        Ok(()) => match typed::<WriteTextFileResponse>(json!({})) {
                            Ok(r) => responder.respond(r),
                            Err(e) => responder.respond_with_error(e),
                        },
                        Err(e) => responder.respond_with_error(e),
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .on_receive_request(
                    async move |req: RequestPermissionRequest, responder, _cx| {
                        let outcome = c_perm.permission(&req).await;
                        match typed::<RequestPermissionResponse>(json!({"outcome": outcome})) {
                            Ok(r) => responder.respond(r),
                            Err(e) => responder.respond_with_error(e),
                        }
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .connect_with(transport, async move |cx: ConnectionTo<Agent>| {
                    let _ = conn_tx.send(cx.clone());
                    tokio::select! {
                        _ = stop_rx => {}
                        _ = cx.incoming_closed() => {}
                    }
                    Ok(())
                })
                .await;
        });

        let conn = conn_rx.await.map_err(|_| AcpError::Closed)?;
        let init = json!({
            "protocolVersion": crate::PROTOCOL_VERSION,
            "clientCapabilities": {"fs": {"readTextFile": true, "writeTextFile": true}, "terminal": false},
            "clientInfo": {"name": "rizzd", "version": env!("CARGO_PKG_VERSION")}
        });
        // Untyped, so an agent on another protocol version gets a clear
        // refusal rather than a schema error.
        let init = UntypedMessage::new("initialize", init).map_err(rpc_error)?;
        let response = conn.send_request(init).block_task().await.map_err(|e| match refused_version(&e) {
            Some(version) => AcpError::UnsupportedProtocol(version),
            None => rpc_error(e),
        })?;
        let version = response["protocolVersion"].as_u64().ok_or_else(|| AcpError::Protocol("no protocolVersion".into()))?;
        if version != crate::PROTOCOL_VERSION {
            return Err(AcpError::UnsupportedProtocol(version));
        }
        let agent_name = response.pointer("/agentInfo/name").and_then(Value::as_str).map(str::to_owned);
        Ok(Self {
            config,
            gates,
            events,
            conn,
            agent_name,
            snapshot: std::sync::Mutex::new(BTreeMap::new()),
            lock_snapshot: std::sync::Mutex::new(BTreeMap::new()),
            permissions: std::sync::Mutex::new((PermissionMode::Auto, None)),
            worktree: std::sync::atomic::AtomicBool::new(false),
            _stop: stop_tx,
            child: None,
        })
    }

    /// Start `command[0]` with the remaining args, talking ACP over its stdio.
    pub async fn spawn(
        command: &[String],
        config: ClientConfig,
        gates: Arc<Mutex<GateStack>>,
        events: EventSink,
    ) -> Result<Self, AcpError> {
        let (program, args) = command.split_first().ok_or_else(|| AcpError::Io("no agent command given".into()))?;
        let mut child = tokio::process::Command::new(program)
            .args(args)
            .current_dir(&config.project_root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| AcpError::Io(format!("{program}: {e}")))?;
        let stdin = child.stdin.take().ok_or_else(|| AcpError::Io("the agent's stdin is not piped".into()))?;
        let stdout = child.stdout.take().ok_or_else(|| AcpError::Io("the agent's stdout is not piped".into()))?;
        let mut agent = Self::connect(stdout, stdin, config, gates, events).await?;
        agent.child = Some(child);
        Ok(agent)
    }

    /// `agentInfo.name` from the agent's `initialize` response.
    pub fn agent_name(&self) -> Option<String> {
        self.agent_name.clone()
    }

    /// Answer permission requests for `mode`, asking through `broker` when the
    /// policy says Ask (R-176, R-242). Scaffold: stored only until the r4 lock.
    pub fn set_permissions(&self, mode: PermissionMode, broker: Arc<dyn QuestionBroker>) {
        *self.permissions.lock().unwrap_or_else(|e| e.into_inner()) = (mode, Some(broker));
    }

    /// Give each new session its own git worktree (R-254). Scaffold: stored
    /// only until the r4 lock.
    pub fn set_worktree(&self, on: bool) {
        self.worktree.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// `session/new` with `cwd` = project root and one MCP server named
    /// `rizzcode`. Also snapshots the locked test files' contents so the
    /// after-turn check can restore them.
    pub async fn new_session(&self) -> Result<String, AcpError> {
        let root = &self.config.project_root;
        let request: NewSessionRequest = typed(json!({
            "cwd": root,
            "mcpServers": [{
                "name": "rizzcode",
                "command": self.config.rizzd_exe,
                "args": ["mcp", "--project", root],
                "env": []
            }]
        }))
        .map_err(rpc_error)?;
        let response = self.conn.send_request(request).block_task().await.map_err(rpc_error)?;
        let locked: Vec<String> = self.gates.lock().await.guard.lock().files.keys().cloned().collect();
        let snapshot = locked.into_iter().filter_map(|rel| std::fs::read(root.join(&rel)).ok().map(|bytes| (rel, bytes))).collect();
        *self.snapshot.lock().unwrap_or_else(|e| e.into_inner()) = snapshot;
        let guard = self.gates.lock().await.locks.clone();
        *self.lock_snapshot.lock().unwrap_or_else(|e| e.into_inner()) = lock_snapshot(root, &guard);
        Ok(response.session_id.to_string())
    }

    /// Send one prompt and wait for the turn to end. Returns the agent's
    /// stop reason as sent (`end_turn`, `cancelled`, ...). When the turn ends,
    /// any locked test file whose content changed is restored and reported as
    /// a `GateRefused` event with `TestProtected`.
    pub async fn prompt(&self, session_id: &str, text: &str) -> Result<String, AcpError> {
        let request: PromptRequest =
            typed(json!({"sessionId": session_id, "prompt": [{"type": "text", "text": text}]})).map_err(rpc_error)?;
        let result = self.conn.send_request(request).block_task().await;
        // Whatever the agent did with its own tools, locked tests and the
        // user's locked files and blocks come back.
        self.restore_locked_tests();
        let guard = self.gates.lock().await.locks.clone();
        self.restore_locks(&guard);
        let response = result.map_err(rpc_error)?;
        let reason = serde_json::to_value(response.stop_reason).map_err(|e| AcpError::Protocol(e.to_string()))?;
        reason.as_str().map(str::to_owned).ok_or_else(|| AcpError::Protocol(format!("stop reason {reason} is not a string")))
    }

    pub async fn cancel(&self, session_id: &str) -> Result<(), AcpError> {
        let n: CancelNotification = typed(json!({"sessionId": session_id})).map_err(rpc_error)?;
        self.conn.send_notification(n).map_err(rpc_error)
    }

    /// Whether rizzd started the agent process itself.
    pub fn owns_process(&self) -> bool {
        self.child.is_some()
    }

    /// R-216: remove files created under locked paths, and put back every
    /// snapshotted file that changed in a way the lock guard refuses.
    fn restore_locks(&self, guard: &LockGuard) {
        let root = &self.config.project_root;
        let snapshot = self.lock_snapshot.lock().unwrap_or_else(|e| e.into_inner());
        let emit = |refusal: Refusal| self.events.emit(RunEvent::GateRefused { call_id: None, refusal });
        for rel in project_files(root).unwrap_or_default() {
            if guard.locks().is_locked(Path::new(&rel)) && !snapshot.contains_key(&rel) && std::fs::remove_file(root.join(&rel)).is_ok() {
                emit(Refusal::Locked { path: PathBuf::from(rel), lines: None });
            }
        }
        for (rel, bytes) in snapshot.iter() {
            let path = root.join(rel);
            let now = std::fs::read(&path).ok();
            if now.as_deref() == Some(bytes.as_slice()) {
                continue;
            }
            let old = String::from_utf8_lossy(bytes);
            let new = now.as_ref().map(|b| String::from_utf8_lossy(b).into_owned());
            let kind = if now.is_some() { EditKind::Modify } else { EditKind::Delete };
            if let GateDecision::Refuse { refusal } = guard.check_edit(Path::new(rel), kind, Some(&old), new.as_deref()) {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::write(&path, bytes).is_ok() {
                    emit(refusal);
                }
            }
        }
    }

    /// Put back every snapshotted locked test whose content changed or that
    /// was deleted.
    fn restore_locked_tests(&self) {
        let snapshot = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
        for (rel, bytes) in snapshot.iter() {
            let path = self.config.project_root.join(rel);
            if std::fs::read(&path).ok().as_deref() == Some(bytes.as_slice()) {
                continue;
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(&path, bytes).is_ok() {
                self.events.emit(RunEvent::GateRefused { call_id: None, refusal: Refusal::TestProtected { path: PathBuf::from(rel) } });
            }
        }
    }
}

/// The contents of every project file that the lock file locks or that holds
/// locked blocks.
fn lock_snapshot(root: &Path, guard: &LockGuard) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for rel in project_files(root).unwrap_or_default() {
        let Ok(bytes) = std::fs::read(root.join(&rel)) else { continue };
        let keep = guard.locks().is_locked(Path::new(&rel))
            || std::str::from_utf8(&bytes).is_ok_and(|text| text.contains("rizzcode:") && !locked_blocks(text).is_empty());
        if keep {
            out.insert(rel, bytes);
        }
    }
    out
}

impl Ctx {
    /// The root-relative path for an absolute path the agent sent, or `None`
    /// when it lies outside the project (lexically or through a link).
    fn relative(&self, path: &Path) -> Option<PathBuf> {
        if !path.is_absolute() {
            return None;
        }
        let root = lexical(&self.root);
        let rel = lexical(path).strip_prefix(&root).ok()?.to_path_buf();
        if rel.as_os_str().is_empty() {
            return None;
        }
        // A link inside the project must not lead outside it.
        let real_root = std::fs::canonicalize(&root).ok()?;
        let mut existing = root.join(&rel);
        while !existing.exists() {
            existing = existing.parent()?.to_path_buf();
        }
        std::fs::canonicalize(&existing).ok()?.starts_with(&real_root).then_some(rel)
    }

    async fn read(&self, req: &ReadTextFileRequest) -> Result<String, RpcError> {
        let rel = self.relative(&req.path).ok_or_else(|| outside(&req.path))?;
        self.decide(&Action::Read { path: rel.clone() }, None).await?;
        let text = std::fs::read_to_string(self.root.join(&rel))
            .map_err(|e| RpcError::new(REFUSED, format!("cannot read {}: {e}", rel.display())))?;
        if req.line.is_none() && req.limit.is_none() {
            return Ok(text);
        }
        // `line` is 1-based.
        let start = req.line.map_or(0, |l| (l as usize).saturating_sub(1));
        let lines = text.split_inclusive('\n').skip(start);
        Ok(match req.limit {
            Some(n) => lines.take(n as usize).collect(),
            None => lines.collect(),
        })
    }

    async fn write(&self, req: &WriteTextFileRequest) -> Result<(), RpcError> {
        let rel = self.relative(&req.path).ok_or_else(|| outside(&req.path))?;
        self.decide(&Action::Write { path: rel.clone() }, Some(&req.content)).await?;
        let path = self.root.join(&rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| RpcError::new(REFUSED, format!("cannot create {}: {e}", parent.display())))?;
        }
        std::fs::write(&path, &req.content).map_err(|e| RpcError::new(REFUSED, format!("cannot write {}: {e}", rel.display())))
    }

    /// Pass one action through the gates; a refusal is reported and becomes
    /// a JSON-RPC error.
    async fn decide(&self, action: &Action, content: Option<&str>) -> Result<(), RpcError> {
        match self.gates.lock().await.check(action, content) {
            GateDecision::Allow => Ok(()),
            GateDecision::Refuse { refusal } => {
                let message = refusal.to_string();
                self.events.emit(RunEvent::GateRefused { call_id: None, refusal });
                Err(RpcError::new(REFUSED, message))
            }
        }
    }

    /// The permission outcome JSON for a tool call.
    async fn permission(&self, req: &RequestPermissionRequest) -> Value {
        let call = serde_json::to_value(&req.tool_call).unwrap_or(Value::Null);
        let allowed = match self.actions(&call) {
            Some(actions) => {
                let gates = self.gates.lock().await;
                actions.iter().all(|a| gates.check(a, None).is_allowed())
            }
            None => false,
        };
        let options = serde_json::to_value(&req.options).unwrap_or(Value::Null);
        let pick = |kind: &str| {
            options
                .as_array()
                .and_then(|o| o.iter().find(|opt| opt["kind"] == kind))
                .and_then(|opt| opt["optionId"].as_str())
                .map(str::to_owned)
        };
        let chosen = if allowed { pick("allow_once") } else { pick("reject_once").or_else(|| pick("reject_always")) };
        match chosen {
            Some(id) => json!({"outcome": "selected", "optionId": id}),
            None => json!({"outcome": "cancelled"}),
        }
    }

    /// The actions a tool call asks for, or `None` when it cannot be judged.
    fn actions(&self, call: &Value) -> Option<Vec<Action>> {
        let paths: Vec<PathBuf> = match call["locations"].as_array() {
            Some(locs) => locs.iter().map(|l| l["path"].as_str().and_then(|p| self.relative(Path::new(p)))).collect::<Option<Vec<_>>>()?,
            None => Vec::new(),
        };
        let on_each = |make: fn(PathBuf) -> Action| paths.iter().cloned().map(make).collect::<Vec<_>>();
        match call["kind"].as_str().unwrap_or("other") {
            "read" | "search" | "fetch" | "think" => Some(on_each(|path| Action::Read { path })),
            "edit" | "move" if !paths.is_empty() => Some(on_each(|path| Action::Write { path })),
            "delete" if !paths.is_empty() => Some(on_each(|path| Action::Delete { path })),
            "execute" => {
                let command = call.pointer("/rawInput/command").map(|c| match c {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                });
                Some(vec![Action::Exec { command: command.or_else(|| call["title"].as_str().map(str::to_owned)).unwrap_or_default() }])
            }
            _ => None,
        }
    }
}

/// `path` with `.` and `..` resolved without touching the disk.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn outside(path: &Path) -> RpcError {
    RpcError::new(REFUSED, format!("{} is outside the project", path.display()))
}

fn rpc_error(e: RpcError) -> AcpError {
    let code = serde_json::to_value(&e).ok().and_then(|v| v["code"].as_i64()).unwrap_or(-32603);
    AcpError::Rpc { code, message: e.message }
}

/// The agent's protocol version, when the SDK refused its `initialize`
/// response for naming another one.
fn refused_version(e: &RpcError) -> Option<u64> {
    let detail = e.data.as_ref()?.as_str()?;
    let after =
        ["unsupported ACP protocol version ", "but peer negotiated "].iter().find_map(|m| detail.split_once(m).map(|(_, rest)| rest))?;
    after.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// The text of a content block, if it is text.
fn text_of(block: &Value) -> Option<&str> {
    if block["type"] == "text" { block["text"].as_str() } else { None }
}

/// The run event for an agent's `session/update`, if it maps to one.
fn event_for(n: &SessionNotification) -> Option<RunEvent> {
    let u = serde_json::to_value(&n.update).ok()?;
    match u["sessionUpdate"].as_str()? {
        "agent_thought_chunk" => Some(RunEvent::Reasoning { text: text_of(&u["content"])?.to_owned() }),
        "agent_message_chunk" => Some(RunEvent::Message { text: text_of(&u["content"])?.to_owned() }),
        "tool_call" => Some(RunEvent::ToolCall {
            call_id: u["toolCallId"].as_str()?.to_owned(),
            tool: u["title"].as_str().unwrap_or_default().to_owned(),
            args: match &u["rawInput"] {
                Value::Null => json!({}),
                v => v.clone(),
            },
        }),
        "tool_call_update" => {
            let ok = match u["status"].as_str()? {
                "completed" => true,
                "failed" => false,
                _ => return None,
            };
            let output = u["content"]
                .as_array()
                .map(|items| items.iter().filter_map(|item| text_of(&item["content"])).collect::<Vec<_>>().join("\n"))
                .unwrap_or_default();
            Some(RunEvent::ToolResult { call_id: u["toolCallId"].as_str()?.to_owned(), ok, output, files_touched: vec![] })
        }
        _ => None,
    }
}
