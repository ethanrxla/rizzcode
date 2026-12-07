//! The agent loop: R-080..R-099, and what r4 adds to it: R-079, R-218, R-219, R-225, R-243, R-245, R-250, R-255, R-257, R-258.

mod support;

use async_trait::async_trait;
use rizzd_core::agent::{
    AgentLoop, DriftChecker, DriftFlag, DriftReport, LoopDeps, LoopError, ModelDriftChecker, RunOutcome, SpecConflict,
};
use rizzd_core::comments::{AnchoredComment, CommentAction};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::gates::Refusal;
use rizzd_core::guard::TestLock;
use rizzd_core::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
use rizzd_core::mode::{Action, Mode};
use rizzd_core::model::{ProviderError, Role, ToolSpec};
use rizzd_core::paths::PathPolicy;
use rizzd_core::pending::{QuestionAnswer, QuestionKind, QuestionStore};
use rizzd_core::permissions::PermissionMode;
use rizzd_core::project::{Project, ProjectConfig, Task, TaskList, TaskStatus};
use rizzd_core::questions::QuestionBroker;
use rizzd_core::results::TestResults;
use rizzd_core::run::StopReason;
use rizzd_core::spec::{MasterSpec, Requirement};
use rizzd_core::testmap::TestMap;
use rizzd_core::tool::{Effect, Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use support::*;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_util::sync::CancellationToken;

const R001_TEXT: &str = "When the user runs `wc count <text>`, the system shall print the number of words.";
const TEST_FILE: &str = "rizzcode/tests/test_wc.py";
const TEST_FILE_CONTENT: &str = "from wc import count\n\ndef test_r001_counts():\n    assert count('a b c') == 3\n";

fn t(n: &str) -> TestName {
    TestName::new(n)
}

fn requirement(n: u32, title: &str, text: &str) -> Requirement {
    Requirement { id: ReqId::new(n), title: title.into(), text: text.into(), done_when: Some("it works".into()) }
}

fn task(id: &str, req: u32, deps: &[&str], status: TaskStatus) -> Task {
    Task {
        id: TaskId::new(id),
        title: format!("Task {id}"),
        requirements: vec![ReqId::new(req)],
        depends_on: deps.iter().map(|d| TaskId::new(*d)).collect(),
        status,
    }
}

struct Rig {
    dir: tempfile::TempDir,
    provider: Arc<ScriptedProvider>,
    tests: Arc<ScriptedTests>,
    checkpoints: Arc<MemCheckpointer>,
    drift: Arc<FakeDrift>,
    cross: Arc<FakeCrossCheck>,
    events: UnboundedReceiver<RunEvent>,
    agent: AgentLoop,
}

impl Rig {
    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    fn drain(&mut self) -> Vec<RunEvent> {
        let mut out = vec![];
        while let Ok(e) = self.events.try_recv() {
            out.push(e);
        }
        out
    }

    async fn run(&self, task: &str, mode: Mode) -> Result<RunOutcome, LoopError> {
        self.agent.run_task(&RunId::new("run-1"), &TaskId::new(task), mode, CancellationToken::new()).await
    }

    /// Tool-role messages the model was sent for `call_id`, across all requests.
    fn tool_replies(&self, call_id: &str) -> Vec<String> {
        let reqs = self.provider.requests.lock().unwrap();
        let mut out = vec![];
        if let Some(last) = reqs.last() {
            for m in &last.messages {
                if m.role == Role::Tool && m.tool_call_id.as_deref() == Some(call_id) {
                    out.push(m.content.clone());
                }
            }
        }
        out
    }
}

struct Opts {
    lock: bool,
    t1_done: bool,
    max_steps: u32,
    max_failures: u32,
    permission_mode: PermissionMode,
    questions: QuestionStore,
    broker: Option<Arc<dyn QuestionBroker>>,
    conflicts: Vec<SpecConflict>,
    extra_tools: Vec<Arc<dyn Tool>>,
    files: Vec<(&'static str, String)>,
    comments: Vec<AnchoredComment>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            lock: true,
            t1_done: false,
            max_steps: 10,
            max_failures: 2,
            permission_mode: PermissionMode::Auto,
            questions: QuestionStore::default(),
            broker: None,
            conflicts: vec![],
            extra_tools: vec![],
            files: vec![],
            comments: vec![],
        }
    }
}

