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

## r2 -> r3: Add code locks, R-212..R-217: the user locks files and folders in `.rizzcode/locks.json` and blocks of code between `rizzcode:lock` and `rizzcode:unlock` comment markers, and no agent may change them: the lock guard refuses such edits in the gate stack (after the mode policy, before the test guard), the ACP client restores what an outside agent broke with its own tools, and `rizzd lock`, `unlock` and `locks` manage them. R-050's text gains the lock guard; the gate and client test fixtures gain the new `locks` field.

Spec:

```diff
diff --git a/rizzcode/spec/master-spec.md b/rizzcode/spec/master-spec.md
index eb734b0..5568a14 100644
--- a/rizzcode/spec/master-spec.md
+++ b/rizzcode/spec/master-spec.md
@@ -1,5 +1,5 @@
 # rizzd master spec
-Revision: 2
+Revision: 3
 
 ## Goal
 rizzd is the RizzCode agent daemon, Phase 1 of RizzCode: a Rust daemon with no UI that takes a project's master spec and locked unit test suite and builds the code task by task, red then green, behind a spec gate, a red gate, a green gate, a test guard and a mode policy, writing a git checkpoint after every step, a structured run log and a changelog entry for every finished task. It is driven from the terminal and from editors over ACP, drives outside agents (Hermes, Claude Code, Codex) as an ACP client under the same gates, and serves its project to them over MCP. Phase 1 is done when rizzd builds a small Python CLI from a written spec and test suite with every gate enforced and a stable checkpoint after each task.
@@ -13,6 +13,7 @@ rizzd is the RizzCode agent daemon, Phase 1 of RizzCode: a Rust daemon with no U
 - Checkpoints live on per-run git branches and never move HEAD, the index or the user's branch.
 - No code is written before a requirement and a failing test exist for it; the spec and the tests change only together, through the change flow, with a human approving both.
 - The tests under `crates/*/tests/**`, this spec and `rizzcode/tests.map.json` are locked by hash; agents never edit them to get green.
+- Files, folders and blocks of code that the user locks (`.rizzcode/locks.json` and `rizzcode:lock` comment markers) are never changed by an agent, in any mode.
 - Phase 1 has no UI: rizzd is driven from the terminal, over ACP and over MCP.
 - License: AGPL-3.0-only; every dependency must be compatible with it, and code taken from other projects keeps its own license files and copyright notices.
 - The end-to-end tests need `git` and Python 3 with pytest (`RIZZD_TEST_PYTHON`).
@@ -184,7 +185,7 @@ The system shall give every refusal a display text that names what was refused:
 Done when: the texts contain "R-003", "R-002", "R-009", "failing test", "rizzcode/tests/test_wc.py", "@pytest.mark.skip", "plan" and "../x" for the corresponding refusals.
 
 ### R-050 Gate stack order
-When the gate stack checks a planned action, it shall apply the mode policy first, then for a write the test guard, then the red gate, and shall return the first refusal, or allow the action when none refuses.
+When the gate stack checks a planned action, it shall apply the mode policy first, then for a write the lock guard (R-215) and the test guard, then the red gate, and shall return the first refusal, or allow the action when none refuses.
 Done when: in Review mode a write to the locked `rizzcode/tests/test_wc.py` is refused with `ModeForbids`; in Code mode it is refused with `TestProtected`, a write to `wc.py` is refused with `NoRedTest`, a read of `wc.py` and a new `rizzcode/tests/test_new.py` are allowed, and after a task test fails the write to `wc.py` is allowed.
 
 ### R-051 Test lock snapshot
@@ -743,9 +744,42 @@ When the user runs `rizzd --project <dir> status`, the system shall run the proj
 it shall change no file in the project, and shall exit 0 when every requirement is done, 1 otherwise, and 2, with an error on stderr, when the project cannot be loaded or its tests cannot be run.
 Done when: on the toy project as created it prints "✗ R-001 Count words (failing: test_r001_counts_words)", "✗ R-002 Count lines (failing: test_r002_counts_lines)", "spec r1: 0/2 requirements done" and "next: T-001 Count words" and exits 1; with the words code and T-001 done it prints "✓ R-001 Count words", "spec r1: 1/2 requirements done" and "next: T-002 Count lines" and exits 1; with the finished code and both tasks done it prints "spec r1: 2/2 requirements done" and "next: none" and exits 0; with R-003 it prints "? R-003 Count bytes (no test)" and exits 1; `git status --porcelain` reads the same before and after every run; an empty directory exits 2 with non-empty stderr, and a project whose test command is a program that does not exist exits 2 with an error naming that program.
 
+### R-212 Lock file
+When the system reads `.rizzcode/locks.json`, shaped `{"paths": [<patterns>]}`, it shall keep each pattern with `\` read as `/`, and shall treat a root-relative path as locked when a pattern ending in `/` names a folder the path lies under, when it matches a pattern as a glob (`**` any number of whole segments, `*` any run of characters within a segment), or when it is `.rizzcode/locks.json` itself;
+a missing lock file shall lock only `.rizzcode/locks.json`, and if the JSON is invalid or `paths` is not a list of strings it shall fail with `LocksError::Invalid`.
+Done when: with `["vendor/", "src/billing.rs", "**/*.lock", "legacy\\old.py"]`, the paths `vendor/a/b.rs`, `src/billing.rs`, `Cargo.lock`, `sub/x.lock`, `legacy/old.py`, `legacy\old.py` and `.rizzcode/locks.json` are locked and `vendored/a.rs`, `src/billing.rs.bak` and `src/main.rs` are not; the patterns read back as `vendor/`, `src/billing.rs`, `**/*.lock` and `legacy/old.py`; a project with no lock file locks `.rizzcode/locks.json` and not `wc.py`; `{"paths": "vendor"}` and `not json` fail with `Invalid`; the locks round-trip through JSON.
+
+### R-213 Locked blocks
+The system shall find the locked blocks in a file's text: a block starts at a marker line `rizzcode:lock` and ends at the next marker line `rizzcode:unlock`, both included, or at the last line when none follows, where a marker line is, after leading whitespace, a comment opener (`//`, `#`, `--`, `;`, `%`, `/*` or `<!--`), optional spaces and the marker word, followed by nothing or by a space and any text;
+an unlock marker outside a block and a lock marker inside one shall start or end nothing, and each block shall have its first and last line numbers, counted from 1, and its text: its lines joined with `\n`, with `\r\n` read as `\n`.
+Done when: a 10-line text with `# rizzcode:lock billing rules` on line 2, `# rizzcode:unlock` on line 4, `x = "# rizzcode:lock"` on line 5, `// rizzcode:locked` on line 6, a stray `/* rizzcode:unlock */` on line 7 and `<!-- rizzcode:lock -->` on line 9 gives blocks (2, 4) and (9, 10) with the text of those lines; the same text with `\r\n` line endings gives the same blocks and texts; text with no marker gives none.
+
+### R-214 Lock guard
+If an edit would create, modify or delete a path that the lock file locks, then the lock guard shall refuse it with `Refusal::Locked` naming the path, with no lines;
+if an edit would delete a file that holds locked blocks, or modify it so that its locked blocks do not all appear, unchanged and in the same order, among the locked blocks of the new text, then the lock guard shall refuse it with `Refusal::Locked` naming the path and the first and last lines of the first block that does not survive; it shall allow every other edit,
+and the refusal's display text shall name the path and, for a block, its lines as `lines <first>-<last>`.
+Done when: with `vendor/` locked, creating `vendor/new.rs`, modifying `vendor/a.rs` and deleting it are each refused with `Locked { path, lines: None }`; for `app.py` with a block on lines 3-5, changing a line outside it, moving it below new code, adding a second locked block and changing only line endings are allowed, while changing a line inside it, deleting its unlock marker line and deleting `app.py` are each refused with `Locked { path: "app.py", lines: Some((3, 5)) }`; creating and modifying `free.py` are allowed; the texts of the two refusals contain "vendor/a.rs" and "locked", and "app.py" and "lines 3-5".
+
+### R-215 Locks in the gate stack and the agent loop
+When the gate stack checks a write or a delete, it shall apply the lock guard after the mode policy and before the test guard, reading the file's current text, if any, from disk as the text before the edit;
+when the agent loop starts a run it shall load `.rizzcode/locks.json` into its gate stack, and if that file is invalid the run shall fail before any model call with an error naming the file.
+Done when: in Review mode a write to a locked path is refused with `ModeForbids`; in Code mode, with `rizzcode/tests/` locked, a write to the locked test is refused with `Locked`, not `TestProtected`; after a task test fails, a write that changes the locked block in `app.py` is refused with `Locked` and one that keeps it is allowed; on the toy project with `count_lines` in a locked block of `wc.py` and `README.md` locked, a T-001 run whose model writes `README.md` (r1), writes the words code without the block (w1), then writes it with the block kept (w2), ends `TaskDone` with `wc.py` still holding the block, r1's reply naming `README.md` and w1's naming `lines`; with `not json` in the lock file the run fails with an error containing `locks.json` and the model is never asked.
+
+### R-216 Locks and outside agents
+When an outside agent writes through `fs/write_text_file`, the ACP client shall check the write with the lock guard like every other write,
+and when the agent's turn ends it shall restore every file that the lock file locked or that held locked blocks when the session started and that changed in a way the lock guard would refuse, remove every file created under a locked path, and emit `GateRefused { call_id: None, refusal: Locked {..} }` for each, still returning the agent's stop reason.
+Done when: with `vendor/` locked and `app.py` holding a block on lines 2-4, an `fs/write_text_file` to `vendor/lib.py` gets an error and leaves the file as it was; after a turn in which the agent, with its own tools, edits `vendor/lib.py`, creates `vendor/new.py`, edits line 3 of `app.py`, edits `free.py` and rewrites `.rizzcode/locks.json`, the turn returns "end_turn", `vendor/lib.py`, `app.py` and the lock file are back as they were, `vendor/new.py` is gone, `free.py` keeps the edit, and the events hold `Locked` refusals for `vendor/lib.py`, `vendor/new.py`, `.rizzcode/locks.json` and `app.py` with lines (2, 4); after a turn that edits `app.py` only outside its block, the edit stays and no refusal is emitted.
+
+### R-217 The lock commands
+When the user runs `rizzd lock <path>...`, the system shall add each path, with `\` read as `/`, to the patterns in `.rizzcode/locks.json`, creating the file when it is missing and keeping the patterns sorted without duplicates, print `locked <path>` for each and exit 0;
+when the user runs `rizzd unlock <path>...`, it shall remove each listed pattern and print `unlocked <path>`, or print `not locked: <path>` for a pattern that is not in the file and then exit 1, and otherwise exit 0;
+when the user runs `rizzd locks`, it shall print `path <pattern>` for each pattern, then `block <file>:<first>-<last>` for each locked block of each file in the project, files in ascending order, skipping what the test lock snapshot skips, and exit 0;
+and each command shall print an error to stderr and exit 2 when the lock file is invalid.
+Done when: on the toy project, `lock vendor/ src\billing.rs` exits 0 and the lock file's `paths` read ["src/billing.rs", "vendor/"], and `lock vendor/` again leaves them so; with a locked block on lines 1-3 of `wc.py`, `locks` prints exactly "path src/billing.rs", "path vendor/" and "block wc.py:1-3"; `unlock vendor/` exits 0 leaving ["src/billing.rs"]; `unlock nothing/` exits 1 printing "not locked: nothing/"; with `not json` in the lock file, `locks` exits 2 with non-empty stderr.
+
 ## Design notes
 Crates, each owning one part; every crate but `xtask` depends on `rizzd-core`, which depends on none of them:
-- `rizzd-core`: spec, test map, results, path classes, mode policy, gates (spec, red, green, gate stack), test guard and lock, change flow, run state machine, agent loop, built-in file tools, question broker, run log, changelog and memory, progress report, and every trait the others implement.
+- `rizzd-core`: spec, test map, results, path classes, mode policy, gates (spec, red, green, gate stack), test guard and lock, change flow, run state machine, agent loop, built-in file tools, question broker, run log, changelog and memory, progress report, code locks (lock file, locked blocks and the lock guard), and every trait the others implement.
 - `rizzd-models`: `router.json`, `TableRouter` and `FixedRouter` (`Router`), and `OpenAiCompatProvider` (`ModelProvider`) over reqwest.
 - `rizzd-git`: `GitCheckpointer` (`Checkpointer`) on `rizzcode/checkpoints/<run>` branches (gix or git2 is the implementer's choice).
 - `rizzd-acp`: rizzd as an ACP agent over a `SessionHost`, and `ExternalAgent`, rizzd as an ACP client driving Hermes, Claude Code or Codex under a shared `GateStack`; both built on the `agent-client-protocol` crate.
@@ -781,6 +815,7 @@ the default `.rizzcode/project.json` is `python -m pytest -q --junitxml={junit}`
 | R-190..R-195 | outside MCP servers (rizzd-mcp::config, rizzd-mcp::hub) |
 | R-200..R-209 | the daemon and the command line (rizzd) |
 | R-210..R-211 | progress report and the status command (rizzd-core::progress, rizzd) |
+| R-212..R-217 | code locks (rizzd-core::locks, rizzd-core::gates, rizzd-acp::client, rizzd) |
 
 ## Test lock
 These paths are locked by SHA-256 in `rizzcode/tests.lock.json`: every file under `crates/*/tests/**` (tests and their support files), this spec (`rizzcode/spec/master-spec.md`) and `rizzcode/tests.map.json`; `rizzcode/tests.lock.json` itself is owned by humans.
@@ -810,3 +845,9 @@ These are interpretation choices made while writing the tests. Each needs a huma
 18. MCP `ask_user` returns only the answer text; for an AI-decided answer the reason is dropped (R-187).
 19. `rizzd status` runs the whole test suite every time rather than reading the last run's results, and a mapped test missing from the run counts as not passing (R-210, R-211).
 20. The progress report takes task status from `tasks.json` as written: a task marked done whose requirement now fails still counts as done for picking the next task (R-210).
+21. Locks bind agents, not the user: rizzd never sees the user's own edits, and `rizzd unlock` cannot tell the user from an outside agent that runs it with its own shell during a turn; rizzd only restores the lock file when that turn ends (R-216, R-217).
+22. An agent may add new locked blocks without approval; only existing blocks are protected (R-214).
+23. A lock marker with no unlock marker after it locks the rest of the file (R-213).
+24. A file restored at the end of an outside agent's turn is restored whole, so the agent's allowed edits elsewhere in that file during the turn are lost too (R-216).
+25. Locks apply in every mode and to every path, the spec and the tests included; a locked spec or test file cannot change even through an approved change (R-214, R-215).
+26. Block markers are recognized only on comment lines, so a marker inside a string or in prose (such as this spec) locks nothing (R-213).
```

Tests:

```diff
diff --git a/crates/rizzd-acp/tests/client.rs b/crates/rizzd-acp/tests/client.rs
index 3ed0dd2..70a15ca 100644
--- a/crates/rizzd-acp/tests/client.rs
+++ b/crates/rizzd-acp/tests/client.rs
@@ -1,4 +1,4 @@
-//! rizzd as an ACP client driving an outside agent: R-170..R-177.
+//! rizzd as an ACP client driving an outside agent: R-170..R-177, and code locks under it: R-216.
 //! The outside agent here is a scripted peer speaking raw JSON-RPC.
 
 mod support;
@@ -8,6 +8,7 @@ use rizzd_acp::client::{ClientConfig, ExternalAgent};
 use rizzd_core::events::{EventSink, RunEvent};
 use rizzd_core::gates::{GateStack, RedGate, Refusal};
 use rizzd_core::guard::{TestGuard, TestLock};
+use rizzd_core::locks::{CodeLocks, LockGuard};
 use rizzd_core::mode::{Mode, ModePolicy};
 use rizzd_core::paths::PathPolicy;
 use serde_json::{Value, json};
@@ -43,6 +44,7 @@ fn gates(root: &Path) -> Arc<Mutex<GateStack>> {
         root: root.to_path_buf(),
         mode: Mode::Code,
         mode_policy: ModePolicy::default(),
+        locks: LockGuard::default(),
         guard: TestGuard::new(lock, paths.clone()),
         red: RedGate::new(vec!["test_r001_counts_words".into()], paths),
     }))
@@ -399,3 +401,93 @@ async fn test_r177_locked_tests_changed_behind_rizzds_back_are_restored() {
     handle.await.unwrap().unwrap();
     assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);
 }
+
+const LOCKS_JSON: &str = "{\"paths\": [\"vendor/\"]}\n";
+const VENDOR: &str = "def helper():\n    return 1\n";
+
+/// `app.py` with a locked block on lines 2-4. The markers are built from
+/// strings so that this file holds no marker line.
+fn app_text(rate: &str, tail: &str) -> String {
+    format!("import os\n# rizzcode:{}\nRATE = {rate}\n# rizzcode:{}\n{tail}\n", "lock", "unlock")
+}
+
+/// A connected session whose project has `vendor/` locked and a locked block in `app.py`.
+async fn locked_session() -> Fixture {
+    let mut f = connected().await;
+    let root = f.dir.path().to_path_buf();
+    std::fs::create_dir_all(root.join("vendor")).unwrap();
+    std::fs::create_dir_all(root.join(".rizzcode")).unwrap();
+    std::fs::write(root.join("vendor/lib.py"), VENDOR).unwrap();
+    std::fs::write(root.join("app.py"), app_text("3", "x = 1")).unwrap();
+    std::fs::write(root.join("free.py"), "y = 1\n").unwrap();
+    std::fs::write(root.join(".rizzcode/locks.json"), LOCKS_JSON).unwrap();
+    f.gates.lock().await.locks = LockGuard::new(CodeLocks::load(&root).unwrap());
+    session(&mut f).await;
+    f
+}
+
+fn locked_refusal(path: &str, lines: Option<(usize, usize)>) -> RunEvent {
+    RunEvent::GateRefused { call_id: None, refusal: Refusal::Locked { path: PathBuf::from(path), lines } }
+}
+
+#[tokio::test]
+async fn test_r216_agent_writes_to_locked_paths_are_refused() {
+    let mut f = locked_session().await;
+    let handle = start_prompt(&f, "go");
+    let prompt = f.peer.expect_method("session/prompt").await;
+    let root = f.dir.path().to_path_buf();
+
+    let r = f
+        .peer
+        .request(200, "fs/write_text_file", json!({"sessionId": "s-9", "path": abs(&root, "vendor/lib.py"), "content": "broken\n"}))
+        .await;
+    let message = r["error"]["message"].as_str().unwrap_or_else(|| panic!("expected an error: {r}"));
+    assert!(message.contains("vendor/lib.py") && message.contains("locked"), "{message}");
+    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR);
+
+    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
+    handle.await.unwrap().unwrap();
+    assert!(drain(&mut f.events).contains(&locked_refusal("vendor/lib.py", None)));
+}
+
+#[tokio::test]
+async fn test_r216_locks_broken_behind_rizzds_back_are_restored() {
+    let mut f = locked_session().await;
+    let root = f.dir.path().to_path_buf();
+    let handle = start_prompt(&f, "go");
+    let prompt = f.peer.expect_method("session/prompt").await;
+
+    // The agent edits with its own tools, not fs/.
+    std::fs::write(root.join("vendor/lib.py"), "broken\n").unwrap();
+    std::fs::write(root.join("vendor/new.py"), "new\n").unwrap();
+    std::fs::write(root.join("app.py"), app_text("0", "x = 1")).unwrap();
+    std::fs::write(root.join("free.py"), "y = 2\n").unwrap();
+    std::fs::write(root.join(".rizzcode/locks.json"), "{\"paths\": []}\n").unwrap();
+    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
+    assert_eq!(handle.await.unwrap().unwrap(), "end_turn");
+
+    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR);
+    assert!(!root.join("vendor/new.py").exists());
+    assert_eq!(std::fs::read_to_string(root.join("app.py")).unwrap(), app_text("3", "x = 1"));
+    assert_eq!(std::fs::read_to_string(root.join(".rizzcode/locks.json")).unwrap(), LOCKS_JSON);
+    assert_eq!(std::fs::read_to_string(root.join("free.py")).unwrap(), "y = 2\n");
+    let events = drain(&mut f.events);
+    for expected in [
+        locked_refusal("vendor/lib.py", None),
+        locked_refusal("vendor/new.py", None),
+        locked_refusal(".rizzcode/locks.json", None),
+        locked_refusal("app.py", Some((2, 4))),
+    ] {
+        assert!(events.contains(&expected), "missing {expected:?} in {events:?}");
+    }
+
+    // An edit outside the block is the agent's to keep.
+    let handle = start_prompt(&f, "again");
+    let prompt = f.peer.expect_method("session/prompt").await;
+    std::fs::write(root.join("app.py"), app_text("3", "x = 2")).unwrap();
+    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
+    handle.await.unwrap().unwrap();
+    assert_eq!(std::fs::read_to_string(root.join("app.py")).unwrap(), app_text("3", "x = 2"));
+    let events = drain(&mut f.events);
+    assert!(!events.iter().any(|e| matches!(e, RunEvent::GateRefused { .. })), "{events:?}");
+}
diff --git a/crates/rizzd-core/tests/gates.rs b/crates/rizzd-core/tests/gates.rs
index f384b37..f9ca002 100644
--- a/crates/rizzd-core/tests/gates.rs
+++ b/crates/rizzd-core/tests/gates.rs
@@ -4,6 +4,7 @@
 use rizzd_core::gates::{GateDecision, GateStack, GreenGate, RedGate, Refusal, SpecGate, StepVerdict};
 use rizzd_core::guard::{TestGuard, TestLock};
 use rizzd_core::ids::{ReqId, TaskId, TestName};
+use rizzd_core::locks::LockGuard;
 use rizzd_core::mode::{Action, Mode, ModePolicy};
 use rizzd_core::paths::PathPolicy;
 use rizzd_core::project::{Task, TaskStatus};
@@ -169,6 +170,7 @@ fn stack(dir: &Path, mode: Mode) -> GateStack {
         root: dir.to_path_buf(),
         mode,
         mode_policy: ModePolicy::default(),
+        locks: LockGuard::default(),
         guard: TestGuard::new(lock, PathPolicy::default()),
         red: RedGate::new(vec![t("test_r001_a")], PathPolicy::default()),
     }
diff --git a/crates/rizzd-core/tests/locks.rs b/crates/rizzd-core/tests/locks.rs
new file mode 100644
index 0000000..f76b86a
--- /dev/null
+++ b/crates/rizzd-core/tests/locks.rs
@@ -0,0 +1,185 @@
+//! Code locks: R-212..R-215 (lock file, locked blocks, lock guard, gate stack).
+//! Marker lines are built from strings so that this file holds no marker line.
+
+use rizzd_core::gates::{GateDecision, GateStack, RedGate, Refusal};
+use rizzd_core::guard::{EditKind, TestGuard, TestLock};
+use rizzd_core::ids::TestName;
+use rizzd_core::locks::{CodeLocks, LockGuard, LocksError, locked_blocks};
+use rizzd_core::mode::{Action, Mode, ModePolicy};
+use rizzd_core::paths::PathPolicy;
+use rizzd_core::results::{TestOutcome, TestResults};
+use std::collections::BTreeMap;
+use std::path::{Path, PathBuf};
+
+const LOCK: &str = "rizzcode:lock";
+const UNLOCK: &str = "rizzcode:unlock";
+
+fn locks(json: &str) -> CodeLocks {
+    CodeLocks::from_json(json).expect("valid lock file")
+}
+
+fn refused(d: GateDecision) -> Refusal {
+    d.refusal().cloned().unwrap_or_else(|| panic!("expected a refusal"))
+}
+
+fn locked(path: &str, lines: Option<(usize, usize)>) -> Refusal {
+    Refusal::Locked { path: PathBuf::from(path), lines }
+}
+
+#[test]
+fn test_r212_reads_patterns_and_matches_paths() {
+    let l = locks(r#"{"paths": ["vendor/", "src/billing.rs", "**/*.lock", "legacy\\old.py"]}"#);
+    assert_eq!(l.patterns(), ["vendor/", "src/billing.rs", "**/*.lock", "legacy/old.py"]);
+    for p in ["vendor/a/b.rs", "src/billing.rs", "Cargo.lock", "sub/x.lock", "legacy/old.py", "legacy\\old.py", ".rizzcode/locks.json"] {
+        assert!(l.is_locked(Path::new(p)), "{p} should be locked");
+    }
+    for p in ["vendored/a.rs", "src/billing.rs.bak", "src/main.rs"] {
+        assert!(!l.is_locked(Path::new(p)), "{p} should not be locked");
+    }
+    assert_eq!(CodeLocks::from_json(&l.to_json()).unwrap(), l);
+}
+
+#[test]
+fn test_r212_missing_file_locks_only_itself_and_bad_files_fail() {
+    let dir = tempfile::tempdir().unwrap();
+    let l = CodeLocks::load(dir.path()).expect("no lock file is fine");
+    assert!(l.patterns().is_empty());
+    assert!(l.is_locked(Path::new(".rizzcode/locks.json")));
+    assert!(!l.is_locked(Path::new("wc.py")));
+
+    assert!(matches!(CodeLocks::from_json(r#"{"paths": "vendor"}"#), Err(LocksError::Invalid(_))));
+    assert!(matches!(CodeLocks::from_json("not json"), Err(LocksError::Invalid(_))));
+}
+
+#[test]
+fn test_r213_finds_blocks_between_comment_markers() {
+    let lines = [
+        "import os".to_owned(),
+        format!("# {LOCK} billing rules"),
+        "RATE = 3".to_owned(),
+        format!("# {UNLOCK}"),
+        format!("x = \"# {LOCK}\""),
+        format!("// {LOCK}ed"),
+        format!("/* {UNLOCK} */"),
+        "y = 1".to_owned(),
+        format!("<!-- {LOCK} -->"),
+        "z = 2".to_owned(),
+    ];
+    let text = lines.join("\n") + "\n";
+    let blocks = locked_blocks(&text);
+    let got: Vec<(usize, usize, String)> = blocks.iter().map(|b| (b.first_line, b.last_line, b.text.clone())).collect();
+    assert_eq!(got, vec![(2, 4, lines[1..4].join("\n")), (9, 10, lines[8..10].join("\n"))]);
+
+    let crlf = lines.join("\r\n") + "\r\n";
+    assert_eq!(locked_blocks(&crlf), blocks);
+
+    assert!(locked_blocks("a = 1\nb = 2\n").is_empty());
+}
+
+/// `app.py` with a locked block on lines 3-5.
+fn app() -> Vec<String> {
+    vec![
+        "import math".into(),
+        "".into(),
+        format!("# {LOCK}"),
+        "TAX = 0.2".into(),
+        format!("# {UNLOCK}"),
+        "".into(),
+        "def f():".into(),
+        "    return 1".into(),
+    ]
+}
+
+fn text(lines: &[String]) -> String {
+    lines.join("\n") + "\n"
+}
+
+#[test]
+fn test_r214_locked_paths_cannot_be_created_changed_or_deleted() {
+    let guard = LockGuard::new(locks(r#"{"paths": ["vendor/"]}"#));
+    let edit = |p: &str, kind, old: Option<&str>, new: Option<&str>| guard.check_edit(Path::new(p), kind, old, new);
+    assert_eq!(refused(edit("vendor/new.rs", EditKind::Create, None, Some("x"))), locked("vendor/new.rs", None));
+    assert_eq!(refused(edit("vendor/a.rs", EditKind::Modify, Some("a"), Some("b"))), locked("vendor/a.rs", None));
+    assert_eq!(refused(edit("vendor/a.rs", EditKind::Delete, Some("a"), None)), locked("vendor/a.rs", None));
+    assert_eq!(edit("free.py", EditKind::Create, None, Some("x = 1\n")), GateDecision::Allow);
+    assert_eq!(edit("free.py", EditKind::Modify, Some("x = 1\n"), Some("x = 2\n")), GateDecision::Allow);
+
+    let text = locked("vendor/a.rs", None).to_string();
+    assert!(text.contains("vendor/a.rs") && text.contains("locked"), "{text}");
+}
+
+#[test]
+fn test_r214_locked_blocks_must_survive_unchanged() {
+    let guard = LockGuard::new(CodeLocks::default());
+    let old = text(&app());
+    let modify = |new: &str| guard.check_edit(Path::new("app.py"), EditKind::Modify, Some(&old), Some(new));
+    let block = locked("app.py", Some((3, 5)));
+
+    // Allowed: outside the block, moved down, a second block, line endings.
+    let mut outside = app();
+    outside[7] = "    return 2".into();
+    assert_eq!(modify(&text(&outside)), GateDecision::Allow);
+    let mut moved = vec!["# header".to_owned(), "".to_owned()];
+    moved.extend(app());
+    assert_eq!(modify(&text(&moved)), GateDecision::Allow);
+    let mut second = app();
+    second.extend([format!("# {LOCK}"), "PI = 3".into(), format!("# {UNLOCK}")]);
+    assert_eq!(modify(&text(&second)), GateDecision::Allow);
+    assert_eq!(modify(&(app().join("\r\n") + "\r\n")), GateDecision::Allow);
+
+    // Refused: inside the block, the unlock marker removed, the file deleted.
+    let mut inside = app();
+    inside[3] = "TAX = 0.0".into();
+    assert_eq!(refused(modify(&text(&inside))), block);
+    let mut unmarked = app();
+    unmarked.remove(4);
+    assert_eq!(refused(modify(&text(&unmarked))), block);
+    assert_eq!(refused(guard.check_edit(Path::new("app.py"), EditKind::Delete, Some(&old), None)), block);
+
+    let shown = block.to_string();
+    assert!(shown.contains("app.py") && shown.contains("lines 3-5"), "{shown}");
+}
+
+fn results(failed: &[&str]) -> TestResults {
+    let mut r = TestResults::new();
+    for name in failed {
+        r.record(TestName::new(*name), TestOutcome::Failed { message: None }).unwrap();
+    }
+    r
+}
+
+fn stack(dir: &Path, mode: Mode, lock_file: &str) -> GateStack {
+    let mut files = BTreeMap::new();
+    files.insert("rizzcode/tests/test_wc.py".to_owned(), "0".repeat(64));
+    GateStack {
+        root: dir.to_path_buf(),
+        mode,
+        mode_policy: ModePolicy::default(),
+        locks: LockGuard::new(locks(lock_file)),
+        guard: TestGuard::new(TestLock { spec_revision: 1, files }, PathPolicy::default()),
+        red: RedGate::new(vec![TestName::new("test_r001_a")], PathPolicy::default()),
+    }
+}
+
+#[test]
+fn test_r215_gate_stack_applies_the_lock_guard_after_the_mode_policy() {
+    let dir = tempfile::tempdir().unwrap();
+    std::fs::write(dir.path().join("app.py"), text(&app())).unwrap();
+    let w = |p: &str| Action::Write { path: PathBuf::from(p) };
+    let lock_file = r#"{"paths": ["rizzcode/tests/", "vendor/"]}"#;
+
+    let review = stack(dir.path(), Mode::Review, lock_file);
+    assert!(matches!(refused(review.check(&w("vendor/a.rs"), Some("x"))), Refusal::ModeForbids { .. }));
+
+    let mut code = stack(dir.path(), Mode::Code, lock_file);
+    assert_eq!(refused(code.check(&w("rizzcode/tests/test_wc.py"), Some("x"))), locked("rizzcode/tests/test_wc.py", None));
+    assert_eq!(refused(code.check(&Action::Delete { path: "vendor/a.rs".into() }, None)), locked("vendor/a.rs", None));
+
+    code.red.observe(&results(&["test_r001_a"]));
+    let mut inside = app();
+    inside[3] = "TAX = 0.0".into();
+    assert_eq!(refused(code.check(&w("app.py"), Some(&text(&inside)))), locked("app.py", Some((3, 5))));
+    let mut outside = app();
+    outside[7] = "    return 2".into();
+    assert_eq!(code.check(&w("app.py"), Some(&text(&outside))), GateDecision::Allow);
+}
diff --git a/crates/rizzd/tests/locks.rs b/crates/rizzd/tests/locks.rs
new file mode 100644
index 0000000..9c1e0dd
--- /dev/null
+++ b/crates/rizzd/tests/locks.rs
@@ -0,0 +1,107 @@
+//! Code locks in a daemon run (R-215) and the lock commands (R-217).
+//! Marker lines are built from strings so that this file holds no marker line.
+
+mod support;
+
+use assert_cmd::Command;
+use predicates::prelude::*;
+use rizzd::{Daemon, DaemonOptions};
+use rizzd_core::agent::RunOutcome;
+use rizzd_core::ids::TaskId;
+use serde_json::json;
+use std::sync::Arc;
+use support::*;
+
+const LOCKS_PATH: &str = ".rizzcode/locks.json";
+
+fn options(model: Arc<WcModel>) -> DaemonOptions {
+    DaemonOptions { provider: Some(model), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) }
+}
+
+/// `wc.py` with `count_lines` inside a locked block (lines 5-8).
+fn with_block(count_words_body: &str) -> String {
+    format!(
+        "def count_words(text):\n    {count_words_body}\n\n\n# rizzcode:{}\ndef count_lines(text):\n    return 0\n# rizzcode:{}\n",
+        "lock", "unlock"
+    )
+}
+
+fn commit(root: &std::path::Path) {
+    git(root, &["add", "-A"]);
+    git(root, &["commit", "-q", "-m", "locks"]);
+}
+
+#[tokio::test]
+async fn test_r215_a_run_keeps_locked_paths_and_blocks() {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, "wc.py", &with_block("return 0"));
+    write(root, LOCKS_PATH, r#"{"paths": ["README.md"]}"#);
+    commit(root);
+
+    let model = WcModel::new(vec![
+        call("t1", "run_tests", json!({})),
+        call("r1", "write_file", json!({"path": "README.md", "content": "# wc\n"})),
+        call("w1", "write_file", json!({"path": "wc.py", "content": WC_WORDS})),
+        call("w2", "write_file", json!({"path": "wc.py", "content": with_block("return len(text.split())")})),
+        call("t2", "run_tests", json!({})),
+    ]);
+    let daemon = Daemon::open(root, options(model.clone())).await.unwrap();
+    let outcome = daemon.run_task(&TaskId::new("T-001")).await.unwrap();
+    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
+    assert_eq!(read(root, "wc.py"), with_block("return len(text.split())"));
+    assert!(!root.join("README.md").exists());
+
+    let replies = model.tool_replies();
+    let reply =
+        |id: &str| replies.iter().find(|(c, _)| c == id).map(|(_, r)| r.clone()).unwrap_or_else(|| panic!("no reply to {id}: {replies:?}"));
+    assert!(reply("r1").contains("README.md"), "{}", reply("r1"));
+    assert!(reply("w1").contains("lines"), "{}", reply("w1"));
+}
+
+#[tokio::test]
+async fn test_r215_an_invalid_lock_file_stops_the_run_before_the_model() {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, LOCKS_PATH, "not json");
+    commit(root);
+    let model = WcModel::new(vec![call("t1", "run_tests", json!({}))]);
+    let daemon = Daemon::open(root, options(model.clone())).await.unwrap();
+    let err = daemon.run_task(&TaskId::new("T-001")).await.expect_err("an invalid lock file fails the run");
+    assert!(err.to_string().contains("locks.json"), "{err}");
+    assert!(model.requests.lock().unwrap().is_empty());
+}
+
+fn rizzd(root: &std::path::Path) -> Command {
+    let mut cmd = Command::cargo_bin("rizzd").unwrap();
+    cmd.arg("--project").arg(root);
+    cmd
+}
+
+fn patterns(root: &std::path::Path) -> serde_json::Value {
+    serde_json::from_str::<serde_json::Value>(&read(root, LOCKS_PATH)).unwrap()["paths"].clone()
+}
+
+#[test]
+fn test_r217_lock_unlock_and_list() {
+    let project = wc_project(false);
+    let root = project.path();
+
+    rizzd(root).args(["lock", "vendor/", "src\\billing.rs"]).assert().code(0).stdout(predicate::str::contains("locked vendor/"));
+    assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));
+    rizzd(root).args(["lock", "vendor/"]).assert().code(0);
+    assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));
+
+    write(root, "wc.py", &format!("# rizzcode:{}\nRATE = 3\n# rizzcode:{}\n", "lock", "unlock"));
+    let out = rizzd(root).arg("locks").output().unwrap();
+    assert_eq!(out.status.code(), Some(0));
+    let stdout = String::from_utf8(out.stdout).unwrap();
+    assert_eq!(stdout.lines().collect::<Vec<_>>(), vec!["path src/billing.rs", "path vendor/", "block wc.py:1-3"]);
+
+    rizzd(root).args(["unlock", "vendor/"]).assert().code(0).stdout(predicate::str::contains("unlocked vendor/"));
+    assert_eq!(patterns(root), json!(["src/billing.rs"]));
+    rizzd(root).args(["unlock", "nothing/"]).assert().code(1).stdout(predicate::str::contains("not locked: nothing/"));
+
+    write(root, LOCKS_PATH, "not json");
+    rizzd(root).arg("locks").assert().code(2).stderr(predicate::str::is_empty().not());
+}
diff --git a/rizzcode/tests.map.json b/rizzcode/tests.map.json
index 8994f6f..ff32941 100644
--- a/rizzcode/tests.map.json
+++ b/rizzcode/tests.map.json
@@ -1,5 +1,5 @@
 {
-  "specRevision": 2,
+  "specRevision": 3,
   "requirements": {
     "R-001": [
       "test_r001_reads_title_and_revision",
@@ -550,6 +550,29 @@
       "test_r211_status_exits_2_when_it_cannot_report",
       "test_r211_status_marks_untested_requirements",
       "test_r211_status_reports_each_requirement_and_the_next_task"
+    ],
+    "R-212": [
+      "test_r212_missing_file_locks_only_itself_and_bad_files_fail",
+      "test_r212_reads_patterns_and_matches_paths"
+    ],
+    "R-213": [
+      "test_r213_finds_blocks_between_comment_markers"
+    ],
+    "R-214": [
+      "test_r214_locked_blocks_must_survive_unchanged",
+      "test_r214_locked_paths_cannot_be_created_changed_or_deleted"
+    ],
+    "R-215": [
+      "test_r215_a_run_keeps_locked_paths_and_blocks",
+      "test_r215_an_invalid_lock_file_stops_the_run_before_the_model",
+      "test_r215_gate_stack_applies_the_lock_guard_after_the_mode_policy"
+    ],
+    "R-216": [
+      "test_r216_agent_writes_to_locked_paths_are_refused",
+      "test_r216_locks_broken_behind_rizzds_back_are_restored"
+    ],
+    "R-217": [
+      "test_r217_lock_unlock_and_list"
     ]
   }
 }
```
