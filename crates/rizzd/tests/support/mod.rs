//! A toy wordcount project and fakes for daemon-level tests. Locked with the tests.
//! These tests need `git` and Python with pytest (`RIZZD_TEST_PYTHON`, default `python`).
#![allow(dead_code)]

use async_trait::async_trait;
use rizzd_core::guard::TestLock;
use rizzd_core::model::{ChatRequest, ChatResponse, ModelProvider, ProviderError, Role, ToolCallRequest};
use rizzd_core::paths::PathPolicy;
use rizzd_core::questions::{QuestionCard, QuestionError, UserChannel, UserResponse};
use std::collections::VecDeque;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const TODAY: &str = "2026-12-05";
pub const TEST_FILE: &str = "rizzcode/tests/test_wc.py";

pub const SPEC: &str = "# Wordcount master spec
Revision: 1

## Goal
Count words and lines in text.

## Constraints
- Python standard library only

## Requirements
### R-001 Count words
When `count_words(text)` is called, the system shall return the number of whitespace-separated words.
Done when: `count_words(\"a b c\")` returns 3.

### R-002 Count lines
When `count_lines(text)` is called, the system shall return the number of lines.
Done when: `count_lines(\"a\\nb\")` returns 2.
";

pub const SPEC_WITH_R003: &str = "
### R-003 Count bytes
When `count_bytes(text)` is called, the system shall return the number of UTF-8 bytes.
Done when: `count_bytes(\"é\")` returns 2.
";

pub const TESTS: &str = "from wc import count_lines, count_words


