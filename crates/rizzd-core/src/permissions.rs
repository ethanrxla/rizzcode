//! Permission modes and the permission policy (R-240..R-243): how often the
//! user is asked. The gate stack applies in every mode.

use crate::gates::{GateStack, Refusal};
use crate::mode::Action;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// How often rizzd asks the user before an action the gates allowed (R-240).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionMode {
    Manual,
    #[default]
    Auto,
    FullAccess,
    DangerouslyBypass,
}

impl PermissionMode {
    /// `manual`, `auto`, `full_access` or `dangerously_bypass`.
    pub fn id(self) -> &'static str {
        match self {
            PermissionMode::Manual => "manual",
            PermissionMode::Auto => "auto",
            PermissionMode::FullAccess => "full_access",
            PermissionMode::DangerouslyBypass => "dangerously_bypass",
        }
    }
}

impl fmt::Display for PermissionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown permission mode {0:?}: expected manual, auto, full_access or dangerously_bypass")]
pub struct UnknownPermissionMode(pub String);

impl FromStr for PermissionMode {
    type Err = UnknownPermissionMode;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "manual" => Ok(PermissionMode::Manual),
            "auto" => Ok(PermissionMode::Auto),
            "full_access" => Ok(PermissionMode::FullAccess),
            "dangerously_bypass" => Ok(PermissionMode::DangerouslyBypass),
            other => Err(UnknownPermissionMode(other.to_owned())),
        }
    }
}

/// What the policy decides for an action the gate stack allowed (R-241).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    AllowAlways,
    AllowOnce,
    Ask,
}

/// The permission policy table (R-241).
pub struct PermissionPolicy;

impl PermissionPolicy {
    pub fn decide(mode: PermissionMode, action: &Action) -> Permission {
        let _ = (mode, action);
        todo!("R-241: scaffold, implemented after the r4 lock")
    }
}

/// The gate stack's refusal, or else the policy's decision (R-241).
pub fn permit(gates: &GateStack, mode: PermissionMode, action: &Action, content: Option<&str>) -> Result<Permission, Refusal> {
    let _ = (gates, mode, action, content);
    todo!("R-241: scaffold, implemented after the r4 lock")
}