fn rig(script: Vec<Result<rizzd_core::model::ChatResponse, ProviderError>>, test_script: Vec<TestResults>, opts: Opts) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("rizzcode/tests")).unwrap();
    std::fs::write(root.join(TEST_FILE), TEST_FILE_CONTENT).unwrap();
    for (rel, text) in &opts.files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    let spec = MasterSpec {
        title: "Wordcount".into(),
        revision: 1,
        goal: Some("Count words.".into()),
        constraints: vec!["Standard library only".into()],
        requirements: vec![
            requirement(1, "Count words", R001_TEXT),
            requirement(2, "Characters", "When the user passes --chars, the system shall print the number of characters."),
            requirement(3, "Untested", "When asked, the system shall do a thing nobody tested."),
        ],
    };
    let mut reqs = BTreeMap::new();
    reqs.insert(ReqId::new(1), vec![t("test_r001_counts")]);
    reqs.insert(ReqId::new(2), vec![t("test_r002_chars")]);
    let t1 = if opts.t1_done { TaskStatus::Done } else { TaskStatus::Todo };
    let lock = opts.lock.then(|| {
        let mut files = BTreeMap::new();
        files.insert(TEST_FILE.to_owned(), "0".repeat(64));
        TestLock { spec_revision: 1, files }
    });
    let project = Project {
        root: root.to_path_buf(),
        spec_text: String::new(),
        spec,
        test_map: TestMap { spec_revision: 1, requirements: reqs },
        tasks: TaskList {
            tasks: vec![task("T-001", 1, &[], t1), task("T-002", 2, &["T-001"], TaskStatus::Todo), task("T-003", 3, &[], TaskStatus::Todo)],
        },
        config: ProjectConfig {
            test_command: vec!["unused".into()],
            max_steps: opts.max_steps,
            max_consecutive_failures: opts.max_failures,
            permission_mode: opts.permission_mode,
        },
        lock,
        paths: PathPolicy::default(),
        questions: opts.questions,
    };

    let provider = ScriptedProvider::new(script);
    let tests = ScriptedTests::new(test_script);
    let checkpoints = MemCheckpointer::new();
    let drift = Arc::new(FakeDrift::default());
    let cross = Arc::new(FakeCrossCheck::default());
    *cross.conflicts.lock().unwrap() = opts.conflicts;
    let mut tools = ToolRegistry::with_file_tools();
    for tool in opts.extra_tools {
        tools.register(tool).unwrap();
    }
    let (sink, events) = EventSink::channel();
    let agent = AgentLoop::new(LoopDeps {
        project: Arc::new(project),
        router: Arc::new(FakeRouter(provider.clone())),
        tools,
        test_runner: tests.clone(),
        checkpointer: checkpoints.clone(),
        questions: opts.broker.unwrap_or_else(|| Arc::new(NoUser)),
        drift: drift.clone(),
        spec_check: cross.clone(),
        events: sink,
    })
    .with_comments(opts.comments);
    Rig { dir, provider, tests, checkpoints, drift, cross, events, agent }
}

fn fail1() -> TestResults {
    results(&[("test_r001_counts", false)])
}

fn pass1() -> TestResults {
    results(&[("test_r001_counts", true)])
}

const WC: &str = "def count(s):\n    return len(s.split())\n";

fn happy_script() -> Vec<Result<rizzd_core::model::ChatResponse, ProviderError>> {
    vec![
        call("c1", "run_tests", json!({})),
        call("c2", "write_file", json!({"path": "wc.py", "content": WC})),
        call("c3", "run_tests", json!({})),
    ]
}

#[tokio::test]
async fn test_r080_refuses_a_task_the_spec_gate_rejects() {
    let mut r = rig(vec![], vec![], Opts::default());
    let outcome = r.run("T-003", Mode::Code).await.unwrap();
    assert_eq!(outcome, RunOutcome::Refused { refusal: Refusal::NoTests { id: ReqId::new(3) } });
    assert_eq!(r.provider.calls(), 0, "the model is never asked");
    let events = r.drain();
    assert!(events.contains(&RunEvent::GateRefused { call_id: None, refusal: Refusal::NoTests { id: ReqId::new(3) } }));
}

#[tokio::test]
async fn test_r081_unknown_task_is_an_error() {
    let r = rig(vec![], vec![], Opts::default());
    assert_eq!(r.run("T-404", Mode::Code).await, Err(LoopError::UnknownTask(TaskId::new("T-404"))));
}

#[tokio::test]
async fn test_r082_prompts_the_model_with_requirements_tests_and_tools() {
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    r.run("T-001", Mode::Code).await.unwrap();
    let reqs = r.provider.requests.lock().unwrap();
    let first = &reqs[0];
    assert_eq!(first.model, "fake-model");
    assert_eq!(first.messages[0].role, Role::System);
    let system = &first.messages[0].content;
    for needle in ["R-001", R001_TEXT, "test_r001_counts"] {
        assert!(system.contains(needle), "system prompt should contain {needle:?}");
    }
    let names: Vec<&str> = first.tools.iter().map(|t| t.name.as_str()).collect();
    for tool in ["run_tests", "read_file", "write_file", "list_dir"] {
        assert!(names.contains(&tool), "{tool} offered");
    }
}

