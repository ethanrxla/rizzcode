//! rizzd as an ACP client driving an outside agent.

use crate::AcpError;
use rizzd_core::events::EventSink;
use rizzd_core::gates::GateStack;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::Mutex;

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
        let _ = (reader, writer, config, gates, events);
        todo!("R-170..R-171")
    }

    /// Start `command[0]` with the remaining args, talking ACP over its stdio.
    pub async fn spawn(
        command: &[String],
        config: ClientConfig,
        gates: Arc<Mutex<GateStack>>,
        events: EventSink,
    ) -> Result<Self, AcpError> {
        let _ = (command, config, gates, events);
        todo!("R-170")
    }

    /// `agentInfo.name` from the agent's `initialize` response.
    pub fn agent_name(&self) -> Option<String> {
        let _ = (&self.config, &self.gates, &self.events);
        todo!("R-170")
    }

    /// `session/new` with `cwd` = project root and one MCP server named
    /// `rizzcode`. Also snapshots the locked test files' contents so the
    /// after-turn check can restore them.
    pub async fn new_session(&self) -> Result<String, AcpError> {
        todo!("R-172")
    }

    /// Send one prompt and wait for the turn to end. Returns the agent's
    /// stop reason as sent (`end_turn`, `cancelled`, ...). When the turn ends,
    /// any locked test file whose content changed is restored and reported as
    /// a `GateRefused` event with `TestProtected`.
    pub async fn prompt(&self, session_id: &str, text: &str) -> Result<String, AcpError> {
        let _ = (session_id, text);
        todo!("R-173..R-177")
    }

    pub async fn cancel(&self, session_id: &str) -> Result<(), AcpError> {
        let _ = session_id;
        todo!("R-173")
    }
}
