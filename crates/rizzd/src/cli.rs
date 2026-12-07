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

use crate::{Daemon, DaemonOptions, NoUserChannel};
use async_trait::async_trait;
use clap::{Parser, Subcommand};
use rizzd_core::agent::RunOutcome;
use rizzd_core::checkpoint::{CheckpointError, Checkpointer};
use rizzd_core::guard::TestLock;
use rizzd_core::ids::{RunId, TaskId};
use rizzd_core::locks::{CodeLocks, locked_blocks, project_files};
use rizzd_core::progress::{RequirementState, progress_report};
use rizzd_core::project::{Project, ROUTER_PATH, TEST_LOCK_PATH};
use rizzd_core::questions::{CardKind, QuestionCard, QuestionError, UserChannel, UserResponse};
use rizzd_core::testmap::spec_check;
use rizzd_core::testrun::{CommandTestRunner, TestRunner};
use rizzd_git::GitCheckpointer;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    /// Run the tests and show how far the code is along its spec.
    Status,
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
    /// Lock files or folders (a trailing `/`) so that no agent changes them.
    Lock {
        #[arg(required = true)]
        paths: Vec<String>,
    },
    /// Remove locks added with `rizzd lock`.
    Unlock {
        #[arg(required = true)]
        paths: Vec<String>,
    },
    /// List the locked paths and every locked block in the project.
    Locks,
}

#[derive(Debug, Subcommand)]
pub enum TestsAction {
    Lock,
    Verify,
}

/// Run a parsed command line; returns the process exit code.
pub async fn run(cli: Cli) -> i32 {
    let root = cli.project;
    let result = match cli.command {
        Command::Check => check(&root),
        Command::Status => status(&root).await,
        Command::Run { task } => run_tasks(&root, task).await,
        Command::Acp => serve_acp(&root).await,
        Command::Mcp => serve_mcp(&root).await,
        Command::Tests { action: TestsAction::Lock } => lock_tests(&root),
        Command::Tests { action: TestsAction::Verify } => verify_tests(&root),
        Command::Restore { run } => restore(&root, &run).await,
        Command::Lock { paths } => lock_paths(&root, &paths),
        Command::Unlock { paths } => unlock_paths(&root, &paths),
        Command::Locks => list_locks(&root),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rizzd: {message}");
            2
        }
    }
}

/// An exit code, or an error message for stderr (exit code 2).
type Exit = Result<i32, String>;

fn load(root: &Path) -> Result<Project, String> {
    Project::load(root).map_err(|e| e.to_string())
}

fn check(root: &Path) -> Exit {
    let project = load(root)?;
    let revision = project.spec.revision;
    let report = spec_check(&project.spec, &project.test_map);
    if report.is_ready() {
        println!("spec r{revision}: ready");
        return Ok(0);
    }
    println!("spec r{revision}: not ready");
    if let Some((spec, map)) = report.revision_mismatch {
        println!("the spec is at revision {spec} but tests.map.json is for revision {map}");
    }
    if report.missing_goal {
        println!("the spec has no ## Goal");
    }
    if report.missing_constraints {
        println!("the spec has no ## Constraints");
    }
    for id in &report.untested {
        println!("{id}: no test is mapped to it in tests.map.json");
    }
    for id in &report.unknown {
        println!("{id}: in tests.map.json but not in the spec");
    }
    Ok(1)
}

/// R-217: `rizzd lock <path>...`.
fn lock_paths(root: &Path, paths: &[String]) -> Exit {
    let mut locks = CodeLocks::load(root).map_err(|e| e.to_string())?;
    for p in paths {
        locks.add(p);
    }
    locks.save(root).map_err(|e| e.to_string())?;
    for p in paths {
        println!("locked {}", stored_pattern(p));
    }
    Ok(0)
}

/// R-217: `rizzd unlock <path>...`.
fn unlock_paths(root: &Path, paths: &[String]) -> Exit {
    let mut locks = CodeLocks::load(root).map_err(|e| e.to_string())?;
    let mut code = 0;
    for p in paths {
        if locks.remove(p) {
            println!("unlocked {}", stored_pattern(p));
        } else {
            println!("not locked: {p}");
            code = 1;
        }
    }
    locks.save(root).map_err(|e| e.to_string())?;
    Ok(code)
}

