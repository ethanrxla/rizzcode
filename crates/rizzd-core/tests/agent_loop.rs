//! The agent loop: R-080..R-099.

mod support;

use rizzd_core::agent::{AgentLoop, DriftChecker, DriftFlag, DriftReport, LoopDeps, LoopError, ModelDriftChecker, RunOutcome};
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::gates::Refusal;
use rizzd_core::guard::TestLock;
use rizzd_core::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
use rizzd_core::mode::Mode;
use rizzd_core::model::{ProviderError, Role};
use rizzd_core::paths::PathPolicy;
use rizzd_core::project::{Project, ProjectConfig, Task, TaskList, TaskStatus};
use rizzd_core::results::TestResults;
use rizzd_core::run::StopReason;
use rizzd_core::spec::{MasterSpec, Requirement};
use rizzd_core::testmap::TestMap;
use rizzd_core::tool::ToolRegistry;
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
}

impl Default for Opts {
    fn default() -> Self {
        Self { lock: true, t1_done: false, max_steps: 10, max_failures: 2 }
    }
}

fn rig(script: Vec<Result<rizzd_core::model::ChatResponse, ProviderError>>, test_script: Vec<TestResults>, opts: Opts) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("rizzcode/tests")).unwrap();
    std::fs::write(root.join(TEST_FILE), TEST_FILE_CONTENT).unwrap();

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
        },
        lock,
        paths: PathPolicy::default(),
    };

    let provider = ScriptedProvider::new(script);
    let tests = ScriptedTests::new(test_script);
    let checkpoints = MemCheckpointer::new();
    let drift = Arc::new(FakeDrift::default());
    let (sink, events) = EventSink::channel();
    let agent = AgentLoop::new(LoopDeps {
        project: Arc::new(project),
        router: Arc::new(FakeRouter(provider.clone())),
        tools: ToolRegistry::with_file_tools(),
        test_runner: tests.clone(),
        checkpointer: checkpoints.clone(),
        questions: Arc::new(NoUser),
        drift: drift.clone(),
        events: sink,
    });
    Rig { dir, provider, tests, checkpoints, drift, events, agent }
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
    assert_eq!(inputs.len(), r.provider.calls() + 1);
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
    let mut r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
    *r.checkpoints.diff_text.lock().unwrap() = "diff --git a/wc.py b/wc.py\n+def count(s):\n".into();
    *r.drift.report.lock().unwrap() = DriftReport { flags: vec![DriftFlag { path: "wc.py".into(), reason: "prints debug output".into() }] };
    let outcome = r.run("T-001", Mode::Code).await.unwrap();
    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "flags do not block: {outcome:?}");
    let calls = r.drift.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0.iter().map(|q| q.id).collect::<Vec<_>>(), vec![ReqId::new(1)]);
    assert!(calls[0].1.contains("+def count(s):"));
    let asked = r.checkpoints.diffs_asked.lock().unwrap().clone();
    let last = format!("cp-{}", r.checkpoints.inputs().len());
    assert_eq!(asked, vec![(CheckpointId::new("cp-1"), CheckpointId::new(last))], "diff from run start to the stable checkpoint");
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
    assert!(r.drain().contains(&RunEvent::GateRefused {
        call_id: Some("c2".into()),
        refusal: Refusal::TestProtected { path: PathBuf::from(TEST_FILE) },
    }));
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
