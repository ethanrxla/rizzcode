//! Tools the agent can call, and the built-in file tools.

use crate::mode::{Action, Mode};
use crate::model::ToolSpec;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Read,
    Write,
    Exec,
    Ask,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolContext {
    /// Absolute project root.
    pub root: PathBuf,
    pub mode: Mode,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ToolOutput {
    /// What the model sees.
    pub text: String,
    /// Root-relative paths the call created, changed or deleted.
    pub files_touched: Vec<PathBuf>,
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    #[error("{0} is outside the project root")]
    OutsideRoot(PathBuf),
    #[error("bad arguments: {0}")]
    InvalidArgs(String),
    #[error("{0}")]
    Io(String),
    #[error("{0}")]
    Failed(String),
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn spec(&self) -> ToolSpec;
    fn effect(&self) -> Effect;
    /// What a call with `args` would do, for the gates to check before the
    /// call runs.
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError>;
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a tool named {0:?} is already registered")]
pub struct DuplicateTool(pub String);

#[derive(Clone, Default)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, tool: Arc<dyn Tool>) -> Result<(), DuplicateTool> {
        let _ = (tool, &self.tools);
        todo!("R-104")
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        let _ = name;
        todo!("R-104")
    }

    /// Specs of every tool, ascending by name.
    pub fn specs(&self) -> Vec<ToolSpec> {
        todo!("R-104")
    }

    /// `read_file`, `write_file` and `list_dir`.
    pub fn with_file_tools() -> Self {
        todo!("R-100")
    }
}

/// Resolve a model-supplied path against `root`. Rejects absolute paths and
/// any path that leaves `root` (`..`, or a symlink pointing outside).
/// Returns the absolute path.
pub fn resolve_in_root(root: &Path, requested: &str) -> Result<PathBuf, ToolError> {
    let _ = (root, requested);
    todo!("R-101")
}

/// `read_file {path}`: the file's text.
pub struct ReadFileTool;
/// `write_file {path, content}`: create or replace a file, making parent directories.
pub struct WriteFileTool;
/// `list_dir {path}`: entries, directories suffixed with `/`, ascending.
pub struct ListDirTool;

#[async_trait]
impl Tool for ReadFileTool {
    fn spec(&self) -> ToolSpec {
        todo!("R-100")
    }
    fn effect(&self) -> Effect {
        todo!("R-100")
    }
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        let _ = args;
        todo!("R-100")
    }
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let _ = (args, ctx);
        todo!("R-102")
    }
}

#[async_trait]
impl Tool for WriteFileTool {
    fn spec(&self) -> ToolSpec {
        todo!("R-100")
    }
    fn effect(&self) -> Effect {
        todo!("R-100")
    }
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        let _ = args;
        todo!("R-100")
    }
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let _ = (args, ctx);
        todo!("R-103")
    }
}

#[async_trait]
impl Tool for ListDirTool {
    fn spec(&self) -> ToolSpec {
        todo!("R-100")
    }
    fn effect(&self) -> Effect {
        todo!("R-100")
    }
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        let _ = args;
        todo!("R-100")
    }
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let _ = (args, ctx);
        todo!("R-102")
    }
}