/// R-217: `rizzd locks`.
fn list_locks(root: &Path) -> Exit {
    let locks = CodeLocks::load(root).map_err(|e| e.to_string())?;
    for p in locks.patterns() {
        println!("path {p}");
    }
    for rel in project_files(root).map_err(|e| e.to_string())? {
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else { continue };
        for b in locked_blocks(&text) {
            println!("block {rel}:{}-{}", b.first_line, b.last_line);
        }
    }
    Ok(0)
}

/// A path as the lock file stores it.
fn stored_pattern(p: &str) -> String {
    let mut one = CodeLocks::default();
    one.add(p);
    one.patterns()[0].clone()
}

/// R-211: run the tests once and print the progress report.
async fn status(root: &Path) -> Exit {
    let project = load(root)?;
    let runner = CommandTestRunner::from_command(&project.config.test_command);
    let results = runner.run(root).await.map_err(|e| e.to_string())?;
    let report = progress_report(&project.spec, &project.test_map, &results, &project.tasks);
    for r in &report.requirements {
        match &r.state {
            RequirementState::Done => println!("✓ {} {}", r.id, r.title),
            RequirementState::Failing { tests } => {
                let names: Vec<&str> = tests.iter().map(|t| t.as_str()).collect();
                println!("✗ {} {} (failing: {})", r.id, r.title, names.join(", "))
            }
            RequirementState::Untested => println!("? {} {} (no test)", r.id, r.title),
        }
    }
    println!("spec r{}: {}/{} requirements done", report.revision, report.done(), report.total());
    match &report.next_task {
        Some(t) => println!("next: {} {}", t.id, t.title),
        None => println!("next: none"),
    }
    Ok(if report.is_complete() { 0 } else { 1 })
}

async fn run_tasks(root: &Path, task: Option<String>) -> Exit {
    if !root.join(ROUTER_PATH).exists() {
        return Err(format!("{} is missing: it names the models to run on", root.join(ROUTER_PATH).display()));
    }
    let daemon = Daemon::open(root, DaemonOptions::default()).await.map_err(|e| e.to_string())?;
    let ran = match task {
        Some(id) => {
            let id = TaskId::new(id);
            let outcome = daemon.run_task(&id).await.map_err(|e| e.to_string())?;
            vec![(id, outcome)]
        }
        None => daemon.run_ready().await.map_err(|e| e.to_string())?,
    };
    if ran.is_empty() {
        println!("no task is ready");
    }
    let mut all_done = true;
    for (id, outcome) in &ran {
        match outcome {
            RunOutcome::TaskDone { checkpoint } => {
                let short: String = checkpoint.id.as_str().chars().take(7).collect();
                println!("{id}: done [checkpoint {short}]");
            }
            RunOutcome::Refused { refusal } => {
                all_done = false;
                println!("{id}: refused: {refusal}");
            }
            RunOutcome::Stopped { reason } => {
                all_done = false;
                println!("{id}: stopped: {}", serde_json::to_string(reason).unwrap_or_default());
            }
            RunOutcome::Blocked { question } => {
                all_done = false;
                println!("{id}: blocked on {question}");
            }
        }
    }
    Ok(if all_done { 0 } else { 1 })
}

/// Stdin carries the protocol, so no one can answer questions there.
fn protocol_options() -> DaemonOptions {
    DaemonOptions { channel: Some(Arc::new(NoUserChannel)), ..DaemonOptions::default() }
}

async fn serve_acp(root: &Path) -> Exit {
    let daemon = Daemon::open(root, protocol_options()).await.map_err(|e| e.to_string())?;
    if let Err(e) = rizzd_acp::agent::serve(daemon.host(), tokio::io::stdin(), tokio::io::stdout()).await {
        eprintln!("rizzd acp: {e}");
    }
    Ok(0)
}

