//! rizzd: wiring and the command line.
//!
//! `Daemon` loads a project and builds the real parts (table router, git
//! checkpointer, command test runner, interactive question broker, MCP hub)
//! behind the `rizzd-core` traits.

pub mod cli;

use async_trait::async_trait;
use rizzd_core::agent::{AgentLoop, LoopDeps, LoopError, ModelDriftChecker, ModelSpecCrossChecker, RunOutcome};
use rizzd_core::change::{ChangeFlow, ChangeProposal};
use rizzd_core::checkpoint::{CheckpointInfo, CheckpointInput, Checkpointer};
use rizzd_core::deviation::{ChangeDrafter, PromptChecker};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::host::{
    HostError, LogChange, ProjectServices, ProposalReceipt, ServiceError, SessionHost, SpecSnapshot, TestReport, TurnEnd,
};
use rizzd_core::ids::{RunId, SessionKey, TaskId};
use rizzd_core::log::{ChangelogEntry, RunLog, promote_to_changelog, today_utc};
use rizzd_core::mode::Mode;
use rizzd_core::model::{ModelProvider, Router};
use rizzd_core::pending::AnswerChecker;
use rizzd_core::project::{Project, ProjectError, ROUTER_PATH, Task, TaskStatus};
use rizzd_core::questions::{
    Answer, InteractiveBroker, ModelClarifier, Question, QuestionBroker, QuestionCard, QuestionError, UserChannel, UserResponse,
};
use rizzd_core::run::StopReason;
use rizzd_core::testmap::requirement_coverage;
use rizzd_core::testrun::{CommandTestRunner, TestRunner};
use rizzd_core::tool::ToolRegistry;
use rizzd_git::GitCheckpointer;
use rizzd_mcp::config::McpConfig;
use rizzd_mcp::hub::McpHub;
use rizzd_models::config::RouterConfig;
use rizzd_models::router::{FixedRouter, TableRouter};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

#[derive(Default, Clone)]
pub struct DaemonOptions {
    /// Use this provider for every route instead of `.rizzcode/router.json`.
    pub provider: Option<Arc<dyn ModelProvider>>,
    /// Where question cards go. Defaults to the terminal.
    pub channel: Option<Arc<dyn UserChannel>>,
    /// `YYYY-MM-DD` for changelog entries. Defaults to today (UTC).
    pub today: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Loop(#[from] LoopError),
    #[error("{0}")]
    Setup(String),
}

pub struct Daemon {
    inner: Arc<Inner>,
}

/// The project's parts, shared by the daemon, its ACP sessions and its MCP
/// services.
struct Inner {
    root: PathBuf,
    /// The project as of the last finished run; each run works on a copy.
    project: Mutex<Project>,
    router: Arc<dyn Router>,
    checkpointer: Arc<dyn Checkpointer>,
    test_runner: Arc<dyn TestRunner>,
    channel: Arc<dyn UserChannel>,
    hub: McpHub,
    today: Option<String>,
    /// One run at a time: runs share the working tree.
    run_lock: tokio::sync::Mutex<()>,
    proposals: Mutex<BTreeMap<String, ChangeFlow>>,
    /// Each ACP session's token for the prompt running in it.
    sessions: Mutex<HashMap<String, CancellationToken>>,
    counter: AtomicU64,
    /// `rizzd run --unattended`: no one answers, so the step limit stops the run (R-221).
    unattended: std::sync::atomic::AtomicBool,
    /// Checks ACP prompts against the spec (R-227); the model checker when unset.
    prompt_checker: Mutex<Option<Arc<dyn PromptChecker>>>,
    /// Drafts spec changes from answers (R-233); the model drafter when unset.
    change_drafter: Mutex<Option<Arc<dyn ChangeDrafter>>>,
    /// Finds what an answer leaves open (R-231); the model checker when unset.
    answer_checker: Mutex<Option<Arc<dyn AnswerChecker>>>,
}

impl Daemon {
    /// Load the project at `root`. A missing spec is `DaemonError::Project`;
    /// a root that is not a git repository is `DaemonError::Setup` naming git.
    pub async fn open(root: &Path, options: DaemonOptions) -> Result<Self, DaemonError> {
        let project = Project::load(root)?;
        let checkpointer = GitCheckpointer::open(root)
            .map_err(|e| DaemonError::Setup(format!("{} is not the root of a git repository: {e}", root.display())))?;
        let router: Arc<dyn Router> = match options.provider {
            Some(provider) => Arc::new(FixedRouter { provider, model: "default".into() }),
            None => load_router(root)?,
        };
        let test_command = &project.config.test_command;
        if test_command.is_empty() {
            return Err(DaemonError::Setup("test_command in .rizzcode/project.json is empty".into()));
        }
        let test_runner = Arc::new(CommandTestRunner::from_command(test_command));
        let mcp = McpConfig::load(root).map_err(|e| DaemonError::Setup(e.to_string()))?;
        let hub = McpHub::start(&mcp).await;
        let inner = Inner {
            root: root.to_path_buf(),
            project: Mutex::new(project),
            router,
            checkpointer: Arc::new(checkpointer),
            test_runner,
            channel: options.channel.unwrap_or_else(|| Arc::new(cli::TerminalChannel)),
            hub,
            today: options.today,
            run_lock: tokio::sync::Mutex::new(()),
            proposals: Mutex::new(BTreeMap::new()),
            sessions: Mutex::new(HashMap::new()),
            counter: AtomicU64::new(0),
            unattended: std::sync::atomic::AtomicBool::new(false),
            prompt_checker: Mutex::new(None),
            change_drafter: Mutex::new(None),
            answer_checker: Mutex::new(None),
        };
        Ok(Self { inner: Arc::new(inner) })
    }

