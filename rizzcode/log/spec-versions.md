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

## r3 -> r4: Apply Ethan's decisions on the 26 r3 open questions, plus his extra requirements: questions block only their task and stay pending in a question store, listed by `rizzd status` and over ACP and MCP (R-221..R-226, R-235); tests that pass before any code raise a question instead of finishing the task (R-218); the spec gate cross-checks a task's requirements against the rest of the spec (R-219, R-220); spec drift blocks the stable checkpoint, and prompts that deviate from the spec become drafted spec changes (R-095, R-227, R-228, R-233, R-234); invalid answers show the card again and fail after three in a row (R-121, R-128, R-229), and skipped or partly answered questions become pending clarifying questions instead of being decided for the user (R-230..R-232), and every open point is asked up front, in one batch, before a spec change is drafted or a task runs from a prompt (R-236, R-237); the step limit is per project and asks to extend (R-079); new test files need approval (R-057); four permission modes control only how often the user is asked, with the gate stack in every mode (R-240..R-243); outside MCP tools count as command execution and run in Plan and Review only from an allowlist, asked on first use (R-190, R-194, R-195, R-244, R-245); `ask_user` returns the AI's reason (R-187); done tasks whose tests fail show as regressed (R-210, R-211); locks are enforced, by read-only files, a watch and partial reverts during an outside agent's turn and then by worktrees, and only the user adds locks, by commands that need a terminal (R-214, R-216, R-250..R-255); an approved change may lift a lock for one revision (R-250); and the back end for the editor's right-click entries: locking a selected block (R-256) and anchored comments that go with the next prompt or run as an edit limited to their lines (R-257..R-259). CONFIRM decisions move to the design notes; interpretation calls are open questions 27-51. Phase 2 items are listed as future work without requirements. The terminal tests use the new dev-dependency portable-pty (MIT) in crates/rizzd/Cargo.toml.

Spec:

