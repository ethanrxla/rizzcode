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
use rizzd_core::host::SessionHost;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};

/// Serve one ACP connection until the reader closes.
pub async fn serve<R, W>(host: Arc<dyn SessionHost>, reader: R, writer: W) -> Result<(), AcpError>
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let _ = (host, reader, writer);
    todo!("R-160..R-167")
}
