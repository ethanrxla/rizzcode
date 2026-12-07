//! The agent loop: one task, from spec gate to stable checkpoint.
//!
//! Each step: ask the routed model for the next move; for every tool call,
//! work out its actions, pass them through the gate stack, run the tool only
//! if every action is allowed, and feed the result (or the refusal) back to
//! the model. `run_tests` is handled by the loop itself so the red and green
//! gates see every test run. After every step the loop writes a checkpoint;
//! a checkpoint is stable when the green gate says the task is done.

use crate::checkpoint::{CheckpointInfo, CheckpointInput, Checkpointer};
use crate::events::{EventSink, RunEvent};
use crate::gates::{GateDecision, GateStack, GreenGate, RedGate, Refusal, SpecGate, StepVerdict};
use crate::guard::{TestGuard, TestLock};
use crate::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
use crate::locks::{CodeLocks, LockGuard};
use crate::mode::{Mode, ModePolicy};
use crate::model::{ChatMessage, ChatRequest, RouteKind, Router, ToolCallRequest, ToolSpec};
use crate::project::{Project, TaskStatus};
use crate::questions::QuestionBroker;
use crate::results::{TestOutcome, TestResults};
use crate::run::{RunConfig, RunEventIn, RunMachine, RunState, StopReason};
use crate::spec::Requirement;
use crate::testrun::TestRunner;
use crate::tool::{ToolContext, ToolError, ToolOutput, ToolRegistry};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

/// The tool name the loop reserves for running the project's tests.
pub const RUN_TESTS_TOOL: &str = "run_tests";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriftFlag {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DriftReport {
    pub flags: Vec<DriftFlag>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("drift check failed: {0}")]
pub struct DriftError(pub String);

/// A conflict between a task's requirement and another one (R-219).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecConflict {
    pub requirement: ReqId,
    /// The other requirement, if the checker named one.
    pub with: Option<ReqId>,
    pub reason: String,
    /// A real contradiction blocks the task; anything else is a warning.
    pub contradiction: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("spec cross-check failed: {0}")]
pub struct CheckError(pub String);

/// Cross-references a task's requirements against the rest of the spec (R-219).
#[async_trait]
pub trait SpecCrossChecker: Send + Sync {
    async fn check(&self, task: &[Requirement], others: &[Requirement]) -> Result<Vec<SpecConflict>, CheckError>;
}

/// Asks the Plan route, offering no tools, for `{"conflicts": [...]}` (R-220).
pub struct ModelSpecCrossChecker {
    pub router: Arc<dyn Router>,
}

#[async_trait]
impl SpecCrossChecker for ModelSpecCrossChecker {
    async fn check(&self, task: &[Requirement], others: &[Requirement]) -> Result<Vec<SpecConflict>, CheckError> {
        let _ = (task, others, &self.router);
        todo!("R-220: scaffold, implemented after the r4 lock")
    }
}

/// After a task is green, compare its diff to the requirement text and flag
/// code the spec never asked for. Flags are reported, they do not block.
#[async_trait]
pub trait DriftChecker: Send + Sync {
    async fn check(&self, requirements: &[Requirement], diff: &str) -> Result<DriftReport, DriftError>;
}

/// Asks the `Review` route, offering no tools, for drift flags as JSON:
/// `{"flags": [{"path": "...", "reason": "..."}]}`. A reply that is not that
/// JSON yields one flag with path `*` saying the check was inconclusive; a
/// drift check never passes silently.
pub struct ModelDriftChecker {
    pub router: Arc<dyn Router>,
}