#[tokio::test]
async fn test_r083_refuses_source_edits_before_red_and_tells_the_model() {
    let script = vec![call("c1", "write_file", json!({"path": "wc.py", "content": WC}))];
    let mut r = rig(script, vec![fail1()], Opts::default());
    r.run("T-001", Mode::Code).await.unwrap();
    assert!(!r.path("wc.py").exists(), "the refused write never happened");
    let replies = r.tool_replies("c1");
    assert_eq!(replies.len(), 1);
    assert!(replies[0].contains(&Refusal::NoRedTest.to_string()), "{replies:?}");
    let events = r.drain();
    assert!(events.contains(&RunEvent::GateRefused { call_id: Some("c1".into()), refusal: Refusal::NoRedTest }));
    assert!(!events.iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
}

#[tokio::test]
async fn test_r084_run_tests_is_handled_by_the_loop() {
    let script = vec![call("c1", "run_tests", json!({}))];
    let mut r = rig(script, vec![fail1()], Opts::default());
    r.run("T-001", Mode::Code).await.unwrap();
    assert!(r.tests.runs() >= 1);
    let replies = r.tool_replies("c1");
    assert!(replies.iter().any(|t| t.contains("test_r001_counts")), "{replies:?}");
    let events = r.drain();
    assert!(events.contains(&RunEvent::TestsRan { passed: 0, failed: 1, failing: vec![t("test_r001_counts")] }));
}

#[tokio::test]
async fn test_r085_happy_path_ends_with_a_stable_checkpoint() {
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    match outcome {
        RunOutcome::TaskDone { checkpoint } => assert!(checkpoint.stable),
        other => panic!("expected TaskDone, got {other:?}"),
    }
    assert_eq!(std::fs::read_to_string(r.path("wc.py")).unwrap(), WC);
    assert_eq!(r.tests.runs(), 2);
    assert_eq!(r.provider.calls(), 3, "the loop stops as soon as the task is green");
    let inputs = r.checkpoints.inputs();
    assert!(inputs.last().unwrap().stable);
    assert!(inputs[..inputs.len() - 1].iter().all(|i| !i.stable));
}

#[tokio::test]
async fn test_r086_checkpoints_at_run_start_and_after_every_step() {
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    r.run("T-001", Mode::Code).await.unwrap();
    let inputs = r.checkpoints.inputs();
    assert_eq!(inputs.len(), r.provider.calls() + 2, "run start, one per step, and the stable one");
    assert!(!inputs[0].stable);
    let last = inputs.last().unwrap();
    assert_eq!(last.model, "fake-model");
    assert_eq!(last.tests, Some((1, 1)));
    let chat = last.chat_state.as_array().expect("chat state is the message list");
    assert!(!chat.is_empty());
}

#[tokio::test]
async fn test_r087_events_trace_every_step() {
    let mut r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    r.run("T-001", Mode::Code).await.unwrap();
    let events = r.drain();
    assert_eq!(events.first(), Some(&RunEvent::RunStarted { run: RunId::new("run-1"), task: TaskId::new("T-001"), mode: Mode::Code }));
    assert!(matches!(events.last(), Some(RunEvent::RunFinished { .. })));
    assert!(events.contains(&RunEvent::Reasoning { text: "thinking about run_tests".into() }));
    let call_at = events
        .iter()
        .position(|e| matches!(e, RunEvent::ToolCall { call_id, tool, .. } if call_id == "c2" && tool == "write_file"))
        .expect("ToolCall c2");
    let result_at = events
        .iter()
        .position(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, files_touched, .. } if call_id == "c2" && files_touched == &vec![PathBuf::from("wc.py")]))
        .expect("ToolResult c2");
    assert!(call_at < result_at);
    assert!(events.iter().any(|e| matches!(e, RunEvent::Checkpointed { stable: true, .. })));
}

#[tokio::test]
async fn test_r088_unknown_tools_are_reported_not_run() {
    let script = vec![call("c1", "rm_rf", json!({"path": "/"}))];
    let mut r = rig(script, vec![fail1()], Opts::default());
    r.run("T-001", Mode::Code).await.unwrap();
    let replies = r.tool_replies("c1");
    assert!(replies.iter().any(|t| t.contains("unknown tool")), "{replies:?}");
    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: false, .. } if call_id == "c1")));
}

#[tokio::test]
async fn test_r089_stops_when_a_test_keeps_failing() {
    let script = vec![
        call("c1", "run_tests", json!({})),
        call("c2", "write_file", json!({"path": "wc.py", "content": "def count(s): return 0\n"})),
        call("c3", "run_tests", json!({})),
        call("c4", "write_file", json!({"path": "wc.py", "content": "def count(s): return 1\n"})),
        call("c5", "run_tests", json!({})),
        call("c6", "run_tests", json!({})),
    ];
    let r = rig(script, vec![fail1()], Opts::default());
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::TestKeepsFailing { test: t("test_r001_counts"), attempts: 2 } });
    assert!(r.checkpoints.inputs().iter().all(|i| !i.stable));
}

#[tokio::test]
async fn test_r090_stops_at_the_step_limit() {
    let script = (0..12).map(|i| call(&format!("c{i}"), "list_dir", json!({"path": "."}))).collect();
    let r = rig(script, vec![], Opts::default());
    assert_eq!(r.run("T-001", Mode::Code).await.unwrap(), RunOutcome::Stopped { reason: StopReason::MaxSteps });
    assert_eq!(r.provider.calls(), 10);
}

