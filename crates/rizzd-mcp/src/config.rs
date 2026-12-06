//! `.rizzcode/mcp.json`, in the `mcpServers` shape other agents use:
//!
//! ```json
//! { "mcpServers": {
//!     "docs":  { "command": "docs-mcp", "args": ["--stdio"], "env": { "LEVEL": "info" } },
//!     "issues": { "url": "http://localhost:9000/mcp" } } }
//! ```

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ServerEntry {
    Stdio {
        command: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        env: BTreeMap<String, String>,
    },
    Http {
        url: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct McpConfig {
    #[serde(rename = "mcpServers", default)]
    pub servers: BTreeMap<String, ServerEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum McpConfigError {
    #[error("mcp.json is not valid: {0}")]
    Invalid(String),
    #[error("server {0:?} needs exactly one of \"command\" or \"url\"")]
    Ambiguous(String),
    /// Names use ASCII letters, digits, '-' and '_', and never contain "__",
    /// which separates server from tool in namespaced tool names.
    #[error("server name {0:?} may only use letters, digits, '-' and '_', and not \"__\"")]
    BadName(String),
    #[error("{0}")]
    Io(String),
}

impl McpConfig {
    pub fn from_json(src: &str) -> Result<Self, McpConfigError> {
        let _ = src;
        todo!("R-190..R-191")
    }

    /// `<root>/.rizzcode/mcp.json`; a missing file is an empty config.
    pub fn load(root: &Path) -> Result<Self, McpConfigError> {
        let _ = root;
        todo!("R-192")
    }
}
