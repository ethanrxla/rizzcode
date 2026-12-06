# Spec versions

## r1 -> r2: Add R-210 (progress report) and R-211 (`rizzd status`), so that rizzd can say, from the spec, the test map and one test run, which requirements are done, which fail, which have no test, and which task is next; and move the license constraint from Apache-2.0 to AGPL-3.0-only, as the product spec decided on Dec 5.

Spec:

```diff
diff --git a/rizzcode/spec/master-spec.md b/rizzcode/spec/master-spec.md
index 57ff94c..eb734b0 100644
--- a/rizzcode/spec/master-spec.md
+++ b/rizzcode/spec/master-spec.md
@@ -1,5 +1,5 @@
 # rizzd master spec
-Revision: 1
+Revision: 2
 
 ## Goal
 rizzd is the RizzCode agent daemon, Phase 1 of RizzCode: a Rust daemon with no UI that takes a project's master spec and locked unit test suite and builds the code task by task, red then green, behind a spec gate, a red gate, a green gate, a test guard and a mode policy, writing a git checkpoint after every step, a structured run log and a changelog entry for every finished task. It is driven from the terminal and from editors over ACP, drives outside agents (Hermes, Claude Code, Codex) as an ACP client under the same gates, and serves its project to them over MCP. Phase 1 is done when rizzd builds a small Python CLI from a written spec and test suite with every gate enforced and a stable checkpoint after each task.
@@ -14,7 +14,7 @@ rizzd is the RizzCode agent daemon, Phase 1 of RizzCode: a Rust daemon with no U
 - No code is written before a requirement and a failing test exist for it; the spec and the tests change only together, through the change flow, with a human approving both.
 - The tests under `crates/*/tests/**`, this spec and `rizzcode/tests.map.json` are locked by hash; agents never edit them to get green.
 - Phase 1 has no UI: rizzd is driven from the terminal, over ACP and over MCP.
-- License: Apache-2.0; every dependency must be compatible.
+- License: AGPL-3.0-only; every dependency must be compatible with it, and code taken from other projects keeps its own license files and copyright notices.
 - The end-to-end tests need `git` and Python 3 with pytest (`RIZZD_TEST_PYTHON`).
 
 ## Requirements
@@ -733,15 +733,25 @@ Done when: an `initialize` sent to `rizzd acp` is answered with agentInfo.name "
 When the daemon runs the ready tasks of the toy wordcount project (spec r1 with R-001 and R-002, locked tests, tasks T-001 then T-002), the system shall finish both tasks red then green, each on a stable checkpoint, with every gate enforced, without touching the tests or the user's branch, and record the work in the task list, the changelog and one run log per task.
 Done when: both tasks end `TaskDone` with stable checkpoints whose tests are `(1, 2)` and `(2, 2)`; the premature `write_file` (w0) got the `NoRedTest` text; `wc.py` is the finished code, the test file is unchanged and the lock verifies clean; HEAD is `main` with 1 commit; there are exactly two `rizzcode/checkpoints/*` branches, each stable checkpoint is on one and holds that task's `wc.py`; all tasks are done; the Unreleased section has a line for R-001 and for R-002, each starting "- 2026-12-05 " and naming its checkpoint's first 7 characters; there are two `.jsonl` logs.
 
+### R-210 Progress report
+When the system builds a progress report from a spec, its test map, a test run and the task list, it shall list every requirement in spec order with its ID, title and state: `Done` when tests are mapped to it and every one passed, `Failing` with its mapped tests that did not pass (failed, skipped or absent from the run), in map order, when tests are mapped to it and any did not pass, and `Untested` when no test is mapped to it;
+it shall count the done requirements and all requirements, and name the next ready task as `TaskList::next_ready` picks it, or none.
+Done when: for a spec ordered R-002, R-001, R-003, with R-001 mapped to `test_r001_a` and `test_r001_b` and R-002 to `test_r002_a`, a run where `test_r001_a` and `test_r002_a` passed and `test_r001_b` was skipped lists R-002 `Done`, R-001 `Failing` [`test_r001_b`] and R-003 `Untested`, in that order with their titles, 1 of 3 done, and the done requirements equal requirement coverage's covered list; with `test_r001_b` absent from the run R-001 is still `Failing` [`test_r001_b`]; with it passing, 2 of 3 are done; with T-001 done and T-002 (depending on T-001) todo the next task is T-002, and with both done it is none.
+
+### R-211 The status command
+When the user runs `rizzd --project <dir> status`, the system shall run the project's tests once and print the progress report: one line per requirement in spec order, `✓ R-<n> <title>` when done, `✗ R-<n> <title> (failing: <tests, joined with ", ">)` when failing and `? R-<n> <title> (no test)` when untested, then `spec r<N>: <done>/<total> requirements done`, then `next: <task ID> <task title>` or `next: none`;
+it shall change no file in the project, and shall exit 0 when every requirement is done, 1 otherwise, and 2, with an error on stderr, when the project cannot be loaded or its tests cannot be run.
+Done when: on the toy project as created it prints "✗ R-001 Count words (failing: test_r001_counts_words)", "✗ R-002 Count lines (failing: test_r002_counts_lines)", "spec r1: 0/2 requirements done" and "next: T-001 Count words" and exits 1; with the words code and T-001 done it prints "✓ R-001 Count words", "spec r1: 1/2 requirements done" and "next: T-002 Count lines" and exits 1; with the finished code and both tasks done it prints "spec r1: 2/2 requirements done" and "next: none" and exits 0; with R-003 it prints "? R-003 Count bytes (no test)" and exits 1; `git status --porcelain` reads the same before and after every run; an empty directory exits 2 with non-empty stderr, and a project whose test command is a program that does not exist exits 2 with an error naming that program.
+
 ## Design notes
 Crates, each owning one part; every crate but `xtask` depends on `rizzd-core`, which depends on none of them:
-- `rizzd-core`: spec, test map, results, path classes, mode policy, gates (spec, red, green, gate stack), test guard and lock, change flow, run state machine, agent loop, built-in file tools, question broker, run log, changelog and memory, and every trait the others implement.
+- `rizzd-core`: spec, test map, results, path classes, mode policy, gates (spec, red, green, gate stack), test guard and lock, change flow, run state machine, agent loop, built-in file tools, question broker, run log, changelog and memory, progress report, and every trait the others implement.
 - `rizzd-models`: `router.json`, `TableRouter` and `FixedRouter` (`Router`), and `OpenAiCompatProvider` (`ModelProvider`) over reqwest.
 - `rizzd-git`: `GitCheckpointer` (`Checkpointer`) on `rizzcode/checkpoints/<run>` branches (gix or git2 is the implementer's choice).
 - `rizzd-acp`: rizzd as an ACP agent over a `SessionHost`, and `ExternalAgent`, rizzd as an ACP client driving Hermes, Claude Code or Codex under a shared `GateStack`; both built on the `agent-client-protocol` crate.
 - `rizzd-mcp`: rizzd's MCP server over `ProjectServices`, and `McpHub`, which turns the servers in `.rizzcode/mcp.json` into `Tool`s; both built on `rmcp`.
 - `rizzd`: the `Daemon` wiring (real router or a fixed provider, git checkpointer, command test runner, interactive broker, MCP hub) and the `rizzd` CLI.
-- `xtask`: `cargo xtask lock` and `cargo xtask verify [--cargo-list]`, human-owned.
+- `xtask`: `cargo xtask lock`, `cargo xtask verify [--cargo-list]` and `cargo xtask junit <path>`, which runs the workspace's tests and writes their results as a JUnit report, so that rizzd can report on its own repository; human-owned.
 Traits in `rizzd-core`, one job each: `ModelProvider`, `Router`, `Tool`, `TestRunner`, `Checkpointer`, `QuestionBroker`, `UserChannel`, `Clarifier`, `DriftChecker`, `MemoryStore`, `Retriever` (Phase 3; no implementation yet), `SessionHost` and `ProjectServices`. Default implementations in core: `CommandTestRunner`, `InteractiveBroker`, `ModelClarifier`, `ModelDriftChecker`, `FileMemoryStore`. `RunEvent` and `EventSink` carry progress to the run log, the ACP agent and the CLI.
 The API docs promise these behaviors, which no test checks yet: the default path globs also include `**/vitest.config.*`, `**/*.test.js` and `**/*.spec.ts`; the lock snapshot also skips `.git/`; the red gate (and the gate stack's guard step) also apply to deletes; `SKIP_MARKERS` is `#[ignore`, `@pytest.mark.skip`, `@pytest.mark.xfail`, `pytest.skip(`, `@unittest.skip`, `@unittest.expectedFailure`, `it.skip(`, `describe.skip(`, `test.skip(`, `xit(`, `xdescribe(`, `.only(`, `t.Skip(`;
 the default `.rizzcode/project.json` is `python -m pytest -q --junitxml={junit}`, `max_steps` 40, `max_consecutive_failures` 3; `InteractiveBroker::max_rounds` defaults to 8; `ModelClarifier` uses the Plan route and `ModelDriftChecker` the Review route; `spec_check` lists unknown IDs ascending; the ACP agent shows `Question` events as `agent_message_chunk`; the ACP client maps `move` to Write and `search`, `fetch` and `think` to Read, and a `failed` `tool_call_update` to `ToolResult { ok: false }` with the update's text joined as output; `ExternalAgent::spawn`, `Daemon::host()` and `rizzd run [--task T-001]` (exit 0 all done, 1 refused or stopped) exist but are untested; `RouterConfig::from_json` checks in the order invalid JSON, secrets, route keys, providers, cloud opt-in; the changelog summary is the task's title.