#[tokio::test]
async fn test_r091_cancel_stops_before_the_next_step() {
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    let token = CancellationToken::new();
    token.cancel();
    let outcome = r.agent.run_task(&RunId::new("run-1"), &TaskId::new("T-001"), Mode::Code, token).await.unwrap();
    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::Cancelled });
    assert_eq!(r.provider.calls(), 0);
}

#[tokio::test]
async fn test_r092_earlier_tasks_tests_must_stay_green() {
    let script = vec![
        call("c1", "run_tests", json!({})),
        call("c2", "write_file", json!({"path": "wc.py", "content": "broken"})),
        call("c3", "run_tests", json!({})),
        call("c4", "write_file", json!({"path": "wc.py", "content": WC})),
        call("c5", "run_tests", json!({})),
    ];
    let tests = vec![
        results(&[("test_r002_chars", false), ("test_r001_counts", true)]),
        results(&[("test_r002_chars", true), ("test_r001_counts", false)]),
        results(&[("test_r002_chars", true), ("test_r001_counts", true)]),
    ];
    let r = rig(script, tests, Opts { t1_done: true, ..Opts::default() });
    let outcome = r.run("T-002", Mode::Code).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
    let inputs = r.checkpoints.inputs();
    assert_eq!(inputs.iter().filter(|i| i.stable).count(), 1);
    assert!(inputs.last().unwrap().stable);
    assert_eq!(r.provider.calls(), 5);
}

#[tokio::test]
async fn test_r093_a_reply_without_tool_calls_makes_the_loop_run_the_tests() {
    let script = vec![
        call("c1", "run_tests", json!({})),
        call("c2", "write_file", json!({"path": "wc.py", "content": WC})),
        Ok(say("I think it's done")),
    ];
    let r = rig(script, vec![fail1(), pass1()], Opts::default());
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
    assert_eq!(r.tests.runs(), 2);
    assert_eq!(r.provider.calls(), 3);
}

#[tokio::test]
async fn test_r093_failing_tests_after_a_plain_reply_go_back_to_the_model() {
    let script = vec![
        call("c1", "run_tests", json!({})),
        call("c2", "write_file", json!({"path": "wc.py", "content": "wrong"})),
        Ok(say("done")),
        call("c4", "write_file", json!({"path": "wc.py", "content": WC})),
        call("c5", "run_tests", json!({})),
    ];
    let r = rig(script, vec![fail1(), fail1(), pass1()], Opts { max_failures: 3, ..Opts::default() });
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
    let reqs = r.provider.requests.lock().unwrap();
    let fourth = &reqs[3];
    let told = fourth.messages.iter().any(|m| m.role == Role::User && m.content.contains("test_r001_counts"));
    assert!(told, "the model is told which tests still fail");
}

#[tokio::test]
async fn test_r094_review_mode_cannot_edit_source() {
    let script = vec![call("c1", "run_tests", json!({})), call("c2", "write_file", json!({"path": "wc.py", "content": WC}))];
    let mut r = rig(script, vec![fail1()], Opts::default());
    r.run("T-001", Mode::Review).await.unwrap();
    assert!(!r.path("wc.py").exists());
    assert!(r.drain().iter().any(|e| matches!(
        e,
        RunEvent::GateRefused { call_id: Some(id), refusal: Refusal::ModeForbids { mode: Mode::Review, .. } } if id == "c2"
    )));
}

#[tokio::test]
async fn test_r095_runs_the_drift_check_on_the_green_diff() {
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    *r.checkpoints.diff_text.lock().unwrap() = "diff --git a/wc.py b/wc.py\n+def count(s):\n".into();
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "no flag, no block: {outcome:?}");
    let calls = r.drift.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0.iter().map(|q| q.id).collect::<Vec<_>>(), vec![ReqId::new(1)]);
    assert!(calls[0].1.contains("+def count(s):"));
    let asked = r.checkpoints.diffs_asked.lock().unwrap().clone();
    let inputs = r.checkpoints.inputs();
    let green = format!("cp-{}", inputs.len() - 1);
    assert_eq!(asked, vec![(CheckpointId::new("cp-1"), CheckpointId::new(green))], "diff from run start to the green step");
    assert!(!inputs[inputs.len() - 2].stable, "the green step is checked before anything is stable");
    assert!(inputs.last().unwrap().stable);
}

#[tokio::test]
async fn test_r095_drift_flags_block_the_stable_checkpoint() {
    let mut r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    *r.checkpoints.diff_text.lock().unwrap() = "diff --git a/wc.py b/wc.py\n+def count(s):\n".into();
    let flag = DriftFlag { path: "wc.py".into(), reason: "prints debug output".into() };
    *r.drift.report.lock().unwrap() = DriftReport { flags: vec![flag.clone()] };
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::Drift { flags: vec![flag] } });
    assert!(r.checkpoints.inputs().iter().all(|i| !i.stable), "drift leaves no stable checkpoint");
    assert_eq!(r.drift.calls.lock().unwrap().len(), 1);
    assert!(r.drain().contains(&RunEvent::DriftFlagged { path: "wc.py".into(), reason: "prints debug output".into() }));
}