#[async_trait]
impl DriftChecker for ModelDriftChecker {
    async fn check(&self, requirements: &[Requirement], diff: &str) -> Result<DriftReport, DriftError> {
        let (route, provider) = self.router.select(RouteKind::Review).map_err(|e| DriftError(e.to_string()))?;
        let mut prompt = String::from("Requirements:\n");
        for r in requirements {
            prompt.push_str(&format!("- {} {}: {}\n", r.id, r.title, r.text));
        }
        prompt.push_str("\nDiff:\n");
        prompt.push_str(diff);
        let request = ChatRequest {
            model: route.model,
            messages: vec![
                ChatMessage::system(
                    "You review a code diff against the requirements it was written for. Flag any change the \
                     requirements never asked for: extra features, flags, output, files or dependencies. \
                     Reply with only JSON: {\"flags\": [{\"path\": \"<file>\", \"reason\": \"<what was not asked for>\"}]}. \
                     Reply {\"flags\": []} if every change is asked for.",
                ),
                ChatMessage::user(prompt),
            ],
            tools: vec![],
            temperature: None,
        };
        let response = provider.complete(request).await.map_err(|e| DriftError(e.to_string()))?;
        match serde_json::from_str::<DriftReport>(crate::questions::strip_fence(&response.content)) {
            Ok(report) => Ok(report),
            Err(_) => Ok(DriftReport {
                flags: vec![DriftFlag {
                    path: "*".into(),
                    reason: "the drift check was inconclusive: the reviewer did not reply with the flags JSON".into(),
                }],
            }),
        }
    }
}

