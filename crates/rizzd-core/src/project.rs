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
use crate::pending::QuestionStore;
use crate::permissions::PermissionMode;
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
    /// Waits on the answer to a question (R-221).
    Blocked,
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
        serde_json::from_str(src).map_err(|e| ProjectError::Invalid { path: PathBuf::from(TASKS_PATH), message: e.to_string() })
    }

    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("a task list always serializes");
        s.push('\n');
        s
    }

    pub fn get(&self, id: &TaskId) -> Option<&Task> {
        self.tasks.iter().find(|t| &t.id == id)
    }

    /// The first `Todo` task, in file order, whose dependencies are all `Done`.
    pub fn next_ready(&self) -> Option<&Task> {
        self.tasks.iter().find(|t| {
            t.status == TaskStatus::Todo && t.depends_on.iter().all(|d| self.get(d).is_some_and(|dep| dep.status == TaskStatus::Done))
        })
    }

    pub fn set_status(&mut self, id: &TaskId, status: TaskStatus) -> Result<(), ProjectError> {
        let task = self.tasks.iter_mut().find(|t| &t.id == id).ok_or_else(|| ProjectError::UnknownTask(id.clone()))?;
        task.status = status;
        Ok(())
    }
}

/// `.rizzcode/project.json`. Every field is optional in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectConfig {
    pub test_command: Vec<String>,
    pub max_steps: u32,
    pub max_consecutive_failures: u32,
    /// How often the user is asked (R-240); `auto` by default.
    pub permission_mode: PermissionMode,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            test_command: vec!["python".into(), "-m".into(), "pytest".into(), "-q".into(), "--junitxml={junit}".into()],
            max_steps: 40,
            max_consecutive_failures: 3,
            permission_mode: PermissionMode::Auto,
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
    /// `rizzcode/questions.json` (R-222).
    pub questions: QuestionStore,
}

impl Project {
    /// Load every file in the table above. The spec, test map and task list
    /// are required; the lock and project config are optional.
    pub fn load(root: &Path) -> Result<Self, ProjectError> {
        let read = |rel: &str| -> Result<Option<String>, ProjectError> {
            match std::fs::read_to_string(root.join(rel)) {
                Ok(s) => Ok(Some(s)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        };
        let required = |rel: &str| -> Result<String, ProjectError> { read(rel)?.ok_or_else(|| ProjectError::Missing(root.join(rel))) };
        let invalid = |rel: &str, e: &dyn std::fmt::Display| ProjectError::Invalid { path: root.join(rel), message: e.to_string() };

        let spec_text = required(SPEC_PATH)?;
        let spec = MasterSpec::parse(&spec_text).map_err(|source| ProjectError::Spec { path: root.join(SPEC_PATH), source })?;
        let test_map = TestMap::from_json(&required(TEST_MAP_PATH)?)
            .map_err(|source| ProjectError::TestMap { path: root.join(TEST_MAP_PATH), source })?;
        let tasks = serde_json::from_str::<TaskList>(&required(TASKS_PATH)?).map_err(|e| invalid(TASKS_PATH, &e))?;
        let config = match read(PROJECT_CONFIG_PATH)? {
            Some(s) => serde_json::from_str(&s).map_err(|e| invalid(PROJECT_CONFIG_PATH, &e))?,
            None => ProjectConfig::default(),
        };
        let lock = match read(TEST_LOCK_PATH)? {
            Some(s) => Some(TestLock::from_json(&s).map_err(|e| invalid(TEST_LOCK_PATH, &e))?),
            None => None,
        };
        // Loading the question store (R-222): scaffold, implemented after the r4 lock.
        let questions = QuestionStore::default();
        Ok(Project { root: root.to_path_buf(), spec_text, spec, test_map, tasks, config, lock, paths: PathPolicy::default(), questions })
    }

    /// Persist `self.tasks` to `rizzcode/tasks.json`.
    pub fn save_tasks(&self) -> Result<(), ProjectError> {
        std::fs::write(self.root.join(TASKS_PATH), self.tasks.to_json())?;
        Ok(())
    }
}