#[tokio::test]
async fn test_r096_model_drift_checker_parses_flags() {
    let reply = r#"{"flags": [{"path": "wc.py", "reason": "adds a --verbose flag nobody asked for"}]}"#;
    let provider = ScriptedProvider::new(vec![Ok(say(reply))]);
    let checker = ModelDriftChecker { router: Arc::new(FakeRouter(provider.clone())) };
    let reqs = vec![requirement(1, "Count words", R001_TEXT)];
    let report = checker.check(&reqs, "+    if verbose: print(s)\n").await.unwrap();
    assert_eq!(report.flags, vec![DriftFlag { path: "wc.py".into(), reason: "adds a --verbose flag nobody asked for".into() }]);
    let sent = provider.requests.lock().unwrap()[0].messages.iter().map(|m| m.content.clone()).collect::<String>();
    assert!(sent.contains(R001_TEXT) && sent.contains("if verbose: print(s)"));
    assert!(provider.requests.lock().unwrap()[0].tools.is_empty(), "a drift check offers the model no tools");
}

#[tokio::test]
async fn test_r096_model_drift_checker_never_passes_silently() {
    let provider = ScriptedProvider::new(vec![Ok(say("Looks fine to me!"))]);
    let checker = ModelDriftChecker { router: Arc::new(FakeRouter(provider)) };
    let report = checker.check(&[requirement(1, "Count words", R001_TEXT)], "+x\n").await.unwrap();
    assert_eq!(report.flags.len(), 1);
    assert_eq!(report.flags[0].path, "*");
    assert!(report.flags[0].reason.contains("inconclusive"));
}

async fn try_to_edit_locked_test(lock: bool) {
    let script = vec![
        call("c1", "run_tests", json!({})),
        call("c2", "write_file", json!({"path": TEST_FILE, "content": "def test_r001_counts():\n    pass\n"})),
    ];
    let mut r = rig(script, vec![fail1()], Opts { lock, ..Opts::default() });
    r.run("T-001", Mode::Code).await.unwrap();
    assert_eq!(std::fs::read_to_string(r.path(TEST_FILE)).unwrap(), TEST_FILE_CONTENT);
    let events = r.drain();
    assert!(events.contains(&RunEvent::GateRefused {
        call_id: Some("c2".into()),
        refusal: Refusal::TestProtected { path: PathBuf::from(TEST_FILE) },
    }));
    let warning = events
        .iter()
        .position(|e| matches!(e, RunEvent::Warning { text } if text.contains("no test lock") && text.contains("rizzd tests lock")));
    if lock {
        assert!(!events.iter().any(|e| matches!(e, RunEvent::Warning { .. })), "{events:?}");
    } else {
        let first_call = events.iter().position(|e| matches!(e, RunEvent::ToolCall { .. })).unwrap();
        assert!(warning.expect("a warning that there is no test lock") < first_call);
    }
}

#[tokio::test]
async fn test_r097_locked_tests_cannot_be_edited() {
    try_to_edit_locked_test(true).await;
}

#[tokio::test]
async fn test_r098_without_a_lock_existing_tests_are_locked_at_run_start() {
    try_to_edit_locked_test(false).await;
}

#[tokio::test]
async fn test_r099_model_errors_stop_the_run() {
    let r = rig(vec![Err(ProviderError::Transport("connection refused".into()))], vec![], Opts::default());
    match r.run("T-001", Mode::Code).await.unwrap() {
        RunOutcome::Stopped { reason: StopReason::ModelError { message } } => assert!(message.contains("connection refused")),
        other => panic!("expected ModelError, got {other:?}"),
    }
}

// ---------------------------------------------------------------- r4

#[tokio::test]
async fn test_r079_the_step_limit_comes_from_the_project() {
    let script = (0..5).map(|i| call(&format!("c{i}"), "list_dir", json!({"path": "."}))).collect();
    let r = rig(script, vec![], Opts { max_steps: 2, ..Opts::default() });
    assert_eq!(r.run("T-001", Mode::Code).await.unwrap(), RunOutcome::Stopped { reason: StopReason::MaxSteps });
    assert_eq!(r.provider.calls(), 2);
}

#[tokio::test]
async fn test_r218_tests_that_pass_before_any_code_stop_the_run() {
    let r = rig(vec![call("c1", "run_tests", json!({}))], vec![pass1()], Opts::default());
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::TestsPassedBeforeCode { tests: vec![t("test_r001_counts")] } });
    assert_eq!(r.provider.calls(), 1);
    assert!(r.checkpoints.inputs().iter().all(|i| !i.stable));
    assert!(r.drift.calls.lock().unwrap().is_empty(), "no drift check without code");
}

#[tokio::test]
async fn test_r218_a_plain_done_before_any_code_is_caught_too() {
    let r = rig(vec![Ok(say("done"))], vec![pass1()], Opts::default());
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::TestsPassedBeforeCode { tests: vec![t("test_r001_counts")] } });
    assert!(r.checkpoints.inputs().iter().all(|i| !i.stable));
}

