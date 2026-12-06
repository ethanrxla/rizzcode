//! A RizzCode project on disk.
//!
//! | File | Holds |
//! | --- | --- |
//! | `rizzcode/spec/master-spec.md` | the master spec |
//! | `rizzcode/tests.map.json` | requirement -> tests |
//! | `rizzcode/tests.lock.json` | hashes of the locked tests (optional) |
//! | `rizzcode/tasks.json` | tasks, each naming requirements |
//! | `.rizzcode/project.json` | test command and run limits (optional) |
//! | `.rizzcode/router.json` | model routes (read by rizzd-models) |
//! | `.rizzcode/mcp.json` | MCP servers (read by rizzd-mcp) |

use crate::guard::TestLock;
use crate::ids::{ReqId, TaskId};
use crate::paths::PathPolicy;
use crate::spec::{MasterSpec, SpecError};
use crate::testmap::{TestMap, TestMapError};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SPEC_PATH: &str = "rizzcode/spec/master-spec.md";
pub const TEST_MAP_PATH: &str = "rizzcode/tests.map.json";
pub const TEST_LOCK_PATH: &str = "rizzcode/tests.lock.json";
pub const TASKS_PATH: &str = "rizzcode/tasks.json";
pub const SPEC_VERSION_LOG_PATH: &str = "rizzcode/log/spec-versions.md";
pub const PROJECT_CONFIG_PATH: &str = ".rizzcode/project.json";
pub const ROUTER_PATH: &str = ".rizzcode/router.json";
pub const MCP_CONFIG_PATH: &str = ".rizzcode/mcp.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Todo,
    InProgress,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub requirements: Vec<ReqId>,
    #[serde(default)]
    pub depends_on: Vec<TaskId>,
    #[serde(default)]
    pub status: TaskStatus,
}

/// `rizzcode/tasks.json`: `{"tasks": [...]}`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TaskList {
    pub tasks: Vec<Task>,
}

impl TaskList {
    pub fn from_json(src: &str) -> Result<Self, ProjectError> {
        let _ = src;
        todo!("R-113")
    }

    pub fn to_json(&self) -> String {
        todo!("R-113")
    }

    pub fn get(&self, id: &TaskId) -> Option<&Task> {
        let _ = id;
        todo!("R-113")
    }

    /// The first `Todo` task, in file order, whose dependencies are all `Done`.
    pub fn next_ready(&self) -> Option<&Task> {
        todo!("R-114")
    }

    pub fn set_status(&mut self, id: &TaskId, status: TaskStatus) -> Result<(), ProjectError> {
        let _ = (id, status);
        todo!("R-113")
    }
}

/// `.rizzcode/project.json`. Every field is optional in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectConfig {
    pub test_command: Vec<String>,
    pub max_steps: u32,
    pub max_consecutive_failures: u32,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            test_command: vec!["python".into(), "-m".into(), "pytest".into(), "-q".into(), "--junitxml={junit}".into()],
            max_steps: 40,
            max_consecutive_failures: 3,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{0} is missing")]
    Missing(PathBuf),
    #[error("{path}: {source}")]
    Spec { path: PathBuf, source: SpecError },
    #[error("{path}: {source}")]
    TestMap { path: PathBuf, source: TestMapError },
    #[error("{path}: {message}")]
    Invalid { path: PathBuf, message: String },
    #[error("no task {0}")]
    UnknownTask(TaskId),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
    pub spec_text: String,
    pub spec: MasterSpec,
    pub test_map: TestMap,
    pub tasks: TaskList,
    pub config: ProjectConfig,
    /// `None` when `rizzcode/tests.lock.json` does not exist yet.
    pub lock: Option<TestLock>,
    pub paths: PathPolicy,
}

impl Project {
    /// Load every file in the table above. The spec, test map and task list
    /// are required; the lock and project config are optional.
    pub fn load(root: &Path) -> Result<Self, ProjectError> {
        let _ = root;
        todo!("R-112")
    }

    /// Persist `self.tasks` to `rizzcode/tasks.json`.
    pub fn save_tasks(&self) -> Result<(), ProjectError> {
        todo!("R-113")
    }
}