    /// Run one task in Code mode, logging its events to
    /// `rizzcode/log/<run>.jsonl`. On `TaskDone` the task is marked `Done` in
    /// `rizzcode/tasks.json` and its stable checkpoint is promoted into
    /// `CHANGELOG.md` with the task's title as the summary and its
    /// requirements. Any other outcome changes neither file.
    pub async fn run_task(&self, task: &TaskId) -> Result<RunOutcome, DaemonError> {
        self.inner.run(task, Mode::Code, None, CancellationToken::new()).await
    }

    /// Run `next_ready` tasks one after another until none is ready or a run
    /// ends other than `TaskDone`.
    pub async fn run_ready(&self) -> Result<Vec<(TaskId, RunOutcome)>, DaemonError> {
        let mut ran = Vec::new();
        while let Some(task) = self.inner.next_ready() {
            let outcome = self.run_task(&task).await?;
            let done = matches!(outcome, RunOutcome::TaskDone { .. });
            ran.push((task, outcome));
            if !done {
                break;
            }
        }
        Ok(ran)
    }

    pub fn services(&self) -> Arc<dyn ProjectServices> {
        self.inner.clone()
    }

    pub fn host(&self) -> Arc<dyn SessionHost> {
        self.inner.clone()
    }

    /// Run with no one to answer: the step limit stops a run instead of raising a question (R-221).
    pub fn set_unattended(&mut self, unattended: bool) {
        self.inner.unattended.store(unattended, Ordering::Relaxed);
    }

    /// Use `checker` for ACP prompts instead of the model prompt checker (R-227).
    pub fn set_prompt_checker(&mut self, checker: Arc<dyn PromptChecker>) {
        *self.inner.prompt_checker.lock().unwrap_or_else(|e| e.into_inner()) = Some(checker);
    }

    /// Use `drafter` for answered questions instead of the model change drafter (R-233).
    pub fn set_change_drafter(&mut self, drafter: Arc<dyn ChangeDrafter>) {
        *self.inner.change_drafter.lock().unwrap_or_else(|e| e.into_inner()) = Some(drafter);
    }