fn conflict(contradiction: bool) -> SpecConflict {
    SpecConflict {
        requirement: ReqId::new(1),
        with: Some(ReqId::new(2)),
        reason: "R-002 also counts characters as words".into(),
        contradiction,
    }
}

#[tokio::test]
async fn test_r219_a_warning_conflict_is_reported_and_the_run_goes_on() {
    let mut r = rig(happy_script(), vec![fail1(), pass1()], Opts { conflicts: vec![conflict(false)], ..Opts::default() });
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
    assert_eq!(*r.cross.calls.lock().unwrap(), vec![(vec![ReqId::new(1)], vec![ReqId::new(2), ReqId::new(3)])]);
    assert!(r.drain().contains(&RunEvent::SpecConflict {
        requirement: ReqId::new(1),
        with: Some(ReqId::new(2)),
        reason: "R-002 also counts characters as words".into(),
        contradiction: false,
    }));
}

#[tokio::test]
async fn test_r219_a_contradiction_stops_the_run_before_the_model() {
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts { conflicts: vec![conflict(true)], ..Opts::default() });
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::SpecContradiction { conflicts: vec![conflict(true)] } });
    assert_eq!(r.provider.calls(), 0);
}

#[tokio::test]
async fn test_r219_an_accepted_contradiction_no_longer_stops_the_task() {
    let mut questions = QuestionStore::default();
    let id = questions.add(Some(TaskId::new("T-001")), QuestionKind::SpecConflict, "R-001 contradicts R-002".into(), None);
    questions.answer(&id, QuestionAnswer::Pick(0)).unwrap();
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts { conflicts: vec![conflict(true)], questions, ..Opts::default() });
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
}

#[tokio::test]
async fn test_r219_plan_and_review_runs_skip_the_cross_check() {
    let r = rig(vec![Ok(say("looked"))], vec![fail1()], Opts { conflicts: vec![conflict(true)], ..Opts::default() });
    r.run("T-001", Mode::Review).await.unwrap();
    assert!(r.cross.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn test_r225_the_next_run_sees_the_answered_questions() {
    let mut questions = QuestionStore::default();
    questions.add(Some(TaskId::new("T-002")), QuestionKind::StepLimit, "not this task".into(), None);
    questions.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "not answered".into(), None);
    let id = questions.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "T-001 used its 10 steps without finishing.".into(), None);
    assert_eq!(id, "Q-3");
    questions.answer(&id, QuestionAnswer::Text("Keep going, and skip the README".into())).unwrap();
    let r = rig(happy_script(), vec![fail1(), pass1()], Opts { questions, ..Opts::default() });
    r.run("T-001", Mode::Code).await.unwrap();
    let reqs = r.provider.requests.lock().unwrap();
    let first = &reqs[0].messages[0].content;
    for needle in ["Q-3", "T-001 used its 10 steps without finishing.", "Keep going, and skip the README"] {
        assert!(first.contains(needle), "the first message should hold {needle:?}");
    }
    assert!(!first.contains("not this task") && !first.contains("not answered"));
}

const WC_START: &str = "def count(s):\n    return 0\n";

#[tokio::test]
async fn test_r243_manual_mode_asks_before_every_read() {
    let script = vec![call("c1", "read_file", json!({"path": "wc.py"}))];
    let broker = ScriptedBroker::new(&["Reject"]);
    let opts = Opts {
        permission_mode: PermissionMode::Manual,
        broker: Some(broker.clone()),
        files: vec![("wc.py", WC_START.into())],
        ..Opts::default()
    };
    let mut r = rig(script, vec![fail1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    let replies = r.tool_replies("c1");
    assert!(replies.iter().any(|t| t.contains("did not allow")), "{replies:?}");
    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: false, .. } if call_id == "c1")));

    let broker = ScriptedBroker::new(&["Allow once"]);
    let opts = Opts {
        permission_mode: PermissionMode::Manual,
        broker: Some(broker.clone()),
        files: vec![("wc.py", WC_START.into())],
        ..Opts::default()
    };
    let mut r = rig(vec![call("c1", "read_file", json!({"path": "wc.py"}))], vec![fail1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
    let asked = broker.asked();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].text.contains("read wc.py"), "{:?}", asked[0]);
    assert_eq!(asked[0].options, vec!["Allow once".to_owned(), "Always allow".to_owned(), "Reject".to_owned()]);
}

/// An outside MCP tool as the hub registers it.
struct Lookup;

#[async_trait]
impl Tool for Lookup {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "docs__lookup".into(),
            description: "Look something up".into(),
            input_schema: json!({"type": "object", "properties": {}}),
        }
    }
    fn effect(&self) -> Effect {
        Effect::Exec
    }
    fn actions(&self, _args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        Ok(vec![Action::CallTool { tool: "docs__lookup".into() }])
    }
    async fn call(&self, _args: serde_json::Value, _ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        Ok(ToolOutput { text: "found it".into(), files_touched: vec![], data: None })
    }
}

