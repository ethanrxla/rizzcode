//! Identifiers shared across rizzd.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// A requirement ID such as `R-012`.
///
/// Displays zero-padded to at least three digits (`R-007`, `R-120`,
/// `R-1000`). Parses `R-` followed by one or more ASCII digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ReqId(u32);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a requirement id: {0:?}")]
pub struct IdError(pub String);

impl ReqId {
    pub const fn new(number: u32) -> Self {
        Self(number)
    }

    pub const fn number(self) -> u32 {
        self.0
    }

    /// Parse `R-<digits>`.
    pub fn parse(s: &str) -> Result<Self, IdError> {
        let err = || IdError(s.to_owned());
        let digits = s.strip_prefix("R-").ok_or_else(err)?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(err());
        }
        digits.parse().map(Self).map_err(|_| err())
    }
}

impl fmt::Display for ReqId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "R-{:03}", self.0)
    }
}

impl FromStr for ReqId {
    type Err = IdError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl TryFrom<String> for ReqId {
    type Error = IdError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s)
    }
}

impl From<ReqId> for String {
    fn from(id: ReqId) -> String {
        id.to_string()
    }
}

macro_rules! string_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(s: impl Into<String>) -> Self {
                Self(s.into())
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.to_owned())
            }
        }
    };
}

string_id!(
    /// A task ID from `rizzcode/tasks.json`, such as `T-001`.
    TaskId
);
string_id!(
    /// One agent run of one task.
    RunId
);
string_id!(
    /// A test's bare function name, such as `test_r012_rejects_empty_title`.
    /// Test names are unique within a project.
    TestName
);
string_id!(
    /// A checkpoint: the full hex id of its git commit.
    CheckpointId
);
string_id!(
    /// A session opened by a client over ACP.
    SessionKey
);