async fn serve_mcp(root: &Path) -> Exit {
    let daemon = Daemon::open(root, protocol_options()).await.map_err(|e| e.to_string())?;
    // A client that closes stdin mid-handshake ends the session; that is not a failure.
    if let Err(e) = rizzd_mcp::server::serve(daemon.services(), tokio::io::stdin(), tokio::io::stdout()).await {
        eprintln!("rizzd mcp: {e}");
    }
    Ok(0)
}

fn lock_tests(root: &Path) -> Exit {
    let project = load(root)?;
    let lock = TestLock::snapshot(root, &project.paths, project.spec.revision).map_err(|e| e.to_string())?;
    let path = root.join(TEST_LOCK_PATH);
    std::fs::write(&path, lock.to_json()).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("locked {} files at spec r{}", lock.files.len(), lock.spec_revision);
    Ok(0)
}

fn verify_tests(root: &Path) -> Exit {
    let project = load(root)?;
    let lock = project.lock.ok_or_else(|| format!("{} is missing: run `rizzd tests lock`", root.join(TEST_LOCK_PATH).display()))?;
    let diff = lock.verify(root, &project.paths).map_err(|e| e.to_string())?;
    if diff.is_clean() {
        println!("tests match the lock");
        return Ok(0);
    }
    for path in &diff.modified {
        println!("modified: {path}");
    }
    for path in &diff.deleted {
        println!("deleted: {path}");
    }
    for path in &diff.added {
        println!("added: {path}");
    }
    Ok(1)
}

async fn restore(root: &Path, run: &str) -> Exit {
    let git = GitCheckpointer::open(root).map_err(|e| e.to_string())?;
    match git.restore_last_stable(&RunId::new(run)).await {
        Ok(restored) => {
            println!("restored checkpoint {} of run {run}", restored.checkpoint.id);
            Ok(0)
        }
        Err(e @ CheckpointError::NoStableCheckpoint(_)) => {
            eprintln!("rizzd: {e}");
            Ok(1)
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Question cards on stderr, answers from stdin.
pub struct TerminalChannel;

#[async_trait]
impl UserChannel for TerminalChannel {
    async fn present(&self, card: QuestionCard) -> Result<UserResponse, QuestionError> {
        let confirming = matches!(card.kind, CardKind::ConfirmAiPick { .. });
        let mut text = format!("\n? {}\n", card.text);
        match &card.kind {
            CardKind::ConfirmAiPick { pick } => text.push_str(&format!("  The AI picks: {} ({})\n", pick.pick, pick.reason)),
            CardKind::FleshedOut { options } => {
                for (i, o) in options.iter().enumerate() {
                    text.push_str(&format!("  {}. {}: {}\n", i + 1, o.label, o.tradeoffs));
                }
            }
            _ => {
                for (i, o) in card.options.iter().enumerate() {
                    text.push_str(&format!("  {}. {o}\n", i + 1));
                }
            }
        }
        text.push_str(if confirming {
            "y = confirm, n = reject\n> "
        } else {
            "Type an answer or a number; r = rephrase, f = flesh out, a = let the AI decide\n> "
        });
        eprint!("{text}");
        let line = tokio::task::spawn_blocking(|| {
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).map(|n| (n, line))
        })
        .await
        .map_err(|_| QuestionError::NoUser)?;
        let line = match line {
            Ok((0, _)) | Err(_) => return Err(QuestionError::NoUser),
            Ok((_, line)) => line.trim().to_owned(),
        };
        Ok(match (confirming, line.as_str()) {
            (true, "y" | "yes") => UserResponse::Confirm,
            (true, _) => UserResponse::Reject,
            (false, "r") => UserResponse::Rephrase,
            (false, "f") => UserResponse::FleshOut,
            (false, "a") => UserResponse::LetAiDecide,
            (false, text) => match text.parse::<usize>() {
                Ok(n) if n >= 1 && n <= card.options.len() => UserResponse::Pick { index: n - 1 },
                _ => UserResponse::Answer { text: text.to_owned() },
            },
        })
    }
}