#[tokio::test]
async fn test_r243_auto_mode_asks_only_for_commands_and_outside_tools() {
    let script = vec![
        call("c1", "run_tests", json!({})),
        call("c2", "read_file", json!({"path": "wc.py"})),
        call("c3", "write_file", json!({"path": "wc.py", "content": WC})),
        call("c4", "docs__lookup", json!({})),
    ];
    let broker = ScriptedBroker::new(&["Allow once"]);
    let opts = Opts {
        broker: Some(broker.clone()),
        files: vec![("wc.py", WC_START.into())],
        extra_tools: vec![Arc::new(Lookup)],
        max_failures: 5,
        ..Opts::default()
    };
    let mut r = rig(script, vec![fail1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    let asked = broker.asked();
    assert_eq!(asked.len(), 1, "only the outside tool asks: {asked:?}");
    assert!(asked[0].text.contains("docs__lookup"));
    let events = r.drain();
    for id in ["c2", "c3", "c4"] {
        assert!(events.iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == id)), "{id}");
    }
}

const MCP_JSON: &str = r#"{"mcpServers": {"docs": {"command": "docs-mcp", "args": ["--stdio"]}}}"#;

async fn plan_lookup(answers: &[&str]) -> (Rig, Arc<ScriptedBroker>) {
    let broker = ScriptedBroker::new(answers);
    let opts = Opts {
        broker: Some(broker.clone()),
        extra_tools: vec![Arc::new(Lookup)],
        files: vec![(".rizzcode/mcp.json", MCP_JSON.into())],
        ..Opts::default()
    };
    let r = rig(vec![call("c1", "docs__lookup", json!({}))], vec![fail1()], opts);
    r.run("T-001", Mode::Plan).await.unwrap();
    (r, broker)
}

fn mcp_json(r: &Rig) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(r.path(".rizzcode/mcp.json")).unwrap()).unwrap()
}

#[tokio::test]
async fn test_r245_always_allow_adds_the_tool_to_the_allowlist() {
    let (mut r, broker) = plan_lookup(&["Always allow"]).await;
    assert_eq!(broker.asked().len(), 1);
    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
    let json = mcp_json(&r);
    assert_eq!(json["mcpServers"]["docs"]["allow"], json!(["lookup"]));
    assert_eq!(json["mcpServers"]["docs"]["command"], "docs-mcp");
}

#[tokio::test]
async fn test_r245_allow_once_and_reject() {
    let (mut r, _) = plan_lookup(&["Allow once"]).await;
    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
    let unchanged: serde_json::Value = serde_json::from_str(MCP_JSON).unwrap();
    assert_eq!(mcp_json(&r), unchanged);

    let (mut r, _) = plan_lookup(&["Reject"]).await;
    let replies = r.tool_replies("c1");
    assert!(replies.iter().any(|t| t.contains("docs__lookup")), "{replies:?}");
    assert!(!r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));

    let (mut r, _) = plan_lookup(&[]).await;
    assert!(!r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")), "no user, no call");
}

const LOCK: &str = "rizzcode:lock";
const UNLOCK: &str = "rizzcode:unlock";

fn app_py(tax: &str) -> String {
    format!("import math\n\n# {LOCK}\nTAX = {tax}\n# {UNLOCK}\n")
}