```diff
diff --git a/rizzcode/spec/master-spec.md b/rizzcode/spec/master-spec.md
index 5568a14..287226e 100644
--- a/rizzcode/spec/master-spec.md
+++ b/rizzcode/spec/master-spec.md
@@ -1,5 +1,5 @@
 # rizzd master spec
-Revision: 3
+Revision: 4
 
 ## Goal
 rizzd is the RizzCode agent daemon, Phase 1 of RizzCode: a Rust daemon with no UI that takes a project's master spec and locked unit test suite and builds the code task by task, red then green, behind a spec gate, a red gate, a green gate, a test guard and a mode policy, writing a git checkpoint after every step, a structured run log and a changelog entry for every finished task. It is driven from the terminal and from editors over ACP, drives outside agents (Hermes, Claude Code, Codex) as an ACP client under the same gates, and serves its project to them over MCP. Phase 1 is done when rizzd builds a small Python CLI from a written spec and test suite with every gate enforced and a stable checkpoint after each task.
@@ -13,7 +13,9 @@ rizzd is the RizzCode agent daemon, Phase 1 of RizzCode: a Rust daemon with no U
 - Checkpoints live on per-run git branches and never move HEAD, the index or the user's branch.
 - No code is written before a requirement and a failing test exist for it; the spec and the tests change only together, through the change flow, with a human approving both.
 - The tests under `crates/*/tests/**`, this spec and `rizzcode/tests.map.json` are locked by hash; agents never edit them to get green.
-- Files, folders and blocks of code that the user locks (`.rizzcode/locks.json` and `rizzcode:lock` comment markers) are never changed by an agent, in any mode.
+- Files, folders and blocks of code that the user locks (`.rizzcode/locks.json` and `rizzcode:lock` comment markers) are never changed by an agent, in any mode, unless the user approved that path for the current spec revision; only the user adds, moves or removes locks.
+- A question blocks only the task that needs its answer: rizzd keeps working on every other ready task, and pending questions stay listed until they are answered.
+- Permission modes only change how often the user is asked: the gate stack (spec, red and green gates, test guard, lock guard, mode policy) applies in every permission mode, `dangerously_bypass` included.
 - Phase 1 has no UI: rizzd is driven from the terminal, over ACP and over MCP.
 - License: AGPL-3.0-only; every dependency must be compatible with it, and code taken from other projects keeps its own license files and copyright notices.
 - The end-to-end tests need `git` and Python 3 with pytest (`RIZZD_TEST_PYTHON`).
@@ -186,7 +188,7 @@ Done when: the texts contain "R-003", "R-002", "R-009", "failing test", "rizzcod
 
 ### R-050 Gate stack order
 When the gate stack checks a planned action, it shall apply the mode policy first, then for a write the lock guard (R-215) and the test guard, then the red gate, and shall return the first refusal, or allow the action when none refuses.
-Done when: in Review mode a write to the locked `rizzcode/tests/test_wc.py` is refused with `ModeForbids`; in Code mode it is refused with `TestProtected`, a write to `wc.py` is refused with `NoRedTest`, a read of `wc.py` and a new `rizzcode/tests/test_new.py` are allowed, and after a task test fails the write to `wc.py` is allowed.
+Done when: in Review mode a write to the locked `rizzcode/tests/test_wc.py` is refused with `ModeForbids`; in Code mode it is refused with `TestProtected`, a write to `wc.py` is refused with `NoRedTest`, a read of `wc.py` is allowed, a new `rizzcode/tests/test_new.py` is refused with `TestNotApproved` and allowed once that path is approved, and after a task test fails the write to `wc.py` is allowed.
 
 ### R-051 Test lock snapshot
 When the system snapshots the test lock of a project, it shall record the spec revision and, for every test and test-config file under the root, its root-relative path with `/` separators mapped to the lowercase hex SHA-256 of its bytes,
@@ -208,13 +210,17 @@ Done when: after approving `rizzcode/tests/test_wc.py`, modifying it is allowed
 
 ### R-055 Skip markers in new tests
 The system shall find skip markers in text by plain substring match against the `SKIP_MARKERS` list, which includes `#[ignore`, `@pytest.mark.skip`, `@pytest.mark.xfail` and `.only(`, returning the markers found in list order,
-and if a new test file's content holds a skip marker, then the test guard shall refuse it with `Refusal::SkipMarker` naming the path and the marker.
-Done when: plain test code has no markers; `@pytest.mark.xfail` above `@pytest.mark.skip(reason='x')` gives [`@pytest.mark.skip`, `@pytest.mark.xfail`]; `#[ignore]` gives [`#[ignore`]; `it.only(` gives [`.only(`]; creating `rizzcode/tests/test_new.py` with `@pytest.mark.skip` is refused with `SkipMarker { marker: "@pytest.mark.skip" }` and creating it without a marker is allowed.
+and if a new test file's content holds a skip marker, then the test guard shall refuse it with `Refusal::SkipMarker` naming the path and the marker, whether or not the path is approved.
+Done when: plain test code has no markers; `@pytest.mark.xfail` above `@pytest.mark.skip(reason='x')` gives [`@pytest.mark.skip`, `@pytest.mark.xfail`]; `#[ignore]` gives [`#[ignore`]; `it.only(` gives [`.only(`]; creating `rizzcode/tests/test_new.py` with `@pytest.mark.skip` is refused with `SkipMarker { marker: "@pytest.mark.skip" }` before and after the path is approved, and once it is approved, creating it without a marker is allowed.
 
 ### R-056 Guard ignores non-test files
 The test guard shall allow every create, modify and delete of a file that is neither a test nor a test-config file, even when its content holds a skip marker.
 Done when: create, modify and delete of `wc.py` with the content `@pytest.mark.skip`, and of `rizzcode/spec/master-spec.md`, are all allowed.
 
+### R-057 New test files need approval
+If an edit would create a test or test-config file that is not in the test lock and whose path has not been approved through the change flow, then the test guard shall refuse it with `Refusal::TestNotApproved` naming the path, in every mode, and the refusal's display text shall name the path and say that a new test needs the user's approval.
+Done when: creating `rizzcode/tests/test_new.py` and `pkg/conftest.py` without a marker is each refused with `TestNotApproved` naming that path, and its text contains the path and "approv"; after approving `rizzcode/tests/test_new.py`, creating it is allowed while creating `pkg/conftest.py` is still refused.
+
 ### R-060 Complete change proposals
 If a change proposal's reason, spec diff or test diff is empty or only whitespace, then the change flow shall refuse it with `ChangeError::MissingReason`, `MissingSpecDiff` or `MissingTestDiff` respectively.
 Done when: a reason of "  " gives `MissingReason`, an empty spec diff gives `MissingSpecDiff`, a test diff of "\n" gives `MissingTestDiff`, and a full proposal is accepted.
@@ -245,9 +251,9 @@ While `Gating`, when the spec gate refuses, the run machine shall move to `Refus
 Done when: `Gate(Refuse(NoRequirement))` gives `Refused { NoRequirement }` and `Gate(Allow)` gives `Red`.
 
 ### R-072 From red
-While `Red`, when a test run shows a task test failing the run machine shall move to `Green`, when the task tests and earlier tests all pass it shall move to `Checkpointing`,
+While `Red`, when a test run shows a task test failing the run machine shall move to `Green`, when the task tests and earlier tests all pass it shall stop with `StopReason::TestsPassedBeforeCode` naming the task tests in ascending order,
 and when the task tests pass but an earlier test fails it shall stay `Red`.
-Done when: a run with the task test passing and the earlier test failing stays `Red`; a run with the task test failing gives `Green`; from `Red`, a run with both passing gives `Checkpointing`.
+Done when: a run with the task test passing and the earlier test failing stays `Red`; a run with the task test failing gives `Green`; from `Red`, a run with both passing gives `Stopped { TestsPassedBeforeCode { tests: [test_task] } }`.
 
 ### R-073 From green to done
 While `Green`, when a test run shows the task tests and earlier tests all passing the run machine shall move to `Checkpointing`, and otherwise stay `Green`;
@@ -276,6 +282,10 @@ Done when: from `Green`, `QuestionAsked` gives `AwaitingUser { resume: Green }`,
 If an event is not valid in the current state, then the run machine shall return a `TransitionError` and leave the state unchanged.
 Done when: a test run in `Idle`, `StepTaken` or `Start` in `Gating`, and `Cancel`, `StepTaken` or `Start` in `TaskDone` are errors and the state stays `Idle`, `Gating` and `TaskDone`.
 
+### R-079 Run limits are per project
+The run machine shall take `max_steps` and `max_consecutive_failures` from the project's `.rizzcode/project.json`, defaulting to 40 and 3.
+Done when: a project with no `project.json` runs with `max_steps` 40 and `max_consecutive_failures` 3, and one with `{"max_steps": 2}` stops a run that only lists directories after exactly 2 model calls (R-090).
+
 ### R-080 Refused tasks never reach the model
 If the spec gate refuses the task, then the agent loop shall return `RunOutcome::Refused` with that refusal and emit `GateRefused` with no call ID, without asking the model.
 Done when: running T-003, whose R-003 has no tests, returns `Refused { NoTests { id: R-003 } }`, the model is called 0 times and the events include `GateRefused { call_id: None, refusal: NoTests { id: R-003 } }`.
@@ -297,12 +307,12 @@ When the model calls `run_tests`, the agent loop shall run the project's tests t
 Done when: after a `run_tests` call the test runner ran at least once, the tool reply mentions `test_r001_counts` and the events include `TestsRan { passed: 0, failed: 1, failing: [test_r001_counts] }`.
 
 ### R-085 Happy path
-When the green gate reports the task done, the agent loop shall write a stable checkpoint, stop asking the model and return `RunOutcome::TaskDone` with that checkpoint, every earlier checkpoint of the run being unstable.
+When the green gate reports the task done and the drift check finds nothing (R-095), the agent loop shall write a stable checkpoint, stop asking the model and return `RunOutcome::TaskDone` with that checkpoint, every earlier checkpoint of the run being unstable.
 Done when: the script run tests (red), write `wc.py`, run tests (green) returns `TaskDone` with a stable checkpoint, `wc.py` holds the written code, the tests ran twice, the model was called 3 times, and only the last checkpoint is stable.
 
 ### R-086 Checkpoint every step
-The agent loop shall write a checkpoint at the start of a run and after every model step, each recording the model name, the latest test run as `(passed, total)` and the chat so far as a JSON array of messages, the run-start checkpoint being unstable.
-Done when: on the happy path the number of checkpoints is the number of model calls plus one, the first is unstable, and the last records model "fake-model", tests `(1, 1)` and a non-empty chat array.
+The agent loop shall write a checkpoint at the start of a run and after every model step, and one more, the stable one, when a task finishes, each recording the model name, the latest test run as `(passed, total)` and the chat so far as a JSON array of messages, the run-start checkpoint being unstable.
+Done when: on the happy path the number of checkpoints is the number of model calls plus two, the first is unstable, and the last records model "fake-model", tests `(1, 1)` and a non-empty chat array.
 
 ### R-087 Events trace the run
 While a run proceeds, the agent loop shall emit `RunStarted` (run, task, mode) first and `RunFinished` last, a `Reasoning` event for the model's reasoning, a `ToolCall` before the matching `ToolResult` (with its outcome and the files it touched), and a `Checkpointed` event for each checkpoint.
@@ -337,9 +347,9 @@ While running in Review mode, the agent loop shall refuse source writes with `Re
 Done when: a `write_file` of `wc.py` in Review mode leaves `wc.py` absent and emits `GateRefused { call_id: Some("c2"), refusal: ModeForbids { mode: Review, .. } }`.
 
 ### R-095 Drift check
-When a task turns green, the agent loop shall ask the checkpointer for the diff from the run-start checkpoint to the stable checkpoint, pass the task's requirements and that diff to the drift checker once, and emit `DriftFlagged` for each flag,
-and drift flags shall not stop the task from finishing.
-Done when: with one flag on `wc.py`, the run still returns `TaskDone`, the drift checker is called once with [R-001] and a diff containing "+def count(s):", the diff asked for is from `cp-1` to the last checkpoint, and `DriftFlagged { path: "wc.py", reason: "prints debug output" }` is emitted.
+When a task turns green, the agent loop shall write that step's checkpoint as unstable, ask the checkpointer for the diff from the run-start checkpoint to it, and pass the task's requirements and that diff to the drift checker once;
+when the drift checker returns no flag it shall write a stable checkpoint and finish the task, and when it returns flags it shall emit `DriftFlagged` for each, write no stable checkpoint and stop with `StopReason::Drift` carrying the flags.
+Done when: with no flag the run returns `TaskDone`, the diff asked for is from `cp-1` to the checkpoint just before the stable one, and the drift checker was called once with [R-001] and a diff containing "+def count(s):"; with one flag on `wc.py` the run returns `Stopped { Drift { flags: [{ path: "wc.py", reason: "prints debug output" }] } }`, no checkpoint is stable, and `DriftFlagged { path: "wc.py", reason: "prints debug output" }` is emitted.
 
 ### R-096 Model drift checker
 When the model drift checker checks a diff, it shall send the routed model the requirement texts and the diff with no tools offered, and read its reply as `{"flags": [{"path", "reason"}]}`;
@@ -351,13 +361,27 @@ If the model tries to write a locked test file, then the agent loop shall refuse
 Done when: with a lock, a `write_file` of `rizzcode/tests/test_wc.py` leaves its content unchanged and emits `GateRefused { call_id: Some("c2"), refusal: TestProtected { path: rizzcode/tests/test_wc.py } }`.
 
 ### R-098 Tests are locked at run start
-When a project has no test lock, the agent loop shall snapshot the existing test and test-config files at the start of the run and protect them as locked tests for the run.
-Done when: without `rizzcode/tests.lock.json`, the same write to `rizzcode/tests/test_wc.py` is refused with `TestProtected`, the file is unchanged and the `GateRefused` event is emitted.
+When a project has no test lock, the agent loop shall snapshot the existing test and test-config files at the start of the run and protect them as locked tests for the run, and shall emit `RunEvent::Warning` saying that there is no test lock and that the user should review the tests and run `rizzd tests lock`.
+Done when: without `rizzcode/tests.lock.json`, the same write to `rizzcode/tests/test_wc.py` is refused with `TestProtected`, the file is unchanged, the `GateRefused` event is emitted, and a `Warning` whose text contains "no test lock" and "rizzd tests lock" is emitted before the first `ToolCall`; with a lock no `Warning` is emitted.
 
 ### R-099 Model errors
 If the model provider returns an error, then the agent loop shall stop the run with `StopReason::ModelError` whose message contains the provider's error text.
 Done when: a `Transport("connection refused")` error returns `Stopped { ModelError { message } }` with "connection refused" in the message.
 
+### R-218 Tests that pass before any code
+If the task's tests and the earlier tests all pass in a test run before any of the task's tests was seen failing, then the agent loop shall stop with `StopReason::TestsPassedBeforeCode` naming the task's tests, write no stable checkpoint and not call the drift checker, whether the tests ran on the model's `run_tests` call or after a plain reply.
+Done when: a `run_tests` call whose run has `test_r001_counts` passing returns `Stopped { TestsPassedBeforeCode { tests: [test_r001_counts] } }` after one model call, with no stable checkpoint and no drift check; a plain "done" as the first reply with the same results returns the same outcome.
+
+### R-219 Spec cross-check in the loop
+When a Code-mode run passes the spec gate, the agent loop shall pass the task's requirements and the spec's other requirements, in spec order, to the spec cross-checker once before asking the model for a step, and emit `SpecConflict { requirement, with, reason, contradiction }` for each conflict it returns;
+a conflict that is not a contradiction shall not stop the run, and a contradiction shall stop it with `StopReason::SpecContradiction` carrying the contradictions before any model step, unless the project's question store holds an answered `spec_conflict` question for the task whose answer is "Keep the spec as it is and build the task" (R-225), in which case contradictions are reported like other conflicts; Plan and Review runs skip the check.
+Done when: with a warning on R-001 against R-002 the happy path still ends `TaskDone`, `SpecConflict { requirement: R-001, with: R-002, contradiction: false, .. }` is emitted, and the checker was called once with [R-001] and [R-002, R-003]; with a contradiction the run returns `Stopped { SpecContradiction { .. } }` and the model is never called; with that contradiction and an answered "Keep the spec as it is and build the task" question for T-001 the run ends `TaskDone`; a Review run does not call the checker.
+
+### R-220 Model spec cross-checker
+When the model spec cross-checker checks a task's requirements, it shall send the Plan route the task's requirements and the other requirements (ID, title, text and done condition) with no tools offered, and read its reply as `{"conflicts": [{"requirement", "with", "reason", "contradiction"}]}`, where an object without `conflicts` means no conflict;
+if the reply is not a JSON object, then it shall return one conflict that is not a contradiction, with `with` empty, whose reason says the check was inconclusive.
+Done when: a reply naming a contradiction between R-001 and R-002 gives exactly that conflict; the request contains R-001's and R-002's text and offers no tools; the reply `{"flags": []}` gives no conflict; "Looks fine!" gives one conflict, not a contradiction, whose reason contains "inconclusive".
+
 ### R-100 File tools
 The tool registry built with the file tools shall hold `list_dir`, `read_file` and `write_file`, listed by name in ascending order, with `read_file` and `list_dir` having the `Read` effect and `write_file` the `Write` effect,
 each declaring an object input schema that requires `path`; each tool shall declare the actions a call would take, and if a required argument is missing, then it shall fail with `ToolError::InvalidArgs`.
@@ -411,8 +435,8 @@ Done when: answering "Postgres" returns `Given { question_id: "Q-1", text: "Post
 
 ### R-121 Picking an option
 When the user picks an option by index, the interactive broker shall answer with the text of that option on the shown card,
-and if the index is out of range, then it shall fail with `QuestionError::BadPick` giving the index and the number of options.
-Done when: picking 1 on the original card answers "Postgres"; picking 5 fails with `BadPick { index: 5, len: 2 }`.
+and if the index is out of range, then it shall show the same card again with a notice giving the index and the number of options (R-229).
+Done when: picking 1 on the original card answers "Postgres"; picking 5 shows the `Original` card again with a notice containing "5" and "2", and then picking 1 answers "Postgres".
 
 ### R-122 Rephrase
 When the user asks for a rephrase, the interactive broker shall show a `Rephrased` card with the clarifier's rewording of the question, keeping the question ID.
@@ -440,8 +464,12 @@ When the interactive broker handles a question, it shall emit one `Question` eve
 Done when: a rephrase round then the answer "Postgres" emits exactly `Question { id: "Q-1", text: "Which database?" }` and `Answered { id: "Q-1", answer: "Postgres" }`.
 
 ### R-128 Confirm without a pick
-If the user confirms or rejects when the shown card is not an AI pick, then the interactive broker shall fail with `QuestionError::UnexpectedResponse`.
-Done when: Confirm on the original card fails with `UnexpectedResponse`.
+If the user confirms or rejects when the shown card is not an AI pick, then the interactive broker shall show the same card again with a notice saying there is no AI pick to confirm or reject.
+Done when: Confirm on the original card shows the `Original` card again with a notice containing "no AI pick", and answering "Postgres" then returns that answer; Reject on the original card does the same.
+
+### R-229 Three invalid answers in a row
+If the user gives three invalid responses in a row (out-of-range picks, or Confirm or Reject on a card that is not an AI pick), then the interactive broker shall fail with the error of the third, `QuestionError::BadPick` or `QuestionError::UnexpectedResponse`; a valid response shall reset the count, and every card shown, re-shown ones included, shall count toward `max_rounds`.
+Done when: picks 5, 6 and 7 on a two-option card fail with `BadPick { index: 7, len: 2 }` after exactly 3 cards; Confirm, Confirm, Reject fails with `UnexpectedResponse`; pick 5, Rephrase, pick 5, pick 5, then pick 0 answers "SQLite".
 
 ### R-129 Model clarifier
 When the model clarifier rephrases, fleshes out or decides a question, it shall send the routed model a request containing the question text and read its JSON reply: `{"text"}` for a rephrase, `{"options": [{"label", "tradeoffs"}]}` for flesh-out, `{"pick", "reason"}` for a decision;
@@ -511,8 +539,8 @@ When the git checkpointer restores a checkpoint, it shall put the checkpoint's f
 Done when: after checkpointing `a.txt` as "v1\n" and editing it to "v2\n", restoring gives "v1\n", the chat state `["v1 chat"]` and the checkpoint's ID, with HEAD unchanged and no `.rizzcode-checkpoint`.
 
 ### R-147 Restore the last stable checkpoint
-When the git checkpointer restores a run's last stable checkpoint, it shall restore that checkpoint's files and chat state, bring back files deleted since, remove files that only later checkpoints of the run hold, and keep files no checkpoint holds.
-Done when: after a stable checkpoint, a broken edit, a new file, a deleted file and an unstable checkpoint, then a user file, restoring gives the stable checkpoint's ID and chat, `a.txt` "v1\n", `keep.txt` back, `new.txt` gone and the user's `mine.txt` kept.
+When the git checkpointer restores a run's last stable checkpoint, it shall restore that checkpoint's files and chat state, bring back files deleted since, remove files that only later checkpoints of the run hold, keep files no checkpoint holds, and return the kept files' root-relative paths in ascending order.
+Done when: after a stable checkpoint, a broken edit, a new file, a deleted file and an unstable checkpoint, then a user file, restoring gives the stable checkpoint's ID and chat, `a.txt` "v1\n", `keep.txt` back, `new.txt` gone, the user's `mine.txt` kept and `kept` equal to [`mine.txt`].
 
 ### R-148 No stable checkpoint
 If a run has no stable checkpoint, then restoring its last stable checkpoint shall fail with `CheckpointError::NoStableCheckpoint` naming the run and change no file.
@@ -609,7 +637,7 @@ If the outside agent answers `initialize` with a protocol version other than 1,
 Done when: an answer with protocolVersion 2 fails with `UnsupportedProtocol(2)`.
 
 ### R-172 Offering rizzd's MCP server to the agent
-When rizzd opens a session on an outside agent, it shall send `session/new` with `cwd` the project root and exactly one MCP server named `rizzcode` whose command is the rizzd executable and whose args are `mcp`, `--project`, <project root>, and return the agent's session ID.
+When rizzd opens a session on an outside agent, it shall send `session/new` with `cwd` the agent's working directory (the project root, or the session's worktree when worktree isolation is on, R-254) and exactly one MCP server named `rizzcode` whose command is the rizzd executable and whose args are `mcp`, `--project`, <project root>, and return the agent's session ID.
 Done when: session/new carries the project root as cwd and one server {name "rizzcode", command `/opt/rizzd/bin/rizzd`, args ["mcp", "--project", <root>]}, and the call returns "s-9".
 
 ### R-173 Prompting an outside agent
@@ -620,28 +648,28 @@ Done when: the prompt params are `{sessionId: "s-9", prompt: [{type: text, text:
 
 ### R-174 Agent writes pass the gates
 When an outside agent calls `fs/write_text_file`, rizzd shall check the write through the gate stack and write the file only if it is allowed, and if it is refused or outside the project root, then it shall answer with a JSON-RPC error and leave the file untouched.
-Done when: a source write before red, a write to the locked test, a new test file with `@pytest.mark.skip` and a write outside the root all get errors and change nothing; a new test file without a marker is written.
+Done when: a source write before red, a write to the locked test, a new test file with `@pytest.mark.skip`, a new test file without a marker whose path is not approved, and a write outside the root all get errors and change nothing; once the new test file's path is approved, it is written.
 
 ### R-175 Agent reads stay in the project
 When an outside agent calls `fs/read_text_file`, rizzd shall return the content of a file inside the project root, and if the path is outside the root, then it shall answer with an error that does not reveal the content.
 Done when: reading `wc.py` returns its content; reading a file in another directory gets an error not containing "hunter2"; reading `<root>/../escape.txt` gets an error.
 
 ### R-176 Permission requests
-When an outside agent sends `session/request_permission`, rizzd shall turn its kind and locations into actions (`read` as Read, `edit` as Write, `delete` as Delete, `execute` as Exec), check them through the gate stack, and select an `allow_once` option only when every action is allowed and a `reject_once` option otherwise;
-an `edit` with no locations or an unknown kind shall be rejected.
-Done when: read of `wc.py` selects "yes" (allow_once, not "always"); edit and delete of the locked test, an edit of `wc.py` before red, an edit with no locations and kind `teleport` select "no"; an edit of a new test file and `execute` in Code mode select "yes"; `execute` after the gate stack switches to Plan mode selects "no".
+When an outside agent sends `session/request_permission`, rizzd shall turn its kind and locations into actions (`read` as Read, `edit` as Write, `delete` as Delete, `execute` as Exec), check them through the gate stack, and select a `reject_once` option when any action is refused, an `edit` has no locations or the kind is unknown;
+otherwise it shall answer as the permission policy decides for the session's permission mode (R-241): an `allow_always` option for `AllowAlways` (an `allow_once` option when the agent offers none), an `allow_once` option for `AllowOnce`, and for `Ask` the option that matches the user's answer to a permission card (R-242).
+Done when: in the default `auto` mode, a read of `wc.py` selects "always"; edit and delete of the locked test, an edit of `wc.py` before red, an edit of a new test file, an edit with no locations and kind `teleport` select "no"; after red an edit of `wc.py` selects "yes"; `execute` with no user to ask selects "no", and `execute` after the gate stack switches to Plan mode selects "no".
 
 ### R-177 Locked tests restored after a turn
 When an outside agent's turn ends, rizzd shall restore every locked test file that changed or disappeared during the turn to its locked content, and report a change as `GateRefused` with no call ID and `Refusal::TestProtected` naming the path, while still returning the agent's stop reason.
-Done when: a locked test rewritten outside `fs/` reads its original text after the turn, the turn returns "end_turn" and `GateRefused { call_id: None, refusal: TestProtected { path: rizzcode/tests/test_wc.py } }` is emitted; a locked test deleted during a later turn is back afterwards.
+Done when: a locked test rewritten outside `fs/` (its read-only flag cleared first, R-251) reads its original text after the turn, `GateRefused { call_id: None, refusal: TestProtected { path: rizzcode/tests/test_wc.py } }` is emitted and the turn returns the agent's stop reason; a locked test deleted during a later turn is back afterwards.
 
 ### R-180 MCP handshake
 When an MCP client sends `initialize`, the system shall answer with the client's protocol version, `serverInfo.name` "rizzd" and the `tools` capability.
 Done when: version "2025-11-25" is echoed with serverInfo.name "rizzd" and a tools capability object, and version "2025-06-18" is echoed too.
 
-### R-181 The seven project tools
-When an MCP client lists tools, the system shall offer exactly `get_spec`, `update_spec`, `list_tasks`, `run_tests`, `checkpoint`, `ask_user` and `log_change`, each with a description and an object input schema whose `required` lists its mandatory arguments.
-Done when: the tool names equal the seven, each has a non-empty description and an inputSchema of type object, `update_spec` requires exactly reason, spec_diff and test_diff, and `ask_user` requires exactly question.
+### R-181 The project tools
+When an MCP client lists tools, the system shall offer exactly `get_spec`, `update_spec`, `list_tasks`, `run_tests`, `checkpoint`, `ask_user`, `log_change`, `list_questions` and `answer_question`, each with a description and an object input schema whose `required` lists its mandatory arguments.
+Done when: the tool names equal the nine, each has a non-empty description and an inputSchema of type object, `update_spec` requires exactly reason, spec_diff and test_diff, `ask_user` requires exactly question, and `answer_question` requires exactly id.
 
 ### R-182 The get_spec tool
 When an MCP client calls `get_spec`, the system shall return the current spec as `structuredContent` `{revision, text}`, and, as for every tool result, the same JSON as a text content block.
@@ -664,8 +692,8 @@ When an MCP client calls `checkpoint` with a message, the system shall write a c
 Done when: checkpoint "wc counts words" returns `{"id": "abc1234", "stable": false}` and reaches the service; log_change "Count words" [R-001] returns `{"logged": true}` and the service got that summary and R-001.
 
 ### R-187 The ask_user tool
-When an MCP client calls `ask_user`, the system shall ask the user the question with its options (none when absent) and return `{"answer": ...}` holding the answer text, or the pick when the AI decided.
-Done when: "Which database?" with options Postgres and SQLite returns `{"answer": "Postgres"}` and the service saw that text and those options; a decided answer returns `{"answer": "SQLite"}` and the question had no options.
+When an MCP client calls `ask_user`, the system shall ask the user the question with its options (none when absent) and return `{"answer": ...}` holding the answer text, or, when the AI decided, `{"answer": <pick>, "reason": <reason>}`.
+Done when: "Which database?" with options Postgres and SQLite returns exactly `{"answer": "Postgres"}` and the service saw that text and those options; a decided answer returns `{"answer": "SQLite", "reason": "one file, no server"}` and the question had no options.
 
 ### R-188 Service errors
 If the project service fails, then the system shall return a tool result with `isError: true` whose text holds the error.
@@ -675,9 +703,13 @@ Done when: a failing `run_tests` returns isError true with "pytest not found" in
 If an MCP client calls an unknown tool or leaves out a required argument, then the system shall answer with an error (a JSON-RPC error or an `isError` result), call no service, and keep serving.
 Done when: `rm_rf` and `update_spec` with only a reason are errors, no proposal reaches the service, and a following `get_spec` still returns revision 3.
 
+### R-235 Questions over MCP
+When an MCP client calls `list_questions`, the system shall return `{"questions": [{id, task, kind, text, options}]}` holding the pending questions, and when it calls `answer_question` with an `id` and either an `answer` text or a `pick` index, it shall record that answer as `rizzd answer` does (R-224) and return `{"id", "answer"}`, the answer being the picked option's text for a pick; a missing answer and pick, or an answer the service refuses, shall give an `isError` result.
+Done when: `list_questions` returns Q-1 for T-001 with its kind, text and two options; `answer_question {id: "Q-1", pick: 0}` returns `{"id": "Q-1", "answer": "The feature already exists: mark the task done"}` and the service got Q-1 with that pick; `answer_question {id: "Q-1"}` and an answer to unknown Q-9 are errors.
+
 ### R-190 Servers in mcp.json
-When the system reads `mcp.json` shaped `{"mcpServers": {...}}`, it shall read an entry with `command` (and optional `args` and `env`) as a stdio server and an entry with `url` as an HTTP server, and an empty object as no servers.
-Done when: `docs` parses as stdio `docs-mcp` with args ["--stdio"] and env LEVEL=info, `issues` as HTTP `http://localhost:9000/mcp`, `bare` as stdio with no args or env, and `{}` gives the default empty config.
+When the system reads `mcp.json` shaped `{"mcpServers": {...}}`, it shall read an entry with `command` (and optional `args` and `env`) as a stdio server and an entry with `url` as an HTTP server, each with an optional `allow` list of the server's tool names allowed in Plan and Review modes (`"*"` for all of them), and an empty object as no servers.
+Done when: `docs` parses as stdio `docs-mcp` with args ["--stdio"], env LEVEL=info and allow ["lookup"], `issues` as HTTP `http://localhost:9000/mcp` with allow ["*"], `bare` as stdio with no args, env or allow, and `{}` gives the default empty config; the config's tool allowlist allows `docs__lookup` and `issues__create_issue` and not `docs__mutate` or `bare__x`.
 
 ### R-191 Validating mcp.json
 If a server entry has both `command` and `url` or neither, then the system shall reject it with `McpConfigError::Ambiguous`; if a server name uses anything but ASCII letters, digits, `-` and `_`, or contains `__`, then with `McpConfigError::BadName`; and if the file is not valid JSON, then with `McpConfigError::Invalid`.
@@ -692,13 +724,13 @@ The system shall name an outside MCP tool `<server>__<tool>` in its tool registr
 Done when: `docs` / `lookup` gives `docs__lookup` and `issue-tracker` / `create_issue` gives `issue-tracker__create_issue`.
 
 ### R-194 MCP tool effects
-The system shall treat an outside MCP tool whose `readOnlyHint` annotation is true as a read and every other outside MCP tool as command execution.
-Done when: `Some(true)` gives `Effect::Read` and `Some(false)` and `None` give `Effect::Exec`.
+The system shall treat every outside MCP tool as command execution, whatever its `readOnlyHint` annotation says: each one has the `Exec` effect and a call declares one `CallTool` action naming the tool's namespaced name.
+Done when: `Some(true)`, `Some(false)` and `None` all give `Effect::Exec`.
 
 ### R-195 MCP hub
 When the MCP hub starts, it shall connect to every configured server, mark a server that fails to start as failed while the others still load, and offer the tools of each ready server under namespaced names with the server's input schema,
-a read tool declaring no actions and any other tool declaring one `Exec` of its namespaced name; a call shall return the text content as the output text and `structuredContent` as data, and an `isError` result shall fail with `ToolError::Failed` holding the text.
-Done when: `docs` is `Ready { tools: 2 }`, `broken` is `Failed`, `absent` has no status; the tools are [docs__lookup, docs__mutate] with effects Read and Exec, lookup's schema requires ["q"], lookup declares [] and mutate [Exec "docs__mutate"]; lookup "rizz" returns text "found rizz" and data `{"q": "rizz"}`; mutate fails with `Failed` containing "read-only filesystem".
+each tool declaring one `CallTool` of its namespaced name; a call shall return the text content as the output text and `structuredContent` as data, and an `isError` result shall fail with `ToolError::Failed` holding the text.
+Done when: `docs` is `Ready { tools: 2 }`, `broken` is `Failed`, `absent` has no status; the tools are [docs__lookup, docs__mutate], both with effect Exec, lookup's schema requires ["q"], lookup declares [CallTool "docs__lookup"] and mutate [CallTool "docs__mutate"]; lookup "rizz" returns text "found rizz" and data `{"q": "rizz"}`; mutate fails with `Failed` containing "read-only filesystem".
 
 ### R-200 Opening the daemon
 When the daemon opens a project root, it shall load the project and require a git repository, and serve the project's spec through its project services;
@@ -711,8 +743,8 @@ when the task does not end `TaskDone`, it shall change neither file.
 Done when: T-001 ends `TaskDone` with a stable checkpoint, the task list reads T-001 done and T-002 todo, `wc.py` holds the words code, a CHANGELOG line with "(R-001)" starts "- 2026-12-05 " and ends "[checkpoint <first 7 of the ID>]", and exactly one `.jsonl` log exists containing "run_started" and "run_finished"; the refused T-003 returns `Refused { NoTests { id: R-003 } }`, leaves every task todo and the changelog unchanged, and the model is never asked.
 
 ### R-202 Running every ready task
-When the daemon runs the ready tasks, it shall run the next ready task, one after another in dependency order, until none is ready or a run ends other than `TaskDone`, and return each task with its outcome.
-Done when: on the toy project with R-003, it runs T-001 and T-002 to `TaskDone` and T-003 to `Refused { NoTests { id: R-003 } }`, and the task list reads T-001 done, T-002 done, T-003 todo.
+When the daemon runs the ready tasks, it shall run the next ready task, one after another in dependency order, until none is ready or a run ends `Refused` or `Stopped`, and return each task with its outcome; a run that ends `Blocked` (R-221) shall not stop the others.
+Done when: on the toy project with R-003, it runs T-001 and T-002 to `TaskDone` and T-003 to `Refused { NoTests { id: R-003 } }`, and the task list reads T-001 done, T-002 done, T-003 todo; with the words code already in `wc.py` and T-002 depending on nothing, T-001 ends `Blocked`, T-002 still runs to `TaskDone`, and the task list reads T-001 blocked and T-002 done.
 
 ### R-205 The check command
 When the user runs `rizzd --project <dir> check`, the system shall print `spec r<N>: ready` and exit 0 when the spec is ready, print one line per problem and exit 1 when it is not, and print an error to stderr and exit 2 when the project cannot be loaded.
@@ -723,8 +755,8 @@ When the user runs `rizzd tests lock`, the system shall write `rizzcode/tests.lo
 Done when: after deleting the lock, `tests lock` exits 0 and writes a lock at revision 1 holding `rizzcode/tests/test_wc.py` and `pytest.ini`; `tests verify` exits 0, and after editing the test file exits 1 printing its path.
 
 ### R-207 The restore command
-When the user runs `rizzd restore --run <run>`, the system shall restore the run's last stable checkpoint and exit 0, or exit 1 when the run has none, leaving the current branch as it was.
-Done when: before any checkpoint the command exits 1; after a stable checkpoint of the words code and an unstable one of "garbage", it exits 0, `wc.py` holds the words code and HEAD is still `main`.
+When the user runs `rizzd restore --run <run>`, the system shall restore the run's last stable checkpoint, print `kept <path>` for each file the restore kept (R-147), and exit 0, or exit 1 when the run has none, leaving the current branch as it was.
+Done when: before any checkpoint the command exits 1; after a stable checkpoint of the words code, an unstable one of "garbage" and a new `notes.txt` written after both, it exits 0, `wc.py` holds the words code, `notes.txt` is still there, stdout has the line "kept notes.txt" and HEAD is still `main`.
 
 ### R-208 ACP and MCP on stdio
 When the user runs `rizzd acp` or `rizzd mcp`, the system shall serve ACP or MCP respectively over stdin and stdout and exit 0 when stdin closes.
@@ -736,13 +768,13 @@ Done when: both tasks end `TaskDone` with stable checkpoints whose tests are `(1
 
 ### R-210 Progress report
 When the system builds a progress report from a spec, its test map, a test run and the task list, it shall list every requirement in spec order with its ID, title and state: `Done` when tests are mapped to it and every one passed, `Failing` with its mapped tests that did not pass (failed, skipped or absent from the run), in map order, when tests are mapped to it and any did not pass, and `Untested` when no test is mapped to it;
-it shall count the done requirements and all requirements, and name the next ready task as `TaskList::next_ready` picks it, or none.
-Done when: for a spec ordered R-002, R-001, R-003, with R-001 mapped to `test_r001_a` and `test_r001_b` and R-002 to `test_r002_a`, a run where `test_r001_a` and `test_r002_a` passed and `test_r001_b` was skipped lists R-002 `Done`, R-001 `Failing` [`test_r001_b`] and R-003 `Untested`, in that order with their titles, 1 of 3 done, and the done requirements equal requirement coverage's covered list; with `test_r001_b` absent from the run R-001 is still `Failing` [`test_r001_b`]; with it passing, 2 of 3 are done; with T-001 done and T-002 (depending on T-001) todo the next task is T-002, and with both done it is none.
+it shall count the done requirements and all requirements, list as regressed, in file order, every task marked `done` that has a requirement which is not `Done`, and name the next ready task as `TaskList::next_ready` picks it with every regressed task counted as `todo`, or none.
+Done when: for a spec ordered R-002, R-001, R-003, with R-001 mapped to `test_r001_a` and `test_r001_b` and R-002 to `test_r002_a`, a run where `test_r001_a` and `test_r002_a` passed and `test_r001_b` was skipped lists R-002 `Done`, R-001 `Failing` [`test_r001_b`] and R-003 `Untested`, in that order with their titles, 1 of 3 done, and the done requirements equal requirement coverage's covered list; with `test_r001_b` absent from the run R-001 is still `Failing` [`test_r001_b`]; with it passing, 2 of 3 are done; with T-001 done and T-002 (depending on T-001) todo the next task is T-002, and with both done it is none; with T-001 (R-001) and T-002 marked done and `test_r001_b` failing, T-001 is regressed and is the next task.
 
 ### R-211 The status command
-When the user runs `rizzd --project <dir> status`, the system shall run the project's tests once and print the progress report: one line per requirement in spec order, `✓ R-<n> <title>` when done, `✗ R-<n> <title> (failing: <tests, joined with ", ">)` when failing and `? R-<n> <title> (no test)` when untested, then `spec r<N>: <done>/<total> requirements done`, then `next: <task ID> <task title>` or `next: none`;
+When the user runs `rizzd --project <dir> status`, the system shall run the project's tests once and print the progress report: one line per requirement in spec order, `✓ R-<n> <title>` when done, `✗ R-<n> <title> (failing: <tests, joined with ", ">)` when failing and `? R-<n> <title> (no test)` when untested, then `spec r<N>: <done>/<total> requirements done`, then `regressed: <task ID> <task title>` for each regressed task, then `next: <task ID> <task title>` or `next: none`;
 it shall change no file in the project, and shall exit 0 when every requirement is done, 1 otherwise, and 2, with an error on stderr, when the project cannot be loaded or its tests cannot be run.
-Done when: on the toy project as created it prints "✗ R-001 Count words (failing: test_r001_counts_words)", "✗ R-002 Count lines (failing: test_r002_counts_lines)", "spec r1: 0/2 requirements done" and "next: T-001 Count words" and exits 1; with the words code and T-001 done it prints "✓ R-001 Count words", "spec r1: 1/2 requirements done" and "next: T-002 Count lines" and exits 1; with the finished code and both tasks done it prints "spec r1: 2/2 requirements done" and "next: none" and exits 0; with R-003 it prints "? R-003 Count bytes (no test)" and exits 1; `git status --porcelain` reads the same before and after every run; an empty directory exits 2 with non-empty stderr, and a project whose test command is a program that does not exist exits 2 with an error naming that program.
+Done when: on the toy project as created it prints "✗ R-001 Count words (failing: test_r001_counts_words)", "✗ R-002 Count lines (failing: test_r002_counts_lines)", "spec r1: 0/2 requirements done" and "next: T-001 Count words" and exits 1; with the words code and T-001 done it prints "✓ R-001 Count words", "spec r1: 1/2 requirements done" and "next: T-002 Count lines" and exits 1; with the finished code and both tasks done it prints "spec r1: 2/2 requirements done" and "next: none" and exits 0; with both tasks done but the starting code it prints "regressed: T-001 Count words" and "regressed: T-002 Count lines" and "next: T-001 Count words" and exits 1; with R-003 it prints "? R-003 Count bytes (no test)" and exits 1; `git status --porcelain` reads the same before and after every run; an empty directory exits 2 with non-empty stderr, and a project whose test command is a program that does not exist exits 2 with an error naming that program.
 
 ### R-212 Lock file
 When the system reads `.rizzcode/locks.json`, shaped `{"paths": [<patterns>]}`, it shall keep each pattern with `\` read as `/`, and shall treat a root-relative path as locked when a pattern ending in `/` names a folder the path lies under, when it matches a pattern as a glob (`**` any number of whole segments, `*` any run of characters within a segment), or when it is `.rizzcode/locks.json` itself;
@@ -756,9 +788,10 @@ Done when: a 10-line text with `# rizzcode:lock billing rules` on line 2, `# riz
 
 ### R-214 Lock guard
 If an edit would create, modify or delete a path that the lock file locks, then the lock guard shall refuse it with `Refusal::Locked` naming the path, with no lines;
-if an edit would delete a file that holds locked blocks, or modify it so that its locked blocks do not all appear, unchanged and in the same order, among the locked blocks of the new text, then the lock guard shall refuse it with `Refusal::Locked` naming the path and the first and last lines of the first block that does not survive; it shall allow every other edit,
-and the refusal's display text shall name the path and, for a block, its lines as `lines <first>-<last>`.
-Done when: with `vendor/` locked, creating `vendor/new.rs`, modifying `vendor/a.rs` and deleting it are each refused with `Locked { path, lines: None }`; for `app.py` with a block on lines 3-5, changing a line outside it, moving it below new code, adding a second locked block and changing only line endings are allowed, while changing a line inside it, deleting its unlock marker line and deleting `app.py` are each refused with `Locked { path: "app.py", lines: Some((3, 5)) }`; creating and modifying `free.py` are allowed; the texts of the two refusals contain "vendor/a.rs" and "locked", and "app.py" and "lines 3-5".
+if an edit would delete a file that holds locked blocks, or modify it so that its locked blocks do not all appear, unchanged and in the same order, among the locked blocks of the new text, then the lock guard shall refuse it with `Refusal::Locked` naming the path and the first and last lines of the first block that does not survive;
+if an edit would add, remove or reorder a marker line (R-213) of a file, so that the new text's marker lines are not the old text's marker lines in the same order, then it shall refuse it with `Refusal::Locked` naming the path and, as both first and last line, the line of the first marker in the new text that differs (or, when only markers were removed, the line in the old text of the first one missing); it shall allow every other edit, and every edit to a path approved for the current spec revision (R-250);
+the refusal's display text shall name the path and, for a block, its lines as `lines <first>-<last>`.
+Done when: with `vendor/` locked, creating `vendor/new.rs`, modifying `vendor/a.rs` and deleting it are each refused with `Locked { path, lines: None }`; for `app.py` with a block on lines 3-5, changing a line outside it, moving it below new code and changing only line endings are allowed, while changing a line inside it, deleting its unlock marker line and deleting `app.py` are each refused with `Locked { path: "app.py", lines: Some((3, 5)) }`, adding a second locked block at lines 9-11 is refused with `Locked { path: "app.py", lines: Some((9, 9)) }` and adding a lock marker to `free.py` is refused with `Locked { path: "free.py", lines: Some((1, 1)) }`; creating and modifying `free.py` without markers are allowed; the texts of the refusals contain "vendor/a.rs" and "locked", and "app.py" and "lines 3-5".
 
 ### R-215 Locks in the gate stack and the agent loop
 When the gate stack checks a write or a delete, it shall apply the lock guard after the mode policy and before the test guard, reading the file's current text, if any, from disk as the text before the edit;
@@ -767,26 +800,173 @@ Done when: in Review mode a write to a locked path is refused with `ModeForbids`
 
 ### R-216 Locks and outside agents
 When an outside agent writes through `fs/write_text_file`, the ACP client shall check the write with the lock guard like every other write,
-and when the agent's turn ends it shall restore every file that the lock file locked or that held locked blocks when the session started and that changed in a way the lock guard would refuse, remove every file created under a locked path, and emit `GateRefused { call_id: None, refusal: Locked {..} }` for each, still returning the agent's stop reason.
-Done when: with `vendor/` locked and `app.py` holding a block on lines 2-4, an `fs/write_text_file` to `vendor/lib.py` gets an error and leaves the file as it was; after a turn in which the agent, with its own tools, edits `vendor/lib.py`, creates `vendor/new.py`, edits line 3 of `app.py`, edits `free.py` and rewrites `.rizzcode/locks.json`, the turn returns "end_turn", `vendor/lib.py`, `app.py` and the lock file are back as they were, `vendor/new.py` is gone, `free.py` keeps the edit, and the events hold `Locked` refusals for `vendor/lib.py`, `vendor/new.py`, `.rizzcode/locks.json` and `app.py` with lines (2, 4); after a turn that edits `app.py` only outside its block, the edit stays and no refusal is emitted.
+and when the agent's turn ends it shall revert (R-252) every file that the lock file locked or that held locked blocks when the session started and that changed in a way the lock guard would refuse, remove every file created under a locked path, and emit `GateRefused { call_id: None, refusal: Locked {..} }` for each, still returning the agent's stop reason.
+Done when: with `vendor/` locked and `app.py` holding a block on lines 2-4, an `fs/write_text_file` to `vendor/lib.py` gets an error and leaves the file as it was; after a turn in which the agent, with its own tools and clearing read-only flags first, edits `vendor/lib.py`, creates `vendor/new.py`, edits line 3 of `app.py` and its last line, edits `free.py` and rewrites `.rizzcode/locks.json`, `vendor/lib.py`, the lock file and `app.py`'s block are back as they were while `app.py` keeps the last-line edit, `vendor/new.py` is gone, `free.py` keeps the edit, and the events hold `Locked` refusals for `vendor/lib.py`, `vendor/new.py`, `.rizzcode/locks.json` and `app.py` with lines (2, 4); after a turn that edits `app.py` only outside its block, the edit stays and no refusal is emitted.
 
 ### R-217 The lock commands
-When the user runs `rizzd lock <path>...`, the system shall add each path, with `\` read as `/`, to the patterns in `.rizzcode/locks.json`, creating the file when it is missing and keeping the patterns sorted without duplicates, print `locked <path>` for each and exit 0;
-when the user runs `rizzd unlock <path>...`, it shall remove each listed pattern and print `unlocked <path>`, or print `not locked: <path>` for a pattern that is not in the file and then exit 1, and otherwise exit 0;
+When the user runs `rizzd lock <path>...` and confirms it (R-253), the system shall add each path, with `\` read as `/`, to the patterns in `.rizzcode/locks.json`, creating the file when it is missing and keeping the patterns sorted without duplicates, print `locked <path>` for each and exit 0;
+when the user runs `rizzd unlock <path>...` and confirms it, it shall remove each listed pattern and print `unlocked <path>`, or print `not locked: <path>` for a pattern that is not in the file and then exit 1, and otherwise exit 0;
 when the user runs `rizzd locks`, it shall print `path <pattern>` for each pattern, then `block <file>:<first>-<last>` for each locked block of each file in the project, files in ascending order, skipping what the test lock snapshot skips, and exit 0;
 and each command shall print an error to stderr and exit 2 when the lock file is invalid.
-Done when: on the toy project, `lock vendor/ src\billing.rs` exits 0 and the lock file's `paths` read ["src/billing.rs", "vendor/"], and `lock vendor/` again leaves them so; with a locked block on lines 1-3 of `wc.py`, `locks` prints exactly "path src/billing.rs", "path vendor/" and "block wc.py:1-3"; `unlock vendor/` exits 0 leaving ["src/billing.rs"]; `unlock nothing/` exits 1 printing "not locked: nothing/"; with `not json` in the lock file, `locks` exits 2 with non-empty stderr.
+Done when: on the toy project, at a terminal answering "y", `lock vendor/ src\billing.rs` exits 0 and the lock file's `paths` read ["src/billing.rs", "vendor/"], and `lock vendor/` again leaves them so; with a locked block on lines 1-3 of `wc.py`, `locks` prints exactly "path src/billing.rs", "path vendor/" and "block wc.py:1-3"; `unlock vendor/` answered "y" exits 0 leaving ["src/billing.rs"]; `unlock nothing/` answered "y" exits 1 printing "not locked: nothing/"; with `not json` in the lock file, `locks` exits 2 with non-empty stderr.
+
+### R-221 Questions block only their task
+When a Code-mode run of a task stops with `TestsPassedBeforeCode`, `MaxSteps`, `Drift` or `SpecContradiction`, the daemon shall add a question of kind `tests_passed_before_code`, `step_limit`, `drift` or `spec_conflict` about it, with the task's ID and that kind's options (see the table in the design notes), to the question store, mark the task `blocked` in `rizzcode/tasks.json`, log `QuestionRaised { id, task, text }` to the run log, and return `RunOutcome::Blocked { question }` naming the question's ID;
+`TaskList::next_ready` shall never pick a blocked task, so a task that depends on one waits; when the daemon runs unattended (`rizzd run --unattended`), a run that reaches the step limit shall still end `Stopped { MaxSteps }` and raise no question.
+Done when: on the toy project with the words code already in `wc.py`, running T-001 returns `Blocked { question: "Q-1" }`, T-001 reads `blocked`, `rizzcode/questions.json` holds Q-1 for T-001 of kind `tests_passed_before_code` whose text names `test_r001_counts_words` and whose options are "The feature already exists: mark the task done" and "Strengthen the tests through the change flow", no line was added to the changelog, the run log holds `question_raised`, and next_ready is none; with `max_steps` 2 and a model that only lists directories, running T-001 returns `Blocked` with a `step_limit` question whose options are "Extend: run the task again" and "Stop the task", and the same run unattended returns `Stopped { MaxSteps }` and adds no question.
+
+### R-222 Question store
+The question store shall keep questions in `rizzcode/questions.json`, shaped `{"questions": [{"id", "task", "kind", "text", "context", "options", "answer"}]}` with `task`, `context` and `answer` null when absent, treat a missing file as no questions, give a new question the ID `Q-<n>` where n is one more than the highest number in the file, list the pending (unanswered) questions in file order, and record an answer;
+if the file is not that JSON it shall fail with `QuestionStoreError::Invalid`, and answering an ID it does not hold shall fail with `QuestionStoreError::Unknown` and an answered one with `QuestionStoreError::AlreadyAnswered`; the project load shall read the store, and the lock guard shall treat `rizzcode/questions.json` as locked, like `.rizzcode/locks.json`.
+Done when: an empty store adds Q-1 then Q-2; after Q-1 is answered "yes" only Q-2 is pending; saving and loading the file reads the same questions; answering Q-9 fails with `Unknown("Q-9")` and answering Q-1 again with `AlreadyAnswered("Q-1")`; `{bad` fails with `Invalid`; a project with the file loads it; a write to `rizzcode/questions.json` is refused with `Locked`.
+
+### R-223 Pending questions in status
+When the user runs `rizzd status`, the system shall also print, after the `next:` line, `blocked: <task ID> <task title> (<question ID>)` for each blocked task, then for each pending question `question <ID> (<task ID>): <text>`, or `question <ID>: <text>` when it names no task, followed by one line `  <index>. <option>` per option, and `change <id>: awaiting approval: <reason>` for each change proposal awaiting approval (R-233).
+Done when: on the toy project after T-001 was blocked with the words code in place, status prints "blocked: T-001 Count words (Q-1)", a line starting "question Q-1 (T-001): " that contains "passed before any code was written", "  0. The feature already exists: mark the task done" and "  1. Strengthen the tests through the change flow", and leaves `git status --porcelain` as it was.
+
+### R-224 The answer command
+When the user runs `rizzd answer <ID> <text>` or `rizzd answer <ID> --pick <index>`, the system shall record the answer (the option's text for a pick) in the question store, apply it to the question's task (R-225), print `answered <ID>: <answer>` and exit 0;
+it shall print why and exit 1 for an ID the store does not hold, an answered question or a pick out of range, and exit 2 with an error on stderr when the project cannot be loaded.
+Done when: on the blocked toy project, `answer Q-1 --pick 0` exits 0 printing "answered Q-1: The feature already exists: mark the task done", T-001 reads `done` and Q-1 is no longer pending; `answer Q-1 --pick 0` again exits 1; `answer Q-9 yes` exits 1; `answer Q-2 --pick 5` on a two-option question exits 1 and leaves Q-2 pending; an empty directory exits 2.
+
+### R-225 What an answer does
+When an answer to a question about a task is recorded, the system shall: for `tests_passed_before_code`, mark the task `done` on option 0 and keep it `blocked` on option 1; for `step_limit`, set it `todo` on option 0 and keep it `blocked` on option 1; for `drift`, set it `todo` on option 0 and on option 1 keep it `blocked` and draft a spec change (R-233); for `spec_conflict`, set it `todo` on option 0 and on option 1 keep it `blocked` and draft a spec change; for `deviation`, draft a spec change; and for a free-text answer to any kind but `deviation`, set the task `todo`; a task that would go back to `todo` stays `blocked` while another question about it is pending (R-237);
+the next run of a task shall show the model, in its first message, every answered question about the task with its answer.
+Done when: the answer effects table gives MarkDone, StayBlocked, Unblock, StayBlocked, Unblock, DraftChange, Unblock, DraftChange, DraftChange for (tests_passed_before_code, 0), (tests_passed_before_code, 1), (step_limit, 0), (step_limit, 1), (drift, 0), (drift, 1), (spec_conflict, 0), (spec_conflict, 1) and (deviation, free text), and Unblock for free text on step_limit; a loop run of T-001 in a project whose store holds an answered Q-3 about T-001 sends a first message containing "Q-3", its text and its answer.
+
+### R-226 Questions over ACP
+When an ACP prompt's run ends `Blocked`, the daemon shall send a message holding the question's ID, text and numbered options and end the turn as `NeedsUser`, and when a prompt reads `<question ID>: <answer>`, it shall record that answer (a whole number picking that option) instead of running a task, report it in a message and end the turn as `Completed`.
+Done when: on the toy project with the words code in place, a prompt "run T-001" ends `NeedsUser` whose question contains "Q-1" and the session got a message containing "Q-1", "passed before any code was written" and "0. The feature already exists: mark the task done"; the prompt "Q-1: 0" then ends `Completed` and T-001 reads `done`.
+
+### R-227 Deviating prompts
+When an ACP prompt names no task and is not an answer, the daemon shall ask the prompt checker whether the prompt asks only for work the spec already covers; when it does, the daemon shall run the next ready task as before, and when it does not, it shall run no task, send a message saying that the request deviates from the spec and summarizing the deviation, add a `deviation` question that names no task, asks how the requirement should read and keeps the prompt as its context, and end the turn as `NeedsUser`.
+Done when: with a prompt checker replying `{"in_spec": false, "summary": "adds a --json flag"}`, the prompt "add a --json flag" runs no task (the coding model is never called), the turn ends `NeedsUser`, a message contains "deviat" and "adds a --json flag", and the store holds a pending `deviation` question with context "add a --json flag"; with `{"in_spec": true}` the prompt "keep going" runs T-001.
+
+### R-228 Model prompt checker
+When the model prompt checker checks a prompt, it shall send the Plan route the spec text and the prompt with no tools offered and read `{"in_spec": <bool>, "summary": <text>, "open": [<points>]}`, where a missing `in_spec` means true and a missing `open` means the prompt leaves nothing open (R-237); if the reply is not a JSON object, then it shall report a deviation whose summary says the check was inconclusive.
+Done when: `{"in_spec": false, "summary": "adds a --json flag"}` gives a deviation with that summary; `{"flags": []}` gives in spec with nothing open; `{"in_spec": true, "open": ["Count blank lines as lines?"]}` gives in spec with that open point; "Sure!" gives a deviation whose summary contains "inconclusive"; the request contains the prompt and the spec's title and offers no tools.
+
+### R-230 Skipping a question
+When the user skips a question card (`UserResponse::Skip`), the interactive broker shall return `Answer::Skipped` with the question's ID, deciding nothing, and emit `Question` and `Answered` events with the answer text "(skipped)".
+Done when: Skip on the original card returns `Skipped { question_id: "Q-1" }` after one card, and the events are `Question { id: "Q-1", text: "Which database?" }` and `Answered { id: "Q-1", answer: "(skipped)" }`.
+
+### R-231 Open points become clarifying questions
+When an agent asks the user through `ask_user` and the answer is `Skipped`, the daemon shall add a `clarification` question to the question store with the question's text and options and the agent's context; when the answer is `Given`, it shall ask the answer checker which points of the question the answer leaves open and add one `clarification` question per open point, its text that point and its context naming the original question and the answer; it shall never fill in an open point itself;
+the result shall carry the answer, if any, and the IDs of the new questions, and MCP `ask_user` shall then return `{"answer": ..., "pending": [<IDs>], "note": <text>}`, leaving out `answer` when it was skipped, where the note says the user has not answered those points yet and the agent must not decide them itself but go on with work that does not depend on them; a result with no new questions shall be returned as before (R-187).
+Done when: through the daemon, with a channel that skips, `ask_user` "Which database?" with options Postgres and SQLite stores pending Q-1 of kind `clarification` with that text and those options and returns no answer and pending ["Q-1"]; in a new project, with the answer "Postgres" and a checker reporting the open point "Which version of Postgres?", it returns the answer "Postgres" and pending ["Q-1"], and Q-1's text is "Which version of Postgres?" and its context contains "Which database?" and "Postgres"; with a checker reporting nothing, nothing is stored and pending is empty; over MCP, a skipped question returns `pending` ["Q-1"] with no `answer` and a note containing "not answered" and "do not decide", and a partly answered one returns `answer` "Postgres" with `pending` ["Q-2"].
+
+### R-232 Model answer checker
+When the model answer checker checks an answer, it shall send the Plan route the question, its options and the answer with no tools offered and read `{"open": [<points>]}`, where an object without `open` means nothing is open; if the reply is not a JSON object, then it shall report the whole question as one open point, so that nothing is decided on the user's behalf.
+Done when: `{"open": ["Which version of Postgres?"]}` gives that point; `{"flags": []}` gives none; "Looks answered" gives one point equal to the question's text; the request contains the question and the answer and offers no tools.
+
+### R-233 Drafting a spec change
+When the user answers a `deviation` question, or picks "Change the spec" on a `drift` or `spec_conflict` question, the daemon shall ask the change drafter for a proposal (reason, spec diff, test diff) from the question, its context and the answer, register it through the change flow as awaiting approval, keep it in `rizzcode/changes/<id>.json`, and keep the task blocked; rizzd shall never apply a proposal itself, and when the drafter fails it shall register nothing and say why in the answer's output.
+Done when: after the `deviation` question for "add a --json flag" is answered "Print the counts as one JSON object", `rizzcode/changes/chg-1.json` holds the drafter's reason, spec diff and test diff with status `awaiting_approval`, the drafter's request contained the prompt and the answer, the spec file is unchanged, and `rizzd status` prints a line starting "change chg-1: awaiting approval: "; proposals made through MCP `update_spec` are kept the same way.
+
+### R-234 Model change drafter
+When the model change drafter drafts a change, it shall send the Plan route the spec text, the question, its context and the answer with no tools offered and read `{"reason", "spec_diff", "test_diff"}`; if the reply is not that JSON or a part is empty, then it shall fail with `ChangeError` naming what is missing.
+Done when: a JSON reply gives a proposal with those three parts; "I would add R-004" fails; a reply with an empty `test_diff` fails with `MissingTestDiff`; the request offers no tools and contains the answer.
+
+### R-236 Questions before a drafted change
+Before the daemon drafts a spec change from an answer (R-233), it shall ask the answer checker (R-232) which points the request and the answer leave open, and when there are any it shall add all of them at once as `clarification` questions whose context names the question being answered, draft nothing, and draft only when the last of them is answered, once, from the original answer together with every clarification and its answer; a change is never drafted first and revised for points that could have been asked up front.
+Done when: after the `deviation` question Q-1 for "add a --json flag" is answered "Print the counts as JSON" and the checker reports "Which keys?" and "Pretty-printed or one line?", Q-2 and Q-3 are pending clarifications whose context names Q-1, no file is in `rizzcode/changes/` and the drafter was not called; after Q-2 is answered "words and lines" there is still no draft; after Q-3 is answered "one line" the drafter is called exactly once, with an answer containing "Print the counts as JSON", "words and lines" and "one line", and `rizzcode/changes/chg-1.json` exists.
+
+### R-237 Questions before a run
+When an ACP prompt is in the spec (R-227) but the prompt checker reports open points, the daemon shall run no task and write no code, add all of the open points at once as `clarification` questions about the task the prompt would run, mark that task `blocked`, send one message listing every question with its ID, and end the turn as `NeedsUser`; the task shall go back to `todo` only when the last of those questions is answered, and its next run shall show the model every answered question (R-225).
+Done when: with a prompt checker replying in spec with the open points "Count blank lines as lines?" and "Count a trailing newline?", the prompt "count lines" runs no task (the coding model is never called), Q-1 and Q-2 are pending clarifications about T-001, T-001 is `blocked`, one message contains "Q-1", "Q-2" and both points, and the turn ends `NeedsUser`; after "Q-1: yes" T-001 is still `blocked`; after "Q-2: no" it is `todo`.
+
+### R-240 Permission modes
+The system shall know four permission modes with IDs `manual`, `auto`, `full_access` and `dangerously_bypass`, read the project's from `permission_mode` in `.rizzcode/project.json` with `auto` as the default, and reject any other value when loading the project with `ProjectError::Invalid`.
+Done when: each ID parses to its mode and displays back as the same ID, and "yolo" does not parse; a project with no `permission_mode` loads `auto`; `{"permission_mode": "full_access"}` loads `full_access`; `{"permission_mode": "yolo"}` fails with `Invalid`.
+
+### R-241 Permission policy
+For an action the gate stack allowed, the permission policy shall decide `AllowAlways`, `AllowOnce` or `Ask`: in `manual`, `Ask` for reads, writes, deletes, command execution and outside tool calls; in `auto`, `AllowAlways` for reads, `AllowOnce` for writes and deletes, and `Ask` for command execution and outside tool calls; in `full_access`, `AllowAlways` for reads and `AllowOnce` for everything else; in `dangerously_bypass`, `AllowAlways` for everything; running the tests and asking the user shall be `AllowOnce` in `manual`, `auto` and `full_access`;
+and the permission check shall return the gate stack's refusal for an action the gate stack refuses, in every mode, `dangerously_bypass` included.
+Done when: the decisions for Read, Write, Delete, Exec, CallTool, RunTests and Ask in each of the four modes match that table; in `dangerously_bypass`, a write to the locked test is refused with `TestProtected`, a source write before red with `NoRedTest`, a write to a locked path with `Locked` and an `Exec` in Plan mode with `ModeForbids`.
+
+### R-242 Asking for permission
+When the permission policy says `Ask` for an outside agent's permission request, the ACP client shall ask the user through its question broker with a card whose text names the agent and the action and whose options are "Allow once", "Always allow" and "Reject": "Allow once" selects an `allow_once` option, "Always allow" selects an `allow_once` option and allows every later request for the same action (same kind and same command, tool or path) in the session without asking, and "Reject", any other answer or a broker that cannot ask (`QuestionError::NoUser`) selects a `reject_once` option.
+Done when: in `auto` mode with a broker answering "Allow once", `execute` of `pytest` selects "yes" and a second identical request asks again; answering "Always allow" selects "yes" and a third identical request selects "yes" without asking, while `execute` of `make` asks; answering "Reject" selects "no"; the card's text contains "hermes" and "pytest"; in `manual` mode a read of `wc.py` asks; in `full_access` mode `execute` selects "yes" without asking; in `dangerously_bypass` mode `execute` selects "always" without asking.
+
+### R-243 Permissions in the agent loop
+Before running a tool call that the gate stack allowed, the agent loop shall apply the permission policy for the project's permission mode, asking through its question broker when the policy says `Ask`, with the same card and answers as R-242 ("Always allow" holding for the rest of the run), and if the user rejects or cannot be asked, then it shall not run the tool, shall answer the call with a tool message saying the user did not allow it, and shall emit a `ToolResult` with `ok: false`.
+Done when: in `manual` mode with a broker that answers "Reject", a `read_file` of `wc.py` gets a tool reply containing "did not allow" and a `ToolResult { ok: false }`; with a broker that answers "Allow once", the read runs and the broker saw one card whose text contains "read wc.py"; in `auto` mode reads and writes never reach the broker; in `auto` mode an outside tool call asks.
+
+### R-244 Outside tools in Plan and Review modes
+While in Plan or Review mode, the mode policy shall allow a `CallTool` action only when the tool allowlist built from `.rizzcode/mcp.json` allows the tool, and shall otherwise refuse it with `Refusal::ToolNotAllowed` naming the tool and the mode; in Code mode it shall allow every `CallTool`.
+Done when: with `docs__lookup` allowed, `CallTool docs__lookup` is allowed in Plan, Review and Code; `CallTool docs__mutate` is refused with `ToolNotAllowed { tool: "docs__mutate", mode: Plan }` in Plan and with `mode: Review` in Review, and allowed in Code; the refusal's text names the tool and "allow".
+
+### R-245 Allowing a tool on first use
+When the gate stack refuses an outside tool call with `ToolNotAllowed` in the agent loop, the loop shall ask the user through its question broker with a card whose options are "Allow once", "Always allow" and "Reject": "Allow once" runs that call, "Always allow" adds the tool's name to its server's `allow` list in `.rizzcode/mcp.json`, keeping the rest of the file, and runs the call, and "Reject" or a broker that cannot ask answers the call with the refusal's text.
+Done when: in Plan mode with a fake `docs__lookup` tool and a `docs` entry in `mcp.json`, answering "Always allow" runs the tool and leaves `mcp.json` with `docs.allow` ["lookup"] and the entry's `command` kept; answering "Allow once" runs it and leaves `mcp.json` unchanged; answering "Reject" does not run it and the tool reply names `docs__lookup`; with no user the tool is not run.
+
+### R-250 Approved paths
+The system shall read `.rizzcode/approved.json`, shaped `{"specRevision": <n>, "paths": [<paths>]}`, as the paths the user approved for spec revision n, ignoring it at any other revision; while it applies, the test guard and the lock guard shall allow edits to those paths, and when the agent loop or the ACP client lets through an edit that the lock guard would otherwise refuse, it shall emit `LockLifted { path, lines }` before the edit and `Relocked { path }` after it; the lock guard shall treat `.rizzcode/approved.json` as locked, like `.rizzcode/locks.json`.
+Done when: with `{"specRevision": 4, "paths": ["app.py", "rizzcode/tests/test_wc.py"]}` and the spec at r4, a change inside `app.py`'s block and a modification of the locked test are allowed, and with the spec at r5 both are refused; a write to `.rizzcode/approved.json` is refused with `Locked`; a loop run at r4 whose model rewrites `app.py`'s block after red emits `LockLifted { path: "app.py", lines: Some((3, 5)) }` then `Relocked { path: "app.py" }` and writes the file.
+
+### R-251 Locked files are read-only during an outside agent's turn
+While an outside agent's turn runs, the ACP client shall make every file that the lock file locks, every locked test file, `.rizzcode/locks.json` and `.rizzcode/approved.json` read-only, restoring their permissions when the turn ends, and shall watch every file it snapshotted (R-177, R-216): when one changes during the turn in a way the guards refuse, it shall within one second revert it (R-252), emit the refusal, and send `session/cancel` for the session, and the turn shall still return the agent's stop reason.
+Done when: during a turn `vendor/lib.py`, the locked test and `.rizzcode/locks.json` are read-only and `free.py` is not, and after the turn none of them is read-only; when the agent, clearing the read-only flag first, rewrites `vendor/lib.py` in the middle of a turn, the file is back within one second, a `session/cancel` for s-9 arrives before the agent ends the turn, `Locked` is emitted for `vendor/lib.py`, and the turn returns "cancelled" as the agent answers.
+
+### R-252 Reverting only the locked parts
+When the system reverts a file an agent changed against a lock, it shall, for a file whose locked blocks broke, put back the old text of each block in place of the matching block of the agent's text when the agent's text has the same marker lines in the same order, keeping the agent's other edits, and otherwise put back the whole old text; for a path the lock file locks or a locked test, it shall put back the whole file;
+either way it shall emit `LockReverted { path, diff, agent_text }`, where `diff` is the unified diff from the old text to the agent's text and `agent_text` holds the agent's whole text when it was not kept, and none otherwise.
+Done when: for a block on lines 3-5, an agent text that edits line 1 and line 4 reverts to the old block with the line-1 edit kept and not whole-file; an agent text that drops the unlock marker reverts to the old text, whole-file; over ACP, the `LockReverted` event for `app.py` in R-216's turn has a diff containing the line-3 change and no `agent_text`, and the one for `vendor/lib.py` has `agent_text` "broken\n".
+
+### R-253 Lock commands need the user at a terminal
+When the user runs `rizzd lock`, `rizzd unlock` or `rizzd approve`, with paths or blocks (R-256), the system shall ask on the terminal for confirmation (`Lock vendor/? [y/N]`, `Lock app.py:3-5? [y/N]`, `Unlock ...`, `Approve ...`) and change files only after `y` or `yes`, exiting 1 and changing nothing on any other answer; when stdin is not a terminal it shall print an error saying the command needs the user at a terminal and exit 2, changing nothing;
+`rizzd approve <path>...` shall write `.rizzcode/approved.json` for the current spec revision with the given paths added, and `rizzd approve --clear` shall remove it.
+Done when: with stdin piped, `lock vendor/`, `unlock vendor/` and `approve app.py` each exit 2 with "terminal" in stderr and write nothing; at a terminal, `lock vendor/` answered "n" exits 1 and writes nothing; `approve app.py` answered "y" exits 0 and writes `{"specRevision": 1, "paths": ["app.py"]}`, and `approve --clear` answered "y" removes the file.
+
+### R-254 Outside agents work in their own worktree
+When worktree isolation is on, the ACP client shall give each session a git worktree of the project in the system's temporary folder, filled with the project's current files (what the test lock snapshot would see, tracked or not), and send that worktree as the session's `cwd`; the agent's `fs/` requests shall resolve against the worktree; allowed `fs/write_text_file` writes shall land in both; at the start of each turn rizzd shall copy the project's files into the worktree again, and when the turn ends it shall bring every file the agent created, changed or deleted in the worktree into the project through the gate stack, applying the allowed edits, leaving each refused one out of the project and reporting it as `GateRefused` with no call ID; the worktree shall be removed when the client is dropped.
+Done when: with isolation on, session/new's cwd is a directory outside the project that holds `wc.py` and the locked test; after a turn in which the agent writes `notes.md` and `rizzcode/tests/test_wc.py` and `vendor/lib.py` (locked) in the worktree with its own tools, the project has `notes.md`, the locked test and `vendor/lib.py` are unchanged in the project, and `TestProtected` and `Locked` refusals are emitted; a later turn starts with the worktree's `vendor/lib.py` back to the project's text; the worktree is gone after the client is dropped.
+
+### R-255 Unclosed lock markers
+When a `rizzcode:lock` marker has no `rizzcode:unlock` after it, the system shall report it: `unclosed_locks` shall return the line of each such marker, `rizzd locks` shall print `warning: <file>:<line>: rizzcode:lock has no rizzcode:unlock, so it locks the rest of the file`, and the agent loop shall emit a `Warning` naming the file and line at the start of a run.
+Done when: a text with a closed block on lines 1-3 and a lock marker on line 5 with no unlock gives [5]; with that text in `wc.py`, `rizzd locks` prints "block wc.py:1-3", "block wc.py:5-6" and "warning: wc.py:5: rizzcode:lock has no rizzcode:unlock, so it locks the rest of the file" and exits 0; a loop run on a project whose `wc.py` holds it emits a `Warning` containing "wc.py:5".
+
+### R-256 Locking a selected block
+When the user runs `rizzd lock <file>:<first>-<last>` and confirms it (R-253), the system shall insert a lock marker line before line first and an unlock marker line after line last of that file, each written in the file's comment syntax (table below) with the indentation of line first and the file's line endings, print `locked <file>:<first>-<last2>` where last2 = last + 2 is the new block's last line, and exit 0;
+when the user runs `rizzd unlock <file>:<first>-<last>` and confirms it, it shall remove the marker lines of every locked block that overlaps those lines, print `unlocked <file>:<a>-<b>` with each such block's old lines and exit 0, or print `not locked: <file>:<first>-<last>` and exit 1 when no block overlaps them;
+an argument of `lock` or `unlock` is a block when it ends in `:<digits>-<digits>`, and otherwise a path pattern (R-217), where a path that names an existing folder of the project and does not end in `/` is taken with a `/` added;
+the command shall print an error to stderr, exit 2 and change nothing when the file's type has no known comment syntax, when the file does not exist, when first is 0, first > last or last is past the file's last line, or when lock is asked for lines that overlap a locked block or hold a marker line;
+no MCP tool, ACP method or built-in agent tool shall add or remove lock markers: agents get no way to call this command (R-214).
+Done when: at a terminal answering "y", `lock app.py:3-5` on a 6-line `app.py` whose line 3 is indented four spaces exits 0 printing "locked app.py:3-7" and leaves an 8-line file with `    # rizzcode:lock` on line 3 and `    # rizzcode:unlock` on line 7 and the old lines 3-5 between them, and `locked_blocks` then gives (3, 7); the same in `main.rs` writes `// rizzcode:lock`, in `page.html` `<!-- rizzcode:lock -->` and in `style.css` `/* rizzcode:lock */`; a `\r\n` file gets `\r\n` marker lines; `unlock app.py:4-4` then exits 0 printing "unlocked app.py:3-7" and gives back the original text; `unlock app.py:1-2` exits 1 printing "not locked: app.py:1-2"; with a block on lines 3-6 of an 8-line `app.py`, `lock` of `data.bin:1-1`, `app.py:5-99`, `app.py:0-1`, `app.py:4-2`, `missing.py:1-1` and `app.py:2-4` each exit 2 and leave the files as they were; `lock vendor` with a `vendor` folder adds `vendor/` to the lock file; with stdin piped, `lock app.py:3-5` exits 2 and writes nothing; rizzd's MCP tools (R-181) and its built-in tools include none whose name contains "lock".
+
+| Comment syntax | File types |
+| --- | --- |
+| `# rizzcode:lock` | `.py`, `.sh`, `.bash`, `.rb`, `.pl`, `.r`, `.toml`, `.yaml`, `.yml`, `.ini`, `.cfg`, `.conf`, `.ps1`, and files named `Makefile`, `Dockerfile` or `.gitignore` |
+| `// rizzcode:lock` | `.rs`, `.c`, `.h`, `.cc`, `.cpp`, `.hpp`, `.cs`, `.java`, `.kt`, `.kts`, `.scala`, `.swift`, `.go`, `.dart`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.php`, `.zig` |
+| `-- rizzcode:lock` | `.sql`, `.lua`, `.hs` |
+| `; rizzcode:lock` | `.lisp`, `.clj`, `.el`, `.asm` |
+| `% rizzcode:lock` | `.tex`, `.erl`, `.m` |
+| `/* rizzcode:lock */` | `.css`, `.scss`, `.less` |
+| `<!-- rizzcode:lock -->` | `.html`, `.htm`, `.xml`, `.svg`, `.md`, `.vue` |
+
+### R-257 Anchored comments in a run
+When a Code-mode run is given anchored comments, each an instruction `text` anchored to a root-relative `path` and the lines `first`..`last` of that file, with the action `queue` or `edit`, the agent loop shall add to its first message, in the order given, for each comment a line `Comment on <path>:<first>-<last>: <text>` followed by those lines of the file as they are when the run starts, inside a fenced block, and a comment whose action is `edit` shall also add the line `Edit only <path> lines <first>-<last>.`
+Done when: a run of T-001 given a queued comment "use split()" on `wc.py:1-2` and a queued comment "keep the signature" on `wc.py:4-5` sends a first message containing "Comment on wc.py:1-2: use split()", the text of lines 1-2 of `wc.py`, and then "Comment on wc.py:4-5: keep the signature"; with an `edit` comment on `wc.py:1-2` it also contains "Edit only wc.py lines 1-2.".
+
+### R-258 Scoped edits
+While a run has an `edit` comment, the agent loop shall, after the gate stack allows a write or a delete, refuse it with `Refusal::OutOfScope { path, lines }` naming the comment's path and lines when it is a delete, a write to any other path, or a write to the comment's file whose new text does not start with the old text's lines before `first` and end with the old text's lines after `last` (the lines in between may change, grow or shrink); reads, running the tests and asking the user stay allowed, and every gate applies as in any other run, so an edit comment can only narrow what the run may write.
+Done when: on a 6-line `wc.py` with an `edit` comment on lines 1-2 and red observed, a write that changes lines 1-2 and adds a line between them is allowed; writes that change line 5, create `notes.md` or delete `wc.py` are each refused with `OutOfScope { path: "wc.py", lines: (1, 2) }`, whose text names "wc.py" and "lines 1-2"; a write inside the scope before red is still refused with `NoRedTest`.
+
+### R-259 Comments over ACP
+When a `session/prompt` carries `_meta.rizzcode.comments`, a list of `{"path", "lines": [first, last], "text", "action"}` with `action` `queue` (the default) or `edit`, the ACP agent shall read each path relative to the session's `cwd` (an absolute path inside it is made relative) and pass the prompt text and the comments in order to the session host, which runs them as R-257 and R-258 describe;
+if a path lies outside the `cwd`, `lines` is not two whole numbers with 1 <= first <= last, the action is unknown or more than one comment is an `edit`, then it shall answer with JSON-RPC error -32602 and run nothing; a prompt without comments shall reach the host exactly as before.
+Done when: a prompt "count words" with a queued comment on `/work/wc/wc.py` lines [1, 2] and an edit comment on `app.py` lines [3, 5] reaches the host with the text "count words" and the comments (`wc.py`, 1, 2, queue) and (`app.py`, 3, 5, edit); comments on `/etc/passwd`, with lines [0, 1], with lines [5, 2], with action "delete" and with two edits each give error -32602 and the host gets no prompt; through the daemon, a prompt "run T-001" with a queued comment "use split()" on `wc.py` lines [1, 2] sends the model a first message containing "Comment on wc.py:1-2: use split()".
 
 ## Design notes
 Crates, each owning one part; every crate but `xtask` depends on `rizzd-core`, which depends on none of them:
-- `rizzd-core`: spec, test map, results, path classes, mode policy, gates (spec, red, green, gate stack), test guard and lock, change flow, run state machine, agent loop, built-in file tools, question broker, run log, changelog and memory, progress report, code locks (lock file, locked blocks and the lock guard), and every trait the others implement.
+- `rizzd-core`: spec, test map, results, path classes, mode policy, gates (spec, red, green, gate stack), test guard and lock, change flow, run state machine, agent loop, built-in file tools, question broker and question store, run log, changelog and memory, progress report, code locks (lock file, locked blocks, the lock guard and approved paths), permission modes and policy, and every trait the others implement.
 - `rizzd-models`: `router.json`, `TableRouter` and `FixedRouter` (`Router`), and `OpenAiCompatProvider` (`ModelProvider`) over reqwest.
 - `rizzd-git`: `GitCheckpointer` (`Checkpointer`) on `rizzcode/checkpoints/<run>` branches (gix or git2 is the implementer's choice).
 - `rizzd-acp`: rizzd as an ACP agent over a `SessionHost`, and `ExternalAgent`, rizzd as an ACP client driving Hermes, Claude Code or Codex under a shared `GateStack`; both built on the `agent-client-protocol` crate.
 - `rizzd-mcp`: rizzd's MCP server over `ProjectServices`, and `McpHub`, which turns the servers in `.rizzcode/mcp.json` into `Tool`s; both built on `rmcp`.
 - `rizzd`: the `Daemon` wiring (real router or a fixed provider, git checkpointer, command test runner, interactive broker, MCP hub) and the `rizzd` CLI.
 - `xtask`: `cargo xtask lock`, `cargo xtask verify [--cargo-list]` and `cargo xtask junit <path>`, which runs the workspace's tests and writes their results as a JUnit report, so that rizzd can report on its own repository; human-owned.
-Traits in `rizzd-core`, one job each: `ModelProvider`, `Router`, `Tool`, `TestRunner`, `Checkpointer`, `QuestionBroker`, `UserChannel`, `Clarifier`, `DriftChecker`, `MemoryStore`, `Retriever` (Phase 3; no implementation yet), `SessionHost` and `ProjectServices`. Default implementations in core: `CommandTestRunner`, `InteractiveBroker`, `ModelClarifier`, `ModelDriftChecker`, `FileMemoryStore`. `RunEvent` and `EventSink` carry progress to the run log, the ACP agent and the CLI.
+Traits in `rizzd-core`, one job each: `ModelProvider`, `Router`, `Tool`, `TestRunner`, `Checkpointer`, `QuestionBroker`, `UserChannel`, `Clarifier`, `DriftChecker`, `SpecCrossChecker`, `PromptChecker`, `ChangeDrafter`, `MemoryStore`, `Retriever` (Phase 3; no implementation yet), `SessionHost` and `ProjectServices`. Default implementations in core: `CommandTestRunner`, `InteractiveBroker`, `ModelClarifier`, `ModelDriftChecker`, `ModelSpecCrossChecker`, `ModelPromptChecker`, `ModelChangeDrafter`, `FileMemoryStore`. `RunEvent` and `EventSink` carry progress to the run log, the ACP agent and the CLI.
 The API docs promise these behaviors, which no test checks yet: the default path globs also include `**/vitest.config.*`, `**/*.test.js` and `**/*.spec.ts`; the lock snapshot also skips `.git/`; the red gate (and the gate stack's guard step) also apply to deletes; `SKIP_MARKERS` is `#[ignore`, `@pytest.mark.skip`, `@pytest.mark.xfail`, `pytest.skip(`, `@unittest.skip`, `@unittest.expectedFailure`, `it.skip(`, `describe.skip(`, `test.skip(`, `xit(`, `xdescribe(`, `.only(`, `t.Skip(`;
 the default `.rizzcode/project.json` is `python -m pytest -q --junitxml={junit}`, `max_steps` 40, `max_consecutive_failures` 3; `InteractiveBroker::max_rounds` defaults to 8; `ModelClarifier` uses the Plan route and `ModelDriftChecker` the Review route; `spec_check` lists unknown IDs ascending; the ACP agent shows `Question` events as `agent_message_chunk`; the ACP client maps `move` to Write and `search`, `fetch` and `think` to Read, and a `failed` `tool_call_update` to `ToolResult { ok: false }` with the update's text joined as output; `ExternalAgent::spawn`, `Daemon::host()` and `rizzd run [--task T-001]` (exit 0 all done, 1 refused or stopped) exist but are untested; `RouterConfig::from_json` checks in the order invalid JSON, secrets, route keys, providers, cloud opt-in; the changelog summary is the task's title.
 