    /// Use `checker` to find what answers leave open instead of the model answer checker (R-231).
    pub fn set_answer_checker(&mut self, checker: Arc<dyn AnswerChecker>) {
        *self.inner.answer_checker.lock().unwrap_or_else(|e| e.into_inner()) = Some(checker);
    }
}

/// `.rizzcode/router.json`, or a router with no routes when there is none:
/// commands that need no model still work, and a run says what is missing.
fn load_router(root: &Path) -> Result<Arc<dyn Router>, DaemonError> {
    let path = root.join(ROUTER_PATH);
    let router = if path.exists() {
        TableRouter::load(&path)
    } else {
        TableRouter::from_config(RouterConfig { cloud_opt_in: false, providers: BTreeMap::new(), routes: BTreeMap::new() })
    };
    Ok(Arc::new(router.map_err(|e| DaemonError::Setup(format!("{}: {e}", path.display())))?))
}

impl Inner {
    fn project(&self) -> Project {
        self.project.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn next_ready(&self) -> Option<TaskId> {
        self.project.lock().unwrap_or_else(|e| e.into_inner()).tasks.next_ready().map(|t| t.id.clone())
    }

    /// A run ID unique in this project: the task, the time and a counter.
    fn new_run_id(&self, task: &TaskId) -> RunId {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        let task: String = task.as_str().chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        RunId::new(format!("{task}-{nanos:x}-{n}"))
    }

    /// Run one task in `mode`. Events go to the run log and, when given, to
    /// `forward`.
    async fn run(
        &self,
        task_id: &TaskId,
        mode: Mode,
        forward: Option<EventSink>,
        cancel: CancellationToken,
    ) -> Result<RunOutcome, DaemonError> {
        let _one_at_a_time = self.run_lock.lock().await;
        let project = self.project();
        let task: Task = project.tasks.get(task_id).cloned().ok_or_else(|| LoopError::UnknownTask(task_id.clone()))?;
        let run = self.new_run_id(task_id);
        let log = RunLog::open(&self.root, &run).map_err(|e| DaemonError::Setup(format!("run log: {e}")))?;

        let (events, mut rx) = EventSink::channel();
        let writer = tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                if let Err(e) = log.append(&event) {
                    eprintln!("rizzd: could not write {}: {e}", log.path().display());
                }
                if let Some(out) = &forward {
                    out.emit(event);
                }
            }
        });

        let mut tools = ToolRegistry::with_file_tools();
        for tool in self.hub.tools() {
            if let Err(e) = tools.register(tool) {
                eprintln!("rizzd: {e}");
            }
        }
        let clarifier = Arc::new(ModelClarifier { router: self.router.clone() });
        let questions = InteractiveBroker::new(self.channel.clone(), clarifier, events.clone());
        let deps = LoopDeps {
            project: Arc::new(project),
            router: self.router.clone(),
            tools,
            test_runner: self.test_runner.clone(),
            checkpointer: self.checkpointer.clone(),
            questions: Arc::new(questions),
            drift: Arc::new(ModelDriftChecker { router: self.router.clone() }),
            spec_check: Arc::new(ModelSpecCrossChecker { router: self.router.clone() }),
            events,
        };
        // The loop and its event sinks drop at the end of this statement, so
        // the writer sees the channel close once every event is out.
        let outcome = AgentLoop::new(deps).run_task(&run, task_id, mode, cancel).await;
        let _ = writer.await;
        let outcome = outcome?;

        if mode == Mode::Code
            && let RunOutcome::TaskDone { checkpoint } = &outcome
        {
            self.record_done(&task, checkpoint)?;
        }
        Ok(outcome)
    }

    /// Mark the task done in `rizzcode/tasks.json` and put its stable
    /// checkpoint in the changelog.
    fn record_done(&self, task: &Task, checkpoint: &CheckpointInfo) -> Result<(), DaemonError> {
        {
            let mut project = self.project.lock().unwrap_or_else(|e| e.into_inner());
            project.tasks.set_status(&task.id, TaskStatus::Done)?;
            project.save_tasks()?;
        }
        let entry = ChangelogEntry {
            date: self.today.clone().unwrap_or_else(today_utc),
            summary: task.title.clone(),
            requirements: task.requirements.clone(),
        };
        promote_to_changelog(&self.root, checkpoint, &entry).map_err(|e| DaemonError::Setup(format!("CHANGELOG.md: {e}")))
    }

    /// The task a prompt names (`T-001`), else the next ready one.
    fn task_for_prompt(&self, text: &str) -> Option<TaskId> {
        let project = self.project.lock().unwrap_or_else(|e| e.into_inner());
        let named = text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .map(|word| TaskId::new(word.to_ascii_uppercase()))
            .find(|id| project.tasks.get(id).is_some());
        named.or_else(|| project.tasks.next_ready().map(|t| t.id.clone()))
    }
}

fn failed(e: impl std::fmt::Display) -> ServiceError {
    ServiceError::Failed(e.to_string())
}

#[async_trait]
impl ProjectServices for Inner {
    async fn get_spec(&self) -> Result<SpecSnapshot, ServiceError> {
        let project = self.project.lock().unwrap_or_else(|e| e.into_inner());
        Ok(SpecSnapshot { revision: project.spec.revision, text: project.spec_text.clone() })
    }

