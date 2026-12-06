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
        let junit = fresh_report_path();
        let junit_text = junit.to_string_lossy().into_owned();
        let args: Vec<String> = self.args.iter().map(|a| a.replace("{junit}", &junit_text)).collect();
        let output = tokio::process::Command::new(&self.program)
            .args(&args)
            .current_dir(root)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|e| TestRunError::Spawn(format!("{}: {e}", self.program)))?;
        let report = tokio::fs::read_to_string(&junit).await;
        let _ = tokio::fs::remove_file(&junit).await;
        match report {
            Ok(xml) if !xml.trim().is_empty() => Ok(TestResults::from_junit_xml(&xml)?),
            _ => Err(TestRunError::NoReport {
                exit_code: output.status.code(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            }),
        }
    }
}

/// A path in the temp directory that no other run uses.
fn fresh_report_path() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("rizzd-junit-{}-{nanos}-{n}.xml", std::process::id()))
}