@@ -799,9 +979,9 @@ the default `.rizzcode/project.json` is `python -m pytest -q --junitxml={junit}`
 | R-020..R-024 | path classes (rizzd-core::paths) |
 | R-030..R-033 | mode policy (rizzd-core::mode) |
 | R-040..R-050 | spec, red and green gates and the gate stack (rizzd-core::gates) |
-| R-051..R-056 | test guard and test lock (rizzd-core::guard) |
+| R-051..R-057 | test guard and test lock (rizzd-core::guard) |
 | R-060..R-064 | change flow (rizzd-core::change) |
-| R-070..R-078 | run state machine (rizzd-core::run) |
+| R-070..R-079 | run state machine (rizzd-core::run) |
 | R-080..R-099 | agent loop (rizzd-core::agent) |
 | R-100..R-104 | tools (rizzd-core::tool) |
 | R-110..R-114 | test runner and project files (rizzd-core::testrun, rizzd-core::project) |
@@ -816,6 +996,47 @@ the default `.rizzcode/project.json` is `python -m pytest -q --junitxml={junit}`
 | R-200..R-209 | the daemon and the command line (rizzd) |
 | R-210..R-211 | progress report and the status command (rizzd-core::progress, rizzd) |
 | R-212..R-217 | code locks (rizzd-core::locks, rizzd-core::gates, rizzd-acp::client, rizzd) |
