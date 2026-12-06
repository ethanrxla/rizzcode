//! rizzd and the Agent Client Protocol (ACP), stable protocol version 1.
//!
//! - [`agent`]: rizzd as an ACP agent. Editors and T3 Code start a session,
//!   pick a mode (plan, code, review) and prompt; rizzd streams its run as
//!   `session/update` notifications.
//! - [`client`]: rizzd as an ACP client. rizzd starts Hermes, Claude Code or
//!   Codex, gives it rizzd's MCP server, and answers its file and permission
//!   requests through the gate stack, so an outside agent meets the same gates
//!   as rizzd's own loop.
//!
//! Built on the `agent-client-protocol` crate; the tests speak raw JSON-RPC so
//! they hold across SDK versions.

pub mod agent;
pub mod client;

/// The ACP protocol version rizzd speaks.
pub const PROTOCOL_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AcpError {
    #[error("i/o: {0}")]
    Io(String),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("the agent speaks ACP version {0}; rizzd speaks version 1")]
    UnsupportedProtocol(u64),
    #[error("the peer returned error {code}: {message}")]
    Rpc { code: i64, message: String },
    #[error("the connection closed")]
    Closed,
}
