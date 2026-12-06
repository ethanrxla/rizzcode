//! Running the project's tests.

use crate::results::{ResultsError, TestResults};
use async_trait::async_trait;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TestRunError {
    #[error("could not start the test command: {0}")]
    Spawn(String),
    #[error("the test command wrote no JUnit report (exit code {exit_code:?}): {stderr}")]
    NoReport { exit_code: Option<i32>, stderr: String },
    #[error(transparent)]
    Report(#[from] ResultsError),
}

#[async_trait]
pub trait TestRunner: Send + Sync {
    async fn run(&self, root: &Path) -> Result<TestResults, TestRunError>;
}

/// Runs a command in the project root. Every `{junit}` in `args` is replaced
/// with the path of a fresh temporary file, which is read as a JUnit report
/// after the command exits. A non-zero exit with a report is normal (tests
/// failed); no report is an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandTestRunner {
    pub program: String,
    pub args: Vec<String>,
}

impl CommandTestRunner {
    /// `command[0]` is the program, the rest its args. Panics on empty.
    pub fn from_command(command: &[String]) -> Self {
        Self { program: command[0].clone(), args: command[1..].to_vec() }
    }
}

#[async_trait]
impl TestRunner for CommandTestRunner {
    async fn run(&self, root: &Path) -> Result<TestResults, TestRunError> {
        let _ = root;
        todo!("R-110..R-111")
    }
}