+| R-218..R-220 | tests that pass before code, and the spec cross-check (rizzd-core::agent) |
+| R-221..R-237 | questions that block one task, the question store, skipped and partial answers, questions asked up front, deviations and drafted changes (rizzd-core::questions, rizzd-core::pending, rizzd-core::agent, rizzd, rizzd-mcp) |
+| R-240..R-245 | permission modes, the permission policy and outside tools in Plan and Review (rizzd-core::permissions, rizzd-core::mode, rizzd-acp::client, rizzd-mcp) |
+| R-250..R-256 | approved paths, enforced locks, worktrees, lock warnings and locking a selected block (rizzd-core::locks, rizzd-acp::client, rizzd) |
+| R-257..R-259 | anchored comments and scoped edits (rizzd-core::comments, rizzd-core::agent, rizzd-acp::agent, rizzd) |
+
+### Question kinds
+| Kind | Raised when | Options (index: text) | Answer effect on the task |
+| --- | --- | --- | --- |
+| `tests_passed_before_code` | the task's tests pass before any code was written (R-218) | 0: The feature already exists: mark the task done; 1: Strengthen the tests through the change flow | 0 done, 1 stays blocked |
+| `step_limit` | the run used `max_steps` model steps (R-079) | 0: Extend: run the task again; 1: Stop the task | 0 todo, 1 stays blocked |
+| `drift` | the drift check flagged the green diff (R-095) | 0: Remove what the spec does not ask for; 1: Change the spec to include it | 0 todo, 1 stays blocked and a change is drafted |
+| `spec_conflict` | the spec cross-check found a contradiction (R-219) | 0: Keep the spec as it is and build the task; 1: Change the spec first | 0 todo, 1 stays blocked and a change is drafted |
+| `deviation` | an ACP prompt asks for something the spec does not cover (R-227) | none: the answer says how the requirement should read | a change is drafted (R-233) |
+| `clarification` | the user skipped an agent's question or left part of it open (R-231) | the question's options, or none | the task, if any, goes back to `todo` |
+
+### Decisions (r4)
+These open questions of r3 were confirmed as written:
+- The run that first observes red does not count toward `max_consecutive_failures` (R-074, R-089). (r3 question 5)
+- The end-to-end tests need `git` and Python 3 with pytest (`RIZZD_TEST_PYTHON`); the terminal tests of R-217 and R-253 run rizzd in a pseudo-terminal. (r3 question 7)
+- "Earlier tests" for the green gate are the tests of tasks already marked done, not the whole suite (R-047, R-209). (r3 question 8)
+- A skipped test never counts as passing (R-016, R-048). (r3 question 9)
+- A project with no `tests.lock.json` is not refused: the agent loop locks the existing tests for the run, and now also warns (R-098). (r3 question 11)
+- A model reply with no tool calls is a claim of "done": rizzd runs the tests itself and finishes only when they are green (R-093). (r3 question 12)
+- Restoring the last stable checkpoint keeps the files no checkpoint holds, and now lists them (R-147, R-207). (r3 question 15)
+- `rizzd status` runs the whole test suite every time (R-211). (r3 question 19)
+- A lock marker with no unlock marker locks the rest of the file, and rizzd now warns about it (R-213, R-255). (r3 question 23)
+- Lock markers count only on comment lines; a marker inside a string or in prose locks nothing (R-213). (r3 question 26)
+
+These were changed in r4: the spec gate's cross-check (r3 question 1, R-219..R-220); tests that pass before any code (2, R-072, R-218); questions that block only their task (3, R-221..R-226); drift that blocks and deviations that go through the change flow (4, R-095, R-227, R-228, R-233, R-234); outside MCP tools allowed in Plan and Review only from an allowlist (6, R-190, R-194, R-195, R-244, R-245); new test files that need approval (10, R-050, R-055, R-057, R-174, R-176); invalid answers that show the card again (13, R-121, R-128, R-229); skipped and partly answered questions that become pending clarifying questions instead of being decided for the user, and clarifying questions asked up front in one batch before a spec change is drafted or code is written (with 3 and 13, at Ethan's request, R-225, R-228, R-230..R-232, R-236, R-237); the step limit that asks to extend (14, R-079, R-221); enforced locks, by read-only files and a watch during the turn, then by worktrees (16 and 21, R-251..R-254); four permission modes (17, R-240..R-243); `ask_user`'s reason (18, R-187); regressed tasks in the progress report (20, R-210, R-211); only the user adds locks (22, R-214, R-253); partial reverts (24, R-216, R-252); and approved paths that lift a lock for one revision (25, R-250). Also new in r4, at Ethan's request: the back end for the editor's right-click entries: locking and unlocking a selected block of lines from the command line (R-256), and anchored comments that go with the next prompt or run as an edit limited to their lines (R-257..R-259).
+
+## Future work (Phase 2)
+Notes for the IDE, with no requirements yet; they wait for the product spec:
+- Vector search (RAG) over the spec, so the spec cross-check (R-219) stays cheap on large specs.
+- Pending questions pinned at the bottom of the IDE, so they are in view after the user has been away.
+- The editor is built on VSCodium and keeps its standard right-click menus exactly as they are; RizzCode only adds entries to them, and no others unless Ethan asks (reference points: Cursor 3.28, where Ctrl+K adds the selection to the agent chat, and Antigravity's "Add to Chat" menus and inline comments):
+  - on code: "Comment" (an instruction anchored to the selection or line, then "Queue for next prompt" or "Edit with AI", the second shown as an inline diff to accept or reject), "Add to chat" (the selection, with a comment field in the same flow), "New conversation" (starts a new agent conversation with the selection and an optional comment attached), "Lock selection" (or "Unlock" inside a locked block) and "Lock file" (or "Unlock file");
+  - on a file or folder in the file tree, and on an editor tab: "Add to chat" and "Lock" (or "Unlock").
+  Comments reach rizzd as anchored comments (R-257..R-259), so every edit they produce goes through the gate stack; the lock entries call `rizzd lock` and `rizzd unlock` (R-217, R-256). Locked blocks are marked in the gutter.
+- Confirming `lock`, `unlock` and `approve` through the editor over ACP, in place of the terminal prompt.
+- An editor view of drafted spec changes, to approve the spec diff and the test diff separately.
 
 ## Test lock
 These paths are locked by SHA-256 in `rizzcode/tests.lock.json`: every file under `crates/*/tests/**` (tests and their support files), this spec (`rizzcode/spec/master-spec.md`) and `rizzcode/tests.map.json`; `rizzcode/tests.lock.json` itself is owned by humans.
@@ -824,30 +1045,29 @@ CI runs `cargo xtask verify --cargo-list` on every commit. It fails when a locke
 A change to the spec or the tests goes through the change flow (R-060..R-064): a reason, a unified diff of this spec and a unified diff of the tests and map. A human approves the spec diff and the test diff separately, applies both, bumps `Revision:`, records the entry in the version log, and then runs `cargo xtask lock`. No agent ever runs `cargo xtask lock`.
 
 ## Open questions
-These are interpretation choices made while writing the tests. Each needs a human to confirm it or to change the spec and tests through the change flow.
-1. The spec gate checks only the task's own requirements, not every untested requirement in the spec (R-044 allows T-001 although R-002 has no done condition and R-003 no tests).
-2. If a task's tests already pass at the red step, the task counts as done: `Red` goes straight to `Checkpointing` (R-072), with no artificial red.
-3. A question raised during an ACP turn ends the turn with `end_turn`, and the user's next prompt is the answer (R-164).
-4. Drift-check flags are recorded in the checkpoint and the log but do not block a stable checkpoint (R-095).
-5. The run that first observes red does not count toward `max_consecutive_failures` (R-074, R-089).
-6. Read-only MCP tools (`readOnlyHint`) are treated as reads; all other MCP tools as Exec, so Plan and Review modes refuse them (R-194).
-7. The daemon's end-to-end tests (R-200..R-209) need `git` and Python with pytest (`RIZZD_TEST_PYTHON`).
-8. "Earlier tests" for the green gate are the tests of tasks already marked done, not the whole suite: a later task's failing test does not block a stable checkpoint (R-047, R-209, where T-001 is stable at 1 of 2 tests passing).
-9. A skipped test never counts as passing: it leaves a requirement uncovered and keeps a step from being done (R-016, R-048).
-10. Agents may add new test files without approval, before red, in Code mode and through the ACP client, as long as they carry no skip marker (R-050, R-055, R-174, R-176). The product spec says the spec and the tests change only together; should a new test file need the change flow, or at least a mapped requirement?
-11. A project with no `tests.lock.json` is not refused: the agent loop locks the existing tests at run start (R-098).
-12. A model reply with no tool calls is taken as a claim of "done": the loop runs the tests rather than ending the run (R-093).
-13. An out-of-range pick, or Confirm or Reject without an AI pick, ends the question with an error instead of showing the card again (R-121, R-128); a flesh-out with fewer than two options silently shows the original card again (R-123).
-14. The step limit counts model calls, including steps that only ran the tests (R-075, R-090).
-15. Restoring the last stable checkpoint removes files that a later checkpoint captured but keeps files no checkpoint holds, so a file the agent created after its last checkpoint survives a restore (R-147).
-16. The ACP client restores locked tests that an outside agent changed with its own tools only when the turn ends, and still returns the agent's stop reason (R-177); during the turn the agent may already have run code against the edited tests.
-17. Permission requests that rizzd allows get `allow_once`, never `allow_always`, even for reads (R-176), so the agent asks again every time.
-18. MCP `ask_user` returns only the answer text; for an AI-decided answer the reason is dropped (R-187).
-19. `rizzd status` runs the whole test suite every time rather than reading the last run's results, and a mapped test missing from the run counts as not passing (R-210, R-211).
-20. The progress report takes task status from `tasks.json` as written: a task marked done whose requirement now fails still counts as done for picking the next task (R-210).
-21. Locks bind agents, not the user: rizzd never sees the user's own edits, and `rizzd unlock` cannot tell the user from an outside agent that runs it with its own shell during a turn; rizzd only restores the lock file when that turn ends (R-216, R-217).
-22. An agent may add new locked blocks without approval; only existing blocks are protected (R-214).
-23. A lock marker with no unlock marker after it locks the rest of the file (R-213).
-24. A file restored at the end of an outside agent's turn is restored whole, so the agent's allowed edits elsewhere in that file during the turn are lost too (R-216).
-25. Locks apply in every mode and to every path, the spec and the tests included; a locked spec or test file cannot change even through an approved change (R-214, R-215).
-26. Block markers are recognized only on comment lines, so a marker inside a string or in prose (such as this spec) locks nothing (R-213).
+These are interpretation choices made while writing the r4 tests. Each needs a human to confirm it or to change the spec and tests through the change flow. The numbers go on from r3's.
+27. A blocked task is unblocked only by answering its question; option 1 of `tests_passed_before_code` and `step_limit` keeps it blocked until the user runs it by name (`rizzd run --task T-001`), which runs a blocked task too (R-221, R-225).
+28. "Extend" starts a fresh run of the task from the files as they are, with a new step budget and the answered question in its first message; it does not carry the earlier chat over (R-225).
+29. Unattended runs (`rizzd run --unattended`) are where "no one answers": only there does the step limit still stop the run instead of raising a question; every other question is still raised (R-221).
+30. A spec contradiction blocks the task before any model step; a conflict that is only a warning is reported and the run goes on (R-219).
+31. A drafted change is only a proposal: it waits in `rizzcode/changes/` for the user, who applies it, bumps the revision and locks, as for every change (R-233).
+32. In `auto`, reads are allowed always, writes and deletes once at a time (each one is checked again), and commands and outside tool calls ask; `full_access` never asks; `dangerously_bypass` answers `allow_always` to everything the gates allow, so the agent stops asking, but rizzd still checks every `fs/` write and still enforces locks (R-241).
+33. "Always allow" on a permission card holds for the rest of the session or run and for the same action only, and rizzd still answers the agent `allow_once`, so each later request is checked by the gates again (R-242, R-243).
+34. The user approves the paths a change needs with `rizzd approve <path>...`, for the current spec revision only; tying approvals to a drafted change can come later (R-250, R-253).
+35. Confirmation at a terminal stops agents whose shell has no terminal; an agent that runs commands in a pseudo-terminal could still answer, which is why worktree isolation (R-254) follows (R-253).
+36. Worktree isolation is a switch on the ACP client; rizzd turns it on for every outside agent it starts once R-254 is implemented (R-254).
+37. `rizzd lock app.py:3-5` puts the markers outside the selected lines, so the selection stays as it was and the block grows to lines 3-7; the output names the new range (R-256).
+38. `rizzd unlock` with a block range removes every locked block that overlaps the range, so the user can select any line inside a block to unlock it (R-256).
+39. Comment syntax comes from the file's extension or name (the table under R-256); a file type outside the table is refused rather than guessed (R-256).
+40. Right-clicking a folder locks it as a folder: `rizzd lock vendor` adds `vendor/` when `vendor` is a folder (R-256).
+41. Queuing comments is the editor's job: it sends the queued comments with the next prompt, and rizzd keeps no queue of its own (R-259).
+42. Comments ride on `session/prompt` in `_meta.rizzcode.comments`, ACP's extension field, so an ACP client that knows nothing of them still works (R-259).
+43. "Edit with AI" is a normal run of the task the prompt names, or of the next ready task, with every gate (spec, red, green, test guard, lock guard, mode policy) plus the scope; with no ready task nothing runs, as for any prompt. So an edit to code whose tests already pass stops with `TestsPassedBeforeCode` (R-218) until a failing test exists (R-258).
+44. The inline diff to accept or reject is Phase 2: in Phase 1 an allowed scoped edit is written like any other edit and can be undone from its checkpoint (R-258).
+45. In Phase 1 an agent asks the user only through MCP `ask_user` (outside agents; rizzd's own loop has no ask tool), so clarifying questions name no task; the agent is told what is pending and keeps going on work that does not depend on it. When rizzd's own loop gets an ask tool, an open point will block its task as R-221 does (R-231).
+46. "Let AI decide" stays: it is the user's own choice on the card, not a decision made for them. Skipping is a new button on the card (R-230).
+47. An answer the checker cannot read counts as leaving the whole question open, the same "never pass silently" rule as the drift and spec cross-checks (R-232).
+48. "New conversation" in the editor needs no new back end: the editor opens a new ACP session and sends the selection as a queued comment with the first prompt (R-259).
+49. "Up front" is checked at the two points where rizzd starts something from the user's words: drafting a spec change (R-236) and running a task from an ACP prompt (R-237). A task run from the spec alone needs no batch, because its requirements already carry a `Done when:` line and the spec gate checks them (R-237).
+50. The batch is whatever the checker returns in one call; rizzd does not ask a second round unless an answer itself leaves something open, which R-231 then handles (R-236, R-237).
+51. Answering the last clarification puts a task back to `todo` but does not start it; the next prompt or `rizzd run` runs it, so the user sees the answers settle before any code is written (R-237).
```

Tests:

```diff
diff --git a/crates/rizzd-acp/tests/agent.rs b/crates/rizzd-acp/tests/agent.rs
index b117b50..db41fd2 100644
--- a/crates/rizzd-acp/tests/agent.rs
+++ b/crates/rizzd-acp/tests/agent.rs
@@ -4,6 +4,7 @@ mod support;
 
 use async_trait::async_trait;
 use rizzd_acp::agent::serve;
+use rizzd_core::comments::{AnchoredComment, CommentAction};
 use rizzd_core::events::{EventSink, RunEvent};
 use rizzd_core::gates::Refusal;
 use rizzd_core::host::{HostError, SessionHost, TurnEnd};
@@ -23,6 +24,7 @@ struct FakeHost {
     end: Mutex<Option<TurnEnd>>,
     cancelled: Mutex<Vec<SessionKey>>,
     cancel_signal: Notify,
+    commented: Mutex<Vec<(String, Vec<AnchoredComment>)>>,
 }
 
 #[async_trait]
@@ -51,6 +53,20 @@ impl SessionHost for FakeHost {
         self.cancelled.lock().unwrap().push(session.clone());
         self.cancel_signal.notify_one();
     }
+
+    async fn prompt_with_comments(
+        &self,
+        session: &SessionKey,
+        mode: Mode,
+        text: String,
+        comments: Vec<AnchoredComment>,
+        events: EventSink,
+    ) -> Result<TurnEnd, HostError> {
+        if !comments.is_empty() {
+            self.commented.lock().unwrap().push((text.clone(), comments));
+        }
+        self.prompt(session, mode, text, events).await
+    }
 }
 
 async fn start() -> (Peer, Arc<FakeHost>) {
@@ -202,3 +218,66 @@ async fn test_r167_unknown_methods_are_method_not_found() {
     let r = peer.request(9, "session/teleport", json!({})).await;
     assert_eq!(r["error"]["code"], -32601, "{r}");
 }
+
+fn with_comments(text: &str, comments: Value) -> Value {
+    json!({"sessionId": "s-1", "prompt": [{"type": "text", "text": text}], "_meta": {"rizzcode": {"comments": comments}}})
+}
+
+#[tokio::test]
+async fn test_r259_comments_ride_along_with_a_prompt() {
+    let (mut peer, host) = with_session().await;
+    let comments = json!([
+        {"path": "/work/wc/wc.py", "lines": [1, 2], "text": "use split()"},
+        {"path": "app.py", "lines": [3, 5], "text": "round to cents", "action": "edit"}
+    ]);
+    let r = peer.request(2, "session/prompt", with_comments("count words", comments)).await;
+    assert_eq!(r["result"]["stopReason"], "end_turn", "{r}");
+    let commented = host.commented.lock().unwrap().clone();
+    assert_eq!(
+        commented,
+        vec![(
+            "count words".to_owned(),
+            vec![
+                AnchoredComment {
+                    path: PathBuf::from("wc.py"),
+                    first: 1,
+                    last: 2,
+                    text: "use split()".into(),
+                    action: CommentAction::Queue
+                },
+                AnchoredComment {
+                    path: PathBuf::from("app.py"),
+                    first: 3,
+                    last: 5,
+                    text: "round to cents".into(),
+                    action: CommentAction::Edit
+                },
+            ]
+        )]
+    );
+
+    // Without comments the prompt reaches the host as before.
+    peer.request(3, "session/prompt", prompt("plain")).await;
+    assert_eq!(host.prompts.lock().unwrap().last().unwrap().2, "plain");
+    assert_eq!(host.commented.lock().unwrap().len(), 1);
+}
+
+#[tokio::test]
+async fn test_r259_bad_comments_are_invalid_params() {
+    let (mut peer, host) = with_session().await;
+    let bad = [
+        json!([{"path": "/etc/passwd", "lines": [1, 1], "text": "x"}]),
+        json!([{"path": "wc.py", "lines": [0, 1], "text": "x"}]),
+        json!([{"path": "wc.py", "lines": [5, 2], "text": "x"}]),
+        json!([{"path": "wc.py", "lines": [1, 2], "text": "x", "action": "delete"}]),
+        json!([
+            {"path": "wc.py", "lines": [1, 2], "text": "x", "action": "edit"},
+            {"path": "app.py", "lines": [1, 2], "text": "y", "action": "edit"}
+        ]),
+    ];
+    for (i, comments) in bad.into_iter().enumerate() {
+        let r = peer.request(10 + i as u64, "session/prompt", with_comments("go", comments.clone())).await;
+        assert_eq!(r["error"]["code"], -32602, "{comments}: {r}");
+    }
+    assert!(host.prompts.lock().unwrap().is_empty(), "nothing ran");
+}
diff --git a/crates/rizzd-acp/tests/client.rs b/crates/rizzd-acp/tests/client.rs
index 70a15ca..3fb4430 100644
--- a/crates/rizzd-acp/tests/client.rs
+++ b/crates/rizzd-acp/tests/client.rs
@@ -1,16 +1,21 @@
-//! rizzd as an ACP client driving an outside agent: R-170..R-177, and code locks under it: R-216.
+//! rizzd as an ACP client driving an outside agent: R-170..R-177, permission cards (R-242), and code locks under it: R-216, R-251, R-252 and R-254.
 //! The outside agent here is a scripted peer speaking raw JSON-RPC.
 
 mod support;
 
+use async_trait::async_trait;
 use rizzd_acp::AcpError;
 use rizzd_acp::client::{ClientConfig, ExternalAgent};
 use rizzd_core::events::{EventSink, RunEvent};
 use rizzd_core::gates::{GateStack, RedGate, Refusal};
 use rizzd_core::guard::{TestGuard, TestLock};
-use rizzd_core::locks::{CodeLocks, LockGuard};
+use rizzd_core::ids::TestName;
+use rizzd_core::locks::{ApprovedPaths, CodeLocks, LockGuard};
 use rizzd_core::mode::{Mode, ModePolicy};
 use rizzd_core::paths::PathPolicy;
+use rizzd_core::permissions::PermissionMode;
+use rizzd_core::questions::{Answer, Question, QuestionBroker, QuestionError};
+use rizzd_core::results::{TestOutcome, TestResults};
 use serde_json::{Value, json};
 use std::path::{Path, PathBuf};
 use std::sync::Arc;
@@ -112,6 +117,61 @@ fn drain(rx: &mut mpsc::UnboundedReceiver<RunEvent>) -> Vec<RunEvent> {
     out
 }
 
+/// Writes a file the way an agent with its own tools would: clearing a
+/// read-only flag first (R-251).
+fn force_write(path: &Path, text: &str) {
+    if let Ok(meta) = std::fs::metadata(path) {
+        let mut perms = meta.permissions();
+        #[allow(clippy::permissions_set_readonly_false)]
+        perms.set_readonly(false);
+        std::fs::set_permissions(path, perms).unwrap();
+    }
+    std::fs::write(path, text).unwrap();
+}
+
+fn force_remove(path: &Path) {
+    force_write(path, "");
+    std::fs::remove_file(path).unwrap();
+}
+
+fn read_only(path: &Path) -> bool {
+    std::fs::metadata(path).unwrap().permissions().readonly()
+}
+
+/// The task's test seen failing, so source writes pass the red gate.
+async fn observe_red(f: &Fixture) {
+    let mut results = TestResults::new();
+    results.record(TestName::new("test_r001_counts_words"), TestOutcome::Failed { message: None }).unwrap();
+    f.gates.lock().await.red.observe(&results);
+}
+
+/// Answers permission cards from a script; with the script used up, no one is there.
+#[derive(Default)]
+struct ScriptedBroker {
+    answers: std::sync::Mutex<std::collections::VecDeque<String>>,
+    asked: std::sync::Mutex<Vec<Question>>,
+}
+
+impl ScriptedBroker {
+    fn new(answers: &[&str]) -> Arc<Self> {
+        Arc::new(Self { answers: std::sync::Mutex::new(answers.iter().map(|a| a.to_string()).collect()), asked: Default::default() })
+    }
+    fn asked(&self) -> Vec<Question> {
+        self.asked.lock().unwrap().clone()
+    }
+}
+
+#[async_trait]
+impl QuestionBroker for ScriptedBroker {
+    async fn ask(&self, q: Question) -> Result<Answer, QuestionError> {
+        self.asked.lock().unwrap().push(q.clone());
+        match self.answers.lock().unwrap().pop_front() {
+            Some(text) => Ok(Answer::Given { question_id: q.id, text }),
+            None => Err(QuestionError::NoUser),
+        }
+    }
+}
+
 #[tokio::test]
 async fn test_r170_initializes_as_a_file_system_client() {
     let f = connected().await;
@@ -217,17 +277,12 @@ async fn test_r174_agent_writes_pass_through_the_gates() {
     assert!(r.get("error").is_some(), "{r}");
     assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);
 
-    // New test file: allowed and written.
-    let r = f
-        .peer
-        .request(
-            102,
-            "fs/write_text_file",
-            json!({"sessionId": "s-9", "path": abs(&root, "rizzcode/tests/test_more.py"), "content": "def test_r001_empty():\n    pass\n"}),
-        )
-        .await;
-    assert!(r.get("error").is_none(), "{r}");
-    assert_eq!(std::fs::read_to_string(root.join("rizzcode/tests/test_more.py")).unwrap(), "def test_r001_empty():\n    pass\n");
+    // New test file: refused until the user approves its path (R-057).
+    let more =
+        json!({"sessionId": "s-9", "path": abs(&root, "rizzcode/tests/test_more.py"), "content": "def test_r001_empty():\n    pass\n"});
+    let r = f.peer.request(102, "fs/write_text_file", more.clone()).await;
+    assert!(r.get("error").is_some(), "{r}");
+    assert!(!root.join("rizzcode/tests/test_more.py").exists());
 
     // New test file with a skip marker: refused.
     let r = f.peer.request(103, "fs/write_text_file", json!({"sessionId": "s-9", "path": abs(&root, "rizzcode/tests/test_skip.py"), "content": "import pytest\n@pytest.mark.skip\ndef test_r001_x():\n    pass\n"})).await;
@@ -247,6 +302,14 @@ async fn test_r174_agent_writes_pass_through_the_gates() {
     assert!(r.get("error").is_some(), "{r}");
     assert!(!elsewhere.path().join("x.txt").exists());
 
+    // Once approved, the new test file is written.
+    std::fs::create_dir_all(root.join(".rizzcode")).unwrap();
+    std::fs::write(root.join(".rizzcode/approved.json"), r#"{"specRevision": 1, "paths": ["rizzcode/tests/test_more.py"]}"#).unwrap();
+    f.gates.lock().await.apply_approvals(&ApprovedPaths::load(&root).unwrap().unwrap(), 1);
+    let r = f.peer.request(105, "fs/write_text_file", more).await;
+    assert!(r.get("error").is_none(), "{r}");
+    assert_eq!(std::fs::read_to_string(root.join("rizzcode/tests/test_more.py")).unwrap(), "def test_r001_empty():\n    pass\n");
+
     f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
     handle.await.unwrap().unwrap();
 }
@@ -296,7 +359,7 @@ fn chosen(r: &Value) -> &str {
 }
 
 #[tokio::test]
-async fn test_r176_permission_requests_are_answered_by_the_gates() {
+async fn test_r176_permission_requests_are_answered_by_the_gates_and_the_mode() {
     let mut f = connected().await;
     session(&mut f).await;
     let handle = start_prompt(&f, "go");
@@ -308,7 +371,7 @@ async fn test_r176_permission_requests_are_answered_by_the_gates() {
         .peer
         .request(100, "session/request_permission", permission(json!({"toolCallId": "a", "kind": "read", "locations": loc("wc.py")})))
         .await;
-    assert_eq!(chosen(&r), "yes", "reads are allowed once, never always");
+    assert_eq!(chosen(&r), "always", "in auto mode reads are allowed always");
 
     let r = f
         .peer
@@ -336,7 +399,7 @@ async fn test_r176_permission_requests_are_answered_by_the_gates() {
             permission(json!({"toolCallId": "e", "kind": "edit", "locations": loc("rizzcode/tests/test_more.py")})),
         )
         .await;
-    assert_eq!(chosen(&r), "yes", "a new test file");
+    assert_eq!(chosen(&r), "no", "a new test file needs approval");
 
     let r =
         f.peer.request(105, "session/request_permission", permission(json!({"toolCallId": "f", "kind": "edit", "locations": []}))).await;
@@ -356,7 +419,14 @@ async fn test_r176_permission_requests_are_answered_by_the_gates() {
             permission(json!({"toolCallId": "h", "kind": "execute", "rawInput": {"command": "pytest"}})),
         )
         .await;
-    assert_eq!(chosen(&r), "yes", "exec is allowed in code mode");
+    assert_eq!(chosen(&r), "no", "in auto mode exec asks, and no one is there");
+
+    observe_red(&f).await;
+    let r = f
+        .peer
+        .request(109, "session/request_permission", permission(json!({"toolCallId": "j", "kind": "edit", "locations": loc("wc.py")})))
+        .await;
+    assert_eq!(chosen(&r), "yes", "after red, an edit is allowed once");
 
     f.gates.lock().await.mode = Mode::Plan;
     let r = f
@@ -382,7 +452,7 @@ async fn test_r177_locked_tests_changed_behind_rizzds_back_are_restored() {
     let root = f.dir.path().to_path_buf();
 
     // The agent writes the locked test with its own tools, not fs/.
-    std::fs::write(root.join(TEST_FILE), "def test_r001_counts_words():\n    assert True\n").unwrap();
+    force_write(&root.join(TEST_FILE), "def test_r001_counts_words():\n    assert True\n");
     f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
     assert_eq!(handle.await.unwrap().unwrap(), "end_turn");
 
@@ -396,7 +466,7 @@ async fn test_r177_locked_tests_changed_behind_rizzds_back_are_restored() {
     // A deleted locked test comes back too.
     let handle = start_prompt(&f, "again");
     let prompt = f.peer.expect_method("session/prompt").await;
-    std::fs::remove_file(root.join(TEST_FILE)).unwrap();
+    force_remove(&root.join(TEST_FILE));
     f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
     handle.await.unwrap().unwrap();
     assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);
@@ -457,18 +527,18 @@ async fn test_r216_locks_broken_behind_rizzds_back_are_restored() {
     let handle = start_prompt(&f, "go");
     let prompt = f.peer.expect_method("session/prompt").await;
 
-    // The agent edits with its own tools, not fs/.
-    std::fs::write(root.join("vendor/lib.py"), "broken\n").unwrap();
-    std::fs::write(root.join("vendor/new.py"), "new\n").unwrap();
-    std::fs::write(root.join("app.py"), app_text("0", "x = 1")).unwrap();
-    std::fs::write(root.join("free.py"), "y = 2\n").unwrap();
-    std::fs::write(root.join(".rizzcode/locks.json"), "{\"paths\": []}\n").unwrap();
+    // The agent edits with its own tools, not fs/, clearing read-only flags first.
+    force_write(&root.join("vendor/lib.py"), "broken\n");
+    force_write(&root.join("vendor/new.py"), "new\n");
+    force_write(&root.join("app.py"), &app_text("0", "x = 9"));
+    force_write(&root.join("free.py"), "y = 2\n");
+    force_write(&root.join(".rizzcode/locks.json"), "{\"paths\": []}\n");
     f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
-    assert_eq!(handle.await.unwrap().unwrap(), "end_turn");
+    let _ = handle.await.unwrap().unwrap();
 
     assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR);
     assert!(!root.join("vendor/new.py").exists());
-    assert_eq!(std::fs::read_to_string(root.join("app.py")).unwrap(), app_text("3", "x = 1"));
+    assert_eq!(std::fs::read_to_string(root.join("app.py")).unwrap(), app_text("3", "x = 9"), "the block is back, the last-line edit kept");
     assert_eq!(std::fs::read_to_string(root.join(".rizzcode/locks.json")).unwrap(), LOCKS_JSON);
     assert_eq!(std::fs::read_to_string(root.join("free.py")).unwrap(), "y = 2\n");
     let events = drain(&mut f.events);
@@ -481,6 +551,23 @@ async fn test_r216_locks_broken_behind_rizzds_back_are_restored() {
         assert!(events.contains(&expected), "missing {expected:?} in {events:?}");
     }
 
+    // R-252: the app.py revert kept the agent's other edit; vendor/lib.py was put back whole.
+    let reverted = |path: &str| {
+        events
+            .iter()
+            .find_map(|e| match e {
+                RunEvent::LockReverted { path: p, diff, agent_text } if p == &PathBuf::from(path) => {
+                    Some((diff.clone(), agent_text.clone()))
+                }
+                _ => None,
+            })
+            .unwrap_or_else(|| panic!("no LockReverted for {path} in {events:?}"))
+    };
+    let (diff, agent_text) = reverted("app.py");
+    assert!(diff.contains("-RATE = 3") && diff.contains("+RATE = 0"), "{diff}");
+    assert_eq!(agent_text, None);
+    assert_eq!(reverted("vendor/lib.py").1.as_deref(), Some("broken\n"));
+
     // An edit outside the block is the agent's to keep.
     let handle = start_prompt(&f, "again");
     let prompt = f.peer.expect_method("session/prompt").await;
@@ -491,3 +578,135 @@ async fn test_r216_locks_broken_behind_rizzds_back_are_restored() {
     let events = drain(&mut f.events);
     assert!(!events.iter().any(|e| matches!(e, RunEvent::GateRefused { .. })), "{events:?}");
 }
+
+#[tokio::test]
+async fn test_r242_ask_cards_answer_permission_requests() {
+    let mut f = connected().await;
+    session(&mut f).await;
+    let broker = ScriptedBroker::new(&["Allow once", "Always allow", "Reject"]);
+    f.agent.set_permissions(PermissionMode::Auto, broker.clone());
+    let handle = start_prompt(&f, "go");
+    let prompt = f.peer.expect_method("session/prompt").await;
+    let root = f.dir.path().to_path_buf();
+    let exec = |id: &str, cmd: &str| permission(json!({"toolCallId": id, "kind": "execute", "rawInput": {"command": cmd}}));
+
+    assert_eq!(chosen(&f.peer.request(100, "session/request_permission", exec("a", "pytest")).await), "yes");
+    let card = broker.asked()[0].clone();
+    assert!(card.text.contains("hermes") && card.text.contains("pytest"), "{}", card.text);
+    assert_eq!(card.options, vec!["Allow once", "Always allow", "Reject"]);
+    assert_eq!(chosen(&f.peer.request(101, "session/request_permission", exec("b", "pytest")).await), "yes", "Always allow");
+    assert_eq!(broker.asked().len(), 2, "allow once asks again");
+    assert_eq!(chosen(&f.peer.request(102, "session/request_permission", exec("c", "pytest")).await), "yes");
+    assert_eq!(broker.asked().len(), 2, "always allowed: no card");
+    assert_eq!(chosen(&f.peer.request(103, "session/request_permission", exec("d", "make")).await), "no", "Reject");
+    assert_eq!(broker.asked().len(), 3, "another command asks");
+
+    let manual = ScriptedBroker::new(&["Allow once"]);
+    f.agent.set_permissions(PermissionMode::Manual, manual.clone());
+    let read = permission(json!({"toolCallId": "e", "kind": "read", "locations": [{"path": abs(&root, "wc.py")}]}));
+    assert_eq!(chosen(&f.peer.request(104, "session/request_permission", read).await), "yes");
+    assert_eq!(manual.asked().len(), 1, "manual asks for a read");
+
+    let silent = ScriptedBroker::new(&[]);
+    f.agent.set_permissions(PermissionMode::FullAccess, silent.clone());
+    assert_eq!(chosen(&f.peer.request(105, "session/request_permission", exec("f", "pytest")).await), "yes");
+    f.agent.set_permissions(PermissionMode::DangerouslyBypass, silent.clone());
+    assert_eq!(chosen(&f.peer.request(106, "session/request_permission", exec("g", "pytest")).await), "always");
+    assert!(silent.asked().is_empty());
+
+    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
+    handle.await.unwrap().unwrap();
+}
+
+#[tokio::test]
+async fn test_r251_locked_files_are_read_only_during_a_turn() {
+    let mut f = locked_session().await;
+    let root = f.dir.path().to_path_buf();
+    let handle = start_prompt(&f, "go");
+    let prompt = f.peer.expect_method("session/prompt").await;
+    for rel in ["vendor/lib.py", TEST_FILE, ".rizzcode/locks.json"] {
+        assert!(read_only(&root.join(rel)), "{rel} is read-only during the turn");
+    }
+    assert!(!read_only(&root.join("free.py")));
+    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
+    handle.await.unwrap().unwrap();
+    for rel in ["vendor/lib.py", TEST_FILE, ".rizzcode/locks.json", "free.py"] {
+        assert!(!read_only(&root.join(rel)), "{rel} is writable again after the turn");
+    }
+}
+
+#[tokio::test]
+async fn test_r251_a_lock_broken_mid_turn_is_reverted_and_the_turn_cancelled() {
+    let mut f = locked_session().await;
+    let root = f.dir.path().to_path_buf();
+    let handle = start_prompt(&f, "go");
+    let prompt = f.peer.expect_method("session/prompt").await;
+
+    force_write(&root.join("vendor/lib.py"), "broken\n");
+    let cancel = tokio::time::timeout(std::time::Duration::from_secs(1), f.peer.expect_method("session/cancel"))
+        .await
+        .expect("session/cancel within one second");
+    assert_eq!(cancel["params"]["sessionId"], "s-9");
+    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR, "reverted before the turn ends");
+
+    f.peer.respond(&prompt["id"], json!({"stopReason": "cancelled"})).await;
+    assert_eq!(handle.await.unwrap().unwrap(), "cancelled");
+    assert!(drain(&mut f.events).contains(&locked_refusal("vendor/lib.py", None)));
+}
+
+fn git(root: &Path, args: &[&str]) {
+    let out = std::process::Command::new("git").args(args).current_dir(root).output().expect("git runs");
+    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
+}
+
+#[tokio::test]
+async fn test_r254_outside_agents_work_in_their_own_worktree() {
+    let mut f = connected().await;
+    let root = f.dir.path().to_path_buf();
+    std::fs::create_dir_all(root.join("vendor")).unwrap();
+    std::fs::create_dir_all(root.join(".rizzcode")).unwrap();
+    std::fs::write(root.join("vendor/lib.py"), VENDOR).unwrap();
+    std::fs::write(root.join(".rizzcode/locks.json"), LOCKS_JSON).unwrap();
+    f.gates.lock().await.locks = LockGuard::new(CodeLocks::load(&root).unwrap());
+    git(&root, &["init", "-q", "-b", "main"]);
+    git(&root, &["-c", "user.name=t", "-c", "user.email=t@rizzcode.invalid", "add", "-A"]);
+    git(&root, &["-c", "user.name=t", "-c", "user.email=t@rizzcode.invalid", "commit", "-q", "-m", "project"]);
+    f.agent.set_worktree(true);
+
+    let req = session(&mut f).await;
+    let cwd = PathBuf::from(req["params"]["cwd"].as_str().unwrap());
+    assert!(!cwd.starts_with(&root), "the worktree is outside the project: {}", cwd.display());
+    assert!(cwd.join("wc.py").exists() && cwd.join(TEST_FILE).exists());
+
+    let handle = start_prompt(&f, "go");
+    let prompt = f.peer.expect_method("session/prompt").await;
+    force_write(&cwd.join("notes.md"), "# notes\n");
+    force_write(&cwd.join(TEST_FILE), "def test_r001_counts_words():\n    assert True\n");
+    force_write(&cwd.join("vendor/lib.py"), "broken\n");
+    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
+    handle.await.unwrap().unwrap();
+
+    assert_eq!(std::fs::read_to_string(root.join("notes.md")).unwrap(), "# notes\n");
+    assert_eq!(std::fs::read_to_string(root.join(TEST_FILE)).unwrap(), TEST_TEXT);
+    assert_eq!(std::fs::read_to_string(root.join("vendor/lib.py")).unwrap(), VENDOR);
+    let events = drain(&mut f.events);
+    assert!(
+        events.contains(&RunEvent::GateRefused { call_id: None, refusal: Refusal::TestProtected { path: PathBuf::from(TEST_FILE) } }),
+        "{events:?}"
+    );
+    assert!(events.contains(&locked_refusal("vendor/lib.py", None)), "{events:?}");
+
+    let handle = start_prompt(&f, "again");
+    let prompt = f.peer.expect_method("session/prompt").await;
+    assert_eq!(std::fs::read_to_string(cwd.join("vendor/lib.py")).unwrap(), VENDOR, "each turn starts from the project's files");
+    f.peer.respond(&prompt["id"], json!({"stopReason": "end_turn"})).await;
+    handle.await.unwrap().unwrap();
+
+    drop(f.agent);
+    let gone = async {
+        while cwd.exists() {
+            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
+        }
+    };
+    tokio::time::timeout(std::time::Duration::from_secs(5), gone).await.expect("the worktree is removed when the client is dropped");
+}
diff --git a/crates/rizzd-core/tests/agent_loop.rs b/crates/rizzd-core/tests/agent_loop.rs
index ff4568a..9f40d07 100644
--- a/crates/rizzd-core/tests/agent_loop.rs
+++ b/crates/rizzd-core/tests/agent_loop.rs
@@ -1,21 +1,28 @@
-//! The agent loop: R-080..R-099.
+//! The agent loop: R-080..R-099, and what r4 adds to it: R-079, R-218, R-219, R-225, R-243, R-245, R-250, R-255, R-257, R-258.
 
 mod support;
 
-use rizzd_core::agent::{AgentLoop, DriftChecker, DriftFlag, DriftReport, LoopDeps, LoopError, ModelDriftChecker, RunOutcome};
+use async_trait::async_trait;
+use rizzd_core::agent::{
+    AgentLoop, DriftChecker, DriftFlag, DriftReport, LoopDeps, LoopError, ModelDriftChecker, RunOutcome, SpecConflict,
+};
+use rizzd_core::comments::{AnchoredComment, CommentAction};
 use rizzd_core::events::{EventSink, RunEvent};
 use rizzd_core::gates::Refusal;
 use rizzd_core::guard::TestLock;
 use rizzd_core::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
-use rizzd_core::mode::Mode;
-use rizzd_core::model::{ProviderError, Role};
+use rizzd_core::mode::{Action, Mode};
+use rizzd_core::model::{ProviderError, Role, ToolSpec};
 use rizzd_core::paths::PathPolicy;
+use rizzd_core::pending::{QuestionAnswer, QuestionKind, QuestionStore};
+use rizzd_core::permissions::PermissionMode;
 use rizzd_core::project::{Project, ProjectConfig, Task, TaskList, TaskStatus};
+use rizzd_core::questions::QuestionBroker;
 use rizzd_core::results::TestResults;
 use rizzd_core::run::StopReason;
 use rizzd_core::spec::{MasterSpec, Requirement};
 use rizzd_core::testmap::TestMap;
-use rizzd_core::tool::ToolRegistry;
+use rizzd_core::tool::{Effect, Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};
 use serde_json::json;
 use std::collections::BTreeMap;
 use std::path::PathBuf;
@@ -52,6 +59,7 @@ struct Rig {
     tests: Arc<ScriptedTests>,
     checkpoints: Arc<MemCheckpointer>,
     drift: Arc<FakeDrift>,
+    cross: Arc<FakeCrossCheck>,
     events: UnboundedReceiver<RunEvent>,
     agent: AgentLoop,
 }
@@ -93,11 +101,30 @@ struct Opts {
     t1_done: bool,
     max_steps: u32,
     max_failures: u32,
+    permission_mode: PermissionMode,
+    questions: QuestionStore,
+    broker: Option<Arc<dyn QuestionBroker>>,
+    conflicts: Vec<SpecConflict>,
+    extra_tools: Vec<Arc<dyn Tool>>,
+    files: Vec<(&'static str, String)>,
+    comments: Vec<AnchoredComment>,
 }
 
 impl Default for Opts {
     fn default() -> Self {
-        Self { lock: true, t1_done: false, max_steps: 10, max_failures: 2 }
+        Self {
+            lock: true,
+            t1_done: false,
+            max_steps: 10,
+            max_failures: 2,
+            permission_mode: PermissionMode::Auto,
+            questions: QuestionStore::default(),
+            broker: None,
+            conflicts: vec![],
+            extra_tools: vec![],
+            files: vec![],
+            comments: vec![],
+        }
     }
 }
 
@@ -106,6 +133,11 @@ fn rig(script: Vec<Result<rizzd_core::model::ChatResponse, ProviderError>>, test
     let root = dir.path();
     std::fs::create_dir_all(root.join("rizzcode/tests")).unwrap();
     std::fs::write(root.join(TEST_FILE), TEST_FILE_CONTENT).unwrap();
+    for (rel, text) in &opts.files {
+        let path = root.join(rel);
+        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
+        std::fs::write(path, text).unwrap();
+    }
 
     let spec = MasterSpec {
         title: "Wordcount".into(),
@@ -139,27 +171,37 @@ fn rig(script: Vec<Result<rizzd_core::model::ChatResponse, ProviderError>>, test
             test_command: vec!["unused".into()],
             max_steps: opts.max_steps,
             max_consecutive_failures: opts.max_failures,
+            permission_mode: opts.permission_mode,
         },
         lock,
         paths: PathPolicy::default(),
+        questions: opts.questions,
     };
 
     let provider = ScriptedProvider::new(script);
     let tests = ScriptedTests::new(test_script);
     let checkpoints = MemCheckpointer::new();
     let drift = Arc::new(FakeDrift::default());
+    let cross = Arc::new(FakeCrossCheck::default());
+    *cross.conflicts.lock().unwrap() = opts.conflicts;
+    let mut tools = ToolRegistry::with_file_tools();
+    for tool in opts.extra_tools {
+        tools.register(tool).unwrap();
+    }
     let (sink, events) = EventSink::channel();
     let agent = AgentLoop::new(LoopDeps {
         project: Arc::new(project),
         router: Arc::new(FakeRouter(provider.clone())),
-        tools: ToolRegistry::with_file_tools(),
+        tools,
         test_runner: tests.clone(),
         checkpointer: checkpoints.clone(),
-        questions: Arc::new(NoUser),
+        questions: opts.broker.unwrap_or_else(|| Arc::new(NoUser)),
         drift: drift.clone(),
+        spec_check: cross.clone(),
         events: sink,
-    });
-    Rig { dir, provider, tests, checkpoints, drift, events, agent }
+    })
+    .with_comments(opts.comments);
+    Rig { dir, provider, tests, checkpoints, drift, cross, events, agent }
 }
 
 fn fail1() -> TestResults {
@@ -261,7 +303,7 @@ async fn test_r086_checkpoints_at_run_start_and_after_every_step() {
     let r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
     r.run("T-001", Mode::Code).await.unwrap();
     let inputs = r.checkpoints.inputs();
-    assert_eq!(inputs.len(), r.provider.calls() + 1);
+    assert_eq!(inputs.len(), r.provider.calls() + 2, "run start, one per step, and the stable one");
     assert!(!inputs[0].stable);
     let last = inputs.last().unwrap();
     assert_eq!(last.model, "fake-model");
@@ -403,18 +445,32 @@ async fn test_r094_review_mode_cannot_edit_source() {
 
 #[tokio::test]
 async fn test_r095_runs_the_drift_check_on_the_green_diff() {
-    let mut r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
+    let r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
     *r.checkpoints.diff_text.lock().unwrap() = "diff --git a/wc.py b/wc.py\n+def count(s):\n".into();
-    *r.drift.report.lock().unwrap() = DriftReport { flags: vec![DriftFlag { path: "wc.py".into(), reason: "prints debug output".into() }] };
     let outcome = r.run("T-001", Mode::Code).await.unwrap();
-    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "flags do not block: {outcome:?}");
+    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "no flag, no block: {outcome:?}");
     let calls = r.drift.calls.lock().unwrap().clone();
     assert_eq!(calls.len(), 1);
     assert_eq!(calls[0].0.iter().map(|q| q.id).collect::<Vec<_>>(), vec![ReqId::new(1)]);
     assert!(calls[0].1.contains("+def count(s):"));
     let asked = r.checkpoints.diffs_asked.lock().unwrap().clone();
-    let last = format!("cp-{}", r.checkpoints.inputs().len());
-    assert_eq!(asked, vec![(CheckpointId::new("cp-1"), CheckpointId::new(last))], "diff from run start to the stable checkpoint");
+    let inputs = r.checkpoints.inputs();
+    let green = format!("cp-{}", inputs.len() - 1);
+    assert_eq!(asked, vec![(CheckpointId::new("cp-1"), CheckpointId::new(green))], "diff from run start to the green step");
+    assert!(!inputs[inputs.len() - 2].stable, "the green step is checked before anything is stable");
+    assert!(inputs.last().unwrap().stable);
+}
+
+#[tokio::test]
+async fn test_r095_drift_flags_block_the_stable_checkpoint() {
+    let mut r = rig(happy_script(), vec![fail1(), pass1()], Opts::default());
+    *r.checkpoints.diff_text.lock().unwrap() = "diff --git a/wc.py b/wc.py\n+def count(s):\n".into();
+    let flag = DriftFlag { path: "wc.py".into(), reason: "prints debug output".into() };
+    *r.drift.report.lock().unwrap() = DriftReport { flags: vec![flag.clone()] };
+    let outcome = r.run("T-001", Mode::Code).await.unwrap();
+    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::Drift { flags: vec![flag] } });
+    assert!(r.checkpoints.inputs().iter().all(|i| !i.stable), "drift leaves no stable checkpoint");
+    assert_eq!(r.drift.calls.lock().unwrap().len(), 1);
     assert!(r.drain().contains(&RunEvent::DriftFlagged { path: "wc.py".into(), reason: "prints debug output".into() }));
 }
 
@@ -449,10 +505,20 @@ async fn try_to_edit_locked_test(lock: bool) {
     let mut r = rig(script, vec![fail1()], Opts { lock, ..Opts::default() });
     r.run("T-001", Mode::Code).await.unwrap();
     assert_eq!(std::fs::read_to_string(r.path(TEST_FILE)).unwrap(), TEST_FILE_CONTENT);
-    assert!(r.drain().contains(&RunEvent::GateRefused {
+    let events = r.drain();
+    assert!(events.contains(&RunEvent::GateRefused {
         call_id: Some("c2".into()),
         refusal: Refusal::TestProtected { path: PathBuf::from(TEST_FILE) },
     }));
+    let warning = events
+        .iter()
+        .position(|e| matches!(e, RunEvent::Warning { text } if text.contains("no test lock") && text.contains("rizzd tests lock")));
+    if lock {
+        assert!(!events.iter().any(|e| matches!(e, RunEvent::Warning { .. })), "{events:?}");
+    } else {
+        let first_call = events.iter().position(|e| matches!(e, RunEvent::ToolCall { .. })).unwrap();
+        assert!(warning.expect("a warning that there is no test lock") < first_call);
+    }
 }
 
 #[tokio::test]
@@ -473,3 +539,378 @@ async fn test_r099_model_errors_stop_the_run() {
         other => panic!("expected ModelError, got {other:?}"),
     }
 }
+
+// ---------------------------------------------------------------- r4
+
+#[tokio::test]
+async fn test_r079_the_step_limit_comes_from_the_project() {
+    let script = (0..5).map(|i| call(&format!("c{i}"), "list_dir", json!({"path": "."}))).collect();
+    let r = rig(script, vec![], Opts { max_steps: 2, ..Opts::default() });
+    assert_eq!(r.run("T-001", Mode::Code).await.unwrap(), RunOutcome::Stopped { reason: StopReason::MaxSteps });
+    assert_eq!(r.provider.calls(), 2);
+}
+
+#[tokio::test]
+async fn test_r218_tests_that_pass_before_any_code_stop_the_run() {
+    let r = rig(vec![call("c1", "run_tests", json!({}))], vec![pass1()], Opts::default());
+    let outcome = r.run("T-001", Mode::Code).await.unwrap();
+    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::TestsPassedBeforeCode { tests: vec![t("test_r001_counts")] } });
+    assert_eq!(r.provider.calls(), 1);
+    assert!(r.checkpoints.inputs().iter().all(|i| !i.stable));
+    assert!(r.drift.calls.lock().unwrap().is_empty(), "no drift check without code");
+}
+
+#[tokio::test]
+async fn test_r218_a_plain_done_before_any_code_is_caught_too() {
+    let r = rig(vec![Ok(say("done"))], vec![pass1()], Opts::default());
+    let outcome = r.run("T-001", Mode::Code).await.unwrap();
+    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::TestsPassedBeforeCode { tests: vec![t("test_r001_counts")] } });
+    assert!(r.checkpoints.inputs().iter().all(|i| !i.stable));
+}
+
+fn conflict(contradiction: bool) -> SpecConflict {
+    SpecConflict {
+        requirement: ReqId::new(1),
+        with: Some(ReqId::new(2)),
+        reason: "R-002 also counts characters as words".into(),
+        contradiction,
+    }
+}
+
+#[tokio::test]
+async fn test_r219_a_warning_conflict_is_reported_and_the_run_goes_on() {
+    let mut r = rig(happy_script(), vec![fail1(), pass1()], Opts { conflicts: vec![conflict(false)], ..Opts::default() });
+    let outcome = r.run("T-001", Mode::Code).await.unwrap();
+    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
+    assert_eq!(*r.cross.calls.lock().unwrap(), vec![(vec![ReqId::new(1)], vec![ReqId::new(2), ReqId::new(3)])]);
+    assert!(r.drain().contains(&RunEvent::SpecConflict {
+        requirement: ReqId::new(1),
+        with: Some(ReqId::new(2)),
+        reason: "R-002 also counts characters as words".into(),
+        contradiction: false,
+    }));
+}
+
+#[tokio::test]
+async fn test_r219_a_contradiction_stops_the_run_before_the_model() {
+    let r = rig(happy_script(), vec![fail1(), pass1()], Opts { conflicts: vec![conflict(true)], ..Opts::default() });
+    let outcome = r.run("T-001", Mode::Code).await.unwrap();
+    assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::SpecContradiction { conflicts: vec![conflict(true)] } });
+    assert_eq!(r.provider.calls(), 0);
+}
+
+#[tokio::test]
+async fn test_r219_an_accepted_contradiction_no_longer_stops_the_task() {
+    let mut questions = QuestionStore::default();
+    let id = questions.add(Some(TaskId::new("T-001")), QuestionKind::SpecConflict, "R-001 contradicts R-002".into(), None);
+    questions.answer(&id, QuestionAnswer::Pick(0)).unwrap();
+    let r = rig(happy_script(), vec![fail1(), pass1()], Opts { conflicts: vec![conflict(true)], questions, ..Opts::default() });
+    let outcome = r.run("T-001", Mode::Code).await.unwrap();
+    assert!(matches!(outcome, RunOutcome::TaskDone { .. }), "{outcome:?}");
+}
+
+#[tokio::test]
+async fn test_r219_plan_and_review_runs_skip_the_cross_check() {
+    let r = rig(vec![Ok(say("looked"))], vec![fail1()], Opts { conflicts: vec![conflict(true)], ..Opts::default() });
+    r.run("T-001", Mode::Review).await.unwrap();
+    assert!(r.cross.calls.lock().unwrap().is_empty());
+}
+
+#[tokio::test]
+async fn test_r225_the_next_run_sees_the_answered_questions() {
+    let mut questions = QuestionStore::default();
+    questions.add(Some(TaskId::new("T-002")), QuestionKind::StepLimit, "not this task".into(), None);
+    questions.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "not answered".into(), None);
+    let id = questions.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "T-001 used its 10 steps without finishing.".into(), None);
+    assert_eq!(id, "Q-3");
+    questions.answer(&id, QuestionAnswer::Text("Keep going, and skip the README".into())).unwrap();
+    let r = rig(happy_script(), vec![fail1(), pass1()], Opts { questions, ..Opts::default() });
+    r.run("T-001", Mode::Code).await.unwrap();
+    let reqs = r.provider.requests.lock().unwrap();
+    let first = &reqs[0].messages[0].content;
+    for needle in ["Q-3", "T-001 used its 10 steps without finishing.", "Keep going, and skip the README"] {
+        assert!(first.contains(needle), "the first message should hold {needle:?}");
+    }
+    assert!(!first.contains("not this task") && !first.contains("not answered"));
+}
+
+const WC_START: &str = "def count(s):\n    return 0\n";
+
+#[tokio::test]
+async fn test_r243_manual_mode_asks_before_every_read() {
+    let script = vec![call("c1", "read_file", json!({"path": "wc.py"}))];
+    let broker = ScriptedBroker::new(&["Reject"]);
+    let opts = Opts {
+        permission_mode: PermissionMode::Manual,
+        broker: Some(broker.clone()),
+        files: vec![("wc.py", WC_START.into())],
+        ..Opts::default()
+    };
+    let mut r = rig(script, vec![fail1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    let replies = r.tool_replies("c1");
+    assert!(replies.iter().any(|t| t.contains("did not allow")), "{replies:?}");
+    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: false, .. } if call_id == "c1")));
+
+    let broker = ScriptedBroker::new(&["Allow once"]);
+    let opts = Opts {
+        permission_mode: PermissionMode::Manual,
+        broker: Some(broker.clone()),
+        files: vec![("wc.py", WC_START.into())],
+        ..Opts::default()
+    };
+    let mut r = rig(vec![call("c1", "read_file", json!({"path": "wc.py"}))], vec![fail1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
+    let asked = broker.asked();
+    assert_eq!(asked.len(), 1);
+    assert!(asked[0].text.contains("read wc.py"), "{:?}", asked[0]);
+    assert_eq!(asked[0].options, vec!["Allow once".to_owned(), "Always allow".to_owned(), "Reject".to_owned()]);
+}
+
+/// An outside MCP tool as the hub registers it.
+struct Lookup;
+
+#[async_trait]
+impl Tool for Lookup {
+    fn spec(&self) -> ToolSpec {
+        ToolSpec {
+            name: "docs__lookup".into(),
+            description: "Look something up".into(),
+            input_schema: json!({"type": "object", "properties": {}}),
+        }
+    }
+    fn effect(&self) -> Effect {
+        Effect::Exec
+    }
+    fn actions(&self, _args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
+        Ok(vec![Action::CallTool { tool: "docs__lookup".into() }])
+    }
+    async fn call(&self, _args: serde_json::Value, _ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
+        Ok(ToolOutput { text: "found it".into(), files_touched: vec![], data: None })
+    }
+}
+
+#[tokio::test]
+async fn test_r243_auto_mode_asks_only_for_commands_and_outside_tools() {
+    let script = vec![
+        call("c1", "run_tests", json!({})),
+        call("c2", "read_file", json!({"path": "wc.py"})),
+        call("c3", "write_file", json!({"path": "wc.py", "content": WC})),
+        call("c4", "docs__lookup", json!({})),
+    ];
+    let broker = ScriptedBroker::new(&["Allow once"]);
+    let opts = Opts {
+        broker: Some(broker.clone()),
+        files: vec![("wc.py", WC_START.into())],
+        extra_tools: vec![Arc::new(Lookup)],
+        max_failures: 5,
+        ..Opts::default()
+    };
+    let mut r = rig(script, vec![fail1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    let asked = broker.asked();
+    assert_eq!(asked.len(), 1, "only the outside tool asks: {asked:?}");
+    assert!(asked[0].text.contains("docs__lookup"));
+    let events = r.drain();
+    for id in ["c2", "c3", "c4"] {
+        assert!(events.iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == id)), "{id}");
+    }
+}
+
+const MCP_JSON: &str = r#"{"mcpServers": {"docs": {"command": "docs-mcp", "args": ["--stdio"]}}}"#;
+
+async fn plan_lookup(answers: &[&str]) -> (Rig, Arc<ScriptedBroker>) {
+    let broker = ScriptedBroker::new(answers);
+    let opts = Opts {
+        broker: Some(broker.clone()),
+        extra_tools: vec![Arc::new(Lookup)],
+        files: vec![(".rizzcode/mcp.json", MCP_JSON.into())],
+        ..Opts::default()
+    };
+    let r = rig(vec![call("c1", "docs__lookup", json!({}))], vec![fail1()], opts);
+    r.run("T-001", Mode::Plan).await.unwrap();
+    (r, broker)
+}
+
+fn mcp_json(r: &Rig) -> serde_json::Value {
+    serde_json::from_str(&std::fs::read_to_string(r.path(".rizzcode/mcp.json")).unwrap()).unwrap()
+}
+
+#[tokio::test]
+async fn test_r245_always_allow_adds_the_tool_to_the_allowlist() {
+    let (mut r, broker) = plan_lookup(&["Always allow"]).await;
+    assert_eq!(broker.asked().len(), 1);
+    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
+    let json = mcp_json(&r);
+    assert_eq!(json["mcpServers"]["docs"]["allow"], json!(["lookup"]));
+    assert_eq!(json["mcpServers"]["docs"]["command"], "docs-mcp");
+}
+
+#[tokio::test]
+async fn test_r245_allow_once_and_reject() {
+    let (mut r, _) = plan_lookup(&["Allow once"]).await;
+    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
+    let unchanged: serde_json::Value = serde_json::from_str(MCP_JSON).unwrap();
+    assert_eq!(mcp_json(&r), unchanged);
+
+    let (mut r, _) = plan_lookup(&["Reject"]).await;
+    let replies = r.tool_replies("c1");
+    assert!(replies.iter().any(|t| t.contains("docs__lookup")), "{replies:?}");
+    assert!(!r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")));
+
+    let (mut r, _) = plan_lookup(&[]).await;
+    assert!(!r.drain().iter().any(|e| matches!(e, RunEvent::ToolResult { call_id, ok: true, .. } if call_id == "c1")), "no user, no call");
+}
+
+const LOCK: &str = "rizzcode:lock";
+const UNLOCK: &str = "rizzcode:unlock";
+
+fn app_py(tax: &str) -> String {
+    format!("import math\n\n# {LOCK}\nTAX = {tax}\n# {UNLOCK}\n")
+}
+
+#[tokio::test]
+async fn test_r250_an_approved_path_lifts_its_lock_and_logs_it() {
+    let script = vec![call("c1", "run_tests", json!({})), call("c2", "write_file", json!({"path": "app.py", "content": app_py("0.25")}))];
+    let opts = Opts {
+        files: vec![("app.py", app_py("0.2")), (".rizzcode/approved.json", r#"{"specRevision": 1, "paths": ["app.py"]}"#.into())],
+        ..Opts::default()
+    };
+    let mut r = rig(script, vec![fail1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    assert_eq!(std::fs::read_to_string(r.path("app.py")).unwrap(), app_py("0.25"));
+    let events = r.drain();
+    let lifted =
+        events.iter().position(|e| e == &RunEvent::LockLifted { path: PathBuf::from("app.py"), lines: Some((3, 5)) }).expect("LockLifted");
+    let relocked = events.iter().position(|e| e == &RunEvent::Relocked { path: PathBuf::from("app.py") }).expect("Relocked");
+    assert!(lifted < relocked);
+}
+
+#[tokio::test]
+async fn test_r255_a_run_warns_about_an_unclosed_lock_marker() {
+    let wc = format!("# {LOCK}\nA = 1\n# {UNLOCK}\n\n# {LOCK} the rest\nB = 2\n");
+    let mut r = rig(vec![Ok(say("looking"))], vec![fail1()], Opts { files: vec![("wc.py", wc)], ..Opts::default() });
+    r.run("T-001", Mode::Code).await.unwrap();
+    assert!(r.drain().iter().any(|e| matches!(e, RunEvent::Warning { text } if text.contains("wc.py:5"))));
+}
+
+/// A six-line `wc.py`.
+const WC6: &str = "def count(s):\n    return 0\n\n\ndef keep():\n    return 1\n";
+
+fn comment(path: &str, first: usize, last: usize, text: &str, action: CommentAction) -> AnchoredComment {
+    AnchoredComment { path: PathBuf::from(path), first, last, text: text.into(), action }
+}
+
+/// Everything but the system prompt in the model's first request.
+fn first_message(r: &Rig) -> String {
+    let reqs = r.provider.requests.lock().unwrap();
+    reqs[0].messages.iter().filter(|m| m.role != Role::System).map(|m| m.content.clone()).collect::<Vec<_>>().join("\n")
+}
+
+#[tokio::test]
+async fn test_r257_comments_go_into_the_first_message() {
+    let opts = Opts {
+        files: vec![("wc.py", WC6.into())],
+        comments: vec![
+            comment("wc.py", 1, 2, "use split()", CommentAction::Queue),
+            comment("wc.py", 4, 5, "keep the signature", CommentAction::Queue),
+        ],
+        ..Opts::default()
+    };
+    let r = rig(happy_script(), vec![fail1(), pass1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    let first = first_message(&r);
+    let a = first.find("Comment on wc.py:1-2: use split()").unwrap_or_else(|| panic!("{first}"));
+    let b = first.find("Comment on wc.py:4-5: keep the signature").unwrap_or_else(|| panic!("{first}"));
+    assert!(a < b, "in the order given");
+    assert!(first[a..b].contains("def count(s):\n    return 0"), "{first}");
+    assert!(!first.contains("Edit only"), "{first}");
+}
+
+#[tokio::test]
+async fn test_r257_an_edit_comment_names_its_scope() {
+    let opts = Opts {
+        files: vec![("wc.py", WC6.into())],
+        comments: vec![comment("wc.py", 1, 2, "use split()", CommentAction::Edit)],
+        ..Opts::default()
+    };
+    let r = rig(happy_script(), vec![fail1(), pass1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    let first = first_message(&r);
+    assert!(first.contains("Comment on wc.py:1-2: use split()") && first.contains("Edit only wc.py lines 1-2."), "{first}");
+}
+
+/// A tool that deletes a file.
+struct DeleteFile;
+
+#[async_trait]
+impl Tool for DeleteFile {
+    fn spec(&self) -> ToolSpec {
+        ToolSpec {
+            name: "delete_file".into(),
+            description: "Delete a file".into(),
+            input_schema: json!({"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}),
+        }
+    }
+    fn effect(&self) -> Effect {
+        Effect::Write
+    }
+    fn actions(&self, args: &serde_json::Value) -> Result<Vec<Action>, ToolError> {
+        Ok(vec![Action::Delete { path: PathBuf::from(args["path"].as_str().unwrap_or_default()) }])
+    }
+    async fn call(&self, args: serde_json::Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
+        let path = args["path"].as_str().unwrap_or_default().to_owned();
+        std::fs::remove_file(ctx.root.join(&path)).map_err(|e| ToolError::Failed(e.to_string()))?;
+        Ok(ToolOutput { text: format!("deleted {path}"), files_touched: vec![PathBuf::from(path)], data: None })
+    }
+}
+
+#[tokio::test]
+async fn test_r258_an_edit_comment_limits_writes_to_its_lines() {
+    let inside = "def count(s):\n    words = s.split()\n    return len(words)\n\n\ndef keep():\n    return 1\n";
+    let line5 = "def count(s):\n    return 0\n\n\ndef kept():\n    return 1\n";
+    let script = vec![
+        call("c1", "run_tests", json!({})),
+        call("c2", "write_file", json!({"path": "wc.py", "content": line5})),
+        call("c3", "write_file", json!({"path": "notes.md", "content": "notes\n"})),
+        call("c4", "delete_file", json!({"path": "wc.py"})),
+        call("c5", "write_file", json!({"path": "wc.py", "content": inside})),
+    ];
+    let opts = Opts {
+        files: vec![("wc.py", WC6.into())],
+        comments: vec![comment("wc.py", 1, 2, "use split()", CommentAction::Edit)],
+        extra_tools: vec![Arc::new(DeleteFile)],
+        max_failures: 10,
+        ..Opts::default()
+    };
+    let mut r = rig(script, vec![fail1(), fail1(), fail1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    let out_of_scope = Refusal::OutOfScope { path: PathBuf::from("wc.py"), lines: (1, 2) };
+    let events = r.drain();
+    for id in ["c2", "c3", "c4"] {
+        assert!(
+            events.contains(&RunEvent::GateRefused { call_id: Some(id.into()), refusal: out_of_scope.clone() }),
+            "{id} is out of scope: {events:?}"
+        );
+    }
+    assert!(!r.path("notes.md").exists());
+    assert_eq!(std::fs::read_to_string(r.path("wc.py")).unwrap(), inside, "the in-scope write is allowed");
+    let text = out_of_scope.to_string();
+    assert!(text.contains("wc.py") && text.contains("lines 1-2"), "{text}");
+}
+
+#[tokio::test]
+async fn test_r258_a_scoped_edit_still_needs_red() {
+    let inside = "def count(s):\n    return len(s.split())\n\n\ndef keep():\n    return 1\n";
+    let script = vec![call("c1", "write_file", json!({"path": "wc.py", "content": inside}))];
+    let opts = Opts {
+        files: vec![("wc.py", WC6.into())],
+        comments: vec![comment("wc.py", 1, 2, "use split()", CommentAction::Edit)],
+        ..Opts::default()
+    };
+    let mut r = rig(script, vec![fail1()], opts);
+    r.run("T-001", Mode::Code).await.unwrap();
+    assert!(r.drain().contains(&RunEvent::GateRefused { call_id: Some("c1".into()), refusal: Refusal::NoRedTest }));
+    assert_eq!(std::fs::read_to_string(r.path("wc.py")).unwrap(), WC6);
+}
diff --git a/crates/rizzd-core/tests/checkers.rs b/crates/rizzd-core/tests/checkers.rs
new file mode 100644
index 0000000..e112a11
--- /dev/null
+++ b/crates/rizzd-core/tests/checkers.rs
@@ -0,0 +1,132 @@
+//! The model-backed checkers r4 adds: R-220 (spec cross-checker), R-228 (prompt checker), R-232 (answer checker) and R-234 (change drafter).
+
+mod support;
+
+use rizzd_core::agent::{ModelSpecCrossChecker, SpecConflict, SpecCrossChecker};
+use rizzd_core::change::ChangeError;
+use rizzd_core::deviation::{ChangeDrafter, ModelChangeDrafter, ModelPromptChecker, PromptChecker};
+use rizzd_core::ids::ReqId;
+use rizzd_core::pending::{AnswerChecker, ModelAnswerChecker, QuestionKind, QuestionStore};
+use rizzd_core::questions::Question;
+use rizzd_core::spec::Requirement;
+use std::sync::Arc;
+use support::{FakeRouter, ScriptedProvider, say};
+
+const SPEC_TEXT: &str = "# Wordcount master spec\nRevision: 1\n\n## Goal\nCount words.\n";
+
+fn req(n: u32, text: &str) -> Requirement {
+    Requirement { id: ReqId::new(n), title: format!("Req {n}"), text: text.into(), done_when: Some("it works".into()) }
+}
+
+fn sent(provider: &ScriptedProvider, i: usize) -> String {
+    provider.requests.lock().unwrap()[i].messages.iter().map(|m| m.content.clone()).collect()
+}
+
+#[tokio::test]
+async fn test_r220_model_spec_cross_checker_reads_conflicts() {
+    let reply =
+        r#"{"conflicts": [{"requirement": "R-001", "with": "R-002", "reason": "R-002 counts lines as words", "contradiction": true}]}"#;
+    let provider = ScriptedProvider::new(vec![Ok(say(reply)), Ok(say(r#"{"flags": []}"#)), Ok(say("Looks fine!"))]);
+    let checker = ModelSpecCrossChecker { router: Arc::new(FakeRouter(provider.clone())) };
+    let task = vec![req(1, "the system shall count words")];
+    let others = vec![req(2, "the system shall count each line as a word")];
+
+    let conflicts = checker.check(&task, &others).await.unwrap();
+    assert_eq!(
+        conflicts,
+        vec![SpecConflict {
+            requirement: ReqId::new(1),
+            with: Some(ReqId::new(2)),
+            reason: "R-002 counts lines as words".into(),
+            contradiction: true
+        }]
+    );
+    let text = sent(&provider, 0);
+    assert!(text.contains("the system shall count words") && text.contains("the system shall count each line as a word"), "{text}");
+    assert!(provider.requests.lock().unwrap()[0].tools.is_empty(), "no tools offered");
+
+    assert!(checker.check(&task, &others).await.unwrap().is_empty(), "an object without conflicts means none");
+
+    let inconclusive = checker.check(&task, &others).await.unwrap();
+    assert_eq!(inconclusive.len(), 1);
+    assert!(!inconclusive[0].contradiction);
+    assert_eq!(inconclusive[0].with, None);
+    assert!(inconclusive[0].reason.contains("inconclusive"), "{:?}", inconclusive[0]);
+}
+
+#[tokio::test]
+async fn test_r228_model_prompt_checker_spots_deviations() {
+    let provider = ScriptedProvider::new(vec![
+        Ok(say(r#"{"in_spec": false, "summary": "adds a --json flag"}"#)),
+        Ok(say(r#"{"flags": []}"#)),
+        Ok(say(r#"{"in_spec": true, "open": ["Count blank lines as lines?"]}"#)),
+        Ok(say("Sure!")),
+    ]);
+    let checker = ModelPromptChecker { router: Arc::new(FakeRouter(provider.clone())) };
+
+    let v = checker.check(SPEC_TEXT, "add a --json flag").await;
+    assert!(!v.in_spec);
+    assert_eq!(v.summary, "adds a --json flag");
+    let text = sent(&provider, 0);
+    assert!(text.contains("add a --json flag") && text.contains("Wordcount master spec"), "{text}");
+    assert!(provider.requests.lock().unwrap()[0].tools.is_empty());
+
+    let v = checker.check(SPEC_TEXT, "keep going").await;
+    assert!(v.in_spec, "a missing in_spec means in spec");
+    assert!(v.open.is_empty(), "a missing open means nothing is open");
+
+    let v = checker.check(SPEC_TEXT, "count lines").await;
+    assert!(v.in_spec);
+    assert_eq!(v.open, vec!["Count blank lines as lines?".to_string()]);
+
+    let v = checker.check(SPEC_TEXT, "do a thing").await;
+    assert!(!v.in_spec, "an unreadable reply is treated as a deviation");
+    assert!(v.summary.contains("inconclusive"), "{}", v.summary);
+}
+
+#[tokio::test]
+async fn test_r234_model_change_drafter_reads_a_proposal() {
+    let mut store = QuestionStore::default();
+    let id = store.add(None, QuestionKind::Deviation, "How should the requirement read?".into(), Some("add a --json flag".into()));
+    let question = store.get(&id).unwrap().clone();
+
+    let good = r#"{"reason": "Print JSON on request", "spec_diff": "+### R-003 JSON output", "test_diff": "+def test_r003_json():"}"#;
+    let empty_tests = r#"{"reason": "Print JSON", "spec_diff": "+### R-003", "test_diff": " "}"#;
+    let provider = ScriptedProvider::new(vec![Ok(say(good)), Ok(say("I would add R-004")), Ok(say(empty_tests))]);
+    let drafter = ModelChangeDrafter { router: Arc::new(FakeRouter(provider.clone())) };
+
+    let p = drafter.draft(SPEC_TEXT, &question, "Print the counts as one JSON object").await.unwrap();
+    assert_eq!(p.reason, "Print JSON on request");
+    assert_eq!(p.spec_diff, "+### R-003 JSON output");
+    assert_eq!(p.test_diff, "+def test_r003_json():");
+    let text = sent(&provider, 0);
+    assert!(text.contains("Print the counts as one JSON object") && text.contains("add a --json flag"), "{text}");
+    assert!(provider.requests.lock().unwrap()[0].tools.is_empty());
+
+    assert!(drafter.draft(SPEC_TEXT, &question, "x").await.is_err());
+    assert_eq!(drafter.draft(SPEC_TEXT, &question, "x").await, Err(ChangeError::MissingTestDiff));
+}
+
+#[tokio::test]
+async fn test_r232_model_answer_checker_finds_open_points() {
+    let provider = ScriptedProvider::new(vec![
+        Ok(say(r#"{"open": ["Which version of Postgres?"]}"#)),
+        Ok(say(r#"{"flags": []}"#)),
+        Ok(say("Looks answered")),
+    ]);
+    let checker = ModelAnswerChecker { router: Arc::new(FakeRouter(provider.clone())) };
+    let q = Question {
+        id: String::new(),
+        text: "Which database, and which version?".into(),
+        context: None,
+        options: vec!["Postgres".into(), "SQLite".into()],
+    };
+
+    assert_eq!(checker.open_points(&q, "Postgres").await, vec!["Which version of Postgres?".to_owned()]);
+    let text = sent(&provider, 0);
+    assert!(text.contains("Which database, and which version?") && text.contains("Postgres"), "{text}");
+    assert!(provider.requests.lock().unwrap()[0].tools.is_empty());
+
+    assert!(checker.open_points(&q, "Postgres 17").await.is_empty(), "an object without open means nothing is open");
+    assert_eq!(checker.open_points(&q, "Postgres").await, vec![q.text.clone()], "an unreadable reply leaves the whole question open");
+}
diff --git a/crates/rizzd-core/tests/gates.rs b/crates/rizzd-core/tests/gates.rs
index f9ca002..4921176 100644
--- a/crates/rizzd-core/tests/gates.rs
+++ b/crates/rizzd-core/tests/gates.rs
@@ -188,6 +188,11 @@ fn test_r050_gate_stack_applies_mode_then_guard_then_red() {
     assert!(matches!(refused(code.check(&w("rizzcode/tests/test_wc.py"), Some("x"))), Refusal::TestProtected { .. }));
     assert_eq!(refused(code.check(&w("wc.py"), Some("print(1)"))), Refusal::NoRedTest);
     assert_eq!(code.check(&Action::Read { path: "wc.py".into() }, None), GateDecision::Allow);
+    assert_eq!(
+        refused(code.check(&w("rizzcode/tests/test_new.py"), Some("def test_r001_b(): pass"))),
+        Refusal::TestNotApproved { path: PathBuf::from("rizzcode/tests/test_new.py") }
+    );
+    code.guard.approve("rizzcode/tests/test_new.py");
     assert_eq!(code.check(&w("rizzcode/tests/test_new.py"), Some("def test_r001_b(): pass")), GateDecision::Allow);
 
     code.red.observe(&results(&[("test_r001_a", false)]));
diff --git a/crates/rizzd-core/tests/guard.rs b/crates/rizzd-core/tests/guard.rs
index b61c3e8..aa11d7e 100644
--- a/crates/rizzd-core/tests/guard.rs
+++ b/crates/rizzd-core/tests/guard.rs
@@ -1,4 +1,4 @@
-//! The test guard: R-051..R-056.
+//! The test guard: R-051..R-057.
 
 use rizzd_core::gates::{GateDecision, Refusal};
 use rizzd_core::guard::{EditKind, TestGuard, TestLock, skip_markers};
@@ -130,9 +130,38 @@ fn test_r055_new_test_file_with_a_skip_marker_is_refused() {
         g.check_edit(Path::new(p), EditKind::Create, Some("import pytest\n@pytest.mark.skip\ndef test_r009(): pass\n")),
         GateDecision::refuse(Refusal::SkipMarker { path: p.into(), marker: "@pytest.mark.skip".into() })
     );
+    let mut g = g;
+    g.approve(p);
+    assert_eq!(
+        g.check_edit(Path::new(p), EditKind::Create, Some("import pytest\n@pytest.mark.skip\ndef test_r009(): pass\n")),
+        GateDecision::refuse(Refusal::SkipMarker { path: p.into(), marker: "@pytest.mark.skip".into() }),
+        "approval never lets a skip marker in"
+    );
     assert_eq!(g.check_edit(Path::new(p), EditKind::Create, Some("def test_r009_new():\n    assert False\n")), GateDecision::Allow);
 }
 
+#[test]
+fn test_r057_new_test_files_need_approval() {
+    let mut g = guard();
+    let new_test = "rizzcode/tests/test_new.py";
+    let new_conf = "pkg/conftest.py";
+    for p in [new_test, new_conf] {
+        let refusal = Refusal::TestNotApproved { path: p.into() };
+        assert_eq!(
+            g.check_edit(Path::new(p), EditKind::Create, Some("def test_r009_new():\n    assert False\n")),
+            GateDecision::refuse(refusal.clone())
+        );
+        let text = refusal.to_string();
+        assert!(text.contains(p) && text.contains("approv"), "{text}");
+    }
+    g.approve(new_test);
+    assert_eq!(g.check_edit(Path::new(new_test), EditKind::Create, Some("def test_r009_new():\n    assert False\n")), GateDecision::Allow);
+    assert_eq!(
+        g.check_edit(Path::new(new_conf), EditKind::Create, Some("import sys\n")),
+        GateDecision::refuse(Refusal::TestNotApproved { path: new_conf.into() })
+    );
+}
+
 #[test]
 fn test_r056_guard_ignores_non_test_files() {
     let g = guard();
diff --git a/crates/rizzd-core/tests/locks.rs b/crates/rizzd-core/tests/locks.rs
index f76b86a..2392295 100644
--- a/crates/rizzd-core/tests/locks.rs
+++ b/crates/rizzd-core/tests/locks.rs
@@ -1,10 +1,11 @@
-//! Code locks: R-212..R-215 (lock file, locked blocks, lock guard, gate stack).
+//! Code locks: R-212..R-215 (lock file, locked blocks, lock guard, gate stack), and R-250, R-252, R-255
+//! (approved paths, reverting only the locked parts, unclosed markers).
 //! Marker lines are built from strings so that this file holds no marker line.
 
 use rizzd_core::gates::{GateDecision, GateStack, RedGate, Refusal};
 use rizzd_core::guard::{EditKind, TestGuard, TestLock};
 use rizzd_core::ids::TestName;
-use rizzd_core::locks::{CodeLocks, LockGuard, LocksError, locked_blocks};
+use rizzd_core::locks::{ApprovedPaths, CodeLocks, LockGuard, LocksError, locked_blocks, revert_locked, unclosed_locks};
 use rizzd_core::mode::{Action, Mode, ModePolicy};
 use rizzd_core::paths::PathPolicy;
 use rizzd_core::results::{TestOutcome, TestResults};
@@ -115,17 +116,25 @@ fn test_r214_locked_blocks_must_survive_unchanged() {
     let modify = |new: &str| guard.check_edit(Path::new("app.py"), EditKind::Modify, Some(&old), Some(new));
     let block = locked("app.py", Some((3, 5)));
 
-    // Allowed: outside the block, moved down, a second block, line endings.
+    // Allowed: outside the block, moved down, line endings.
     let mut outside = app();
     outside[7] = "    return 2".into();
     assert_eq!(modify(&text(&outside)), GateDecision::Allow);
     let mut moved = vec!["# header".to_owned(), "".to_owned()];
     moved.extend(app());
     assert_eq!(modify(&text(&moved)), GateDecision::Allow);
+    assert_eq!(modify(&(app().join("\r\n") + "\r\n")), GateDecision::Allow);
+
+    // Only the user adds locks: a second block, or a marker in a file that had none.
     let mut second = app();
     second.extend([format!("# {LOCK}"), "PI = 3".into(), format!("# {UNLOCK}")]);
-    assert_eq!(modify(&text(&second)), GateDecision::Allow);
-    assert_eq!(modify(&(app().join("\r\n") + "\r\n")), GateDecision::Allow);
+    assert_eq!(refused(modify(&text(&second))), locked("app.py", Some((9, 9))));
+    let free_new = format!("# {LOCK}\nx = 1\n");
+    assert_eq!(
+        refused(guard.check_edit(Path::new("free.py"), EditKind::Modify, Some("x = 1\n"), Some(&free_new))),
+        locked("free.py", Some((1, 1)))
+    );
+    assert_eq!(guard.check_edit(Path::new("free.py"), EditKind::Modify, Some("x = 1\n"), Some("x = 2\n")), GateDecision::Allow);
 
     // Refused: inside the block, the unlock marker removed, the file deleted.
     let mut inside = app();
@@ -183,3 +192,68 @@ fn test_r215_gate_stack_applies_the_lock_guard_after_the_mode_policy() {
     outside[7] = "    return 2".into();
     assert_eq!(code.check(&w("app.py"), Some(&text(&outside))), GateDecision::Allow);
 }
+
+fn stack_at(dir: &Path, lock_file: &str, revision: u32) -> GateStack {
+    let mut g = stack(dir, Mode::Code, lock_file);
+    let approved = ApprovedPaths::load(dir).expect("valid approvals").expect("an approvals file");
+    g.apply_approvals(&approved, revision);
+    g
+}
+
+#[test]
+fn test_r250_approved_paths_lift_locks_for_their_revision_only() {
+    let dir = tempfile::tempdir().unwrap();
+    std::fs::write(dir.path().join("app.py"), text(&app())).unwrap();
+    std::fs::create_dir_all(dir.path().join(".rizzcode")).unwrap();
+    std::fs::write(dir.path().join(".rizzcode/approved.json"), r#"{"specRevision": 4, "paths": ["app.py", "rizzcode/tests/test_wc.py"]}"#)
+        .unwrap();
+    let w = |p: &str| Action::Write { path: PathBuf::from(p) };
+    let mut inside = app();
+    inside[3] = "TAX = 0.25".into();
+
+    let mut at4 = stack_at(dir.path(), "{\"paths\": []}", 4);
+    at4.red.observe(&results(&["test_r001_a"]));
+    assert_eq!(at4.check(&w("app.py"), Some(&text(&inside))), GateDecision::Allow);
+    assert_eq!(at4.lifted_lock(&w("app.py"), Some(&text(&inside))), Some(locked("app.py", Some((3, 5)))));
+    assert_eq!(at4.check(&w("rizzcode/tests/test_wc.py"), Some("def test_r001_a(): pass\n")), GateDecision::Allow);
+
+    let mut at5 = stack_at(dir.path(), "{\"paths\": []}", 5);
+    at5.red.observe(&results(&["test_r001_a"]));
+    assert_eq!(refused(at5.check(&w("app.py"), Some(&text(&inside)))), locked("app.py", Some((3, 5))));
+    assert!(matches!(refused(at5.check(&w("rizzcode/tests/test_wc.py"), Some("x"))), Refusal::TestProtected { .. }));
+
+    for p in [".rizzcode/approved.json", "rizzcode/questions.json", ".rizzcode/locks.json"] {
+        assert!(CodeLocks::default().is_locked(Path::new(p)), "{p} is always locked");
+        assert_eq!(refused(at4.check(&w(p), Some("{}"))), locked(p, None));
+    }
+}
+
+#[test]
+fn test_r252_reverts_only_the_locked_parts() {
+    let old = text(&app());
+    let mut edited = app();
+    edited[0] = "import cmath".into();
+    edited[3] = "TAX = 0.0".into();
+    let r = revert_locked(&old, &text(&edited));
+    let mut expected = app();
+    expected[0] = "import cmath".into();
+    assert_eq!(r.text, text(&expected), "the block is back, the edit outside it stays");
+    assert!(!r.whole_file);
+
+    let mut unmarked = app();
+    unmarked.remove(4);
+    unmarked[3] = "TAX = 0.0".into();
+    let r = revert_locked(&old, &text(&unmarked));
+    assert_eq!(r.text, old, "without the same markers, the whole old text comes back");
+    assert!(r.whole_file);
+}
+
+#[test]
+fn test_r255_finds_lock_markers_with_no_unlock() {
+    let t =
+        [format!("# {LOCK}"), "A = 1".to_owned(), format!("# {UNLOCK}"), "".to_owned(), format!("# {LOCK} the rest"), "B = 2".to_owned()]
+            .join("\n")
+            + "\n";
+    assert_eq!(unclosed_locks(&t), vec![5]);
+    assert!(unclosed_locks(&text(&app())).is_empty());
+}
diff --git a/crates/rizzd-core/tests/permissions.rs b/crates/rizzd-core/tests/permissions.rs
new file mode 100644
index 0000000..85f1e7c
--- /dev/null
+++ b/crates/rizzd-core/tests/permissions.rs
@@ -0,0 +1,97 @@
+//! Permission modes and outside tools in Plan and Review: R-241 (the permission policy) and R-244 (the tool allowlist).
+
+use rizzd_core::gates::{GateDecision, GateStack, RedGate, Refusal};
+use rizzd_core::guard::{TestGuard, TestLock};
+use rizzd_core::ids::TestName;
+use rizzd_core::locks::{CodeLocks, LockGuard};
+use rizzd_core::mode::{Action, Mode, ModePolicy, ToolAllowlist};
+use rizzd_core::paths::PathPolicy;
+use rizzd_core::permissions::{Permission, PermissionMode, PermissionPolicy, permit};
+use std::collections::BTreeMap;
+use std::path::{Path, PathBuf};
+
+fn actions() -> Vec<(&'static str, Action)> {
+    vec![
+        ("read", Action::Read { path: "wc.py".into() }),
+        ("write", Action::Write { path: "wc.py".into() }),
+        ("delete", Action::Delete { path: "old.py".into() }),
+        ("exec", Action::Exec { command: "pytest".into() }),
+        ("tool", Action::CallTool { tool: "docs__lookup".into() }),
+        ("tests", Action::RunTests),
+        ("ask", Action::Ask),
+    ]
+}
+
+#[test]
+fn test_r241_the_policy_table() {
+    use Permission::*;
+    let table: [(PermissionMode, [Permission; 7]); 4] = [
+        (PermissionMode::Manual, [Ask, Ask, Ask, Ask, Ask, AllowOnce, AllowOnce]),
+        (PermissionMode::Auto, [AllowAlways, AllowOnce, AllowOnce, Ask, Ask, AllowOnce, AllowOnce]),
+        (PermissionMode::FullAccess, [AllowAlways, AllowOnce, AllowOnce, AllowOnce, AllowOnce, AllowOnce, AllowOnce]),
+        (PermissionMode::DangerouslyBypass, [AllowAlways; 7]),
+    ];
+    for (mode, expected) in table {
+        for ((name, action), want) in actions().into_iter().zip(expected) {
+            assert_eq!(PermissionPolicy::decide(mode, &action), want, "{mode:?} {name}");
+        }
+    }
+}
+
+fn stack(root: &Path, mode: Mode) -> GateStack {
+    let mut files = BTreeMap::new();
+    files.insert("rizzcode/tests/test_wc.py".to_owned(), "0".repeat(64));
+    GateStack {
+        root: root.to_path_buf(),
+        mode,
+        mode_policy: ModePolicy::default(),
+        locks: LockGuard::new(CodeLocks::from_json(r#"{"paths": ["vendor/"]}"#).unwrap()),
+        guard: TestGuard::new(TestLock { spec_revision: 1, files }, PathPolicy::default()),
+        red: RedGate::new(vec![TestName::new("test_r001_a")], PathPolicy::default()),
+    }
+}
+
+#[test]
+fn test_r241_no_mode_lets_a_refused_action_through() {
+    let dir = tempfile::tempdir().unwrap();
+    let code = stack(dir.path(), Mode::Code);
+    let plan = stack(dir.path(), Mode::Plan);
+    let w = |p: &str| Action::Write { path: PathBuf::from(p) };
+    for mode in [PermissionMode::Manual, PermissionMode::Auto, PermissionMode::FullAccess, PermissionMode::DangerouslyBypass] {
+        assert!(matches!(permit(&code, mode, &w("rizzcode/tests/test_wc.py"), Some("x")), Err(Refusal::TestProtected { .. })), "{mode:?}");
+        assert_eq!(permit(&code, mode, &w("wc.py"), Some("x")), Err(Refusal::NoRedTest), "{mode:?}");
+        assert!(matches!(permit(&code, mode, &w("vendor/a.py"), Some("x")), Err(Refusal::Locked { .. })), "{mode:?}");
+        assert!(
+            matches!(
+                permit(&plan, mode, &Action::Exec { command: "make".into() }, None),
+                Err(Refusal::ModeForbids { mode: Mode::Plan, .. })
+            ),
+            "{mode:?}"
+        );
+    }
+    assert_eq!(permit(&code, PermissionMode::DangerouslyBypass, &Action::Read { path: "wc.py".into() }, None), Ok(Permission::AllowAlways));
+    assert_eq!(permit(&code, PermissionMode::Auto, &Action::Exec { command: "make".into() }, None), Ok(Permission::Ask));
+}
+
+#[test]
+fn test_r244_outside_tools_in_plan_and_review_need_the_allowlist() {
+    let mut allow = ToolAllowlist::default();
+    allow.allow("docs", "lookup");
+    let policy = ModePolicy { tools: allow, ..ModePolicy::default() };
+    let call = |tool: &str| Action::CallTool { tool: tool.into() };
+    for mode in [Mode::Plan, Mode::Review, Mode::Code] {
+        assert_eq!(policy.check(mode, &call("docs__lookup")), GateDecision::Allow, "{mode:?}");
+    }
+    for mode in [Mode::Plan, Mode::Review] {
+        let refusal = Refusal::ToolNotAllowed { tool: "docs__mutate".into(), mode };
+        assert_eq!(policy.check(mode, &call("docs__mutate")), GateDecision::refuse(refusal.clone()));
+        let text = refusal.to_string();
+        assert!(text.contains("docs__mutate") && text.contains("allow"), "{text}");
+    }
+    assert_eq!(policy.check(Mode::Code, &call("docs__mutate")), GateDecision::Allow);
+
+    let mut all = ToolAllowlist::default();
+    all.allow("issues", "*");
+    assert!(all.allows("issues__create_issue"));
+    assert!(!all.allows("docs__lookup"));
+}
diff --git a/crates/rizzd-core/tests/progress.rs b/crates/rizzd-core/tests/progress.rs
index e8d5e18..e240feb 100644
--- a/crates/rizzd-core/tests/progress.rs
+++ b/crates/rizzd-core/tests/progress.rs
@@ -125,3 +125,20 @@ fn test_r210_names_the_next_ready_task() {
     let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Done));
     assert_eq!(report.next_task, None);
 }
+
+#[test]
+fn test_r210_a_done_task_whose_tests_fail_is_regressed() {
+    let run = results(&[
+        ("test_r001_a", TestOutcome::Passed),
+        ("test_r001_b", TestOutcome::Failed { message: None }),
+        ("test_r002_a", TestOutcome::Passed),
+    ]);
+    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Done));
+    assert_eq!(report.regressed, vec![TaskId::new("T-001")]);
+    assert_eq!(report.next_task.map(|t| t.id), Some(TaskId::new("T-001")), "a regressed task no longer counts as done");
+
+    let run = results(&[("test_r001_a", TestOutcome::Passed), ("test_r001_b", TestOutcome::Passed), ("test_r002_a", TestOutcome::Passed)]);
+    let report = progress_report(&spec(), &map(), &run, &tasks(TaskStatus::Done, TaskStatus::Done));
+    assert!(report.regressed.is_empty());
+    assert_eq!(report.next_task, None);
+}
diff --git a/crates/rizzd-core/tests/project.rs b/crates/rizzd-core/tests/project.rs
index a6211e1..56e782d 100644
--- a/crates/rizzd-core/tests/project.rs
+++ b/crates/rizzd-core/tests/project.rs
@@ -1,6 +1,7 @@
-//! Test runner and project files: R-110..R-114.
+//! Test runner and project files: R-110..R-114, and R-079, R-240 (run limits and the permission mode in project.json).
 
 use rizzd_core::ids::{ReqId, TaskId, TestName};
+use rizzd_core::permissions::PermissionMode;
 use rizzd_core::project::{Project, ProjectConfig, ProjectError, TaskList, TaskStatus};
 use rizzd_core::results::TestOutcome;
 use rizzd_core::testrun::{CommandTestRunner, TestRunError, TestRunner};
@@ -145,3 +146,35 @@ fn test_r114_next_ready_respects_dependencies_and_order() {
     list.set_status(&TaskId::new("T-002"), TaskStatus::Done).unwrap();
     assert_eq!(list.next_ready(), None);
 }
+
+#[test]
+fn test_r079_run_limits_default_to_40_steps_and_3_failures() {
+    let dir = project_dir();
+    let p = Project::load(dir.path()).unwrap();
+    assert_eq!((p.config.max_steps, p.config.max_consecutive_failures), (40, 3));
+    write(dir.path(), ".rizzcode/project.json", r#"{"max_steps": 2}"#);
+    assert_eq!(Project::load(dir.path()).unwrap().config.max_steps, 2);
+}
+
+#[test]
+fn test_r240_permission_modes_parse_and_load() {
+    for (id, mode) in [
+        ("manual", PermissionMode::Manual),
+        ("auto", PermissionMode::Auto),
+        ("full_access", PermissionMode::FullAccess),
+        ("dangerously_bypass", PermissionMode::DangerouslyBypass),
+    ] {
+        assert_eq!(id.parse::<PermissionMode>().unwrap(), mode);
+        assert_eq!(mode.id(), id);
+        assert_eq!(mode.to_string(), id);
+    }
+    assert!("yolo".parse::<PermissionMode>().is_err());
+
+    let dir = project_dir();
+    assert_eq!(Project::load(dir.path()).unwrap().config.permission_mode, PermissionMode::Auto);
+    assert_eq!(ProjectConfig::default().permission_mode, PermissionMode::Auto);
+    write(dir.path(), ".rizzcode/project.json", r#"{"permission_mode": "full_access"}"#);
+    assert_eq!(Project::load(dir.path()).unwrap().config.permission_mode, PermissionMode::FullAccess);
+    write(dir.path(), ".rizzcode/project.json", r#"{"permission_mode": "yolo"}"#);
+    assert!(matches!(Project::load(dir.path()), Err(ProjectError::Invalid { .. })));
+}
diff --git a/crates/rizzd-core/tests/question_store.rs b/crates/rizzd-core/tests/question_store.rs
new file mode 100644
index 0000000..32117b0
--- /dev/null
+++ b/crates/rizzd-core/tests/question_store.rs
@@ -0,0 +1,109 @@
+//! Questions that block one task: R-222 (the question store) and R-225 (what an answer does).
+
+use rizzd_core::ids::TaskId;
+use rizzd_core::pending::{AnswerEffect, QUESTIONS_PATH, QuestionAnswer, QuestionKind, QuestionStore, QuestionStoreError};
+use rizzd_core::project::Project;
+use std::path::Path;
+
+fn write(root: &Path, rel: &str, text: &str) {
+    let p = root.join(rel);
+    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
+    std::fs::write(p, text).unwrap();
+}
+
+#[test]
+fn test_r222_adds_lists_and_answers_questions() {
+    let mut store = QuestionStore::default();
+    let q1 = store.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "T-001 used its 40 steps.".into(), None);
+    let q2 = store.add(None, QuestionKind::Deviation, "How should the requirement read?".into(), Some("add a --json flag".into()));
+    assert_eq!((q1.as_str(), q2.as_str()), ("Q-1", "Q-2"));
+    assert_eq!(store.pending().iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), vec!["Q-1", "Q-2"]);
+    assert_eq!(store.get("Q-1").unwrap().options, QuestionKind::StepLimit.options());
+
+    let answered = store.answer("Q-1", QuestionAnswer::Text("yes".into())).unwrap();
+    assert_eq!(answered.answer.as_deref(), Some("yes"));
+    assert_eq!(store.pending().iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), vec!["Q-2"]);
+
+    assert_eq!(store.answer("Q-9", QuestionAnswer::Text("x".into())).unwrap_err(), QuestionStoreError::Unknown("Q-9".into()));
+    assert_eq!(store.answer("Q-1", QuestionAnswer::Text("x".into())).unwrap_err(), QuestionStoreError::AlreadyAnswered("Q-1".into()));
+
+    // A pick records the option's text; a pick out of range records nothing.
+    assert_eq!(store.answer("Q-2", QuestionAnswer::Pick(0)).unwrap_err(), QuestionStoreError::BadPick { index: 0, len: 0 });
+    let q3 = store.add(Some(TaskId::new("T-002")), QuestionKind::TestsPassedBeforeCode, "These tests passed.".into(), None);
+    assert_eq!(q3, "Q-3", "one more than the highest number");
+    let answered = store.answer("Q-3", QuestionAnswer::Pick(1)).unwrap();
+    assert_eq!(answered.answer.as_deref(), Some("Strengthen the tests through the change flow"));
+}
+
+#[test]
+fn test_r222_the_store_lives_in_rizzcode_questions_json() {
+    let dir = tempfile::tempdir().unwrap();
+    let root = dir.path();
+    let empty = QuestionStore::load(root).expect("a missing file is no questions");
+    assert!(empty.questions.is_empty());
+
+    let mut store = QuestionStore::default();
+    store.add(Some(TaskId::new("T-001")), QuestionKind::Drift, "The code does more.".into(), Some("wc.py: prints debug output".into()));
+    store.add(None, QuestionKind::Deviation, "How should it read?".into(), None);
+    store.answer("Q-2", QuestionAnswer::Text("as JSON".into())).unwrap();
+    store.save(root).unwrap();
+    assert!(root.join(QUESTIONS_PATH).exists());
+    assert_eq!(QuestionStore::load(root).unwrap(), store);
+
+    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join(QUESTIONS_PATH)).unwrap()).unwrap();
+    let first = &json["questions"][0];
+    assert_eq!(first["id"], "Q-1");
+    assert_eq!(first["task"], "T-001");
+    assert_eq!(first["kind"], "drift");
+    assert_eq!(first["context"], "wc.py: prints debug output");
+    assert_eq!(first["answer"], serde_json::Value::Null);
+    assert_eq!(json["questions"][1]["task"], serde_json::Value::Null);
+
+    write(root, QUESTIONS_PATH, "{bad");
+    assert!(matches!(QuestionStore::load(root), Err(QuestionStoreError::Invalid(_))));
+}
+
+#[test]
+fn test_r222_the_project_loads_its_questions() {
+    let dir = tempfile::tempdir().unwrap();
+    let root = dir.path();
+    write(root, "rizzcode/spec/master-spec.md", "# Toy\nRevision: 1\n\n## Goal\nA toy.\n\n## Constraints\n- none\n\n## Requirements\n");
+    write(root, "rizzcode/tests.map.json", r#"{"specRevision": 1, "requirements": {}}"#);
+    write(root, "rizzcode/tasks.json", r#"{"tasks": []}"#);
+    assert!(Project::load(root).unwrap().questions.questions.is_empty());
+    let mut store = QuestionStore::default();
+    store.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "Extend?".into(), None);
+    store.save(root).unwrap();
+    assert_eq!(Project::load(root).unwrap().questions, store);
+}
+
+#[test]
+fn test_r225_each_kind_and_answer_has_an_effect() {
+    use AnswerEffect::*;
+    use QuestionKind::*;
+    let option = |kind: QuestionKind, i: usize| kind.options()[i].clone();
+    let cases = [
+        (TestsPassedBeforeCode, option(TestsPassedBeforeCode, 0), MarkDone),
+        (TestsPassedBeforeCode, option(TestsPassedBeforeCode, 1), StayBlocked),
+        (StepLimit, option(StepLimit, 0), Unblock),
+        (StepLimit, option(StepLimit, 1), StayBlocked),
+        (Drift, option(Drift, 0), Unblock),
+        (Drift, option(Drift, 1), DraftChange),
+        (SpecConflict, option(SpecConflict, 0), Unblock),
+        (SpecConflict, option(SpecConflict, 1), DraftChange),
+        (Deviation, "Print the counts as one JSON object".to_owned(), DraftChange),
+        (StepLimit, "keep going, but skip the docs".to_owned(), Unblock),
+        (Clarification, "Postgres 17".to_owned(), Unblock),
+    ];
+    for (kind, answer, effect) in cases {
+        assert_eq!(kind.effect(&answer), effect, "{kind:?} answered {answer:?}");
+    }
+    assert_eq!(
+        TestsPassedBeforeCode.options(),
+        vec!["The feature already exists: mark the task done".to_owned(), "Strengthen the tests through the change flow".to_owned()]
+    );
+    assert_eq!(StepLimit.options(), vec!["Extend: run the task again".to_owned(), "Stop the task".to_owned()]);
+    assert_eq!(Drift.options(), vec!["Remove what the spec does not ask for".to_owned(), "Change the spec to include it".to_owned()]);
+    assert_eq!(SpecConflict.options(), vec!["Keep the spec as it is and build the task".to_owned(), "Change the spec first".to_owned()]);
+    assert!(Deviation.options().is_empty());
+}
diff --git a/crates/rizzd-core/tests/questions.rs b/crates/rizzd-core/tests/questions.rs
index b5d1d0f..9701722 100644
--- a/crates/rizzd-core/tests/questions.rs
+++ b/crates/rizzd-core/tests/questions.rs
@@ -1,4 +1,4 @@
-//! Question cards: R-120..R-129.
+//! Question cards: R-120..R-129, R-229 and R-230.
 
 mod support;
 
@@ -85,9 +85,15 @@ async fn test_r121_picking_an_option_answers_with_its_text() {
     let (b, _rx) = broker(user, three());
     assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });
 
-    let user = ScriptedUser::new(vec![UserResponse::Pick { index: 5 }]);
-    let (b, _rx) = broker(user, three());
-    assert_eq!(b.ask(question()).await, Err(QuestionError::BadPick { index: 5, len: 2 }));
+    let user = ScriptedUser::new(vec![UserResponse::Pick { index: 5 }, UserResponse::Pick { index: 1 }]);
+    let (b, _rx) = broker(user.clone(), three());
+    assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });
+    let cards = user.cards();
+    assert_eq!(cards.len(), 2);
+    assert_eq!(cards[0].notice, None);
+    assert_eq!(cards[1].kind, CardKind::Original, "the same card again");
+    let notice = cards[1].notice.clone().expect("a notice says why the card is back");
+    assert!(notice.contains('5') && notice.contains('2'), "{notice}");
 }
 
 #[tokio::test]
@@ -169,10 +175,42 @@ async fn test_r127_logs_the_question_and_the_final_answer() {
 }
 
 #[tokio::test]
-async fn test_r128_confirm_or_reject_without_an_ai_pick_is_an_error() {
-    let user = ScriptedUser::new(vec![UserResponse::Confirm]);
+async fn test_r128_confirm_or_reject_without_an_ai_pick_shows_the_card_again() {
+    for response in [UserResponse::Confirm, UserResponse::Reject] {
+        let user = ScriptedUser::new(vec![response.clone(), UserResponse::Answer { text: "Postgres".into() }]);
+        let (b, _rx) = broker(user.clone(), three());
+        assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });
+        let cards = user.cards();
+        assert_eq!(cards.len(), 2, "{response:?}");
+        assert_eq!(cards[1].kind, CardKind::Original);
+        let notice = cards[1].notice.clone().expect("a notice says why the card is back");
+        assert!(notice.contains("no AI pick"), "{notice}");
+    }
+}
+
+#[tokio::test]
+async fn test_r229_three_invalid_answers_in_a_row_fail() {
+    let picks = |i: &[usize]| i.iter().map(|&index| UserResponse::Pick { index }).collect::<Vec<_>>();
+    let user = ScriptedUser::new(picks(&[5, 6, 7]));
+    let (b, _rx) = broker(user.clone(), three());
+    assert_eq!(b.ask(question()).await, Err(QuestionError::BadPick { index: 7, len: 2 }));
+    assert_eq!(user.cards().len(), 3);
+
+    let user = ScriptedUser::new(vec![UserResponse::Confirm, UserResponse::Confirm, UserResponse::Reject]);
     let (b, _rx) = broker(user, three());
     assert!(matches!(b.ask(question()).await, Err(QuestionError::UnexpectedResponse(_))));
+
+    // A valid response resets the count.
+    let user = ScriptedUser::new(vec![
+        UserResponse::Pick { index: 5 },
+        UserResponse::Rephrase,
+        UserResponse::Pick { index: 5 },
+        UserResponse::Pick { index: 5 },
+        UserResponse::Pick { index: 0 },
+    ]);
+    let (b, _rx) = broker(user.clone(), three());
+    assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "SQLite".into() });
+    assert_eq!(user.cards().len(), 5);
 }
 
 #[tokio::test]
@@ -198,3 +236,22 @@ async fn test_r129_model_clarifier_reads_json_replies() {
     assert!(sent.contains("Which database?"));
     let _ = RouteKind::Plan;
 }
+
+#[tokio::test]
+async fn test_r230_skipping_decides_nothing() {
+    let user = ScriptedUser::new(vec![UserResponse::Skip]);
+    let (b, mut rx) = broker(user.clone(), three());
+    assert_eq!(b.ask(question()).await.unwrap(), Answer::Skipped { question_id: "Q-1".into() });
+    assert_eq!(user.cards().len(), 1);
+    let mut events = vec![];
+    while let Ok(e) = rx.try_recv() {
+        events.push(e);
+    }
+    assert_eq!(
+        events,
+        vec![
+            RunEvent::Question { id: "Q-1".into(), text: "Which database?".into() },
+            RunEvent::Answered { id: "Q-1".into(), answer: "(skipped)".into() },
+        ]
+    );
+}
diff --git a/crates/rizzd-core/tests/run_machine.rs b/crates/rizzd-core/tests/run_machine.rs
index 4e65f47..4bfe969 100644
--- a/crates/rizzd-core/tests/run_machine.rs
+++ b/crates/rizzd-core/tests/run_machine.rs
@@ -71,10 +71,10 @@ fn test_r072_red_moves_to_green_when_a_task_test_fails() {
 }
 
 #[test]
-fn test_r072_red_with_everything_passing_goes_to_checkpointing() {
+fn test_r072_red_with_everything_passing_stops_tests_passed_before_code() {
     let mut m = to_red();
     m.handle(tests_ran(&[("test_task", true), ("test_old", true)])).unwrap();
-    assert_eq!(m.state(), &RunState::Checkpointing);
+    assert_eq!(m.state(), &RunState::Stopped { reason: StopReason::TestsPassedBeforeCode { tests: vec![t("test_task")] } });
 }
 
 #[test]
diff --git a/crates/rizzd-core/tests/support/mod.rs b/crates/rizzd-core/tests/support/mod.rs
index d996934..ec61b82 100644
--- a/crates/rizzd-core/tests/support/mod.rs
+++ b/crates/rizzd-core/tests/support/mod.rs
@@ -178,3 +178,51 @@ impl DriftChecker for FakeDrift {
         Ok(self.report.lock().unwrap().clone())
     }
 }
+
+/// A spec cross-checker that returns set conflicts and records its calls
+/// (the task's requirement IDs and the other requirement IDs).
+#[derive(Default)]
+pub struct FakeCrossCheck {
+    pub conflicts: Mutex<Vec<rizzd_core::agent::SpecConflict>>,
+    pub calls: Mutex<Vec<(Vec<rizzd_core::ids::ReqId>, Vec<rizzd_core::ids::ReqId>)>>,
+}
+
+#[async_trait]
+impl rizzd_core::agent::SpecCrossChecker for FakeCrossCheck {
+    async fn check(
+        &self,
+        task: &[Requirement],
+        others: &[Requirement],
+    ) -> Result<Vec<rizzd_core::agent::SpecConflict>, rizzd_core::agent::CheckError> {
+        self.calls.lock().unwrap().push((task.iter().map(|r| r.id).collect(), others.iter().map(|r| r.id).collect()));
+        Ok(self.conflicts.lock().unwrap().clone())
+    }
+}
+
+/// A broker that answers from a script ("Allow once", "Always allow", ...)
+/// and records every question; with the script empty it fails with `NoUser`.
+#[derive(Default)]
+pub struct ScriptedBroker {
+    pub answers: Mutex<VecDeque<String>>,
+    pub asked: Mutex<Vec<Question>>,
+}
+
+impl ScriptedBroker {
+    pub fn new(answers: &[&str]) -> Arc<Self> {
+        Arc::new(Self { answers: Mutex::new(answers.iter().map(|a| a.to_string()).collect()), asked: Mutex::new(vec![]) })
+    }
+    pub fn asked(&self) -> Vec<Question> {
+        self.asked.lock().unwrap().clone()
+    }
+}
+
+#[async_trait]
+impl QuestionBroker for ScriptedBroker {
+    async fn ask(&self, q: Question) -> Result<Answer, QuestionError> {
+        self.asked.lock().unwrap().push(q.clone());
+        match self.answers.lock().unwrap().pop_front() {
+            Some(text) => Ok(Answer::Given { question_id: q.id, text }),
+            None => Err(QuestionError::NoUser),
+        }
+    }
+}
diff --git a/crates/rizzd-git/tests/checkpoints.rs b/crates/rizzd-git/tests/checkpoints.rs
index edb3524..29302a8 100644
--- a/crates/rizzd-git/tests/checkpoints.rs
+++ b/crates/rizzd-git/tests/checkpoints.rs
@@ -183,6 +183,7 @@ async fn test_r147_restore_last_stable_rolls_code_and_chat_back() {
     assert_eq!(fs::read_to_string(d.join("keep.txt")).unwrap(), "in the stable checkpoint\n");
     assert!(!d.join("new.txt").exists(), "files from later checkpoints are removed");
     assert!(d.join("mine.txt").exists(), "files no checkpoint knows about are kept");
+    assert_eq!(restored.kept, vec!["mine.txt".to_owned()]);
 }
 
 #[tokio::test]
diff --git a/crates/rizzd-mcp/tests/hub.rs b/crates/rizzd-mcp/tests/hub.rs
index dac81e4..54d7c69 100644
--- a/crates/rizzd-mcp/tests/hub.rs
+++ b/crates/rizzd-mcp/tests/hub.rs
@@ -1,4 +1,4 @@
-//! mcp.json and the MCP hub: R-190..R-195.
+//! mcp.json, its tool allowlist and the MCP hub: R-190..R-195.
 
 use rizzd_core::mode::{Action, Mode};
 use rizzd_core::tool::{Effect, ToolContext, ToolError};
@@ -21,8 +21,8 @@ fn echo_server() -> ServerEntry {
 fn test_r190_parses_stdio_and_http_servers() {
     let cfg = McpConfig::from_json(
         r#"{"mcpServers": {
-            "docs": {"command": "docs-mcp", "args": ["--stdio"], "env": {"LEVEL": "info"}},
-            "issues": {"url": "http://localhost:9000/mcp"},
+            "docs": {"command": "docs-mcp", "args": ["--stdio"], "env": {"LEVEL": "info"}, "allow": ["lookup"]},
+            "issues": {"url": "http://localhost:9000/mcp", "allow": ["*"]},
             "bare": {"command": "bare-mcp"}
         }}"#,
     )
@@ -37,6 +37,14 @@ fn test_r190_parses_stdio_and_http_servers() {
     );
     assert_eq!(cfg.servers["issues"], ServerEntry::Http { url: "http://localhost:9000/mcp".into() });
     assert_eq!(cfg.servers["bare"], ServerEntry::Stdio { command: "bare-mcp".into(), args: vec![], env: BTreeMap::new() });
+    assert_eq!(cfg.allow["docs"], vec!["lookup".to_owned()]);
+    assert_eq!(cfg.allow["issues"], vec!["*".to_owned()]);
+    assert!(!cfg.allow.contains_key("bare"));
+    let allowlist = cfg.tool_allowlist();
+    assert!(allowlist.allows("docs__lookup"));
+    assert!(allowlist.allows("issues__create_issue"));
+    assert!(!allowlist.allows("docs__mutate"));
+    assert!(!allowlist.allows("bare__x"));
     assert_eq!(McpConfig::from_json("{}").unwrap(), McpConfig::default());
 }
 
@@ -75,8 +83,8 @@ fn test_r193_tool_names_are_namespaced_by_server() {
 }
 
 #[test]
-fn test_r194_only_read_only_tools_count_as_reads() {
-    assert_eq!(effect_from_annotations(Some(true)), Effect::Read);
+fn test_r194_every_outside_tool_is_command_execution() {
+    assert_eq!(effect_from_annotations(Some(true)), Effect::Exec, "readOnlyHint alone is not trusted");
     assert_eq!(effect_from_annotations(Some(false)), Effect::Exec);
     assert_eq!(effect_from_annotations(None), Effect::Exec);
 }
@@ -89,7 +97,7 @@ async fn test_r195_hub_loads_working_servers_and_isolates_broken_ones() {
         "broken".to_owned(),
         ServerEntry::Stdio { command: "rizzd-test-no-such-mcp-server".into(), args: vec![], env: BTreeMap::new() },
     );
-    let hub = McpHub::start(&McpConfig { servers }).await;
+    let hub = McpHub::start(&McpConfig { servers, ..Default::default() }).await;
 
     assert_eq!(hub.status("docs"), Some(ServerStatus::Ready { tools: 2 }));
     assert!(matches!(hub.status("broken"), Some(ServerStatus::Failed { .. })));
@@ -102,11 +110,11 @@ async fn test_r195_hub_loads_working_servers_and_isolates_broken_ones() {
 
     let lookup = tools.iter().find(|t| t.spec().name == "docs__lookup").unwrap();
     let mutate = tools.iter().find(|t| t.spec().name == "docs__mutate").unwrap();
-    assert_eq!(lookup.effect(), Effect::Read);
+    assert_eq!(lookup.effect(), Effect::Exec);
     assert_eq!(mutate.effect(), Effect::Exec);
     assert_eq!(lookup.spec().input_schema["required"], json!(["q"]));
-    assert_eq!(lookup.actions(&json!({"q": "x"})).unwrap(), vec![]);
-    assert_eq!(mutate.actions(&json!({})).unwrap(), vec![Action::Exec { command: "docs__mutate".into() }]);
+    assert_eq!(lookup.actions(&json!({"q": "x"})).unwrap(), vec![Action::CallTool { tool: "docs__lookup".into() }]);
+    assert_eq!(mutate.actions(&json!({})).unwrap(), vec![Action::CallTool { tool: "docs__mutate".into() }]);
 
     let dir = tempfile::tempdir().unwrap();
     let ctx = ToolContext { root: dir.path().to_path_buf(), mode: Mode::Code };
diff --git a/crates/rizzd-mcp/tests/server.rs b/crates/rizzd-mcp/tests/server.rs
index 7cbfdec..1d8a95f 100644
--- a/crates/rizzd-mcp/tests/server.rs
+++ b/crates/rizzd-mcp/tests/server.rs
@@ -1,12 +1,13 @@
-//! rizzd's MCP server: R-180..R-189. Raw JSON-RPC over an in-memory pipe.
+//! rizzd's MCP server: R-180..R-189 and R-235. Raw JSON-RPC over an in-memory pipe.
 
 mod support;
 
 use async_trait::async_trait;
 use rizzd_core::change::{ChangeProposal, ChangeStatus};
 use rizzd_core::checkpoint::CheckpointInfo;
-use rizzd_core::host::{LogChange, ProjectServices, ProposalReceipt, ServiceError, SpecSnapshot, TestReport};
+use rizzd_core::host::{AskOutcome, LogChange, ProjectServices, ProposalReceipt, ServiceError, SpecSnapshot, TestReport};
 use rizzd_core::ids::{CheckpointId, ReqId, RunId, TaskId, TestName};
+use rizzd_core::pending::{QuestionAnswer, QuestionKind, QuestionStore, StoredQuestion};
 use rizzd_core::project::{Task, TaskStatus};
 use rizzd_core::questions::{Answer, Question};
 use rizzd_core::results::{TestOutcome, TestResults};
@@ -26,6 +27,9 @@ struct FakeServices {
     logged: Mutex<Vec<LogChange>>,
     fail_tests: Mutex<bool>,
     decide: Mutex<bool>,
+    answers: Mutex<Vec<(String, QuestionAnswer)>>,
+    /// Set: `ask_user` leaves these questions pending, with the answer or skipped.
+    pending: Mutex<Option<(Option<&'static str>, Vec<&'static str>)>>,
 }
 
 fn tasks() -> Vec<Task> {
@@ -85,7 +89,7 @@ impl ProjectServices for FakeServices {
     async fn ask_user(&self, question: Question) -> Result<Answer, ServiceError> {
         self.questions.lock().unwrap().push(question.clone());
         if *self.decide.lock().unwrap() {
-            Ok(Answer::Decided { question_id: question.id, pick: "SQLite".into(), reason: "one file".into() })
+            Ok(Answer::Decided { question_id: question.id, pick: "SQLite".into(), reason: "one file, no server".into() })
         } else {
             Ok(Answer::Given { question_id: question.id, text: "Postgres".into() })
         }
@@ -94,6 +98,34 @@ impl ProjectServices for FakeServices {
         self.logged.lock().unwrap().push(change);
         Ok(())
     }
+    async fn ask_user_tracked(&self, question: Question) -> Result<AskOutcome, ServiceError> {
+        let set = self.pending.lock().unwrap().clone();
+        let Some((answer, pending)) = set else {
+            return Ok(AskOutcome { answer: Some(self.ask_user(question).await?), pending: vec![] });
+        };
+        let answer = answer.map(|text| Answer::Given { question_id: question.id, text: text.into() });
+        Ok(AskOutcome { answer, pending: pending.into_iter().map(String::from).collect() })
+    }
+    async fn list_questions(&self) -> Result<Vec<StoredQuestion>, ServiceError> {
+        Ok(pending_store().pending().into_iter().cloned().collect())
+    }
+    async fn answer_question(&self, id: String, answer: QuestionAnswer) -> Result<StoredQuestion, ServiceError> {
+        self.answers.lock().unwrap().push((id.clone(), answer.clone()));
+        let mut store = pending_store();
+        store.answer(&id, answer).cloned().map_err(|e| ServiceError::Failed(e.to_string()))
+    }
+}
+
+/// One pending question, Q-1 about T-001.
+fn pending_store() -> QuestionStore {
+    let mut store = QuestionStore::default();
+    store.add(
+        Some(TaskId::new("T-001")),
+        QuestionKind::TestsPassedBeforeCode,
+        "These tests passed before any code was written.".into(),
+        None,
+    );
+    store
 }
 
 async fn start() -> (Peer, Arc<FakeServices>) {
@@ -163,7 +195,7 @@ async fn test_r180_handshake_names_rizzd_and_offers_tools() {
 }
 
 #[tokio::test]
-async fn test_r181_lists_exactly_the_seven_project_tools() {
+async fn test_r181_lists_exactly_the_nine_project_tools() {
     let (mut peer, _s) = initialized().await;
     let r = peer.request(1, "tools/list", json!({})).await;
     let tools = r["result"]["tools"].as_array().unwrap();
@@ -182,6 +214,9 @@ async fn test_r181_lists_exactly_the_seven_project_tools() {
     assert_eq!(required, vec!["reason", "spec_diff", "test_diff"]);
     let required: Vec<String> = serde_json::from_value(schema("ask_user")["required"].clone()).unwrap();
     assert_eq!(required, vec!["question"]);
+    let required: Vec<String> = serde_json::from_value(schema("answer_question")["required"].clone()).unwrap();
+    assert_eq!(required, vec!["id"]);
+    assert_eq!(TOOL_NAMES.len(), 9);
 }
 
 #[tokio::test]
@@ -234,7 +269,7 @@ async fn test_r186_checkpoint_and_log_change_reach_the_project() {
 }
 
 #[tokio::test]
-async fn test_r187_ask_user_returns_the_answer_text() {
+async fn test_r187_ask_user_returns_the_answer_and_the_reason() {
     let (mut peer, s) = initialized().await;
     let r = call(&mut peer, 1, "ask_user", json!({"question": "Which database?", "options": ["Postgres", "SQLite"]})).await;
     assert_eq!(structured(&r), json!({"answer": "Postgres"}));
@@ -244,7 +279,7 @@ async fn test_r187_ask_user_returns_the_answer_text() {
 
     *s.decide.lock().unwrap() = true;
     let r = call(&mut peer, 2, "ask_user", json!({"question": "Which database?"})).await;
-    assert_eq!(structured(&r), json!({"answer": "SQLite"}), "a decided answer is its pick");
+    assert_eq!(structured(&r), json!({"answer": "SQLite", "reason": "one file, no server"}), "a decided answer is its pick and reason");
     assert!(s.questions.lock().unwrap()[1].options.is_empty());
 }
 
@@ -272,3 +307,45 @@ async fn test_r189_bad_calls_are_errors_not_crashes() {
     let r = call(&mut peer, 3, "get_spec", json!({})).await;
     assert_eq!(structured(&r)["revision"], 3);
 }
+
+#[tokio::test]
+async fn test_r235_questions_over_mcp() {
+    let (mut peer, s) = initialized().await;
+    let r = call(&mut peer, 1, "list_questions", json!({})).await;
+    let listed = structured(&r);
+    let q = &listed["questions"][0];
+    assert_eq!(listed["questions"].as_array().unwrap().len(), 1, "{listed}");
+    assert_eq!(q["id"], "Q-1");
+    assert_eq!(q["task"], "T-001");
+    assert_eq!(q["kind"], "tests_passed_before_code");
+    assert_eq!(q["text"], "These tests passed before any code was written.");
+    assert_eq!(q["options"], json!(["The feature already exists: mark the task done", "Strengthen the tests through the change flow"]));
+
+    let r = call(&mut peer, 2, "answer_question", json!({"id": "Q-1", "pick": 0})).await;
+    assert_eq!(structured(&r), json!({"id": "Q-1", "answer": "The feature already exists: mark the task done"}));
+    assert_eq!(s.answers.lock().unwrap()[0], ("Q-1".to_owned(), QuestionAnswer::Pick(0)));
+
+    let is_error = |r: &Value| r.get("error").is_some() || r["result"]["isError"] == json!(true);
+    let r = peer.request(3, "tools/call", json!({"name": "answer_question", "arguments": {"id": "Q-1"}})).await;
+    assert!(is_error(&r), "no answer and no pick: {r}");
+    let r = peer.request(4, "tools/call", json!({"name": "answer_question", "arguments": {"id": "Q-9", "answer": "yes"}})).await;
+    assert!(is_error(&r), "unknown question: {r}");
+}
+
+#[tokio::test]
+async fn test_r231_ask_user_reports_what_is_still_pending() {
+    let (mut peer, s) = initialized().await;
+    *s.pending.lock().unwrap() = Some((None, vec!["Q-1"]));
+    let r = call(&mut peer, 1, "ask_user", json!({"question": "Which database?"})).await;
+    let out = structured(&r);
+    assert!(out.get("answer").is_none(), "{out}");
+    assert_eq!(out["pending"], json!(["Q-1"]));
+    let note = out["note"].as_str().unwrap_or_default().to_lowercase();
+    assert!(note.contains("not answered") && note.contains("do not decide"), "{note}");
+
+    *s.pending.lock().unwrap() = Some((Some("Postgres"), vec!["Q-2"]));
+    let r = call(&mut peer, 2, "ask_user", json!({"question": "Which database, and which version?"})).await;
+    let out = structured(&r);
+    assert_eq!(out["answer"], "Postgres");
+    assert_eq!(out["pending"], json!(["Q-2"]));
+}
diff --git a/crates/rizzd/tests/cli.rs b/crates/rizzd/tests/cli.rs
index 45f5b19..9e76abc 100644
--- a/crates/rizzd/tests/cli.rs
+++ b/crates/rizzd/tests/cli.rs
@@ -68,14 +68,15 @@ async fn test_r207_restore_returns_to_the_last_stable_checkpoint() {
     cp.checkpoint(&run, input(true)).await.unwrap();
     write(&root, "wc.py", "garbage\n");
     cp.checkpoint(&run, input(false)).await.unwrap();
+    write(&root, "notes.txt", "the user's notes\n");
 
     let root2 = root.clone();
-    tokio::task::spawn_blocking(move || {
-        rizzd(&root2).args(["restore", "--run", "run-7"]).assert().code(0);
-    })
-    .await
-    .unwrap();
+    let out = tokio::task::spawn_blocking(move || rizzd(&root2).args(["restore", "--run", "run-7"]).output().unwrap()).await.unwrap();
+    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
+    let stdout = String::from_utf8(out.stdout).unwrap();
+    assert!(stdout.lines().any(|l| l == "kept notes.txt"), "{stdout}");
     assert_eq!(read(&root, "wc.py"), WC_WORDS);
+    assert_eq!(read(&root, "notes.txt"), "the user's notes\n");
     assert_eq!(git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
 }
 
diff --git a/crates/rizzd/tests/comments.rs b/crates/rizzd/tests/comments.rs
new file mode 100644
index 0000000..81372b4
--- /dev/null
+++ b/crates/rizzd/tests/comments.rs
@@ -0,0 +1,31 @@
+//! Anchored comments through the daemon: R-259.
+
+mod support;
+
+use rizzd::{Daemon, DaemonOptions};
+use rizzd_core::comments::{AnchoredComment, CommentAction};
+use rizzd_core::events::EventSink;
+use rizzd_core::mode::Mode;
+use rizzd_core::model::Role;
+use std::path::PathBuf;
+use std::sync::Arc;
+use support::*;
+
+#[tokio::test]
+async fn test_r259_the_daemon_runs_a_prompt_with_its_comments() {
+    let project = wc_project(false);
+    let root = project.path();
+    let model = WcModel::new(honest_script()[..4].to_vec());
+    let options = DaemonOptions { provider: Some(model.clone()), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) };
+    let daemon = Daemon::open(root, options).await.unwrap();
+    let host = daemon.host();
+    let session = host.new_session(root.to_path_buf()).await.unwrap();
+    let comment =
+        AnchoredComment { path: PathBuf::from("wc.py"), first: 1, last: 2, text: "use split()".into(), action: CommentAction::Queue };
+    host.prompt_with_comments(&session, Mode::Code, "run T-001".into(), vec![comment], EventSink::discard()).await.unwrap();
+
+    let requests = model.requests.lock().unwrap();
+    let first: String =
+        requests[0].messages.iter().filter(|m| m.role != Role::System).map(|m| m.content.clone()).collect::<Vec<_>>().join("\n");
+    assert!(first.contains("Comment on wc.py:1-2: use split()"), "{first}");
+}
diff --git a/crates/rizzd/tests/daemon.rs b/crates/rizzd/tests/daemon.rs
index 8ff83f7..678171e 100644
--- a/crates/rizzd/tests/daemon.rs
+++ b/crates/rizzd/tests/daemon.rs
@@ -97,3 +97,31 @@ async fn test_r202_run_ready_works_in_dependency_order_and_stops_at_the_first_mi
         vec![("T-001".into(), TaskStatus::Done), ("T-002".into(), TaskStatus::Done), ("T-003".into(), TaskStatus::Todo)]
     );
 }
+
+#[tokio::test]
+async fn test_r202_a_blocked_task_does_not_stop_the_others() {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, "wc.py", WC_WORDS);
+    write(
+        root,
+        TASKS_PATH,
+        r#"{"tasks": [{"id": "T-001", "title": "Count words", "requirements": ["R-001"]}, {"id": "T-002", "title": "Count lines", "requirements": ["R-002"]}]}"#,
+    );
+    git(root, &["commit", "-q", "-am", "words already there, T-002 independent"]);
+    let script = vec![
+        // T-001: its tests already pass.
+        call("t1", "run_tests", serde_json::json!({})),
+        // T-002: red, then the lines code, then green.
+        call("t2", "run_tests", serde_json::json!({})),
+        call("w1", "write_file", serde_json::json!({"path": "wc.py", "content": WC_DONE})),
+        call("t3", "run_tests", serde_json::json!({})),
+    ];
+    let daemon = Daemon::open(root, options(WcModel::new(script))).await.unwrap();
+    let ran = daemon.run_ready().await.unwrap();
+    let ids: Vec<&str> = ran.iter().map(|(t, _)| t.as_str()).collect();
+    assert_eq!(ids, vec!["T-001", "T-002"]);
+    assert!(matches!(ran[0].1, RunOutcome::Blocked { .. }), "{:?}", ran[0].1);
+    assert!(matches!(ran[1].1, RunOutcome::TaskDone { .. }), "{:?}", ran[1].1);
+    assert_eq!(statuses(root), vec![("T-001".into(), TaskStatus::Blocked), ("T-002".into(), TaskStatus::Done)]);
+}
diff --git a/crates/rizzd/tests/locks.rs b/crates/rizzd/tests/locks.rs
index 9c1e0dd..5f9d1bf 100644
--- a/crates/rizzd/tests/locks.rs
+++ b/crates/rizzd/tests/locks.rs
@@ -1,4 +1,5 @@
-//! Code locks in a daemon run (R-215) and the lock commands (R-217).
+//! Code locks in a daemon run (R-215), the lock commands (R-217) at a terminal (R-253),
+//! unclosed markers (R-255) and locking a selected block (R-256).
 //! Marker lines are built from strings so that this file holds no marker line.
 
 mod support;
@@ -87,9 +88,11 @@ fn test_r217_lock_unlock_and_list() {
     let project = wc_project(false);
     let root = project.path();
 
-    rizzd(root).args(["lock", "vendor/", "src\\billing.rs"]).assert().code(0).stdout(predicate::str::contains("locked vendor/"));
+    let (code, shown) = at_terminal(root, &["lock", "vendor/", "src\\billing.rs"], "y");
+    assert_eq!(code, 0, "{shown}");
+    assert!(shown.contains("locked vendor/"), "{shown}");
     assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));
-    rizzd(root).args(["lock", "vendor/"]).assert().code(0);
+    assert_eq!(at_terminal(root, &["lock", "vendor/"], "y").0, 0);
     assert_eq!(patterns(root), json!(["src/billing.rs", "vendor/"]));
 
     write(root, "wc.py", &format!("# rizzcode:{}\nRATE = 3\n# rizzcode:{}\n", "lock", "unlock"));
@@ -98,10 +101,152 @@ fn test_r217_lock_unlock_and_list() {
     let stdout = String::from_utf8(out.stdout).unwrap();
     assert_eq!(stdout.lines().collect::<Vec<_>>(), vec!["path src/billing.rs", "path vendor/", "block wc.py:1-3"]);
 
-    rizzd(root).args(["unlock", "vendor/"]).assert().code(0).stdout(predicate::str::contains("unlocked vendor/"));
+    let (code, shown) = at_terminal(root, &["unlock", "vendor/"], "y");
+    assert_eq!(code, 0, "{shown}");
+    assert!(shown.contains("unlocked vendor/"), "{shown}");
     assert_eq!(patterns(root), json!(["src/billing.rs"]));
-    rizzd(root).args(["unlock", "nothing/"]).assert().code(1).stdout(predicate::str::contains("not locked: nothing/"));
+    let (code, shown) = at_terminal(root, &["unlock", "nothing/"], "y");
+    assert_eq!(code, 1, "{shown}");
+    assert!(shown.contains("not locked: nothing/"), "{shown}");
 
     write(root, LOCKS_PATH, "not json");
     rizzd(root).arg("locks").assert().code(2).stderr(predicate::str::is_empty().not());
 }
+
+#[test]
+fn test_r253_lock_commands_need_the_user_at_a_terminal() {
+    let project = wc_project(false);
+    let root = project.path();
+    let approved = root.join(".rizzcode/approved.json");
+
+    for args in [&["lock", "vendor/"][..], &["unlock", "vendor/"], &["approve", "app.py"]] {
+        rizzd(root).args(args).write_stdin("y\n").assert().code(2).stderr(predicate::str::contains("terminal"));
+        assert!(!root.join(LOCKS_PATH).exists(), "{args:?} wrote the lock file");
+        assert!(!approved.exists(), "{args:?} wrote approved.json");
+    }
+
+    let (code, shown) = at_terminal(root, &["lock", "vendor/"], "n");
+    assert_eq!(code, 1, "{shown}");
+    assert!(shown.contains("Lock vendor/?"), "{shown}");
+    assert!(!root.join(LOCKS_PATH).exists());
+
+    let (code, shown) = at_terminal(root, &["approve", "app.py"], "y");
+    assert_eq!(code, 0, "{shown}");
+    let written: serde_json::Value = serde_json::from_str(&read(root, ".rizzcode/approved.json")).unwrap();
+    assert_eq!(written, json!({"specRevision": 1, "paths": ["app.py"]}));
+    let (code, shown) = at_terminal(root, &["approve", "--clear"], "y");
+    assert_eq!(code, 0, "{shown}");
+    assert!(!approved.exists());
+}
+
+#[test]
+fn test_r255_locks_warns_about_an_unclosed_marker() {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, "wc.py", &format!("# rizzcode:{0}\nA = 1\n# rizzcode:{1}\nB = 2\n# rizzcode:{0}\nC = 3\n", "lock", "unlock"));
+    let out = rizzd(root).arg("locks").output().unwrap();
+    assert_eq!(out.status.code(), Some(0));
+    let stdout = String::from_utf8(out.stdout).unwrap();
+    let lines: Vec<&str> = stdout.lines().collect();
+    assert!(lines.contains(&"block wc.py:1-3"), "{stdout}");
+    assert!(lines.contains(&"block wc.py:5-6"), "{stdout}");
+    assert!(lines.contains(&"warning: wc.py:5: rizzcode:lock has no rizzcode:unlock, so it locks the rest of the file"), "{stdout}");
+}
+
+const APP: &str = "import os\n\ndef rate():\n    return 3\n    # end\nprint(rate())\n";
+
+fn marker(opener: &str, word: &str, closer: &str) -> String {
+    format!("{opener} rizzcode:{word}{closer}")
+}
+
+#[test]
+fn test_r256_lock_and_unlock_a_selected_block() {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, "app.py", "import os\n\n    a = 1\n    b = 2\n    c = 3\nprint(a)\n");
+    let original = read(root, "app.py");
+
+    let (code, shown) = at_terminal(root, &["lock", "app.py:3-5"], "y");
+    assert_eq!(code, 0, "{shown}");
+    assert!(shown.contains("locked app.py:3-7"), "{shown}");
+    let locked = read(root, "app.py");
+    let lines: Vec<&str> = locked.lines().collect();
+    assert_eq!(lines.len(), 8, "{locked}");
+    assert_eq!(lines[2], format!("    {}", marker("#", "lock", "")));
+    assert_eq!(&lines[3..6], &["    a = 1", "    b = 2", "    c = 3"]);
+    assert_eq!(lines[6], format!("    {}", marker("#", "unlock", "")));
+    let blocks = rizzd_core::locks::locked_blocks(&locked);
+    assert_eq!(blocks.iter().map(|b| (b.first_line, b.last_line)).collect::<Vec<_>>(), vec![(3, 7)]);
+
+    let (code, shown) = at_terminal(root, &["unlock", "app.py:4-4"], "y");
+    assert_eq!(code, 0, "{shown}");
+    assert!(shown.contains("unlocked app.py:3-7"), "{shown}");
+    assert_eq!(read(root, "app.py"), original);
+
+    let (code, shown) = at_terminal(root, &["unlock", "app.py:1-2"], "y");
+    assert_eq!(code, 1, "{shown}");
+    assert!(shown.contains("not locked: app.py:1-2"), "{shown}");
+}
+
+#[test]
+fn test_r256_markers_use_the_file_comment_syntax_and_line_endings() {
+    let project = wc_project(false);
+    let root = project.path();
+    let cases = [
+        ("main.rs", "fn a() {}\nfn b() {}\n", "//", ""),
+        ("page.html", "<p>a</p>\n<p>b</p>\n", "<!--", " -->"),
+        ("style.css", "a {}\nb {}\n", "/*", " */"),
+    ];
+    for (file, text, opener, closer) in cases {
+        write(root, file, text);
+        let (code, shown) = at_terminal(root, &["lock", &format!("{file}:1-2")], "y");
+        assert_eq!(code, 0, "{file}: {shown}");
+        let lines: Vec<String> = read(root, file).lines().map(str::to_owned).collect();
+        assert_eq!(lines.first(), Some(&marker(opener, "lock", closer)), "{file}");
+        assert_eq!(lines.last(), Some(&marker(opener, "unlock", closer)), "{file}");
+        assert_eq!(lines.len(), 4, "{file}");
+    }
+
+    write(root, "crlf.py", "a = 1\r\nb = 2\r\n");
+    assert_eq!(at_terminal(root, &["lock", "crlf.py:2-2"], "y").0, 0);
+    assert_eq!(read(root, "crlf.py"), format!("a = 1\r\n{}\r\nb = 2\r\n{}\r\n", marker("#", "lock", ""), marker("#", "unlock", "")));
+}
+
+#[test]
+fn test_r256_bad_block_requests_change_nothing() {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, "data.bin", "abc\n");
+    write(root, "app.py", APP);
+    assert_eq!(at_terminal(root, &["lock", "app.py:3-4"], "y").0, 0);
+    let app = read(root, "app.py");
+
+    for target in ["data.bin:1-1", "app.py:5-99", "app.py:0-1", "app.py:4-2", "missing.py:1-1", "app.py:2-4"] {
+        let (code, shown) = at_terminal(root, &["lock", target], "y");
+        assert_eq!(code, 2, "lock {target}: {shown}");
+        assert_eq!(read(root, "app.py"), app, "lock {target} changed app.py");
+        assert_eq!(read(root, "data.bin"), "abc\n");
+        assert!(!root.join("missing.py").exists());
+    }
+
+    rizzd(root).args(["lock", "app.py:1-1"]).write_stdin("y\n").assert().code(2).stderr(predicate::str::contains("terminal"));
+    assert_eq!(read(root, "app.py"), app);
+}
+
+#[test]
+fn test_r256_a_folder_is_locked_as_a_folder() {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, "vendor/lib.py", "x = 1\n");
+    let (code, shown) = at_terminal(root, &["lock", "vendor"], "y");
+    assert_eq!(code, 0, "{shown}");
+    assert_eq!(patterns(root), json!(["vendor/"]));
+}
+
+#[test]
+fn test_r256_agents_get_no_lock_tool() {
+    let builtin: Vec<String> = rizzd_core::tool::ToolRegistry::with_file_tools().specs().into_iter().map(|s| s.name).collect();
+    for name in builtin.iter().map(String::as_str).chain(rizzd_mcp::server::TOOL_NAMES.iter().copied()) {
+        assert!(!name.contains("lock"), "agents can call {name}");
+    }
+}
diff --git a/crates/rizzd/tests/questions.rs b/crates/rizzd/tests/questions.rs
new file mode 100644
index 0000000..03965c2
--- /dev/null
+++ b/crates/rizzd/tests/questions.rs
@@ -0,0 +1,451 @@
+//! Questions that block only their task, at the daemon: R-221 (blocking), R-223 (status),
+//! R-224 (the answer command), R-226 (over ACP), R-227 (deviating prompts), R-231 (clarifying questions), R-233 (drafted changes),
+//! R-236 (questions before a drafted change) and R-237 (questions before a run).
+
+mod support;
+
+use async_trait::async_trait;
+use rizzd::{Daemon, DaemonOptions};
+use rizzd_core::agent::RunOutcome;
+use rizzd_core::change::{ChangeError, ChangeProposal};
+use rizzd_core::deviation::{ChangeDrafter, PromptChecker, PromptVerdict};
+use rizzd_core::events::{EventSink, RunEvent};
+use rizzd_core::host::AskOutcome;
+use rizzd_core::host::TurnEnd;
+use rizzd_core::ids::TaskId;
+use rizzd_core::mode::Mode;
+use rizzd_core::pending::{AnswerChecker, QuestionKind, QuestionStore, StoredQuestion};
+use rizzd_core::project::{TASKS_PATH, TaskList, TaskStatus};
+use rizzd_core::questions::{Answer, Question, QuestionCard, QuestionError, UserChannel, UserResponse};
+use rizzd_core::run::StopReason;
+use serde_json::json;
+use std::path::Path;
+use std::sync::{Arc, Mutex};
+use support::*;
+
+fn options(model: Arc<WcModel>) -> DaemonOptions {
+    DaemonOptions { provider: Some(model), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) }
+}
+
+fn status_of(root: &Path, id: &str) -> TaskStatus {
+    TaskList::from_json(&read(root, TASKS_PATH)).unwrap().tasks.into_iter().find(|t| t.id.as_str() == id).unwrap().status
+}
+
+fn store(root: &Path) -> QuestionStore {
+    QuestionStore::load(root).unwrap()
+}
+
+/// The toy project with the words code already committed, so T-001's tests pass before any code.
+fn words_project() -> tempfile::TempDir {
+    let project = wc_project(false);
+    let root = project.path();
+    write(root, "wc.py", WC_WORDS);
+    git(root, &["commit", "-q", "-am", "words already there"]);
+    project
+}
+
+fn run_tests_script() -> Vec<rizzd_core::model::ChatResponse> {
+    vec![call("t1", "run_tests", json!({}))]
+}
+
+fn rizzd(root: &Path) -> assert_cmd::Command {
+    let mut cmd = assert_cmd::Command::cargo_bin("rizzd").unwrap();
+    cmd.arg("--project").arg(root);
+    cmd
+}
+
+#[tokio::test]
+async fn test_r221_tests_that_pass_before_code_block_the_task() {
+    let project = words_project();
+    let root = project.path();
+    let daemon = Daemon::open(root, options(WcModel::new(run_tests_script()))).await.unwrap();
+    let outcome = daemon.run_task(&TaskId::new("T-001")).await.unwrap();
+    assert_eq!(outcome, RunOutcome::Blocked { question: "Q-1".into() });
+    assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked);
+
+    let store = store(root);
+    let q = store.get("Q-1").expect("Q-1 is stored");
+    assert_eq!(q.task.as_ref().map(|t| t.as_str()), Some("T-001"));
+    assert_eq!(q.kind, QuestionKind::TestsPassedBeforeCode);
+    assert!(q.text.contains("test_r001_counts_words"), "{}", q.text);
+    assert_eq!(q.options, vec!["The feature already exists: mark the task done", "Strengthen the tests through the change flow"]);
+    assert_eq!(read(root, "CHANGELOG.md"), "# Changelog\n\n## [Unreleased]\n");
+
+    let log: String = std::fs::read_dir(root.join("rizzcode/log"))
+        .unwrap()
+        .map(|e| e.unwrap().path())
+        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
+        .map(|p| std::fs::read_to_string(p).unwrap())
+        .collect();
+    assert!(log.contains("\"question_raised\""), "{log}");
+    assert!(TaskList::from_json(&read(root, TASKS_PATH)).unwrap().next_ready().is_none());
+}
+
+#[tokio::test]
+async fn test_r221_the_step_limit_asks_unless_unattended() {
+    let lister = || WcModel::new((0..10).map(|i| call(&format!("l{i}"), "list_dir", json!({"path": "."}))).collect());
+    for unattended in [false, true] {
+        let project = wc_project(false);
+        let root = project.path();
+        write(
+            root,
+            ".rizzcode/project.json",
+            &json!({"test_command": [python(), "-m", "pytest", "-q", "-p", "no:cacheprovider", "--junitxml={junit}"], "max_steps": 2})
+                .to_string(),
+        );
+        git(root, &["commit", "-q", "-am", "two steps"]);
+        let mut daemon = Daemon::open(root, options(lister())).await.unwrap();
+        daemon.set_unattended(unattended);
+        let outcome = daemon.run_task(&TaskId::new("T-001")).await.unwrap();
+        if unattended {
+            assert_eq!(outcome, RunOutcome::Stopped { reason: StopReason::MaxSteps });
+            assert!(store(root).questions.is_empty());
+        } else {
+            assert_eq!(outcome, RunOutcome::Blocked { question: "Q-1".into() });
+            let q = store(root).get("Q-1").unwrap().clone();
+            assert_eq!(q.kind, QuestionKind::StepLimit);
+            assert_eq!(q.options, vec!["Extend: run the task again", "Stop the task"]);
+            assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked);
+        }
+    }
+}
+
+#[tokio::test]
+async fn test_r223_status_lists_blocked_tasks_and_pending_questions() {
+    let project = words_project();
+    let root = project.path().to_path_buf();
+    let daemon = Daemon::open(&root, options(WcModel::new(run_tests_script()))).await.unwrap();
+    daemon.run_task(&TaskId::new("T-001")).await.unwrap();
+    drop(daemon);
+    git(&root, &["add", "-A"]);
+    git(&root, &["commit", "-q", "-m", "blocked"]);
+    let before = git(&root, &["status", "--porcelain"]);
+
+    let r = root.clone();
+    let out = tokio::task::spawn_blocking(move || rizzd(&r).arg("status").output().unwrap()).await.unwrap();
+    let stdout = String::from_utf8(out.stdout).unwrap();
+    let lines: Vec<&str> = stdout.lines().collect();
+    assert!(lines.contains(&"blocked: T-001 Count words (Q-1)"), "{stdout}");
+    let q = lines.iter().find(|l| l.starts_with("question Q-1 (T-001): ")).unwrap_or_else(|| panic!("{stdout}"));
+    assert!(q.contains("passed before any code was written"), "{q}");
+    assert!(lines.contains(&"  0. The feature already exists: mark the task done"), "{stdout}");
+    assert!(lines.contains(&"  1. Strengthen the tests through the change flow"), "{stdout}");
+    assert_eq!(git(&root, &["status", "--porcelain"]), before);
+}
+
+#[tokio::test]
+async fn test_r224_the_answer_command() {
+    let project = words_project();
+    let root = project.path().to_path_buf();
+    let daemon = Daemon::open(&root, options(WcModel::new(run_tests_script()))).await.unwrap();
+    daemon.run_task(&TaskId::new("T-001")).await.unwrap();
+    drop(daemon);
+    // A second, unrelated two-option question.
+    let mut s = store(&root);
+    s.add(None, QuestionKind::SpecConflict, "R-001 and R-002 disagree.".into(), None);
+    s.save(&root).unwrap();
+
+    let r = root.clone();
+    tokio::task::spawn_blocking(move || {
+        rizzd(&r)
+            .args(["answer", "Q-1", "--pick", "0"])
+            .assert()
+            .code(0)
+            .stdout(predicates::str::contains("answered Q-1: The feature already exists: mark the task done"));
+        rizzd(&r).args(["answer", "Q-1", "--pick", "0"]).assert().code(1);
+        rizzd(&r).args(["answer", "Q-9", "yes"]).assert().code(1);
+        rizzd(&r).args(["answer", "Q-2", "--pick", "5"]).assert().code(1);
+        let empty = tempfile::tempdir().unwrap();
+        rizzd(empty.path()).args(["answer", "Q-1", "yes"]).assert().code(2);
+    })
+    .await
+    .unwrap();
+    assert_eq!(status_of(&root, "T-001"), TaskStatus::Done);
+    let pending: Vec<String> = store(&root).pending().iter().map(|q| q.id.clone()).collect();
+    assert_eq!(pending, vec!["Q-2".to_owned()]);
+}
+
+async fn prompt(daemon: &Daemon, session: &rizzd_core::ids::SessionKey, text: &str) -> (TurnEnd, String) {
+    let (sink, mut rx) = EventSink::channel();
+    let end = daemon.host().prompt(session, Mode::Code, text.into(), sink).await.unwrap();
+    let mut messages = String::new();
+    while let Ok(e) = rx.try_recv() {
+        if let RunEvent::Message { text } = e {
+            messages.push_str(&text);
+            messages.push('\n');
+        }
+    }
+    (end, messages)
+}
+
+#[tokio::test]
+async fn test_r226_questions_over_acp() {
+    let project = words_project();
+    let root = project.path();
+    let daemon = Daemon::open(root, options(WcModel::new(run_tests_script()))).await.unwrap();
+    let session = daemon.host().new_session(root.to_path_buf()).await.unwrap();
+
+    let (end, messages) = prompt(&daemon, &session, "run T-001").await;
+    match end {
+        TurnEnd::NeedsUser { question } => assert!(question.contains("Q-1"), "{question}"),
+        other => panic!("expected NeedsUser, got {other:?}"),
+    }
+    assert!(messages.contains("Q-1"), "{messages}");
+    assert!(messages.contains("passed before any code was written"), "{messages}");
+    assert!(messages.contains("0. The feature already exists: mark the task done"), "{messages}");
+
+    let (end, _) = prompt(&daemon, &session, "Q-1: 0").await;
+    assert_eq!(end, TurnEnd::Completed);
+    assert_eq!(status_of(root, "T-001"), TaskStatus::Done);
+}
+
+struct FixedVerdict(bool, &'static str, Vec<&'static str>);
+
+impl FixedVerdict {
+    fn new(in_spec: bool, summary: &'static str) -> Self {
+        FixedVerdict(in_spec, summary, vec![])
+    }
+}
+
+#[async_trait]
+impl PromptChecker for FixedVerdict {
+    async fn check(&self, _spec_text: &str, _prompt: &str) -> PromptVerdict {
+        PromptVerdict { in_spec: self.0, summary: self.1.into(), open: self.2.iter().map(|p| p.to_string()).collect() }
+    }
+}
+
+#[tokio::test]
+async fn test_r227_a_deviating_prompt_raises_a_question_instead_of_running() {
+    let project = wc_project(false);
+    let root = project.path();
+    let model = WcModel::new(honest_script()[..4].to_vec());
+    let mut daemon = Daemon::open(root, options(model.clone())).await.unwrap();
+    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(false, "adds a --json flag")));
+    let session = daemon.host().new_session(root.to_path_buf()).await.unwrap();
+
+    let (end, messages) = prompt(&daemon, &session, "add a --json flag").await;
+    assert!(matches!(end, TurnEnd::NeedsUser { .. }), "{end:?}");
+    assert!(model.requests.lock().unwrap().is_empty(), "no task runs");
+    assert!(messages.contains("deviat") && messages.contains("adds a --json flag"), "{messages}");
+    let s = store(root);
+    let q = s.pending().into_iter().next().expect("a pending question");
+    assert_eq!(q.kind, QuestionKind::Deviation);
+    assert!(q.task.is_none());
+    assert_eq!(q.context.as_deref(), Some("add a --json flag"));
+
+    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(true, "")));
+    let (end, _) = prompt(&daemon, &session, "keep going").await;
+    assert_eq!(end, TurnEnd::Completed);
+    assert_eq!(status_of(root, "T-001"), TaskStatus::Done);
+}
+
+#[derive(Default)]
+struct FakeDrafter {
+    seen: Mutex<Vec<(String, String)>>,
+}
+
+#[async_trait]
+impl ChangeDrafter for FakeDrafter {
+    async fn draft(&self, _spec_text: &str, question: &StoredQuestion, answer: &str) -> Result<ChangeProposal, ChangeError> {
+        self.seen.lock().unwrap().push((question.context.clone().unwrap_or_default(), answer.to_owned()));
+        Ok(ChangeProposal {
+            id: String::new(),
+            reason: "Print the counts as JSON on request".into(),
+            spec_diff: "+### R-003 JSON output".into(),
+            test_diff: "+def test_r003_json():".into(),
+        })
+    }
+}
+
+#[tokio::test]
+async fn test_r233_an_answered_deviation_drafts_a_change_for_approval() {
+    let project = wc_project(false);
+    let root = project.path().to_path_buf();
+    let spec_before = read(&root, "rizzcode/spec/master-spec.md");
+    let drafter = Arc::new(FakeDrafter::default());
+    let mut daemon = Daemon::open(&root, options(WcModel::new(vec![]))).await.unwrap();
+    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(false, "adds a --json flag")));
+    daemon.set_change_drafter(drafter.clone());
+    let session = daemon.host().new_session(root.clone()).await.unwrap();
+    prompt(&daemon, &session, "add a --json flag").await;
+    let (end, _) = prompt(&daemon, &session, "Q-1: Print the counts as one JSON object").await;
+    assert_eq!(end, TurnEnd::Completed);
+
+    assert_eq!(
+        drafter.seen.lock().unwrap().clone(),
+        vec![("add a --json flag".to_owned(), "Print the counts as one JSON object".to_owned())]
+    );
+    let change: serde_json::Value = serde_json::from_str(&read(&root, "rizzcode/changes/chg-1.json")).unwrap();
+    assert_eq!(change["reason"], "Print the counts as JSON on request");
+    assert_eq!(change["spec_diff"], "+### R-003 JSON output");
+    assert_eq!(change["test_diff"], "+def test_r003_json():");
+    assert_eq!(change["status"], "awaiting_approval");
+    assert_eq!(read(&root, "rizzcode/spec/master-spec.md"), spec_before);
+
+    let receipt = daemon
+        .services()
+        .propose_change(ChangeProposal { id: String::new(), reason: "from MCP".into(), spec_diff: "+a".into(), test_diff: "+b".into() })
+        .await
+        .unwrap();
+    assert!(root.join(format!("rizzcode/changes/{}.json", receipt.id)).exists(), "{}", receipt.id);
+    drop(daemon);
+
+    let r = root.clone();
+    let out = tokio::task::spawn_blocking(move || rizzd(&r).arg("status").output().unwrap()).await.unwrap();
+    let stdout = String::from_utf8(out.stdout).unwrap();
+    assert!(stdout.lines().any(|l| l.starts_with("change chg-1: awaiting approval: ")), "{stdout}");
+}
+
+/// A user who gives one response to every card.
+struct Responds(UserResponse);
+
+#[async_trait]
+impl UserChannel for Responds {
+    async fn present(&self, _card: QuestionCard) -> Result<UserResponse, QuestionError> {
+        Ok(self.0.clone())
+    }
+}
+
+struct OpenPoints(Vec<&'static str>);
+
+#[async_trait]
+impl AnswerChecker for OpenPoints {
+    async fn open_points(&self, _question: &Question, _answer: &str) -> Vec<String> {
+        self.0.iter().map(|p| p.to_string()).collect()
+    }
+}
+
+fn which_database() -> Question {
+    Question {
+        id: String::new(),
+        text: "Which database?".into(),
+        context: Some("storing counts".into()),
+        options: vec!["Postgres".into(), "SQLite".into()],
+    }
+}
+
+async fn daemon_with(root: &Path, user: UserResponse, open: Vec<&'static str>) -> Daemon {
+    let options =
+        DaemonOptions { provider: Some(WcModel::new(vec![])), channel: Some(Arc::new(Responds(user))), today: Some(TODAY.into()) };
+    let mut daemon = Daemon::open(root, options).await.unwrap();
+    daemon.set_answer_checker(Arc::new(OpenPoints(open)));
+    daemon
+}
+
+#[tokio::test]
+async fn test_r231_a_skipped_question_stays_pending() {
+    let project = wc_project(false);
+    let root = project.path();
+    let daemon = daemon_with(root, UserResponse::Skip, vec![]).await;
+    let outcome = daemon.services().ask_user_tracked(which_database()).await.unwrap();
+    assert_eq!(outcome, AskOutcome { answer: None, pending: vec!["Q-1".into()] });
+    let s = store(root);
+    let q = s.get("Q-1").expect("Q-1 is stored");
+    assert_eq!(q.kind, QuestionKind::Clarification);
+    assert_eq!(q.text, "Which database?");
+    assert_eq!(q.options, vec!["Postgres", "SQLite"]);
+    assert!(q.answer.is_none());
+    assert!(q.task.is_none());
+}
+
+#[tokio::test]
+async fn test_r231_open_points_of_a_partial_answer_become_questions() {
+    let project = wc_project(false);
+    let root = project.path();
+    let daemon = daemon_with(root, UserResponse::Answer { text: "Postgres".into() }, vec!["Which version of Postgres?"]).await;
+    let outcome = daemon.services().ask_user_tracked(which_database()).await.unwrap();
+    assert!(matches!(&outcome.answer, Some(Answer::Given { text, .. }) if text == "Postgres"), "{outcome:?}");
+    assert_eq!(outcome.pending, vec!["Q-1".to_owned()]);
+    let s = store(root);
+    let q = s.get("Q-1").unwrap();
+    assert_eq!(q.kind, QuestionKind::Clarification);
+    assert_eq!(q.text, "Which version of Postgres?");
+    let context = q.context.clone().unwrap_or_default();
+    assert!(context.contains("Which database?") && context.contains("Postgres"), "{context}");
+
+    let project = wc_project(false);
+    let root = project.path();
+    let daemon = daemon_with(root, UserResponse::Answer { text: "Postgres 17".into() }, vec![]).await;
+    let outcome = daemon.services().ask_user_tracked(which_database()).await.unwrap();
+    assert!(outcome.pending.is_empty());
+    assert!(store(root).questions.is_empty(), "a full answer leaves nothing pending");
+}
+
+/// Reports its open points on the first check only, so a test sees exactly one batch.
+struct OpenOnce(Mutex<Vec<&'static str>>);
+
+#[async_trait]
+impl AnswerChecker for OpenOnce {
+    async fn open_points(&self, _question: &Question, _answer: &str) -> Vec<String> {
+        std::mem::take(&mut *self.0.lock().unwrap()).into_iter().map(|p| p.to_string()).collect()
+    }
+}
+
+#[tokio::test]
+async fn test_r236_open_points_are_asked_before_a_change_is_drafted() {
+    let project = wc_project(false);
+    let root = project.path().to_path_buf();
+    let drafter = Arc::new(FakeDrafter::default());
+    let mut daemon = Daemon::open(&root, options(WcModel::new(vec![]))).await.unwrap();
+    daemon.set_prompt_checker(Arc::new(FixedVerdict::new(false, "adds a --json flag")));
+    daemon.set_change_drafter(drafter.clone());
+    daemon.set_answer_checker(Arc::new(OpenOnce(Mutex::new(vec!["Which keys?", "Pretty-printed or one line?"]))));
+    let session = daemon.host().new_session(root.clone()).await.unwrap();
+    prompt(&daemon, &session, "add a --json flag").await;
+
+    let (_, messages) = prompt(&daemon, &session, "Q-1: Print the counts as JSON").await;
+    let s = store(&root);
+    let pending: Vec<&str> = s.pending().iter().map(|q| q.id.as_str()).collect();
+    assert_eq!(pending, vec!["Q-2", "Q-3"]);
+    for (id, text) in [("Q-2", "Which keys?"), ("Q-3", "Pretty-printed or one line?")] {
+        let q = s.get(id).unwrap();
+        assert_eq!(q.kind, QuestionKind::Clarification);
+        assert_eq!(q.text, text);
+        assert!(q.context.clone().unwrap_or_default().contains("Q-1"), "{:?}", q.context);
+        assert!(messages.contains(id) && messages.contains(text), "{messages}");
+    }
+    assert!(drafter.seen.lock().unwrap().is_empty(), "nothing is drafted while points are open");
+    assert!(!root.join("rizzcode/changes").exists() || std::fs::read_dir(root.join("rizzcode/changes")).unwrap().next().is_none());
+
+    prompt(&daemon, &session, "Q-2: words and lines").await;
+    assert!(drafter.seen.lock().unwrap().is_empty(), "still one point open");
+    assert!(!root.join("rizzcode/changes/chg-1.json").exists());
+
+    prompt(&daemon, &session, "Q-3: one line").await;
+    let seen = drafter.seen.lock().unwrap().clone();
+    assert_eq!(seen.len(), 1, "drafted exactly once: {seen:?}");
+    let answer = &seen[0].1;
+    for part in ["Print the counts as JSON", "words and lines", "one line"] {
+        assert!(answer.contains(part), "{answer}");
+    }
+    assert!(root.join("rizzcode/changes/chg-1.json").exists());
+}
+
+#[tokio::test]
+async fn test_r237_open_points_are_asked_before_a_run() {
+    let project = wc_project(false);
+    let root = project.path();
+    let model = WcModel::new(honest_script()[..4].to_vec());
+    let mut daemon = Daemon::open(root, options(model.clone())).await.unwrap();
+    daemon.set_prompt_checker(Arc::new(FixedVerdict(true, "", vec!["Count blank lines as lines?", "Count a trailing newline?"])));
+    let session = daemon.host().new_session(root.to_path_buf()).await.unwrap();
+
+    let (end, messages) = prompt(&daemon, &session, "count lines").await;
+    assert!(matches!(end, TurnEnd::NeedsUser { .. }), "{end:?}");
+    assert!(model.requests.lock().unwrap().is_empty(), "no task runs and no code is written");
+    let s = store(root);
+    for (id, text) in [("Q-1", "Count blank lines as lines?"), ("Q-2", "Count a trailing newline?")] {
+        let q = s.get(id).unwrap_or_else(|| panic!("{id} is stored"));
+        assert_eq!(q.kind, QuestionKind::Clarification);
+        assert_eq!(q.text, text);
+        assert_eq!(q.task.as_ref().map(|t| t.as_str()), Some("T-001"));
+        assert!(messages.contains(id) && messages.contains(text), "one message lists both: {messages}");
+    }
+    assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked);
+
+    prompt(&daemon, &session, "Q-1: yes").await;
+    assert_eq!(status_of(root, "T-001"), TaskStatus::Blocked, "one question is still open");
+    prompt(&daemon, &session, "Q-2: no").await;
+    assert_eq!(status_of(root, "T-001"), TaskStatus::Todo);
+    assert!(model.requests.lock().unwrap().is_empty(), "answering does not start the run");
+}
diff --git a/crates/rizzd/tests/status.rs b/crates/rizzd/tests/status.rs
index 706b77e..fa38ccf 100644
--- a/crates/rizzd/tests/status.rs
+++ b/crates/rizzd/tests/status.rs
@@ -1,4 +1,4 @@
-//! The status command: R-211.
+//! The status command: R-211, with regressed tasks (r4).
 
 mod support;
 
@@ -72,6 +72,27 @@ fn test_r211_status_reports_each_requirement_and_the_next_task() {
     assert_eq!(lines, vec!["✓ R-001 Count words", "✓ R-002 Count lines", "spec r1: 2/2 requirements done", "next: none"]);
 }
 
+#[test]
+fn test_r211_status_shows_done_tasks_whose_tests_fail_as_regressed() {
+    let project = wc_project(false);
+    let root = project.path();
+    set_tasks_done(root, &["T-001", "T-002"]);
+    let (code, out) = status(root);
+    assert_eq!(code, 1, "{out}");
+    let lines: Vec<&str> = out.lines().collect();
+    assert_eq!(
+        lines,
+        vec![
+            "✗ R-001 Count words (failing: test_r001_counts_words)",
+            "✗ R-002 Count lines (failing: test_r002_counts_lines)",
+            "spec r1: 0/2 requirements done",
+            "regressed: T-001 Count words",
+            "regressed: T-002 Count lines",
+            "next: T-001 Count words",
+        ]
+    );
+}
+
 #[test]
 fn test_r211_status_marks_untested_requirements() {
     let project = wc_project(true);
diff --git a/crates/rizzd/tests/support/mod.rs b/crates/rizzd/tests/support/mod.rs
index 43e63b4..3906403 100644
--- a/crates/rizzd/tests/support/mod.rs
+++ b/crates/rizzd/tests/support/mod.rs
@@ -198,3 +198,42 @@ pub fn honest_script() -> Vec<ChatResponse> {
         call("t4", "run_tests", json!({})),
     ]
 }
+
+/// Runs `rizzd --project <root> <args>` in a pseudo-terminal, typing `answer`
+/// and Enter, and returns the exit code and everything the terminal showed.
+pub fn at_terminal(root: &Path, args: &[&str], answer: &str) -> (i32, String) {
+    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
+    use std::io::{Read, Write};
+
+    let pair = native_pty_system().openpty(PtySize { rows: 24, cols: 200, pixel_width: 0, pixel_height: 0 }).expect("a pty opens");
+    let mut cmd = CommandBuilder::new(env!("CARGO_BIN_EXE_rizzd"));
+    cmd.arg("--project");
+    cmd.arg(root);
+    for a in args {
+        cmd.arg(a);
+    }
+    cmd.cwd(root);
+    let mut child = pair.slave.spawn_command(cmd).expect("rizzd starts in the pty");
+    drop(pair.slave);
+    let mut reader = pair.master.try_clone_reader().unwrap();
+    let out = std::thread::spawn(move || {
+        let mut buf = Vec::new();
+        let mut chunk = [0u8; 4096];
+        // A closed pty reads as an error on some systems: treat it as the end.
+        while let Ok(n) = reader.read(&mut chunk) {
+            if n == 0 {
+                break;
+            }
+            buf.extend_from_slice(&chunk[..n]);
+        }
+        String::from_utf8_lossy(&buf).into_owned()
+    });
+    let mut writer = pair.master.take_writer().unwrap();
+    writer.write_all(format!("{answer}\r").as_bytes()).unwrap();
+    writer.flush().unwrap();
+    let status = child.wait().expect("rizzd ends");
+    drop(writer);
+    drop(pair.master);
+    let shown = out.join().unwrap();
+    (status.exit_code() as i32, shown)
+}
diff --git a/rizzcode/tests.map.json b/rizzcode/tests.map.json
index ff32941..5d3ffac 100644
--- a/rizzcode/tests.map.json
+++ b/rizzcode/tests.map.json
@@ -1,5 +1,5 @@
 {
-  "specRevision": 3,
+  "specRevision": 4,
   "requirements": {
     "R-001": [
       "test_r001_reads_title_and_revision",
@@ -153,6 +153,9 @@
     "R-056": [
       "test_r056_guard_ignores_non_test_files"
     ],
+    "R-057": [
+      "test_r057_new_test_files_need_approval"
+    ],
     "R-060": [
       "test_r060_a_change_needs_reason_spec_diff_and_test_diff"
     ],
@@ -177,7 +180,7 @@
     ],
     "R-072": [
       "test_r072_red_moves_to_green_when_a_task_test_fails",
-      "test_r072_red_with_everything_passing_goes_to_checkpointing"
+      "test_r072_red_with_everything_passing_stops_tests_passed_before_code"
     ],
     "R-073": [
       "test_r073_green_to_checkpointing_to_task_done",
@@ -199,6 +202,10 @@
     "R-078": [
       "test_r078_invalid_events_leave_the_state_unchanged"
     ],
+    "R-079": [
+      "test_r079_run_limits_default_to_40_steps_and_3_failures",
+      "test_r079_the_step_limit_comes_from_the_project"
+    ],
     "R-080": [
       "test_r080_refuses_a_task_the_spec_gate_rejects"
     ],
@@ -246,6 +253,7 @@
       "test_r094_review_mode_cannot_edit_source"
     ],
     "R-095": [
+      "test_r095_drift_flags_block_the_stable_checkpoint",
       "test_r095_runs_the_drift_check_on_the_green_diff"
     ],
     "R-096": [
@@ -323,7 +331,7 @@
       "test_r127_logs_the_question_and_the_final_answer"
     ],
     "R-128": [
-      "test_r128_confirm_or_reject_without_an_ai_pick_is_an_error"
+      "test_r128_confirm_or_reject_without_an_ai_pick_shows_the_card_again"
     ],
     "R-129": [
       "test_r129_model_clarifier_reads_json_replies"
@@ -462,7 +470,7 @@
       "test_r175_agent_reads_are_confined_to_the_project"
     ],
     "R-176": [
-      "test_r176_permission_requests_are_answered_by_the_gates"
+      "test_r176_permission_requests_are_answered_by_the_gates_and_the_mode"
     ],
     "R-177": [
       "test_r177_locked_tests_changed_behind_rizzds_back_are_restored"
@@ -471,7 +479,7 @@
       "test_r180_handshake_names_rizzd_and_offers_tools"
     ],
     "R-181": [
-      "test_r181_lists_exactly_the_seven_project_tools"
+      "test_r181_lists_exactly_the_nine_project_tools"
     ],
     "R-182": [
       "test_r182_get_spec_returns_the_current_revision"
@@ -489,7 +497,7 @@
       "test_r186_checkpoint_and_log_change_reach_the_project"
     ],
     "R-187": [
-      "test_r187_ask_user_returns_the_answer_text"
+      "test_r187_ask_user_returns_the_answer_and_the_reason"
     ],
     "R-188": [
       "test_r188_service_errors_are_tool_errors"
@@ -510,7 +518,7 @@
       "test_r193_tool_names_are_namespaced_by_server"
     ],
     "R-194": [
-      "test_r194_only_read_only_tools_count_as_reads"
+      "test_r194_every_outside_tool_is_command_execution"
     ],
     "R-195": [
       "test_r195_hub_loads_working_servers_and_isolates_broken_ones"
@@ -523,6 +531,7 @@
       "test_r201_a_refused_task_changes_nothing"
     ],
     "R-202": [
+      "test_r202_a_blocked_task_does_not_stop_the_others",
       "test_r202_run_ready_works_in_dependency_order_and_stops_at_the_first_miss"
     ],
     "R-205": [
@@ -541,6 +550,7 @@
       "test_r209_phase1_gate_toy_project_end_to_end"
     ],
     "R-210": [
+      "test_r210_a_done_task_whose_tests_fail_is_regressed",
       "test_r210_a_test_absent_from_the_run_is_failing",
       "test_r210_done_requirements_match_requirement_coverage",
       "test_r210_lists_each_requirement_in_spec_order_with_its_state",
@@ -549,7 +559,8 @@
     "R-211": [
       "test_r211_status_exits_2_when_it_cannot_report",
       "test_r211_status_marks_untested_requirements",
-      "test_r211_status_reports_each_requirement_and_the_next_task"
+      "test_r211_status_reports_each_requirement_and_the_next_task",
+      "test_r211_status_shows_done_tasks_whose_tests_fail_as_regressed"
     ],
     "R-212": [
       "test_r212_missing_file_locks_only_itself_and_bad_files_fail",
@@ -573,6 +584,139 @@
     ],
     "R-217": [
       "test_r217_lock_unlock_and_list"
+    ],
+    "R-218": [
+      "test_r218_a_plain_done_before_any_code_is_caught_too",
+      "test_r218_tests_that_pass_before_any_code_stop_the_run"
+    ],
+    "R-219": [
+      "test_r219_a_contradiction_stops_the_run_before_the_model",
+      "test_r219_a_warning_conflict_is_reported_and_the_run_goes_on",
+      "test_r219_an_accepted_contradiction_no_longer_stops_the_task",
+      "test_r219_plan_and_review_runs_skip_the_cross_check"
+    ],
+    "R-220": [
+      "test_r220_model_spec_cross_checker_reads_conflicts"
+    ],
+    "R-221": [
+      "test_r221_tests_that_pass_before_code_block_the_task",
+      "test_r221_the_step_limit_asks_unless_unattended"
+    ],
+    "R-222": [
+      "test_r222_adds_lists_and_answers_questions",
+      "test_r222_the_project_loads_its_questions",
+      "test_r222_the_store_lives_in_rizzcode_questions_json"
+    ],
+    "R-223": [
+      "test_r223_status_lists_blocked_tasks_and_pending_questions"
+    ],
+    "R-224": [
+      "test_r224_the_answer_command"
+    ],
+    "R-225": [
+      "test_r225_each_kind_and_answer_has_an_effect",
+      "test_r225_the_next_run_sees_the_answered_questions"
+    ],
+    "R-226": [
+      "test_r226_questions_over_acp"
+    ],
+    "R-227": [
+      "test_r227_a_deviating_prompt_raises_a_question_instead_of_running"
+    ],
+    "R-228": [
+      "test_r228_model_prompt_checker_spots_deviations"
+    ],
+    "R-229": [
+      "test_r229_three_invalid_answers_in_a_row_fail"
+    ],
+    "R-230": [
+      "test_r230_skipping_decides_nothing"
+    ],
+    "R-231": [
+      "test_r231_a_skipped_question_stays_pending",
+      "test_r231_ask_user_reports_what_is_still_pending",
+      "test_r231_open_points_of_a_partial_answer_become_questions"
+    ],
+    "R-232": [
+      "test_r232_model_answer_checker_finds_open_points"
+    ],
+    "R-233": [
+      "test_r233_an_answered_deviation_drafts_a_change_for_approval"
+    ],
+    "R-234": [
+      "test_r234_model_change_drafter_reads_a_proposal"
+    ],
+    "R-235": [
+      "test_r235_questions_over_mcp"
+    ],
+    "R-236": [
+      "test_r236_open_points_are_asked_before_a_change_is_drafted"
+    ],
+    "R-237": [
+      "test_r237_open_points_are_asked_before_a_run"
+    ],
+    "R-240": [
+      "test_r240_permission_modes_parse_and_load"
+    ],
+    "R-241": [
+      "test_r241_no_mode_lets_a_refused_action_through",
+      "test_r241_the_policy_table"
+    ],
+    "R-242": [
+      "test_r242_ask_cards_answer_permission_requests"
+    ],
+    "R-243": [
+      "test_r243_auto_mode_asks_only_for_commands_and_outside_tools",
+      "test_r243_manual_mode_asks_before_every_read"
+    ],
+    "R-244": [
+      "test_r244_outside_tools_in_plan_and_review_need_the_allowlist"
+    ],
+    "R-245": [
+      "test_r245_allow_once_and_reject",
+      "test_r245_always_allow_adds_the_tool_to_the_allowlist"
+    ],
+    "R-250": [
+      "test_r250_an_approved_path_lifts_its_lock_and_logs_it",
+      "test_r250_approved_paths_lift_locks_for_their_revision_only"
+    ],
+    "R-251": [
+      "test_r251_a_lock_broken_mid_turn_is_reverted_and_the_turn_cancelled",
+      "test_r251_locked_files_are_read_only_during_a_turn"
+    ],
+    "R-252": [
+      "test_r252_reverts_only_the_locked_parts"
+    ],
+    "R-253": [
+      "test_r253_lock_commands_need_the_user_at_a_terminal"
+    ],
+    "R-254": [
+      "test_r254_outside_agents_work_in_their_own_worktree"
+    ],
+    "R-255": [
+      "test_r255_a_run_warns_about_an_unclosed_lock_marker",
+      "test_r255_finds_lock_markers_with_no_unlock",
+      "test_r255_locks_warns_about_an_unclosed_marker"
+    ],
+    "R-256": [
+      "test_r256_a_folder_is_locked_as_a_folder",
+      "test_r256_agents_get_no_lock_tool",
+      "test_r256_bad_block_requests_change_nothing",
+      "test_r256_lock_and_unlock_a_selected_block",
+      "test_r256_markers_use_the_file_comment_syntax_and_line_endings"
+    ],
+    "R-257": [
+      "test_r257_an_edit_comment_names_its_scope",
+      "test_r257_comments_go_into_the_first_message"
+    ],
+    "R-258": [
+      "test_r258_a_scoped_edit_still_needs_red",
+      "test_r258_an_edit_comment_limits_writes_to_its_lines"
+    ],
+    "R-259": [
+      "test_r259_bad_comments_are_invalid_params",
+      "test_r259_comments_ride_along_with_a_prompt",
+      "test_r259_the_daemon_runs_a_prompt_with_its_comments"
     ]
   }
 }
```
