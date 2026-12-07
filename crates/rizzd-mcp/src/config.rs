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
    /// Each server's `allow` list: its tools allowed in Plan and Review modes (R-190).
    #[serde(skip)]
    pub allow: BTreeMap<String, Vec<String>>,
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
    /// The Plan/Review tool allowlist built from the `allow` lists (R-190, R-244).
    pub fn tool_allowlist(&self) -> rizzd_core::mode::ToolAllowlist {
        todo!("R-190: scaffold, implemented after the r4 lock")
    }

    pub fn from_json(src: &str) -> Result<Self, McpConfigError> {
        let invalid = |e: String| McpConfigError::Invalid(e);
        let raw: serde_json::Value = serde_json::from_str(src).map_err(|e| invalid(e.to_string()))?;
        let top = raw.as_object().ok_or_else(|| invalid("the top level is not an object".into()))?;
        let mut servers = BTreeMap::new();
        let Some(entries) = top.get("mcpServers") else {
            return Ok(Self { servers, ..Self::default() });
        };
        let entries = entries.as_object().ok_or_else(|| invalid("\"mcpServers\" is not an object".into()))?;
        for (name, entry) in entries {
            if !valid_name(name) {
                return Err(McpConfigError::BadName(name.clone()));
            }
            let fields = entry.as_object().ok_or_else(|| invalid(format!("server {name:?} is not an object")))?;
            // Untagged parsing would quietly take a `command` and ignore a `url`.
            if fields.contains_key("command") == fields.contains_key("url") {
                return Err(McpConfigError::Ambiguous(name.clone()));
            }
            let parsed: ServerEntry = serde_json::from_value(entry.clone()).map_err(|e| invalid(format!("server {name:?}: {e}")))?;
            servers.insert(name.clone(), parsed);
        }
        Ok(Self { servers, ..Self::default() })
    }

    /// `<root>/.rizzcode/mcp.json`; a missing file is an empty config.
    pub fn load(root: &Path) -> Result<Self, McpConfigError> {
        let path = root.join(".rizzcode").join("mcp.json");
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::from_json(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(McpConfigError::Io(format!("{}: {e}", path.display()))),
        }
    }
}

/// ASCII letters, digits, '-' and '_', non-empty, and no "__".
fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && !name.contains("__")
}
