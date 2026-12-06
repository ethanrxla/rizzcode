//! Connections to the servers in `.rizzcode/mcp.json`.

use crate::config::McpConfig;
use rizzd_core::tool::{Effect, Tool};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerStatus {
    Ready { tools: usize },
    Failed { error: String },
}

/// `<server>__<tool>`: how an MCP tool is named in rizzd's registry.
pub fn namespaced_tool_name(server: &str, tool: &str) -> String {
    let _ = (server, tool);
    todo!("R-193")
}

/// Effect of an MCP tool from its annotations: `readOnlyHint: true` -> Read;
/// anything else -> Exec, so Plan and Review modes refuse it.
pub fn effect_from_annotations(read_only_hint: Option<bool>) -> Effect {
    let _ = read_only_hint;
    todo!("R-194")
}

pub struct McpHub {}

impl McpHub {
    /// Connect to every configured server. A server that fails to start or
    /// handshake is marked `Failed`; the others still load.
    pub async fn start(config: &McpConfig) -> Self {
        let _ = config;
        todo!("R-195")
    }

    pub fn status(&self, server: &str) -> Option<ServerStatus> {
        let _ = server;
        todo!("R-195")
    }

    /// Tools of every ready server, named with `namespaced_tool_name`, with
    /// the server's description and input schema. A Read tool's `actions` is
    /// empty; an Exec tool's is `[Exec { command: <namespaced name> }]`.
    /// `call` returns the text content joined as `text` and
    /// `structuredContent` as `data`; an `isError` result is
    /// `ToolError::Failed` with the text.
    pub fn tools(&self) -> Vec<Arc<dyn Tool>> {
        todo!("R-195")
    }
}