#[tokio::test]
async fn test_r250_an_approved_path_lifts_its_lock_and_logs_it() {
    let script = vec![call("c1", "run_tests", json!({})), call("c2", "write_file", json!({"path": "app.py", "content": app_py("0.25")}))];
    let opts = Opts {
        files: vec![("app.py", app_py("0.2")), (".rizzcode/approved.json", r#"{"specRevision": 1, "paths": ["app.py"]}"#.into())],
        ..Opts::default()
    };
    let mut r = rig(script, vec![fail1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    assert_eq!(std::fs::read_to_string(r.path("app.py")).unwrap(), app_py("0.25"));
    let events = r.drain();
    let lifted =
        events.iter().position(|e| e == &RunEvent::LockLifted { path: PathBuf::from("app.py"), lines: Some((3, 5)) }).expect("LockLifted");
    let relocked = events.iter().position(|e| e == &RunEvent::Relocked { path: PathBuf::from("app.py") }).expect("Relocked");
    assert!(lifted < relocked);
}

#[tokio::test]
async fn test_r255_a_run_warns_about_an_unclosed_lock_marker() {
    let wc = format!("# {LOCK}\nA = 1\n# {UNLOCK}\n\n# {LOCK} the rest\nB = 2\n");
    let mut r = rig(vec![Ok(say("looking"))], vec![fail1()], Opts { files: vec![("wc.py", wc)], ..Opts::default() });
    r.run("T-001", Mode::Code).await.unwrap();
    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::Warning { text } if text.contains("wc.py:5"))));
}

/// A six-line `wc.py`.
const WC6: &str = "def count(s):\n    return 0\n\n\ndef keep():\n    return 1\n";

fn comment(path: &str, first: usize, last: usize, text: &str, action: CommentAction) -> AnchoredComment {
    AnchoredComment { path: PathBuf::from(path), first, last, text: text.into(), action }
}

/// Everything but the system prompt in the model's first request.
fn first_message(r: &Rig) -> String {
    let reqs = r.provider.requests.lock().unwrap();
    reqs[0].messages.iter().filter(|m| m.role != Role::System).map(|m| m.content.clone()).collect::<Vec<_>>().join("\n")
}

#[tokio::test]
async fn test_r257_comments_go_into_the_first_message() {
    let opts = Opts {
        files: vec![("wc.py", WC6.into())],
        comments: vec![
            comment("wc.py", 1, 2, "use split()", CommentAction::Queue),
            comment("wc.py", 4, 5, "keep the signature", CommentAction::Queue),
        ],
        ..Opts::default()
    };
    let r = rig(happy_script(), vec![fail1(), pass1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    let first = first_message(&r);
    let a = first.find("Comment on wc.py:1-2: use split()").unwrap_or_else(|| panic!("{first}"));
    let b = first.find("Comment on wc.py:4-5: keep the signature").unwrap_or_else(|| panic!("{first}"));
    assert!(a < b, "in the order given");
    assert!(first[a..b].contains("def count(s):\n    return 0"), "{first}");
    assert!(!first.contains("Edit only"), "{first}");
}

#[tokio::test]
async fn test_r257_an_edit_comment_names_its_scope() {
    let opts = Opts {
        files: vec![("wc.py", WC6.into())],
        comments: vec![comment("wc.py", 1, 2, "use split()", CommentAction::Edit)],
        ..Opts::default()
    };
    let r = rig(happy_script(), vec![fail1(), pass1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    let first = first_message(&r);
    assert!(first.contains("Comment on wc.py:1-2: use split()") && first.contains("Edit only wc.py lines 1-2."), "{first}");
}

/// A tool that deletes a file.
struct DeleteFile;

#[async_trait]
impl Tool for DeleteFile {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "delete_file".into(),
            description: "Delete a file".into(),
            input_schema: json!({"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}),
        }
    }
    fn effect(&self) -> Effect {
        Effect::Write
    }
    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
        Ok(vec![Action::Delete { path: PathBuf::from(args["path"].as_str().unwrap_or_default()) }])
    }
    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let path = args["path"].as_str().unwrap_or_default().to_owned();
        std::fs::remove_file(ctx.root.join(&path)).map_err(|e| ToolError::Failed(e.to_string()))?;
        Ok(ToolOutput { text: format!("deleted {path}"), files_touched: vec![PathBuf::from(path)], data: None })
    }
}

#[tokio::test]
async fn test_r258_an_edit_comment_limits_writes_to_its_lines() {
    let inside = "def count(s):\n    words = s.split()\n    return len(words)\n\n\ndef keep():\n    return 1\n";
    let line5 = "def count(s):\n    return 0\n\n\ndef kept():\n    return 1\n";
    let script = vec![
        call("c1", "run_tests", json!({})),
        call("c2", "write_file", json!({"path": "wc.py", "content": line5})),
        call("c3", "write_file", json!({"path": "notes.md", "content": "notes\n"})),
        call("c4", "delete_file", json!({"path": "wc.py"})),
        call("c5", "write_file", json!({"path": "wc.py", "content": inside})),
    ];
    let opts = Opts {
        files: vec![("wc.py", WC6.into())],
        comments: vec![comment("wc.py", 1, 2, "use split()", CommentAction::Edit)],
        extra_tools: vec![Arc::new(DeleteFile)],
        max_failures: 10,
        ..Opts::default()
    };
    let mut r = rig(script, vec![fail1(), fail1(), fail1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    let out_of_scope = Refusal::OutOfScope { path: PathBuf::from("wc.py"), lines: (1, 2) };
    let events = r.drain();
    for id in ["c2", "c3", "c4"] {
        assert!(
            events.contains(&RunEvent::GateRefused { call_id: Some(id.into()), refusal: out_of_scope.clone() }),
            "{id} is out of scope: {events:?}"
        );
    }
    assert!(!r.path("notes.md").exists());
    assert_eq!(std::fs::read_to_string(r.path("wc.py")).unwrap(), inside, "the in-scope write is allowed");
    let text = out_of_scope.to_string();
    assert!(text.contains("wc.py") && text.contains("lines 1-2"), "{text}");
}

#[tokio::test]
async fn test_r258_a_scoped_edit_still_needs_red() {
    let inside = "def count(s):\n    return len(s.split())\n\n\ndef keep():\n    return 1\n";
    let script = vec![call("c1", "write_file", json!({"path": "wc.py", "content": inside}))];
    let opts = Opts {
        files: vec![("wc.py", WC6.into())],
        comments: vec![comment("wc.py", 1, 2, "use split()", CommentAction::Edit)],
        ..Opts::default()
    };
    let mut r = rig(script, vec![fail1()], opts);
    r.run("T-001", Mode::Code).await.unwrap();
    assert!(r.drain().contains(&RunEvent::GateRefused { call_id: Some("c1".into()), refusal: Refusal::NoRedTest }));
    assert_eq!(std::fs::read_to_string(r.path("wc.py")).unwrap(), WC6);
}
