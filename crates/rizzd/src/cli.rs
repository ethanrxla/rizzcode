//! The `rizzd` command line.
//!
//! | Command | Does | Exit code |
//! | --- | --- | --- |
//! | `rizzd check` | spec check: prints `spec r<N>: ready` or one line per problem | 0 ready, 1 not |
//! | `rizzd run [--task T-001]` | run one task, or every ready task in order | 0 all done, 1 refused/stopped |
//! | `rizzd acp` | serve ACP on stdio | 0 |
//! | `rizzd mcp` | serve MCP on stdio | 0 |
//! | `rizzd tests lock` | write `rizzcode/tests.lock.json` | 0 |
//! | `rizzd tests verify` | compare the lock with disk; one line per changed file | 0 clean, 1 changed |
//! | `rizzd restore --run <run>` | restore the run's last stable checkpoint | 0, 1 if none |
//!
//! Every command takes `--project <dir>` (default: the current directory).
//! Errors go to stderr with exit code 2.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "rizzd", version, about = "The RizzCode agent daemon")]
pub struct Cli {
    /// Project root.
    #[arg(long, global = true, default_value = ".")]
    pub project: PathBuf,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check the master spec, test map and readiness.
    Check,
    /// Run a task, or every ready task.
    Run {
        #[arg(long)]
        task: Option<String>,
    },
    /// Serve the Agent Client Protocol on stdio.
    Acp,
    /// Serve rizzd's MCP server on stdio.
    Mcp,
    /// Lock or verify the test suite.
    Tests {
        #[command(subcommand)]
        action: TestsAction,
    },
    /// Restore the last stable checkpoint of a run.
    Restore {
        #[arg(long)]
        run: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum TestsAction {
    Lock,
    Verify,
}

/// Run a parsed command line; returns the process exit code.
pub async fn run(cli: Cli) -> i32 {
    let _ = cli;
    todo!("R-205..R-208")
}