pub struct LoopDeps {
    pub project: Arc<Project>,
    pub router: Arc<dyn Router>,
    /// Tools other than `run_tests`.
    pub tools: ToolRegistry,
    pub test_runner: Arc<dyn TestRunner>,
    pub checkpointer: Arc<dyn Checkpointer>,
    pub questions: Arc<dyn QuestionBroker>,
    pub drift: Arc<dyn DriftChecker>,
    /// The spec cross-check run before the first step (R-219).
    pub spec_check: Arc<dyn SpecCrossChecker>,
    pub events: EventSink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RunOutcome {
    TaskDone {
        checkpoint: CheckpointInfo,
    },
    Refused {
        refusal: Refusal,
    },
    Stopped {
        reason: StopReason,
    },
    /// The task waits on the answer to this question (R-221).
    Blocked {
        question: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoopError {
    #[error("no task {0}")]
    UnknownTask(TaskId),
    #[error("checkpoint failed: {0}")]
    Checkpoint(String),
    #[error("{0}")]
    Other(String),
}

pub struct AgentLoop {
    deps: LoopDeps,
    /// Anchored comments for the run (R-257, R-258).
    comments: Vec<crate::comments::AnchoredComment>,
}

impl AgentLoop {
    pub fn new(deps: LoopDeps) -> Self {
        Self { deps, comments: Vec::new() }
    }

    /// Give the run anchored comments: queued ones go into its first message,
    /// and an edit comment also limits what it may write (R-257, R-258).
    /// Scaffold: stored only; used after the r4 lock.
    pub fn with_comments(mut self, comments: Vec<crate::comments::AnchoredComment>) -> Self {
        self.comments = comments;
        self
    }

    pub async fn run_task(&self, run: &RunId, task_id: &TaskId, mode: Mode, cancel: CancellationToken) -> Result<RunOutcome, LoopError> {
        let d = &self.deps;
        let project = &d.project;
        let task = project.tasks.get(task_id).ok_or_else(|| LoopError::UnknownTask(task_id.clone()))?.clone();
        let locks = CodeLocks::load(&project.root).map_err(other)?;
        d.events.emit(RunEvent::RunStarted { run: run.clone(), task: task_id.clone(), mode });

        let mut machine = RunMachine::new(RunConfig {
            max_steps: project.config.max_steps,
            max_consecutive_failures: project.config.max_consecutive_failures,
        });
        machine.handle(RunEventIn::Start).map_err(other)?;

        // The spec gate guards code: Plan and Review runs may start on an unready spec.
        let gate = if mode == Mode::Code { SpecGate::check(&task, &project.spec, &project.test_map) } else { GateDecision::Allow };
        machine.handle(RunEventIn::Gate(gate.clone())).map_err(other)?;
        if let Some(refusal) = gate.refusal() {
            d.events.emit(RunEvent::GateRefused { call_id: None, refusal: refusal.clone() });
            return Ok(self.finish(RunOutcome::Refused { refusal: refusal.clone() }));
        }

        let task_tests = tests_of(project, &task.requirements);
        let earlier_tests: Vec<TestName> = {
            let reqs: Vec<ReqId> = project
                .tasks
                .tasks
                .iter()
                .filter(|t| t.id != task.id && t.status == TaskStatus::Done)
                .flat_map(|t| t.requirements.iter().copied())
                .collect();
            tests_of(project, &reqs).into_iter().filter(|t| !task_tests.contains(t)).collect()
        };
        let requirements: Vec<Requirement> = task.requirements.iter().filter_map(|id| project.spec.requirement(*id).cloned()).collect();

        // Without a lock file, the tests that exist now are the locked tests for this run.
        let lock = match &project.lock {
            Some(lock) => lock.clone(),
            None => {
                TestLock::snapshot(&project.root, &project.paths, project.spec.revision).map_err(|e| LoopError::Other(e.to_string()))?
            }
        };
        let mut gates = GateStack {
            root: project.root.clone(),
            mode,
            mode_policy: ModePolicy::new(project.paths.clone()),
            locks: LockGuard::new(locks),
            guard: TestGuard::new(lock, project.paths.clone()),
            red: RedGate::new(task_tests.clone(), project.paths.clone()),
        };
        let ctx = ToolContext { root: project.root.clone(), mode };

        let route_kind = match mode {
            Mode::Plan => RouteKind::Plan,
            Mode::Code => RouteKind::Code,
            Mode::Review => RouteKind::Review,
        };
        let (route, provider) = match d.router.select(route_kind) {
            Ok(r) => r,
            Err(e) => return Ok(self.finish(RunOutcome::Stopped { reason: StopReason::ModelError { message: e.to_string() } })),
        };

        let mut tools = vec![run_tests_spec()];
        tools.extend(d.tools.specs().into_iter().filter(|s| s.name != RUN_TESTS_TOOL));
        let prompt = format!("{}: {}", task.id, task.title);
        let mut messages = vec![
            ChatMessage::system(system_prompt(project, &task, mode, &requirements, &task_tests, &earlier_tests)),
            ChatMessage::user(format!("Work on task {prompt}.")),
        ];
        let mut latest_tests: Option<(usize, usize)> = None;

        let start = self
            .checkpoint(
                run,
                CheckpointInput {
                    message: format!("{prompt}: run start"),
                    prompt: prompt.clone(),
                    model: route.model.clone(),
                    tests: None,
                    stable: false,
                    flag: None,
                    chat_state: chat_json(&messages),
                },
            )
            .await?;
        machine.handle(RunEventIn::Checkpointed { stable: false }).map_err(other)?;

        loop {
            if cancel.is_cancelled() {
                let _ = machine.handle(RunEventIn::Cancel);
                return Ok(self.finish(RunOutcome::Stopped { reason: StopReason::Cancelled }));
            }

            let request = ChatRequest { model: route.model.clone(), messages: messages.clone(), tools: tools.clone(), temperature: None };
            let response = match provider.complete(request).await {
                Ok(r) => r,
                Err(e) => return Ok(self.finish(RunOutcome::Stopped { reason: StopReason::ModelError { message: e.to_string() } })),
            };
            if let Some(reasoning) = response.reasoning.as_deref().filter(|r| !r.trim().is_empty()) {
                d.events.emit(RunEvent::Reasoning { text: reasoning.to_owned() });
            }
            if !response.content.trim().is_empty() {
                d.events.emit(RunEvent::Message { text: response.content.clone() });
            }
            messages.push(ChatMessage::assistant(response.content.clone(), response.tool_calls.clone()));

            let mut test_run = |results: &TestResults, machine: &mut RunMachine, gates: &mut GateStack| -> Result<(), LoopError> {
                gates.red.observe(results);
                latest_tests = Some((results.passed_count(), results.len()));
                d.events.emit(RunEvent::TestsRan {
                    passed: results.passed_count(),
                    failed: results.failing().len(),
                    failing: results.failing(),
                });
                machine
                    .handle(RunEventIn::TestsRan {
                        results: results.clone(),
                        task_tests: task_tests.clone(),
                        earlier_tests: earlier_tests.clone(),
                    })
                    .map_err(other)?;
                Ok(())
            };

            if response.tool_calls.is_empty() {
                // A plain reply: the loop checks the work itself.
                match d.test_runner.run(&project.root).await {
                    Ok(results) => {
                        test_run(&results, &mut machine, &mut gates)?;
                        if !matches!(machine.state(), RunState::Checkpointing) {
                            messages.push(ChatMessage::user(format!(
                                "The task is not done yet. {}\nKeep going: make these tests pass without editing them.",
                                describe_results(&results, &task_tests, &earlier_tests)
                            )));
                        }
                    }
                    Err(e) => messages.push(ChatMessage::user(format!("The tests could not be run: {e}"))),
                }
            } else {
                for tc in &response.tool_calls {
                    if machine.state().is_terminal() || matches!(machine.state(), RunState::Checkpointing) {
                        break;
                    }
                    d.events.emit(RunEvent::ToolCall { call_id: tc.id.clone(), tool: tc.name.clone(), args: tc.arguments.clone() });
                    let (ok, reply, files_touched) = if tc.name == RUN_TESTS_TOOL {
                        match d.test_runner.run(&project.root).await {
                            Ok(results) => {
                                test_run(&results, &mut machine, &mut gates)?;
                                (true, describe_results(&results, &task_tests, &earlier_tests), vec![])
                            }
                            Err(e) => (false, format!("The tests could not be run: {e}"), vec![]),
                        }
                    } else {
                        match self.call_tool(tc, &gates, &ctx).await {
                            ToolStep::Done(out) => (true, out.text, out.files_touched),
                            ToolStep::Failed(text) => (false, text, vec![]),
                            ToolStep::Refused(refusal) => {
                                d.events.emit(RunEvent::GateRefused { call_id: Some(tc.id.clone()), refusal: refusal.clone() });
                                (false, refusal.to_string(), vec![])
                            }
                        }
                    };
                    d.events.emit(RunEvent::ToolResult {
                        call_id: tc.id.clone(),
                        ok,
                        output: reply.clone(),
                        files_touched: files_touched.clone(),
                    });
                    messages.push(ChatMessage::tool(tc.id.clone(), reply));
                }
            }

            // Checkpoint the step. It is stable when the green gate says done.
            let stable = matches!(machine.state(), RunState::Checkpointing);
            let step = machine.steps() + 1;
            let checkpoint = self
                .checkpoint(
                    run,
                    CheckpointInput {
                        message: if stable { format!("{prompt}: green") } else { format!("{prompt}: step {step}") },
                        prompt: prompt.clone(),
                        model: response.model.clone().if_empty(&route.model),
                        tests: latest_tests,
                        stable,
                        flag: None,
                        chat_state: chat_json(&messages),
                    },
                )
                .await?;

            if let RunState::Stopped { reason } = machine.state() {
                return Ok(self.finish(RunOutcome::Stopped { reason: reason.clone() }));
            }
            machine.handle(RunEventIn::Checkpointed { stable }).map_err(other)?;
            if stable {
                self.drift_check(&start.id, &checkpoint.id, &requirements).await;
                return Ok(self.finish(RunOutcome::TaskDone { checkpoint }));
            }
            machine.handle(RunEventIn::StepTaken).map_err(other)?;
            if let RunState::Stopped { reason } = machine.state() {
                return Ok(self.finish(RunOutcome::Stopped { reason: reason.clone() }));
            }
        }
    }

    async fn call_tool(&self, tc: &ToolCallRequest, gates: &GateStack, ctx: &ToolContext) -> ToolStep {
        let Some(tool) = self.deps.tools.get(&tc.name) else {
            return ToolStep::Failed(format!("unknown tool {:?}; the tools you can call are listed in the request", tc.name));
        };
        let actions = match tool.actions(&tc.arguments) {
            Ok(a) => a,
            Err(e) => return ToolStep::Failed(e.to_string()),
        };
        let content = tc.arguments.get("content").and_then(|c| c.as_str());
        for action in &actions {
            if let Some(refusal) = gates.check(action, content).refusal() {
                return ToolStep::Refused(refusal.clone());
            }
        }
        match tool.call(tc.arguments.clone(), ctx).await {
            Ok(out) => ToolStep::Done(out),
            Err(ToolError::OutsideRoot(path)) => ToolStep::Refused(Refusal::OutsideRoot { path }),
            Err(e) => ToolStep::Failed(e.to_string()),
        }
    }

    async fn checkpoint(&self, run: &RunId, input: CheckpointInput) -> Result<CheckpointInfo, LoopError> {
        let info = self.deps.checkpointer.checkpoint(run, input).await.map_err(|e| LoopError::Checkpoint(e.to_string()))?;
        self.deps.events.emit(RunEvent::Checkpointed { id: info.id.clone(), stable: info.stable });
        Ok(info)
    }

    /// Flags are reported, never blocking; a failed check is itself a flag.
    async fn drift_check(&self, from: &CheckpointId, to: &CheckpointId, requirements: &[Requirement]) {
        let flags = match self.deps.checkpointer.diff(from, to).await {
            Ok(diff) => match self.deps.drift.check(requirements, &diff).await {
                Ok(report) => report.flags,
                Err(e) => vec![DriftFlag { path: "*".into(), reason: format!("the drift check was inconclusive: {e}") }],
            },
            Err(e) => vec![DriftFlag { path: "*".into(), reason: format!("the drift check was inconclusive: no diff ({e})") }],
        };
        for f in flags {
            self.deps.events.emit(RunEvent::DriftFlagged { path: f.path, reason: f.reason });
        }
    }

    fn finish(&self, outcome: RunOutcome) -> RunOutcome {
        let label = match &outcome {
            RunOutcome::TaskDone { .. } => "task_done".to_owned(),
            RunOutcome::Refused { .. } => "refused".to_owned(),
            RunOutcome::Stopped { reason } => format!("stopped: {}", stop_label(reason)),
            RunOutcome::Blocked { question } => format!("blocked: {question}"),
        };
        self.deps.events.emit(RunEvent::RunFinished { outcome: label });
        outcome
    }
}

enum ToolStep {
    Done(ToolOutput),
    Failed(String),
    Refused(Refusal),
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.trim().is_empty() { fallback.to_owned() } else { self }
    }
}

fn other(e: impl std::fmt::Display) -> LoopError {
    LoopError::Other(e.to_string())
}

fn stop_label(reason: &StopReason) -> String {
    match reason {
        StopReason::Cancelled => "cancelled".into(),
        StopReason::MaxSteps => "max_steps".into(),
        StopReason::TestKeepsFailing { test, attempts } => format!("{test} failed {attempts} times in a row"),
        StopReason::ModelError { message } => format!("model error: {message}"),
        StopReason::TestsPassedBeforeCode { tests } => {
            format!("tests passed before any code was written: {}", tests.iter().map(|t| t.as_str()).collect::<Vec<_>>().join(", "))
        }
        StopReason::Drift { flags } => format!("drift: {} flag(s)", flags.len()),
        StopReason::SpecContradiction { conflicts } => format!("spec contradiction: {} conflict(s)", conflicts.len()),
    }
}

/// The mapped tests of `reqs`, ascending, without repeats.
fn tests_of(project: &Project, reqs: &[ReqId]) -> Vec<TestName> {
    let set: BTreeSet<TestName> = reqs.iter().flat_map(|id| project.test_map.tests_for(*id).iter().cloned()).collect();
    set.into_iter().collect()
}

fn chat_json(messages: &[ChatMessage]) -> serde_json::Value {
    serde_json::to_value(messages).unwrap_or_else(|_| serde_json::Value::Array(vec![]))
}

fn run_tests_spec() -> ToolSpec {
    ToolSpec {
        name: RUN_TESTS_TOOL.to_owned(),
        description: "Run the project's tests and get each test's outcome. Run them before editing source (to see the task's \
                      tests fail) and after every change."
            .to_owned(),
        input_schema: serde_json::json!({"type": "object", "properties": {}}),
    }
}

fn system_prompt(
    project: &Project,
    task: &crate::project::Task,
    mode: Mode,
    requirements: &[Requirement],
    task_tests: &[TestName],
    earlier_tests: &[TestName],
) -> String {
    let mut s =
        format!("You are rizzd, a spec-driven coding agent working in {} mode on the project \"{}\".\n", mode.id(), project.spec.title);
    if let Some(goal) = project.spec.goal.as_deref() {
        s.push_str(&format!("Goal: {}\n", goal.trim()));
    }
    if !project.spec.constraints.is_empty() {
        s.push_str("Constraints:\n");
        for c in &project.spec.constraints {
            s.push_str(&format!("- {c}\n"));
        }
    }
    s.push_str(&format!("\nTask {}: {}\n\nRequirements:\n", task.id, task.title));
    for r in requirements {
        s.push_str(&format!("- {} {}: {}\n", r.id, r.title, r.text));
        if let Some(done) = &r.done_when {
            s.push_str(&format!("  Done when: {done}\n"));
        }
        let tests = project.test_map.tests_for(r.id);
        if !tests.is_empty() {
            let names: Vec<String> = tests.iter().map(|t| t.to_string()).collect();
            s.push_str(&format!("  Tests: {}\n", names.join(", ")));
        }
    }
    if !earlier_tests.is_empty() {
        let names: Vec<String> = earlier_tests.iter().map(|t| t.to_string()).collect();
        s.push_str(&format!("\nTests of finished tasks, which must keep passing: {}\n", names.join(", ")));
    }
    let names: Vec<String> = task_tests.iter().map(|t| t.to_string()).collect();
    s.push_str(&format!(
        "\nRules:\n\
         - Call `{RUN_TESTS_TOOL}` first: source edits are refused until one of this task's tests ({}) has been seen failing.\n\
         - Tests are locked. Never edit, skip or weaken a test to get green; if a test is wrong, say so.\n\
         - Change only what the requirements ask for. Paths are relative to the project root.\n\
         - The task is done when its tests and the tests of finished tasks all pass.\n",
        names.join(", ")
    ));
    s
}

/// What the model is told after a test run.
fn describe_results(results: &TestResults, task_tests: &[TestName], earlier_tests: &[TestName]) -> String {
    let failing = results.failing();
    let mut s = format!("{} passed, {} failed, {} total.", results.passed_count(), failing.len(), results.len());
    for t in &failing {
        match results.outcome(t) {
            Some(TestOutcome::Failed { message: Some(m) }) => s.push_str(&format!("\nFAILED {t}: {m}")),
            _ => s.push_str(&format!("\nFAILED {t}")),
        }
    }
    let missing: Vec<String> =
        task_tests.iter().chain(earlier_tests).filter(|t| results.outcome(t).is_none()).map(|t| t.to_string()).collect();
    if !missing.is_empty() {
        s.push_str(&format!("\nNot run: {}", missing.join(", ")));
    }
    if let StepVerdict::NotDone { failing, .. } = GreenGate::evaluate(task_tests, earlier_tests, results) {
        let still: Vec<String> = failing.iter().map(|t| t.to_string()).collect();
        if !still.is_empty() {
            s.push_str(&format!("\nStill not passing: {}", still.join(", ")));
        }
    } else {
        s.push_str("\nAll of this task's tests and earlier tests pass.");
    }
    s
}