    async fn propose_change(&self, proposal: ChangeProposal) -> Result<ProposalReceipt, ServiceError> {
        let mut proposals = self.proposals.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("chg-{}", proposals.len() + 1);
        let flow = ChangeFlow::propose(ChangeProposal { id: id.clone(), ..proposal })?;
        let status = flow.status();
        proposals.insert(id.clone(), flow);
        Ok(ProposalReceipt { id, status })
    }

    async fn list_tasks(&self) -> Result<Vec<Task>, ServiceError> {
        Ok(self.project.lock().unwrap_or_else(|e| e.into_inner()).tasks.tasks.clone())
    }

    async fn run_tests(&self) -> Result<TestReport, ServiceError> {
        let results = self.test_runner.run(&self.root).await.map_err(failed)?;
        let project = self.project();
        let coverage = requirement_coverage(&project.spec, &project.test_map, &results);
        Ok(TestReport { results, coverage })
    }

    async fn checkpoint(&self, message: String) -> Result<CheckpointInfo, ServiceError> {
        let input = CheckpointInput {
            message,
            prompt: String::new(),
            model: "external".into(),
            tests: None,
            stable: false,
            flag: None,
            chat_state: serde_json::json!([]),
        };
        self.checkpointer.checkpoint(&RunId::new("external"), input).await.map_err(failed)
    }

    async fn ask_user(&self, question: Question) -> Result<Answer, ServiceError> {
        let clarifier = Arc::new(ModelClarifier { router: self.router.clone() });
        let broker = InteractiveBroker::new(self.channel.clone(), clarifier, EventSink::discard());
        broker.ask(question).await.map_err(failed)
    }

    /// Changes an outside agent reports go to `rizzcode/log/changes.md`; only
    /// stable checkpoints go in the changelog.
    async fn log_change(&self, change: LogChange) -> Result<(), ServiceError> {
        use std::io::Write;
        let dir = self.root.join("rizzcode").join("log");
        std::fs::create_dir_all(&dir).map_err(failed)?;
        let ids: Vec<String> = change.requirements.iter().map(ToString::to_string).collect();
        let date = self.today.clone().unwrap_or_else(today_utc);
        let line = format!("- {date} {} ({})\n", change.summary.replace('\n', " "), ids.join(", "));
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("changes.md")).map_err(failed)?;
        file.write_all(line.as_bytes()).map_err(failed)
    }
}

#[async_trait]
impl SessionHost for Inner {
    async fn new_session(&self, _cwd: PathBuf) -> Result<SessionKey, HostError> {
        let key = format!("s-{}", self.counter.fetch_add(1, Ordering::Relaxed));
        self.sessions.lock().unwrap_or_else(|e| e.into_inner()).insert(key.clone(), CancellationToken::new());
        Ok(SessionKey::new(key))
    }

    /// Run the task the prompt names, or the next ready task, in `mode`.
    async fn prompt(&self, session: &SessionKey, mode: Mode, text: String, events: EventSink) -> Result<TurnEnd, HostError> {
        let cancel = {
            let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            let token = sessions.get_mut(session.as_str()).ok_or_else(|| HostError::UnknownSession(session.clone()))?;
            *token = CancellationToken::new();
            token.clone()
        };
        let Some(task) = self.task_for_prompt(&text) else {
            events.emit(RunEvent::Message { text: "No task is ready: every task is done or waits on another.".into() });
            return Ok(TurnEnd::Completed);
        };
        let outcome = self.run(&task, mode, Some(events), cancel).await.map_err(|e| HostError::Failed(e.to_string()))?;
        Ok(match outcome {
            RunOutcome::TaskDone { .. } => TurnEnd::Completed,
            RunOutcome::Refused { refusal } => TurnEnd::Refused { refusal },
            RunOutcome::Stopped { reason: StopReason::Cancelled } => TurnEnd::Cancelled,
            RunOutcome::Stopped { .. } => TurnEnd::Completed,
            // Questions over ACP (R-226): scaffold, implemented after the r4 lock.
            RunOutcome::Blocked { question } => TurnEnd::NeedsUser { question },
        })
    }

    async fn cancel(&self, session: &SessionKey) {
        if let Some(token) = self.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(session.as_str()) {
            token.cancel();
        }
    }
}

/// A channel for when no one can answer, such as when stdin carries a
/// protocol: every question fails with `NoUser`.
pub struct NoUserChannel;

#[async_trait]
impl UserChannel for NoUserChannel {
    async fn present(&self, _card: QuestionCard) -> Result<UserResponse, QuestionError> {
        Err(QuestionError::NoUser)
    }
}
