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
    Read { path: PathBuf },
    Write { path: PathBuf },
    Delete { path: PathBuf },
    Exec { command: String },
    RunTests,
    Ask,
}

#[derive(Debug, Clone, Default)]
pub struct ModePolicy {
    pub paths: PathPolicy,
}

impl ModePolicy {
    pub fn new(paths: PathPolicy) -> Self {
        Self { paths }
    }

    pub fn check(&self, mode: Mode, action: &Action) -> GateDecision {
        let _ = (mode, action);
        todo!("R-030..R-033")
    }
}