@@ -770,6 +780,7 @@ the default `.rizzcode/project.json` is `python -m pytest -q --junitxml={junit}`
 | R-180..R-189 | rizzd's MCP server (rizzd-mcp::server) |
 | R-190..R-195 | outside MCP servers (rizzd-mcp::config, rizzd-mcp::hub) |
 | R-200..R-209 | the daemon and the command line (rizzd) |
+| R-210..R-211 | progress report and the status command (rizzd-core::progress, rizzd) |
 
 ## Test lock
 These paths are locked by SHA-256 in `rizzcode/tests.lock.json`: every file under `crates/*/tests/**` (tests and their support files), this spec (`rizzcode/spec/master-spec.md`) and `rizzcode/tests.map.json`; `rizzcode/tests.lock.json` itself is owned by humans.
@@ -797,3 +808,5 @@ These are interpretation choices made while writing the tests. Each needs a huma
 16. The ACP client restores locked tests that an outside agent changed with its own tools only when the turn ends, and still returns the agent's stop reason (R-177); during the turn the agent may already have run code against the edited tests.
 17. Permission requests that rizzd allows get `allow_once`, never `allow_always`, even for reads (R-176), so the agent asks again every time.
 18. MCP `ask_user` returns only the answer text; for an AI-decided answer the reason is dropped (R-187).