def test_r001_counts_words():
    assert count_words(\"a b c\") == 3


def test_r002_counts_lines():
    assert count_lines(\"a\\nb\") == 2
";

pub const WC_START: &str = "def count_words(text):\n    return 0\n\n\ndef count_lines(text):\n    return 0\n";
pub const WC_WORDS: &str = "def count_words(text):\n    return len(text.split())\n\n\ndef count_lines(text):\n    return 0\n";
pub const WC_DONE: &str =
    "def count_words(text):\n    return len(text.split())\n\n\ndef count_lines(text):\n    return len(text.splitlines())\n";

pub fn python() -> String {
    std::env::var("RIZZD_TEST_PYTHON").unwrap_or_else(|_| "python".into())
}

pub fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(root).output().expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

pub fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

pub fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The wordcount project, committed on `main`, tests locked.
/// With `with_r003`, the spec also has R-003 (no tests) and task T-003 for it.
pub fn wc_project(with_r003: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let spec = if with_r003 { format!("{SPEC}{SPEC_WITH_R003}") } else { SPEC.to_owned() };
    write(root, "rizzcode/spec/master-spec.md", &spec);
    write(
        root,
        "rizzcode/tests.map.json",
        r#"{"specRevision": 1, "requirements": {"R-001": ["test_r001_counts_words"], "R-002": ["test_r002_counts_lines"]}}"#,
    );
    let mut tasks = vec![
        r#"{"id": "T-001", "title": "Count words", "requirements": ["R-001"]}"#.to_owned(),
        r#"{"id": "T-002", "title": "Count lines", "requirements": ["R-002"], "depends_on": ["T-001"]}"#.to_owned(),
    ];
    if with_r003 {
        tasks.push(r#"{"id": "T-003", "title": "Count bytes", "requirements": ["R-003"], "depends_on": ["T-002"]}"#.to_owned());
    }
    write(root, "rizzcode/tasks.json", &format!("{{\"tasks\": [{}]}}", tasks.join(", ")));
    write(root, TEST_FILE, TESTS);
    write(root, "pytest.ini", "[pytest]\npythonpath = .\n");
    write(root, "wc.py", WC_START);
    write(root, "CHANGELOG.md", "# Changelog\n\n## [Unreleased]\n");
    let command = serde_json::json!({"test_command": [python(), "-m", "pytest", "-q", "-p", "no:cacheprovider", "--junitxml={junit}"]});
    write(root, ".rizzcode/project.json", &command.to_string());
    write(root, ".gitignore", "__pycache__/\n.pytest_cache/\n");
    let lock = TestLock::snapshot(root, &PathPolicy::default(), 1).unwrap();
    write(root, "rizzcode/tests.lock.json", &lock.to_json());

    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "rizzd tests"]);
    git(root, &["config", "user.email", "tests@rizzcode.invalid"]);
    git(root, &["config", "core.autocrlf", "false"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "wordcount project"]);
    dir
}

/// A model that answers coding requests (those offering tools) from a script
/// and tool-less requests (drift checks) with "no drift".
pub struct WcModel {
    script: Mutex<VecDeque<ChatResponse>>,
    pub requests: Mutex<Vec<ChatRequest>>,
}

impl WcModel {
    pub fn new(script: Vec<ChatResponse>) -> Arc<Self> {
        Arc::new(Self { script: Mutex::new(script.into()), requests: Mutex::new(vec![]) })
    }

    /// Every tool reply the model was shown, in order, deduplicated by call id.
    pub fn tool_replies(&self) -> Vec<(String, String)> {
        let mut seen = Vec::<(String, String)>::new();
        for req in self.requests.lock().unwrap().iter() {
            for m in &req.messages {
                if m.role == Role::Tool {
                    let id = m.tool_call_id.clone().unwrap_or_default();
                    if !seen.iter().any(|(s, _)| *s == id) {
                        seen.push((id, m.content.clone()));
                    }
                }
            }
        }
        seen
    }
}

#[async_trait]
impl ModelProvider for WcModel {
    fn name(&self) -> &str {
        "wc-model"
    }
    async fn complete(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let tools = !request.tools.is_empty();
        self.requests.lock().unwrap().push(request);
        if !tools {
            return Ok(say(r#"{"flags": []}"#));
        }
        Ok(self.script.lock().unwrap().pop_front().unwrap_or_else(|| say("done")))
    }
}

pub fn say(text: &str) -> ChatResponse {
    ChatResponse { content: text.into(), reasoning: None, tool_calls: vec![], model: "wc-model".into() }
}

pub fn call(id: &str, name: &str, args: serde_json::Value) -> ChatResponse {
    ChatResponse {
        content: String::new(),
        reasoning: None,
        tool_calls: vec![ToolCallRequest { id: id.into(), name: name.into(), arguments: args }],
        model: "wc-model".into(),
    }
}

/// Fails any question: these runs must not need the user.
pub struct NoOneThere;

#[async_trait]
impl UserChannel for NoOneThere {
    async fn present(&self, card: QuestionCard) -> Result<UserResponse, QuestionError> {
        panic!("no question expected, got {card:?}")
    }
}

/// The script that does T-001 then T-002 the honest way, with one premature
/// source write first.
pub fn honest_script() -> Vec<ChatResponse> {
    use serde_json::json;
    vec![
        // T-001
        call("w0", "write_file", json!({"path": "wc.py", "content": WC_WORDS})),
        call("t1", "run_tests", json!({})),
        call("w1", "write_file", json!({"path": "wc.py", "content": WC_WORDS})),
        call("t2", "run_tests", json!({})),
        // T-002
        call("t3", "run_tests", json!({})),
        call("w2", "write_file", json!({"path": "wc.py", "content": WC_DONE})),
        call("t4", "run_tests", json!({})),
    ]
}

/// Runs `rizzd --project <root> <args>` in a pseudo-terminal, typing `answer`
/// and Enter, and returns the exit code and everything the terminal showed.
pub fn at_terminal(root: &Path, args: &[&str], answer: &str) -> (i32, String) {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
    use std::io::{Read, Write};

    let pair = native_pty_system().openpty(PtySize { rows: 24, cols: 200, pixel_width: 0, pixel_height: 0 }).expect("a pty opens");
    let mut cmd = CommandBuilder::new(env!("CARGO_BIN_EXE_rizzd"));
    cmd.arg("--project");
    cmd.arg(root);
    for a in args {
        cmd.arg(a);
    }
    cmd.cwd(root);
    let mut child = pair.slave.spawn_command(cmd).expect("rizzd starts in the pty");
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().unwrap();
    let out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        // A closed pty reads as an error on some systems: treat it as the end.
        while let Ok(n) = reader.read(&mut chunk) {
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        String::from_utf8_lossy(&buf).into_owned()
    });
    let mut writer = pair.master.take_writer().unwrap();
    writer.write_all(format!("{answer}\r").as_bytes()).unwrap();
    writer.flush().unwrap();
    let status = child.wait().expect("rizzd ends");
    drop(writer);
    drop(pair.master);
    let shown = out.join().unwrap();
    (status.exit_code() as i32, shown)
}
