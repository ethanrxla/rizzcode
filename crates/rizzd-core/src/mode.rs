//! Plan, Code and Review modes and what each lets the agent do.

use crate::gates::GateDecision;
use crate::paths::PathPolicy;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Plan,
    Code,
    Review,
}

impl Mode {
    /// `"plan"`, `"code"` or `"review"`: the ACP session mode id.
    pub fn id(self) -> &'static str {
        match self {
            Mode::Plan => "plan",
            Mode::Code => "code",
            Mode::Review => "review",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown mode {0:?}: expected plan, code or review")]
pub struct UnknownMode(pub String);

impl FromStr for Mode {
    type Err = UnknownMode;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "plan" => Ok(Mode::Plan),
            "code" => Ok(Mode::Code),
            "review" => Ok(Mode::Review),
            other => Err(UnknownMode(other.to_owned())),
        }
    }
}

/// Something a tool call would do. Paths are relative to the project root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    Read {
        path: PathBuf,
    },
    Write {
        path: PathBuf,
    },
    Delete {
        path: PathBuf,
    },
    Exec {
        command: String,
    },
    /// A call to an outside (MCP) tool, by its namespaced name (R-194, R-244).
    CallTool {
        tool: String,
    },
    RunTests,
    Ask,
}

#[derive(Debug, Clone, Default)]
pub struct ModePolicy {
    pub paths: PathPolicy,
    /// Outside tools allowed in Plan and Review modes (R-244).
    pub tools: ToolAllowlist,
}

/// The outside tools allowed in Plan and Review modes, per server (R-190, R-244).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolAllowlist {
    /// Server name to its allowed tool names; `"*"` allows all of them.
    pub servers: std::collections::BTreeMap<String, Vec<String>>,
}

impl ToolAllowlist {
    /// Allow `tool` (or `"*"`) of `server`.
    pub fn allow(&mut self, server: &str, tool: &str) {
        let _ = (server, tool);
        todo!("R-244: scaffold, implemented after the r4 lock")
    }

    /// Whether the namespaced tool name (`server__tool`) is allowed.
    pub fn allows(&self, name: &str) -> bool {
        let _ = name;
        todo!("R-244: scaffold, implemented after the r4 lock")
    }
}

impl Action {
    /// Short text for refusals and logs: `write wc.py`, `exec cargo test`.
    pub fn describe(&self) -> String {
        match self {
            Action::Read { path } => format!("read {}", path.display()),
            Action::Write { path } => format!("write {}", path.display()),
            Action::Delete { path } => format!("delete {}", path.display()),
            Action::Exec { command } => format!("exec {command}"),
            Action::CallTool { tool } => format!("call {tool}"),
            Action::RunTests => "run the tests".to_owned(),
            Action::Ask => "ask the user".to_owned(),
        }
    }
}

impl ModePolicy {
    pub fn new(paths: PathPolicy) -> Self {
        Self { paths, tools: ToolAllowlist::default() }
    }

    pub fn check(&self, mode: Mode, action: &Action) -> GateDecision {
        use crate::gates::Refusal;
        use crate::paths::PathClass;
        let allowed = match action {
            Action::Read { .. } | Action::RunTests | Action::Ask => true,
            Action::Write { path } | Action::Delete { path } => match mode {
                Mode::Code => true,
                Mode::Plan => matches!(self.paths.classify(path), PathClass::Plan | PathClass::Test | PathClass::TestConfig),
                Mode::Review => self.paths.classify(path) == PathClass::Annotation,
            },
            // r3 behavior until R-244 is implemented.
            Action::Exec { .. } | Action::CallTool { .. } => mode == Mode::Code,
        };
        if allowed { GateDecision::Allow } else { GateDecision::refuse(Refusal::ModeForbids { mode, action: action.describe() }) }
    }
}