+19. `rizzd status` runs the whole test suite every time rather than reading the last run's results, and a mapped test missing from the run counts as not passing (R-210, R-211).
+20. The progress report takes task status from `tasks.json` as written: a task marked done whose requirement now fails still counts as done for picking the next task (R-210).
```

Tests:

```diff
diff --git a/crates/rizzd-core/tests/progress.rs b/crates/rizzd-core/tests/progress.rs
new file mode 100644
index 0000000..e8d5e18
--- /dev/null
+++ b/crates/rizzd-core/tests/progress.rs
@@ -0,0 +1,127 @@
+//! Progress report: R-210.
+
+use rizzd_core::ids::{ReqId, TaskId, TestName};
+use rizzd_core::progress::{RequirementState, progress_report};
+use rizzd_core::project::{Task, TaskList, TaskStatus};
+use rizzd_core::results::{TestOutcome, TestResults};
+use rizzd_core::spec::{MasterSpec, Requirement};
+use rizzd_core::testmap::{TestMap, requirement_coverage};
+
+fn req(n: u32, title: &str) -> Requirement {
+    Requirement { id: ReqId::new(n), title: title.into(), text: "When x, the system shall y.".into(), done_when: Some("y happens".into()) }
+}
+
+/// Spec order R-002, R-001, R-003: the report must follow it, not the IDs.
+fn spec() -> MasterSpec {
+    MasterSpec {
+        title: "Toy".into(),
+        revision: 4,
+        goal: Some("Do a thing.".into()),
+        constraints: vec!["Stdlib only".into()],
+        requirements: vec![req(2, "Second"), req(1, "First"), req(3, "Third")],
+    }
+}
+
+fn map() -> TestMap {
+    TestMap::from_json(r#"{"specRevision": 4, "requirements": {"R-001": ["test_r001_a", "test_r001_b"], "R-002": ["test_r002_a"]}}"#)
+        .expect("valid map")
+}
+
+fn t(name: &str) -> TestName {
+    TestName::new(name)
+}
+
+fn results(outcomes: &[(&str, TestOutcome)]) -> TestResults {
+    let mut r = TestResults::new();
+    for (name, outcome) in outcomes {
+        r.record(t(name), outcome.clone()).unwrap();
+    }
+    r
+}
+
+fn task(id: &str, reqs: &[u32], deps: &[&str], status: TaskStatus) -> Task {
+    Task {
+        id: TaskId::new(id),
+        title: format!("Task {id}"),
+        requirements: reqs.iter().copied().map(ReqId::new).collect(),
+        depends_on: deps.iter().copied().map(TaskId::new).collect(),
+        status,
+    }
+}
+
+fn tasks(t1: TaskStatus, t2: TaskStatus) -> TaskList {
+    TaskList { tasks: vec![task("T-001", &[1], &[], t1), task("T-002", &[2], &["T-001"], t2)] }
+}
+
+#[test]
+fn test_r210_lists_each_requirement_in_spec_order_with_its_state() {
+    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Skipped), ("test_r002_a", TestOutcome::Passed)]);
+    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Todo, TaskStatus::Todo));
+
+    let rows: Vec<(ReqId, &str, &RequirementState)> = report.requirements.iter().map(|r| (r.id, r.title.as_str(), &r.state)).collect();
+    assert_eq!(
+        rows,
+        vec![
+            (ReqId::new(2), "Second", &RequirementState::Done),
+            (ReqId::new(1), "First", &RequirementState::Failing { tests: vec![t("test_r001_b")] }),
+            (ReqId::new(3), "Third", &RequirementState::Untested),
+        ]
+    );
+    assert_eq!(report.revision, 4);
+    assert_eq!((report.done(), report.total()), (1, 3));
+}
+
+#[test]
+fn test_r210_done_requirements_match_requirement_coverage() {
+    let spec = spec();
+    let map = map();
+    for run in [
+        results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Skipped), ("test_r002_a", TestOutcome::Passed)]),
+        results(&[
+            ("test_r001_a", TestOutcome::Passed),
+            ("test_r001_b", TestOutcome::Passed),
+            ("test_r002_a", TestOutcome::Failed { message: None }),
+        ]),
+        results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]),
+        TestResults::new(),
+    ] {
+        let report = progress_report(&spec, &map, &run, &TaskList::default());
+        let done: Vec<ReqId> = report.requirements.iter().filter(|r| r.state == RequirementState::Done).map(|r| r.id).collect();
+        assert_eq!(done, requirement_coverage(&spec, &map, &run).covered);
+    }
+}
+
+#[test]
+fn test_r210_a_test_absent_from_the_run_is_failing() {
+    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]);
+    let report = progress_report(&spec(), &map(), &run, &TaskList::default());
+    let first = report.requirements.iter().find(|r| r.id == ReqId::new(1)).unwrap();
+    assert_eq!(first.state, RequirementState::Failing { tests: vec![t("test_r001_b")] });
+
+    let run = results(&[
+        ("test_r001_a", TestOutcome::Failed { message: Some("boom".into()) }),
+        ("test_r001_b", TestOutcome::Passed),
+        ("test_r002_a", TestOutcome::Passed),
+    ]);
+    let report = progress_report(&spec(), &map(), &run, &TaskList::default());
+    let first = report.requirements.iter().find(|r| r.id == ReqId::new(1)).unwrap();
+    assert_eq!(first.state, RequirementState::Failing { tests: vec![t("test_r001_a")] });
+
+    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]);
+    let report = progress_report(&spec(), &map(), &run, &TaskList::default());
+    assert_eq!((report.done(), report.total()), (2, 3));
+}
+
+#[test]
+fn test_r210_names_the_next_ready_task() {
+    let run = TestResults::new();
+    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Todo, TaskStatus::Todo));
+    assert_eq!(report.next_task.as_ref().map(|t| t.id.as_str()), Some("T-001"));
+
+    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Todo));
+    let next = report.next_task.expect("T-002 is ready");
+    assert_eq!((next.id.as_str(), next.title.as_str()), ("T-002", "Task T-002"));
+
+    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Done));
+    assert_eq!(report.next_task, None);
+}
diff --git a/crates/rizzd/tests/status.rs b/crates/rizzd/tests/status.rs
new file mode 100644
index 0000000..706b77e
--- /dev/null
+++ b/crates/rizzd/tests/status.rs
@@ -0,0 +1,93 @@
+//! The status command: R-211.
+
+mod support;
+
+use assert_cmd::Command;
+use predicates::prelude::*;
+use support::*;
+
+fn rizzd(root: &std::path::Path) -> Command {
+    let mut cmd = Command::cargo_bin("rizzd").unwrap();
+    cmd.arg("--project").arg(root);
+    cmd
+}
+
+/// Run `rizzd status`, check that it changed nothing git can see, and return
+/// its exit code and stdout.
+fn status(root: &std::path::Path) -> (i32, String) {
+    let before = git(root, &["status", "--porcelain"]);
+    let out = rizzd(root).arg("status").output().unwrap();
+    assert_eq!(git(root, &["status", "--porcelain"]), before, "rizzd status changed the project");
+    (out.status.code().expect("exited"), String::from_utf8(out.stdout).expect("utf-8 stdout"))
+}
+
+fn set_tasks_done(root: &std::path::Path, done: &[&str]) {
+    let mut tasks: serde_json::Value = serde_json::from_str(&read(root, "rizzcode/tasks.json")).unwrap();
+    for t in tasks["tasks"].as_array_mut().unwrap() {
+        if done.contains(&t["id"].as_str().unwrap()) {
+            t["status"] = "done".into();
+        }
+    }
+    write(root, "rizzcode/tasks.json", &tasks.to_string());
+}
+
+#[test]
+fn test_r211_status_reports_each_requirement_and_the_next_task() {
+    let project = wc_project(false);
+    let root = project.path();
+
+    let (code, out) = status(root);
+    assert_eq!(code, 1, "{out}");
+    let lines: Vec<&str> = out.lines().collect();
+    assert_eq!(
+        lines,
+        vec![
+            "✗ R-001 Count words (failing: test_r001_counts_words)",
+            "✗ R-002 Count lines (failing: test_r002_counts_lines)",
+            "spec r1: 0/2 requirements done",
+            "next: T-001 Count words",
+        ]
+    );
+
+    write(root, "wc.py", WC_WORDS);
+    set_tasks_done(root, &["T-001"]);
+    let (code, out) = status(root);
+    assert_eq!(code, 1, "{out}");
+    let lines: Vec<&str> = out.lines().collect();
+    assert_eq!(
+        lines,
+        vec![
+            "✓ R-001 Count words",
+            "✗ R-002 Count lines (failing: test_r002_counts_lines)",
+            "spec r1: 1/2 requirements done",
+            "next: T-002 Count lines",
+        ]
+    );
+
+    write(root, "wc.py", WC_DONE);
+    set_tasks_done(root, &["T-001", "T-002"]);
+    let (code, out) = status(root);
+    assert_eq!(code, 0, "{out}");
+    let lines: Vec<&str> = out.lines().collect();
+    assert_eq!(lines, vec!["✓ R-001 Count words", "✓ R-002 Count lines", "spec r1: 2/2 requirements done", "next: none"]);
+}
+
+#[test]
+fn test_r211_status_marks_untested_requirements() {
+    let project = wc_project(true);
+    let (code, out) = status(project.path());
+    assert_eq!(code, 1, "{out}");
+    assert!(out.lines().any(|l| l == "? R-003 Count bytes (no test)"), "{out}");
+    assert!(out.lines().any(|l| l == "spec r1: 0/3 requirements done"), "{out}");
+}
+
+#[test]
+fn test_r211_status_exits_2_when_it_cannot_report() {
+    let empty = tempfile::tempdir().unwrap();
+    rizzd(empty.path()).arg("status").assert().code(2).stderr(predicate::str::is_empty().not());
+
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, ".rizzcode/project.json", r#"{"test_command": ["rizzd-test-no-such-program"]}"#);
+    rizzd(root).arg("status").assert().code(2).stderr(predicate::str::contains("rizzd-test-no-such-program"));
+}
diff --git a/rizzcode/tests.map.json b/rizzcode/tests.map.json
index 838f31a..8994f6f 100644
--- a/rizzcode/tests.map.json
+++ b/rizzcode/tests.map.json
@@ -1,5 +1,5 @@
 {
-  "specRevision": 1,
+  "specRevision": 2,
   "requirements": {
     "R-001": [
       "test_r001_reads_title_and_revision",
@@ -539,6 +539,17 @@
     ],
     "R-209": [
       "test_r209_phase1_gate_toy_project_end_to_end"
+    ],
+    "R-210": [
+      "test_r210_a_test_absent_from_the_run_is_failing",
+      "test_r210_done_requirements_match_requirement_coverage",
+      "test_r210_lists_each_requirement_in_spec_order_with_its_state",
+      "test_r210_names_the_next_ready_task"
+    ],
+    "R-211": [
+      "test_r211_status_exits_2_when_it_cannot_report",
+      "test_r211_status_marks_untested_requirements",
+      "test_r211_status_reports_each_requirement_and_the_next_task"
     ]
   }
 }
```
