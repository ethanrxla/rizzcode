//! rizzd's MCP server.
//!
//! Answers `initialize` for protocol versions with a handshake (2025-11-25 and
//! earlier), echoing the client's version, with `serverInfo.name: "rizzd"` and
//! the `tools` capability. Each tool maps onto one `ProjectServices` call; a
//! service error becomes a tool result with `isError: true` and the error text.
//!
//! | Tool | Arguments | Result (`structuredContent`) |
//! | --- | --- | --- |
//! | `get_spec` | none | `{revision, text}` |
//! | `update_spec` | `{reason, spec_diff, test_diff}` | `{id, status}`; never edits the spec |
//! | `list_tasks` | none | `{tasks: [{id, title, requirements, depends_on, status}]}` |
//! | `run_tests` | none | `{passed, failed, failing, coverage: {covered, uncovered, ratio}}` |
//! | `checkpoint` | `{message}` | `{id, stable}` |
//! | `ask_user` | `{question, options?}` | `{answer}` |
//! | `log_change` | `{summary, requirements}` | `{logged: true}` |
//!
//! Every result also carries the same JSON as one text content block.
//!
//! `update_spec` passes a `ChangeProposal` with an empty `id` (the service
//! assigns it). `ask_user` passes a `Question` with an empty `id`, no
//! context and `options` (empty when absent); its `answer` is the given text,
//! or the pick of a decided answer. Every tool's `inputSchema` is an object
//! schema whose `required` lists its mandatory arguments; a call with a
//! missing argument or an unknown tool name is an error and calls no service.

use crate::McpError;
use rizzd_core::host::ProjectServices;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};

pub const SERVER_NAME: &str = "rizzd";

pub const TOOL_NAMES: [&str; 7] = ["get_spec", "update_spec", "list_tasks", "run_tests", "checkpoint", "ask_user", "log_change"];

/// Serve one MCP connection until the reader closes.
pub async fn serve<R, W>(services: Arc<dyn ProjectServices>, reader: R, writer: W) -> Result<(), McpError>
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let _ = (services, reader, writer);
    todo!("R-180..R-189")
}
