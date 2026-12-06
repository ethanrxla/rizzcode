//! rizzd and the Model Context Protocol, built on the official `rmcp` SDK.
//!
//! - [`server`]: rizzd's MCP server. Outside agents (Claude Code, Codex,
//!   Hermes) call `get_spec`, `update_spec`, `list_tasks`, `run_tests`,
//!   `checkpoint`, `ask_user` and `log_change`.
//! - [`config`] and [`hub`]: the MCP servers a project lists in
//!   `.rizzcode/mcp.json`, whose tools join rizzd's tool registry.

pub mod config;
pub mod hub;
pub mod server;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum McpError {
    #[error("i/o: {0}")]
    Io(String),
    #[error("protocol: {0}")]
    Protocol(String),
}
