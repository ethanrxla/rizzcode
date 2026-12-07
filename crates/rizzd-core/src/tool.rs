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
        let name = tool.spec().name;
        if self.tools.contains_key(&name) {
            return Err(DuplicateTool(name));
        }
        self.tools.insert(name, tool);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.get(name).cloned()
    }

    /// Specs of every tool, ascending by name.
    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools.values().map(|t| t.spec()).collect()
    }

    /// `read_file`, `write_file` and `list_dir`.
    pub fn with_file_tools() -> Self {
        let mut reg = Self::new();
        for t in [Arc::new(ReadFileTool) as Arc<dyn Tool>, Arc::new(WriteFileTool), Arc::new(ListDirTool)] {
            reg.register(t).expect("built-in tool names are distinct");
        }
        reg
    }
}

/// Resolve a model-supplied path against `root`. Rejects absolute paths and
/// any path that leaves `root` (`..`, or a symlink pointing outside).
/// Returns the absolute path.
pub fn resolve_in_root(root: &Path, requested: &str) -> Result<PathBuf, ToolError> {
    let outside = || ToolError::OutsideRoot(PathBuf::from(requested));
    let rel = relative_path(requested).ok_or_else(outside)?;
    let full = root.join(&rel);
    // Follow links: the deepest part that exists must still be inside root.
    let canon_root = std::fs::canonicalize(root).map_err(|e| ToolError::Io(e.to_string()))?;
    let mut probe = full.clone();
    loop {
        if let Ok(c) = std::fs::canonicalize(&probe) {
            if !c.starts_with(&canon_root) {
                return Err(outside());
            }
            break;
        }
        if !probe.pop() {
            break;
        }
    }
    Ok(full)
}

/// A model-supplied path as a clean relative path, or `None` if it is
/// absolute or climbs out with `..`.
pub fn relative_path(requested: &str) -> Option<PathBuf> {
    let text = requested.trim();
    if text.starts_with('/') || text.starts_with('\\') || text.as_bytes().get(1) == Some(&b':') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in text.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.iter().collect())
}

/// `read_file {path}`: the file's text.
pub struct ReadFileTool;
/// `write_file {path, content}`: create or replace a file, making parent directories.
pub struct WriteFileTool;
/// `list_dir {path}`: entries, directories suffixed with `/`, ascending.
pub struct ListDirTool;

fn str_arg<'a>(args: &'a serde_json::Value, key: &str) -> Result<&'a str, ToolError> {
    args.get(key).and_then(|v| v.as_str()).ok_or_else(|| ToolError::InvalidArgs(format!("`{key}` must be a string")))
}

fn path_arg(args: &serde_json::Value) -> Result<PathBuf, ToolError> {
    let raw = str_arg(args, "path")?;
    Ok(relative_path(raw).unwrap_or_else(|| PathBuf::from(raw)))
}

fn spec(name: &str, description: &str, properties: serde_json::Value, required: &[&str]) -> ToolSpec {
    ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: serde_json::json!({"type": "object", "properties": properties, "required": required}),
    }
}

fn io(e: std::io::Error, path: &str) -> ToolError {
    ToolError::Io(format!("{path}: {e}"))
}

#[async_trait]
impl Tool for ReadFileTool {
    fn spec(&self) -> ToolSpec {
        spec(
            "read_file",
            "Read a text file in the project. `path` is relative to the project root.",
            serde_json::json!({"path": {"type": "string", "description": "File path relative to the project root"}}),
            &["path"],
        )
    }
    fn effect(&self) -> Effect {
        Effect::Read
    }
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        Ok(vec![Action::Read { path: path_arg(args)? }])
    }
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let raw = str_arg(&args, "path")?;
        let full = resolve_in_root(&ctx.root, raw)?;
        let text = tokio::fs::read_to_string(&full).await.map_err(|e| io(e, raw))?;
        Ok(ToolOutput { text, files_touched: vec![], data: None })
    }
}

#[async_trait]
impl Tool for WriteFileTool {
    fn spec(&self) -> ToolSpec {
        spec(
            "write_file",
            "Create or replace a text file in the project, making parent directories. `path` is relative to the project root.",
            serde_json::json!({
                "path": {"type": "string", "description": "File path relative to the project root"},
                "content": {"type": "string", "description": "The whole new file text"}
            }),
            &["path", "content"],
        )
    }
    fn effect(&self) -> Effect {
        Effect::Write
    }
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        str_arg(args, "content")?;
        Ok(vec![Action::Write { path: path_arg(args)? }])
    }
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let raw = str_arg(&args, "path")?;
        let content = str_arg(&args, "content")?;
        let full = resolve_in_root(&ctx.root, raw)?;
        if let Some(parent) = full.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| io(e, raw))?;
        }
        tokio::fs::write(&full, content).await.map_err(|e| io(e, raw))?;
        let rel = relative_path(raw).unwrap_or_else(|| PathBuf::from(raw));
        Ok(ToolOutput {
            text: format!("wrote {} bytes to {}", content.len(), crate::paths::normalize(&rel)),
            files_touched: vec![rel],
            data: None,
        })
    }
}

#[async_trait]
impl Tool for ListDirTool {
    fn spec(&self) -> ToolSpec {
        spec(
            "list_dir",
            "List a directory in the project: one entry per line, directories end with `/`. Use `.` for the project root.",
            serde_json::json!({"path": {"type": "string", "description": "Directory path relative to the project root"}}),
            &["path"],
        )
    }
    fn effect(&self) -> Effect {
        Effect::Read
    }
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        Ok(vec![Action::Read { path: path_arg(args)? }])
    }
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let raw = str_arg(&args, "path")?;
        let full = resolve_in_root(&ctx.root, raw)?;
        let mut rd = tokio::fs::read_dir(&full).await.map_err(|e| io(e, raw))?;
        let mut names = Vec::new();
        while let Some(entry) = rd.next_entry().await.map_err(|e| io(e, raw))? {
            let mut name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().await.map_err(|e| io(e, raw))?.is_dir() {
                name.push('/');
            }
            names.push(name);
        }
        names.sort();
        Ok(ToolOutput { text: names.join("\n"), files_touched: vec![], data: None })
    }
}
