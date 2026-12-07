# rizzd master spec
Revision: 4

## Goal
rizzd is the RizzCode agent daemon, Phase 1 of RizzCode: a Rust daemon with no UI that takes a project's master spec and locked unit test suite and builds the code task by task, red then green, behind a spec gate, a red gate, a green gate, a test guard and a mode policy, writing a git checkpoint after every step, a structured run log and a changelog entry for every finished task. It is driven from the terminal and from editors over ACP, drives outside agents (Hermes, Claude Code, Codex) as an ACP client under the same gates, and serves its project to them over MCP. Phase 1 is done when rizzd builds a small Python CLI from a written spec and test suite with every gate enforced and a stable checkpoint after each task.

## Constraints
- rizzd is written in Rust on tokio and ships as one binary, `rizzd`, built from one Cargo workspace.
- Each replaceable part is a small trait in `rizzd-core` with one default implementation injected at startup; the protocol, model and git crates depend on `rizzd-core`, never the other way round.
- ACP (protocol version 1) is spoken in both directions through the `agent-client-protocol` crate; MCP is spoken through the `rmcp` crate.
- Models are reached over the OpenAI-compatible chat completions API (llama-server, Ollama); a cloud provider is used only when `.rizzcode/router.json` opts in.
- Secrets never go in project files: API keys come from environment variables named in `router.json`.
- Checkpoints live on per-run git branches and never move HEAD, the index or the user's branch.
- No code is written before a requirement and a failing test exist for it; the spec and the tests change only together, through the change flow, with a human approving both.
- The tests under `crates/*/tests/**`, this spec and `rizzcode/tests.map.json` are locked by hash; agents never edit them to get green.
- Files, folders and blocks of code that the user locks (`.rizzcode/locks.json` and `rizzcode:lock` comment markers) are never changed by an agent, in any mode, unless the user approved that path for the current spec revision; only the user adds, moves or removes locks.
- A question blocks only the task that needs its answer: rizzd keeps working on every other ready task, and pending questions stay listed until they are answered.
- Permission modes only change how often the user is asked: the gate stack (spec, red and green gates, test guard, lock guard, mode policy) applies in every permission mode, `dangerously_bypass` included.
- Phase 1 has no UI: rizzd is driven from the terminal, over ACP and over MCP.
- License: AGPL-3.0-only; every dependency must be compatible with it, and code taken from other projects keeps its own license files and copyright notices.
- The end-to-end tests need `git` and Python 3 with pytest (`RIZZD_TEST_PYTHON`).

## Requirements
### R-001 Title and revision
When the spec parser reads a master spec, it shall take the title from the first `# ` heading and the revision from the `Revision:` line,
and if the `Revision:` line is missing it shall fail with `SpecError::MissingRevision`,
and if its value is not a whole number it shall fail with `SpecError::BadRevision` carrying that value.
Done when: a spec headed `# Wordcount master spec` with `Revision: 3` parses to title "Wordcount master spec" and revision 3; without the line it fails with `MissingRevision`; with `Revision: three` it fails with `BadRevision("three")`.

### R-002 Goal and constraints
When the spec parser reads a master spec, it shall take the trimmed text of `## Goal` as the goal, or `None` when that section is empty,
and one constraint per `- ` bullet in `## Constraints`, or an empty list when there is none.
Done when: the goal reads "Count words in text from the command line." and the constraints are the two bullets in order; an empty Goal section gives `None` and a Constraints section with no bullets gives an empty list.

### R-003 Requirements in file order
When the spec parser reads `## Requirements`, it shall read each `### R-<n> <title>` heading as one requirement, in file order, with its ID and title,
and shall take as its text the requirement's non-empty body lines, other than the `Done when:` line, joined with single spaces.
Done when: a spec with R-001, R-002 and R-010 yields IDs 1, 2, 10 and titles "Count words", "Empty text", "Characters"; a statement wrapped over two lines reads "When the text is empty, the system shall print 0." and a one-line statement is kept as written.

### R-004 Done when condition
When a requirement has a `Done when:` line, the spec parser shall take the trimmed text after `Done when:` as its done condition, and `None` when it has no such line.
Done when: R-001's done condition is `` `wc count "a b c"` prints 3. `` and R-010, which has no `Done when:` line, has `None`.

### R-005 EARS form
If a requirement's text does not contain the word "shall" in any letter case, then the spec parser shall fail with `SpecError::NotEars` naming that requirement.
Done when: R-010 with the text "Print characters when asked." fails with `NotEars(R-010)`, and the same spec with "the system SHALL print" parses.

### R-006 Unique IDs
If two requirements share an ID, then the spec parser shall fail with `SpecError::DuplicateId` naming that ID.
Done when: renaming `### R-010 Characters` to `### R-002 Characters` fails with `DuplicateId(R-002)`.

### R-007 Malformed requirement heading
If a `### ` heading inside `## Requirements` does not read `### R-<n> <title>`, then the spec parser shall fail with `SpecError::BadHeading` giving the heading's 1-based line number and its text.
Done when: replacing `### R-010 Characters` with `### Characters` fails with `BadHeading { line, text: "### Characters" }`, where `line` is that heading's line number counted from 1.

### R-008 Other sections and lookup by ID
The spec parser shall ignore every `##` section other than Goal, Constraints and Requirements, including any `###` heading inside one,
and `MasterSpec::requirement` shall return the requirement with a given ID, or `None` when the spec has no such requirement.
Done when: a spec whose `## Design` section holds `### Not a requirement` parses to exactly three requirements; looking up R-010 gives the title "Characters" and looking up R-099 gives `None`.

### R-009 Requirement ID format
The system shall display a requirement ID as `R-` followed by its number zero-padded to at least three digits, shall parse `R-` followed by one or more ASCII digits and reject anything else,
and shall serialize an ID in JSON as that display string and deserialize it with the same parsing rule.
Done when: 7, 120 and 1000 display as `R-007`, `R-120` and `R-1000`; "R-12" and "R-012" both parse to 12; "R12", "r-1", "R-", "R-1a", " R-1" and "" are rejected; R-012 serializes as `"R-012"`, `"R-5"` deserializes to 5 and `"X-5"` is rejected.

### R-010 Test map
When the system reads `rizzcode/tests.map.json`, shaped `{"specRevision": <n>, "requirements": {"R-001": [<test names>]}}`, it shall return the spec revision, the tests mapped to each requirement (none for an unmapped requirement) and the set of all mapped tests;
if the JSON is invalid or a key is not a requirement ID it shall fail with `TestMapError::Invalid`,
and if one test is mapped under two requirements it shall fail with `TestMapError::TestMappedTwice` naming the test and both IDs in file order.
Done when: a map at revision 3 gives R-001 the tests `test_r001_a` and `test_r001_b` in order, three tests in all and no tests for R-009; `{ not json` and a key `bogus` fail with `Invalid`; `test_x` under R-001 and R-002 fails with `TestMappedTwice { test: test_x, first: R-001, second: R-002 }`.

### R-011 Revision mismatch
When the spec check compares a spec with its test map, it shall report `revision_mismatch` as `(spec revision, map revision)` when the two differ, and `None` when they match.
Done when: a spec at r4 with a map at r3 reports `Some((4, 3))` and a spec at r3 reports `None`.

### R-012 Untested requirements
When the spec check compares a spec with its test map, it shall list in `untested`, in spec order, every requirement that has no mapped test.
Done when: a spec ordered R-005, R-001, R-004, R-002 with tests mapped for R-001 and R-002 reports `untested` as R-005, R-004.

### R-013 Unknown requirement IDs
When the spec check compares a spec with its test map, it shall list in `unknown` every requirement ID the map names that the spec does not define.
Done when: a spec with only R-002 and a map naming R-001 and R-002 reports `unknown` as R-001.

### R-014 Missing goal and constraints
When the spec check reads a spec with no goal, it shall set `missing_goal`, and when the spec has no constraint, it shall set `missing_constraints`.
Done when: a spec with no goal and no constraints reports both flags true.

### R-015 Spec readiness
The spec check report shall be ready only when there is no revision mismatch, no untested requirement, no unknown ID, a goal and at least one constraint.
Done when: a matching spec and map is ready, and each of a revision mismatch, an untested requirement, an unknown ID, a missing goal and a missing constraint list on its own makes it not ready.

### R-016 Requirement coverage
When the system computes requirement coverage from a spec, its test map and a test run, it shall count a requirement as covered only when every test mapped to it passed,
list covered and uncovered requirements in spec order, counting a requirement with no mapped test as uncovered,
and report the ratio covered / (covered + uncovered), or 0.0 for a spec with no requirements.
Done when: with R-001's two tests passing and R-002's test failing, coverage of R-001..R-003 is covered [R-001], uncovered [R-002, R-003], ratio 1/3; a skipped or missing test leaves R-001 uncovered; an empty spec has ratio 0.0.

### R-017 Test results
The system shall keep one outcome per test name in a test run, failing with `ResultsError::DuplicateTest` when a name is recorded twice,
shall count only `Passed` as passing (failed, skipped and absent tests do not pass), shall list the failed tests in ascending order, and shall count every recorded result.
Done when: recording `test_a` twice fails with `DuplicateTest(test_a)`; of a run with test_c failed, test_a passed, test_b skipped and test_d failed, only test_a passes, an unknown test does not pass, `failing()` is [test_c, test_d], `len()` is 4 and test_b's outcome is `Skipped`.

### R-018 JUnit reports
When the system parses a JUnit XML report, it shall record each `<testcase name=..>` as one result: `Failed` with its `message` attribute for a `<failure>` or `<error>` child, `Skipped` for a `<skipped>` child, and `Passed` otherwise;
it shall accept a `<testsuites>` root or a bare `<testsuite>` root, and if the input is not a JUnit report it shall fail with `ResultsError::BadReport`.
Done when: a pytest report with four cases gives one passed, one `Failed` with message "assert 1 == 0", one failed from `<error>` and one skipped; a bare `<testsuite>` with one case gives one pass; "hello" and `<html><body/></html>` fail with `BadReport`.

### R-020 Test and test-config files
The path policy shall classify a project-relative path as `TestConfig` when it matches `**/conftest.py`, `**/pytest.ini`, `**/tox.ini`, `**/setup.cfg`, `**/jest.config.*`, `rizzcode/tests.map.json` or `rizzcode/tests.lock.json`,
and otherwise as `Test` when it matches `rizzcode/tests/**`, `tests/**`, `**/tests/**`, `**/test_*.py`, `**/*_test.py`, `**/*_test.go`, `**/*.test.ts` or `**/*.spec.js`; test config is checked before test.
Done when: `rizzcode/tests/test_cli.py`, `rizzcode/tests/fixtures/input.txt`, `tests/test_x.py`, `src/pkg/tests/helpers.py`, `pkg/foo_test.py`, `test_top.py`, `web/app.test.ts`, `web/app.spec.js` and `go/thing_test.go` are `Test`; `conftest.py`, `rizzcode/tests/conftest.py`, `pytest.ini`, `tox.ini`, `setup.cfg`, `jest.config.js`, `rizzcode/tests.map.json` and `rizzcode/tests.lock.json` are `TestConfig`.

### R-021 Plan and annotation files
The path policy shall classify `rizzcode/spec/**`, `rizzcode/notes/**`, `rizzcode/research/**`, `rizzcode/diagrams/**` and `rizzcode/tasks.json` as `Plan`, and `rizzcode/annotations/**` as `Annotation`, ahead of the metadata rule in R-022.
Done when: `rizzcode/spec/master-spec.md`, `rizzcode/notes/ideas.md`, `rizzcode/research/objectives.md`, `rizzcode/diagrams/system.mmd` and `rizzcode/tasks.json` are `Plan` and `rizzcode/annotations/wc.py.md` is `Annotation`.

### R-022 Other metadata
The path policy shall classify any other path under `rizzcode/`, `.rizzcode/` or `.git/`, and any `*.md` file, as `Other`.
Done when: `.rizzcode/router.json`, `rizzcode/log/run-1.jsonl`, `rizzcode/memory/topic.md`, `.git/config`, `README.md`, `docs/guide.md` and `CHANGELOG.md` are `Other`.

### R-023 Source files
The path policy shall classify every path that matches none of the rules in R-020..R-022 as `Source`.
Done when: `wc.py`, `src/app/main.rs`, `pyproject.toml`, `Cargo.toml`, `web/app.ts` and `testing_utils.py` are `Source`.

### R-024 Backslash separators
When a path contains `\`, the path policy shall treat each `\` as `/` before classifying it.
Done when: `rizzcode\tests\test_a.py` is `Test` and `rizzcode\spec\master-spec.md` is `Plan`.

### R-030 Actions allowed in every mode
In every mode (Plan, Code and Review), the mode policy shall allow reading a file, running the tests and asking the user.
Done when: `Read`, `RunTests` and `Ask` are allowed in Plan, Code and Review.

### R-031 Plan mode
While in Plan mode, the mode policy shall allow writes to plan, test and test-config files,
and shall refuse a write or delete of a source file, and any command execution, with `Refusal::ModeForbids` naming the Plan mode.
Done when: writes to `rizzcode/spec/master-spec.md`, `rizzcode/diagrams/a.mmd`, `rizzcode/tests/test_wc.py`, `rizzcode/tests.map.json` and `rizzcode/tasks.json` are allowed; writing `wc.py`, deleting `wc.py` and `Exec { "rm -rf build" }` are refused with `ModeForbids { mode: Plan, .. }`.

### R-032 Code mode
While in Code mode, the mode policy shall allow writes, deletes and command execution.
Done when: writing `wc.py`, deleting `old.py`, `Exec` and writing `rizzcode/tests/test_new.py` are all allowed in Code mode.

### R-033 Review mode
While in Review mode, the mode policy shall allow writes only to annotation files,
and shall refuse writes to source, plan and test files, deletes and command execution with `Refusal::ModeForbids` naming the Review mode.
Done when: writing `rizzcode/annotations/wc.md` is allowed; writing `wc.py`, `rizzcode/spec/master-spec.md` or `rizzcode/tests/test_wc.py`, deleting `wc.py` and `Exec` are refused with `ModeForbids { mode: Review, .. }`.

### R-040 Task with no requirement
If a task names no requirement, then the spec gate shall refuse it with `Refusal::NoRequirement`.
Done when: a task with an empty requirement list is refused with `NoRequirement`.

### R-041 Unknown requirement
If a task names a requirement that the spec does not define, then the spec gate shall refuse it with `Refusal::UnknownRequirement` naming that ID.
Done when: a task naming R-001 and R-009, where the spec has no R-009, is refused with `UnknownRequirement { id: R-009 }`.

### R-042 Requirement without done condition
If a task names a requirement that has no `Done when:` condition, then the spec gate shall refuse it with `Refusal::NoDoneCondition` naming that ID.
Done when: a task naming R-002, which has no done condition, is refused with `NoDoneCondition { id: R-002 }`.

### R-043 Requirement without tests
If a task names a requirement that has no mapped test, then the spec gate shall refuse it with `Refusal::NoTests` naming that ID.
Done when: a task naming R-003, which has no mapped test, is refused with `NoTests { id: R-003 }`.

### R-044 Spec readiness at the gate
If the spec has no goal or no constraint, then the spec gate shall refuse every task with `Refusal::SpecNotReady`,
and when the spec is ready and every requirement the task names is defined, has a done condition and has tests, the spec gate shall allow the task.
Done when: a task naming R-001 is refused with `SpecNotReady` when the goal is removed and when the constraints are cleared, and is allowed against the full spec even though other requirements in that spec lack a done condition or tests.

### R-045 Red gate
The red gate shall refuse a write to a source file with `Refusal::NoRedTest` until one of the task's own tests has been seen `Failed` in a test run of this run,
and once that has happened it shall allow source writes for the rest of the run.
Done when: before any run and after a run where only a non-task test fails, writing `wc.py` is refused with `NoRedTest`; after a run where `test_r001_a` fails, red is observed and the write is allowed, and it stays allowed after a later run where that test passes.

### R-046 Red gate ignores non-source files
The red gate shall allow writes to every file that is not a source file, whether or not red has been observed.
Done when: before red, writes to `rizzcode/tests/test_wc.py`, `rizzcode/spec/master-spec.md`, `README.md` and `rizzcode/annotations/a.md` are allowed.

### R-047 Green gate done
When every one of the task's tests and every earlier test passed in a test run, the green gate shall report the step `Done`, whatever other tests did.
Done when: with `test_new` (task) and `test_old` (earlier) passing and `test_unrelated` failing, the verdict is `Done`.

### R-048 Green gate not done
When any task test or earlier test did not pass, the green gate shall report `NotDone` with `failing`, the tests that ran and did not pass (failed or skipped), and `missing`, the tests with no result, each in ascending order.
Done when: task tests [test_b, test_s, test_a] and earlier tests [test_old, test_gone], with test_b and test_old failed, test_s skipped and the others absent, give `NotDone { failing: [test_b, test_old, test_s], missing: [test_a, test_gone] }`.

### R-049 Refusal text
The system shall give every refusal a display text that names what was refused: the requirement ID for `NoTests`, `NoDoneCondition` and `UnknownRequirement`, the words "failing test" for `NoRedTest`, the path for `TestProtected` and `OutsideRoot`, the marker for `SkipMarker`, and the mode ID for `ModeForbids`.
Done when: the texts contain "R-003", "R-002", "R-009", "failing test", "rizzcode/tests/test_wc.py", "@pytest.mark.skip", "plan" and "../x" for the corresponding refusals.

### R-050 Gate stack order
When the gate stack checks a planned action, it shall apply the mode policy first, then for a write the lock guard (R-215) and the test guard, then the red gate, and shall return the first refusal, or allow the action when none refuses.
Done when: in Review mode a write to the locked `rizzcode/tests/test_wc.py` is refused with `ModeForbids`; in Code mode it is refused with `TestProtected`, a write to `wc.py` is refused with `NoRedTest`, a read of `wc.py` is allowed, a new `rizzcode/tests/test_new.py` is refused with `TestNotApproved` and allowed once that path is approved, and after a task test fails the write to `wc.py` is allowed.

### R-051 Test lock snapshot
When the system snapshots the test lock of a project, it shall record the spec revision and, for every test and test-config file under the root, its root-relative path with `/` separators mapped to the lowercase hex SHA-256 of its bytes,
skipping `target/`, `node_modules/`, `.venv/`, anything `.gitignore` ignores and the lock file itself,
and the lock shall round-trip through JSON with the fields `specRevision` and `files`.
Done when: the snapshot at revision 4 holds exactly `rizzcode/tests.map.json`, `rizzcode/tests/conftest.py` and `rizzcode/tests/test_wc.py`, with "hello\n" hashed as `5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03`, and none of the copies under `build/` (gitignored), `node_modules/`, `.venv/` or `target/`; `rizzcode/tests.lock.json` is never included; the JSON has `specRevision` 2 and a `files` object and parses back to the same lock.

### R-052 Test lock verification
When the system verifies a test lock against the files on disk, it shall report locked files whose hash changed as `modified`, locked files now missing as `deleted` and test or test-config files not in the lock as `added`, each ascending, and shall ignore source files.
Done when: an unchanged project verifies clean; after editing `rizzcode/tests/test_wc.py`, deleting `rizzcode/tests/conftest.py`, adding `rizzcode/tests/test_new.py` and editing `wc.py`, the diff is modified [test_wc.py], deleted [conftest.py], added [test_new.py] and not clean.

### R-053 Locked tests are protected
If an edit would create, modify or delete a file in the test lock, then the test guard shall refuse it with `Refusal::TestProtected` naming the path.
Done when: modifying, deleting or re-creating `rizzcode/tests/test_wc.py`, and modifying `rizzcode/tests/conftest.py`, are each refused with `TestProtected` naming that path.

### R-054 Approved test changes
When a locked path has been approved through the change flow, the test guard shall allow that path to change and shall keep protecting every other locked path.
Done when: after approving `rizzcode/tests/test_wc.py`, modifying it is allowed while deleting `rizzcode/tests/conftest.py` is still refused with `TestProtected`.

### R-055 Skip markers in new tests
The system shall find skip markers in text by plain substring match against the `SKIP_MARKERS` list, which includes `#[ignore`, `@pytest.mark.skip`, `@pytest.mark.xfail` and `.only(`, returning the markers found in list order,
and if a new test file's content holds a skip marker, then the test guard shall refuse it with `Refusal::SkipMarker` naming the path and the marker, whether or not the path is approved.
Done when: plain test code has no markers; `@pytest.mark.xfail` above `@pytest.mark.skip(reason='x')` gives [`@pytest.mark.skip`, `@pytest.mark.xfail`]; `#[ignore]` gives [`#[ignore`]; `it.only(` gives [`.only(`]; creating `rizzcode/tests/test_new.py` with `@pytest.mark.skip` is refused with `SkipMarker { marker: "@pytest.mark.skip" }` before and after the path is approved, and once it is approved, creating it without a marker is allowed.

### R-056 Guard ignores non-test files
The test guard shall allow every create, modify and delete of a file that is neither a test nor a test-config file, even when its content holds a skip marker.
Done when: create, modify and delete of `wc.py` with the content `@pytest.mark.skip`, and of `rizzcode/spec/master-spec.md`, are all allowed.

### R-057 New test files need approval
If an edit would create a test or test-config file that is not in the test lock and whose path has not been approved through the change flow, then the test guard shall refuse it with `Refusal::TestNotApproved` naming the path, in every mode, and the refusal's display text shall name the path and say that a new test needs the user's approval.
Done when: creating `rizzcode/tests/test_new.py` and `pkg/conftest.py` without a marker is each refused with `TestNotApproved` naming that path, and its text contains the path and "approv"; after approving `rizzcode/tests/test_new.py`, creating it is allowed while creating `pkg/conftest.py` is still refused.

### R-060 Complete change proposals
If a change proposal's reason, spec diff or test diff is empty or only whitespace, then the change flow shall refuse it with `ChangeError::MissingReason`, `MissingSpecDiff` or `MissingTestDiff` respectively.
Done when: a reason of "  " gives `MissingReason`, an empty spec diff gives `MissingSpecDiff`, a test diff of "\n" gives `MissingTestDiff`, and a full proposal is accepted.

### R-061 Approval status
The change flow shall start a proposal as `AwaitingApproval`, move it to `SpecApproved` or `TestsApproved` after the first approval and to `Approved` after both, in either order.
Done when: approving the spec then the tests goes AwaitingApproval, SpecApproved, Approved, and approving the tests then the spec goes TestsApproved, Approved.

### R-062 Code waits for both approvals
The change flow shall allow code to change only once both the spec diff and the test diff are approved.
Done when: `may_change_code()` is false before any approval and after the spec approval alone, and true after both.

### R-063 Applying a change
When an approved change is applied at spec revision N, the change flow shall return a version log entry from N to N+1 carrying the reason and both diffs, and shall mark the change `Applied`;
if the change is not yet approved it shall fail with `ChangeError::NotApproved`, and if it was already applied it shall fail with `ChangeError::AlreadyApplied`.
Done when: applying before approval fails with `NotApproved`; after both approvals applying at 3 gives an entry from 3 to 4 with the proposal's reason, spec diff and test diff and status `Applied`; applying again fails with `AlreadyApplied`.

### R-064 Version log entry
When a version log entry is written as Markdown, the system shall start it with the line `## r<from> -> r<to>: <reason>`, followed by a `diff` fenced block holding the spec diff and then a `diff` fenced block holding the test diff.
Done when: the entry for 3 to 4 starts with "## r3 -> r4: Count characters too\n" and contains a ```` ```diff ```` block with the spec diff before one with the test diff.

### R-070 Start and terminal states
The run machine shall start `Idle` and move to `Gating` on `Start`, and shall treat `Refused`, `TaskDone` and `Stopped` as terminal and `Idle`, `Gating`, `Red`, `Green` and `Checkpointing` as live.
Done when: a new machine is `Idle`, `Start` gives `Gating`, `is_terminal()` is true for TaskDone, Stopped and Refused and false for the five live states.

### R-071 Gate decision
While `Gating`, when the spec gate refuses, the run machine shall move to `Refused` with that refusal, and when it allows, to `Red`.
Done when: `Gate(Refuse(NoRequirement))` gives `Refused { NoRequirement }` and `Gate(Allow)` gives `Red`.

### R-072 From red
While `Red`, when a test run shows a task test failing the run machine shall move to `Green`, when the task tests and earlier tests all pass it shall stop with `StopReason::TestsPassedBeforeCode` naming the task tests in ascending order,
and when the task tests pass but an earlier test fails it shall stay `Red`.
Done when: a run with the task test passing and the earlier test failing stays `Red`; a run with the task test failing gives `Green`; from `Red`, a run with both passing gives `Stopped { TestsPassedBeforeCode { tests: [test_task] } }`.

### R-073 From green to done
While `Green`, when a test run shows the task tests and earlier tests all passing the run machine shall move to `Checkpointing`, and otherwise stay `Green`;
while `Checkpointing`, a stable checkpoint shall move it to `TaskDone` and an unstable one back to `Green`, and an unstable checkpoint in `Red` or `Green` shall leave the state unchanged.
Done when: in `Green`, an earlier test failing keeps `Green`, all passing gives `Checkpointing`, and `Checkpointed { stable: true }` gives `TaskDone`; `Checkpointed { stable: false }` leaves `Green` as `Green` and `Red` as `Red` and turns `Checkpointing` into `Green`.

### R-074 A test that keeps failing
If one task test fails in `max_consecutive_failures` consecutive test runs after red was observed, then the run machine shall stop with `StopReason::TestKeepsFailing` naming that test and the number of attempts;
the run that first observed red shall not count, and a run in which the task test passes shall reset the count.
Done when: with a limit of 3, the red run plus two failing runs stay `Green` and a third failing run gives `Stopped { TestKeepsFailing { test: test_task, attempts: 3 } }`; two failures, a pass, then two failures stays `Green`.

### R-075 Step limit
When a model step finishes, the run machine shall count it, and when the count reaches `max_steps` it shall stop with `StopReason::MaxSteps`.
Done when: with `max_steps` 2, one `StepTaken` in `Red` leaves `Red` with `steps()` 1 and a second gives `Stopped { MaxSteps }`.

### R-076 Cancel
When a run is cancelled in any live state, including while awaiting the user, the run machine shall stop with `StopReason::Cancelled`.
Done when: `Cancel` from `Idle`, `Red`, `Green` and `AwaitingUser` gives `Stopped { Cancelled }`.

### R-077 Questions pause the run
When a question is asked, the run machine shall move to `AwaitingUser` remembering the current state, and when it is answered shall return to that state;
if an answer arrives while no question is pending, then it shall reject the event.
Done when: from `Green`, `QuestionAsked` gives `AwaitingUser { resume: Green }`, `QuestionAnswered` gives `Green`, and a second `QuestionAnswered` is an error.

### R-078 Invalid events
If an event is not valid in the current state, then the run machine shall return a `TransitionError` and leave the state unchanged.
Done when: a test run in `Idle`, `StepTaken` or `Start` in `Gating`, and `Cancel`, `StepTaken` or `Start` in `TaskDone` are errors and the state stays `Idle`, `Gating` and `TaskDone`.

### R-079 Run limits are per project
The run machine shall take `max_steps` and `max_consecutive_failures` from the project's `.rizzcode/project.json`, defaulting to 40 and 3.
Done when: a project with no `project.json` runs with `max_steps` 40 and `max_consecutive_failures` 3, and one with `{"max_steps": 2}` stops a run that only lists directories after exactly 2 model calls (R-090).

### R-080 Refused tasks never reach the model
If the spec gate refuses the task, then the agent loop shall return `RunOutcome::Refused` with that refusal and emit `GateRefused` with no call ID, without asking the model.
Done when: running T-003, whose R-003 has no tests, returns `Refused { NoTests { id: R-003 } }`, the model is called 0 times and the events include `GateRefused { call_id: None, refusal: NoTests { id: R-003 } }`.

### R-081 Unknown task
If the task ID is not in the task list, then the agent loop shall fail with `LoopError::UnknownTask` naming it.
Done when: running T-404 fails with `UnknownTask(T-404)`.

### R-082 First prompt
When a run starts, the agent loop shall send the routed model a request whose first message is a system message containing each of the task's requirement IDs, their text and their mapped test names, and shall offer the tools `run_tests`, `read_file`, `write_file` and `list_dir`.
Done when: the first request uses model "fake-model", its first message has role System and contains "R-001", R-001's text and `test_r001_counts`, and its tools include the four tool names.

### R-083 Refused tool calls
If the gate stack refuses an action of a tool call, then the agent loop shall not run the tool, shall answer the call with a tool message containing the refusal text, and shall emit `GateRefused` with that call ID and no successful `ToolResult` for it.
Done when: a `write_file` of `wc.py` before red leaves `wc.py` absent, the model receives exactly one tool message for that call containing the `NoRedTest` text, and the events include `GateRefused { call_id: Some("c1"), refusal: NoRedTest }` and no `ToolResult { ok: true }` for c1.

### R-084 The loop runs the tests
When the model calls `run_tests`, the agent loop shall run the project's tests through the test runner, answer the call with the results naming the failing tests, and emit `TestsRan` with the passed and failed counts and the failing tests.
Done when: after a `run_tests` call the test runner ran at least once, the tool reply mentions `test_r001_counts` and the events include `TestsRan { passed: 0, failed: 1, failing: [test_r001_counts] }`.

### R-085 Happy path
When the green gate reports the task done and the drift check finds nothing (R-095), the agent loop shall write a stable checkpoint, stop asking the model and return `RunOutcome::TaskDone` with that checkpoint, every earlier checkpoint of the run being unstable.
Done when: the script run tests (red), write `wc.py`, run tests (green) returns `TaskDone` with a stable checkpoint, `wc.py` holds the written code, the tests ran twice, the model was called 3 times, and only the last checkpoint is stable.

### R-086 Checkpoint every step
The agent loop shall write a checkpoint at the start of a run and after every model step, and one more, the stable one, when a task finishes, each recording the model name, the latest test run as `(passed, total)` and the chat so far as a JSON array of messages, the run-start checkpoint being unstable.
Done when: on the happy path the number of checkpoints is the number of model calls plus two, the first is unstable, and the last records model "fake-model", tests `(1, 1)` and a non-empty chat array.

### R-087 Events trace the run
While a run proceeds, the agent loop shall emit `RunStarted` (run, task, mode) first and `RunFinished` last, a `Reasoning` event for the model's reasoning, a `ToolCall` before the matching `ToolResult` (with its outcome and the files it touched), and a `Checkpointed` event for each checkpoint.
Done when: on the happy path the first event is `RunStarted { run-1, T-001, Code }`, the last is `RunFinished`, `Reasoning { "thinking about run_tests" }` appears, `ToolCall` c2 `write_file` precedes `ToolResult` c2 with `ok: true` and files touched [`wc.py`], and a `Checkpointed { stable: true }` appears.

### R-088 Unknown tools
If the model calls a tool that is not registered, then the agent loop shall not run anything, shall answer the call with a tool message saying "unknown tool", and shall emit a `ToolResult` with `ok: false`.
Done when: a call to `rm_rf` gets a tool reply containing "unknown tool" and a `ToolResult { call_id: "c1", ok: false }` event.

### R-089 Stop when a test keeps failing
If a task test keeps failing for `max_consecutive_failures` test runs after red, then the agent loop shall stop with `StopReason::TestKeepsFailing` and write no stable checkpoint.
Done when: with a limit of 2, a red run followed by two failing runs returns `Stopped { TestKeepsFailing { test: test_r001_counts, attempts: 2 } }` and no checkpoint is stable.

### R-090 Step limit in the loop
If a run reaches `max_steps` model steps without finishing, then the agent loop shall stop with `StopReason::MaxSteps`.
Done when: with `max_steps` 10 and a model that only lists directories, the run returns `Stopped { MaxSteps }` after exactly 10 model calls.

### R-091 Cancellation
If the run's cancellation token is cancelled, then the agent loop shall stop with `StopReason::Cancelled` before asking the model for another step.
Done when: a run started with an already cancelled token returns `Stopped { Cancelled }` and the model is never called.

### R-092 Earlier tasks stay green
The agent loop shall finish a task only when the tests of the tasks already done pass as well as the task's own tests.
Done when: running T-002 with T-001 done, a run where T-002's test passes but T-001's fails does not finish the task, the run where both pass does, exactly one checkpoint is stable and it is the last, and the model was called 5 times.

### R-093 Plain replies
When the model replies without tool calls, the agent loop shall run the tests itself; if the task is then green it shall finish with `TaskDone`, and otherwise it shall send the model a user message naming the tests that still fail and continue.
Done when: run tests, write, then a plain "I think it's done" finishes `TaskDone` after 2 test runs and 3 model calls; when the tests still fail after a plain "done", the fourth request carries a user message naming `test_r001_counts` and the run later finishes `TaskDone`.

### R-094 Review mode in the loop
While running in Review mode, the agent loop shall refuse source writes with `Refusal::ModeForbids` naming the Review mode and shall not write the file.
Done when: a `write_file` of `wc.py` in Review mode leaves `wc.py` absent and emits `GateRefused { call_id: Some("c2"), refusal: ModeForbids { mode: Review, .. } }`.

### R-095 Drift check
When a task turns green, the agent loop shall write that step's checkpoint as unstable, ask the checkpointer for the diff from the run-start checkpoint to it, and pass the task's requirements and that diff to the drift checker once;
when the drift checker returns no flag it shall write a stable checkpoint and finish the task, and when it returns flags it shall emit `DriftFlagged` for each, write no stable checkpoint and stop with `StopReason::Drift` carrying the flags.
Done when: with no flag the run returns `TaskDone`, the diff asked for is from `cp-1` to the checkpoint just before the stable one, and the drift checker was called once with [R-001] and a diff containing "+def count(s):"; with one flag on `wc.py` the run returns `Stopped { Drift { flags: [{ path: "wc.py", reason: "prints debug output" }] } }`, no checkpoint is stable, and `DriftFlagged { path: "wc.py", reason: "prints debug output" }` is emitted.

### R-096 Model drift checker
When the model drift checker checks a diff, it shall send the routed model the requirement texts and the diff with no tools offered, and read its reply as `{"flags": [{"path", "reason"}]}`;
if the reply is not that JSON, then it shall return one flag with path `*` whose reason says the check was inconclusive.
Done when: a JSON reply gives the flag on `wc.py` with its reason, the request contains R-001's text and the diff line and offers no tools; the reply "Looks fine to me!" gives exactly one flag with path `*` and a reason containing "inconclusive".

### R-097 Locked tests in the loop
If the model tries to write a locked test file, then the agent loop shall refuse it with `Refusal::TestProtected` naming the path, leave the file unchanged and emit `GateRefused` with the call ID.
Done when: with a lock, a `write_file` of `rizzcode/tests/test_wc.py` leaves its content unchanged and emits `GateRefused { call_id: Some("c2"), refusal: TestProtected { path: rizzcode/tests/test_wc.py } }`.

### R-098 Tests are locked at run start
When a project has no test lock, the agent loop shall snapshot the existing test and test-config files at the start of the run and protect them as locked tests for the run, and shall emit `RunEvent::Warning` saying that there is no test lock and that the user should review the tests and run `rizzd tests lock`.
Done when: without `rizzcode/tests.lock.json`, the same write to `rizzcode/tests/test_wc.py` is refused with `TestProtected`, the file is unchanged, the `GateRefused` event is emitted, and a `Warning` whose text contains "no test lock" and "rizzd tests lock" is emitted before the first `ToolCall`; with a lock no `Warning` is emitted.

### R-099 Model errors
If the model provider returns an error, then the agent loop shall stop the run with `StopReason::ModelError` whose message contains the provider's error text.
Done when: a `Transport("connection refused")` error returns `Stopped { ModelError { message } }` with "connection refused" in the message.

### R-218 Tests that pass before any code
If the task's tests and the earlier tests all pass in a test run before any of the task's tests was seen failing, then the agent loop shall stop with `StopReason::TestsPassedBeforeCode` naming the task's tests, write no stable checkpoint and not call the drift checker, whether the tests ran on the model's `run_tests` call or after a plain reply.
Done when: a `run_tests` call whose run has `test_r001_counts` passing returns `Stopped { TestsPassedBeforeCode { tests: [test_r001_counts] } }` after one model call, with no stable checkpoint and no drift check; a plain "done" as the first reply with the same results returns the same outcome.

### R-219 Spec cross-check in the loop
When a Code-mode run passes the spec gate, the agent loop shall pass the task's requirements and the spec's other requirements, in spec order, to the spec cross-checker once before asking the model for a step, and emit `SpecConflict { requirement, with, reason, contradiction }` for each conflict it returns;
a conflict that is not a contradiction shall not stop the run, and a contradiction shall stop it with `StopReason::SpecContradiction` carrying the contradictions before any model step, unless the project's question store holds an answered `spec_conflict` question for the task whose answer is "Keep the spec as it is and build the task" (R-225), in which case contradictions are reported like other conflicts; Plan and Review runs skip the check.
Done when: with a warning on R-001 against R-002 the happy path still ends `TaskDone`, `SpecConflict { requirement: R-001, with: R-002, contradiction: false, .. }` is emitted, and the checker was called once with [R-001] and [R-002, R-003]; with a contradiction the run returns `Stopped { SpecContradiction { .. } }` and the model is never called; with that contradiction and an answered "Keep the spec as it is and build the task" question for T-001 the run ends `TaskDone`; a Review run does not call the checker.

### R-220 Model spec cross-checker
When the model spec cross-checker checks a task's requirements, it shall send the Plan route the task's requirements and the other requirements (ID, title, text and done condition) with no tools offered, and read its reply as `{"conflicts": [{"requirement", "with", "reason", "contradiction"}]}`, where an object without `conflicts` means no conflict;
if the reply is not a JSON object, then it shall return one conflict that is not a contradiction, with `with` empty, whose reason says the check was inconclusive.
Done when: a reply naming a contradiction between R-001 and R-002 gives exactly that conflict; the request contains R-001's and R-002's text and offers no tools; the reply `{"flags": []}` gives no conflict; "Looks fine!" gives one conflict, not a contradiction, whose reason contains "inconclusive".

### R-100 File tools
The tool registry built with the file tools shall hold `list_dir`, `read_file` and `write_file`, listed by name in ascending order, with `read_file` and `list_dir` having the `Read` effect and `write_file` the `Write` effect,
each declaring an object input schema that requires `path`; each tool shall declare the actions a call would take, and if a required argument is missing, then it shall fail with `ToolError::InvalidArgs`.
Done when: the spec names are [list_dir, read_file, write_file] with those effects and each schema is of type object with `path` required; `write_file {path: "src/a.py", content}` declares [Write `src/a.py`], `read_file {path: "a.py"}` declares [Read `a.py`], and `write_file` without `path` or without `content` fails with `InvalidArgs`.

### R-101 Paths stay inside the root
When the system resolves a model-supplied path, it shall return the absolute path inside the project root, normalizing `..` that stays inside,
and if the path is absolute (even inside the root), leaves the root through `..`, or passes through a link pointing outside the root, then it shall fail with `ToolError::OutsideRoot`.
Done when: `a/b.txt` resolves to `<root>/a/b.txt` and `a/../b.txt` to `<root>/b.txt`; `../x`, `a/../../x`, `/etc/passwd`, `C:\Windows\win.ini`, `\\server\share\x` and the absolute path of `<root>/a.txt` fail with `OutsideRoot`; `escape/secret.txt`, where `escape` is a symlink (Unix) or junction (Windows) to another directory, fails with `OutsideRoot`.

### R-102 Read and list
When `read_file` is called, the system shall return the file's text with no files touched, and when `list_dir` is called it shall return the directory's entries one per line in ascending order with directories suffixed `/`;
if the file is missing the call shall fail with `ToolError::Io`, and if the path leaves the root with `ToolError::OutsideRoot`.
Done when: reading `src/b.py` returns "print('b')\n" with no files touched; listing `src` returns the lines `a.py`, `b.py`, `sub/`; reading `nope.py` fails with `Io` and `../x` with `OutsideRoot`.

### R-103 Write
When `write_file` is called, the system shall create or replace the file with the given content, creating missing parent directories, and report the root-relative path as the one file touched.
Done when: writing `pkg/deep/wc.py` creates it with "x = 1\n" and reports [`pkg/deep/wc.py`], and writing it again replaces the content with "x = 2\n" and reports the same path.

### R-104 Unique tool names
If a tool is registered under a name already in the registry, then the registry shall refuse it with `DuplicateTool` naming it and keep the first tool; looking up an unregistered name shall give nothing.
Done when: registering `ReadFileTool` twice fails the second time with `DuplicateTool("read_file")`, `read_file` is still found and `write_file` is not.

### R-110 Command test runner
When the command test runner runs, it shall start the configured program with its arguments in the project root, replacing each `{junit}` argument with the path of a fresh temporary file,
and read that file as a JUnit report after the command exits; a non-zero exit with a report shall not be an error.
Done when: a command that writes a report with one passing and one failing (message "boom") test and exits 1 returns those results; a command that checks for `marker.txt` in its working directory reports `test_here`.

### R-111 Test runner errors
If the test command writes no report, then the command test runner shall fail with `TestRunError::NoReport` carrying the exit code and stderr, and if the program cannot be started, then with `TestRunError::Spawn`.
Done when: a command that writes "collection error" to stderr and exits 4 fails with `NoReport { exit_code: Some(4) }` whose stderr contains "collection error"; the program `rizzd-no-such-program-xyz` fails with `Spawn`.

### R-112 Loading a project
When the system loads a project, it shall read `rizzcode/spec/master-spec.md` (keeping its text and its parsed form), `rizzcode/tests.map.json` and `rizzcode/tasks.json`, and the optional `.rizzcode/project.json` and `rizzcode/tests.lock.json`,
using the default config for a missing config file or field and no lock for a missing lock;
if a required file is missing it shall fail with `ProjectError::Missing` naming it, if the spec does not parse with `ProjectError::Spec`, and if a file is not valid JSON with `ProjectError::Invalid`.
Done when: a project with spec r2, a map and three tasks loads with that root, revision, spec text, mapped tests, three tasks, the default config and no lock; `{"max_steps": 7}` gives `max_steps` 7 with the default `max_consecutive_failures`, and a lock with one file loads; a missing spec gives `Missing` ending in `rizzcode/spec/master-spec.md`, a spec with no revision gives `Spec`, and `[oops` as tasks gives `Invalid`.

### R-113 Task list
The system shall read `rizzcode/tasks.json` as `{"tasks": [...]}` where `status` defaults to `todo` and `depends_on` to empty, shall write the list back so that it reads the same, shall set a task's status,
and if no task has the given ID, then setting its status shall fail with `ProjectError::UnknownTask`; saving the project shall persist the task list to `rizzcode/tasks.json`.
Done when: T-001 reads as `todo` with no dependencies; after setting it `done` the list round-trips through JSON unchanged; setting T-404 fails with `UnknownTask`; a status saved with `save_tasks` is read back by a fresh load.

### R-114 Next ready task
The system shall pick as the next ready task the first `todo` task, in file order, whose dependencies are all `done`, or none when there is no such task.
Done when: T-001 is next; with T-001 in progress nothing is ready (T-002 waits for it); with T-001 done T-002 is next; with T-002 also done nothing is ready (T-003 is already done).

### R-120 Answering a question
When the interactive broker asks a question, it shall show an `Original` card with the question's ID, text and options, and when the user answers with text it shall return `Answer::Given` with the question ID and that text.
Done when: answering "Postgres" returns `Given { question_id: "Q-1", text: "Postgres" }` after one `Original` card showing "Which database?" with options SQLite and Postgres.

### R-121 Picking an option
When the user picks an option by index, the interactive broker shall answer with the text of that option on the shown card,
and if the index is out of range, then it shall show the same card again with a notice giving the index and the number of options (R-229).
Done when: picking 1 on the original card answers "Postgres"; picking 5 shows the `Original` card again with a notice containing "5" and "2", and then picking 1 answers "Postgres".

### R-122 Rephrase
When the user asks for a rephrase, the interactive broker shall show a `Rephrased` card with the clarifier's rewording of the question, keeping the question ID.
Done when: after Rephrase the second card is `Rephrased` with the text "In other words: Which database?" and question ID "Q-1".

### R-123 Help me flesh this out
When the user asks to flesh the question out, the interactive broker shall show a `FleshedOut` card with at most the first three of the clarifier's options, whose labels are the card's pickable options;
if the clarifier offers fewer than two options, then it shall show the `Original` card again.
Done when: with four options offered, the card holds the first three, its options are SQLite, Postgres and Files, and picking 2 answers "Files"; with one option offered, the next card is `Original`.

### R-124 Let AI decide
When the user lets the AI decide, the interactive broker shall show a `ConfirmAiPick` card with the clarifier's pick and reason, and when the user confirms it shall return `Answer::Decided` with the question ID, pick and reason.
Done when: Let AI decide then Confirm returns `Decided { question_id: "Q-1", pick: "SQLite", reason: "one file, no server" }` and the second card is `ConfirmAiPick` with that pick.

### R-125 Rejecting the AI pick
When the user rejects the AI's pick, the interactive broker shall show the `Original` card again.
Done when: Let AI decide, Reject, then answering "Postgres" returns that answer, and the third card is `Original`.

### R-126 Round limit
If the user has not answered after `max_rounds` cards, then the interactive broker shall fail with `QuestionError::TooManyRounds` giving the limit.
Done when: with `max_rounds` 3 and a user who always asks to rephrase, the broker fails with `TooManyRounds(3)` after exactly 3 cards.

### R-127 Questions are logged
When the interactive broker handles a question, it shall emit one `Question` event with the question ID and original text and one `Answered` event with the final answer, and no other events.
Done when: a rephrase round then the answer "Postgres" emits exactly `Question { id: "Q-1", text: "Which database?" }` and `Answered { id: "Q-1", answer: "Postgres" }`.

### R-128 Confirm without a pick
If the user confirms or rejects when the shown card is not an AI pick, then the interactive broker shall show the same card again with a notice saying there is no AI pick to confirm or reject.
Done when: Confirm on the original card shows the `Original` card again with a notice containing "no AI pick", and answering "Postgres" then returns that answer; Reject on the original card does the same.

### R-229 Three invalid answers in a row
If the user gives three invalid responses in a row (out-of-range picks, or Confirm or Reject on a card that is not an AI pick), then the interactive broker shall fail with the error of the third, `QuestionError::BadPick` or `QuestionError::UnexpectedResponse`; a valid response shall reset the count, and every card shown, re-shown ones included, shall count toward `max_rounds`.
Done when: picks 5, 6 and 7 on a two-option card fail with `BadPick { index: 7, len: 2 }` after exactly 3 cards; Confirm, Confirm, Reject fails with `UnexpectedResponse`; pick 5, Rephrase, pick 5, pick 5, then pick 0 answers "SQLite".

### R-129 Model clarifier
When the model clarifier rephrases, fleshes out or decides a question, it shall send the routed model a request containing the question text and read its JSON reply: `{"text"}` for a rephrase, `{"options": [{"label", "tradeoffs"}]}` for flesh-out, `{"pick", "reason"}` for a decision;
if the reply is not that JSON, then it shall fail with `QuestionError::Clarifier`.
Done when: the replies give "Where should the data live?", the two options with their tradeoffs, and the pick SQLite with reason "one file"; the plain reply "I would go with SQLite." fails with `Clarifier`; the first request contains "Which database?".

### R-130 Run log
When the system logs a run, it shall append one JSON line per event to `rizzcode/log/<run>.jsonl`, creating the folder if needed, each line holding `ts`, an RFC 3339 timestamp, and `event`, the event tagged by `type`.
Done when: run `run-7` logs to `rizzcode/log/run-7.jsonl`; three events give three lines, each with a `ts` containing "T" and a string `event.type`.

### R-131 Reading the run log
When the system reads a run log, it shall return its events oldest first, and opening an existing log shall append to it.
Done when: one event written through one handle and two through a second handle on the same run read back as the three events in order.

### R-132 New changelog
When the system adds an entry to empty changelog text, it shall produce `# Changelog`, a blank line, `## [Unreleased]`, a blank line and the entry line `- <date> <summary> (<IDs, comma-space separated>) [checkpoint <first 7 characters of the checkpoint ID>]`.
Done when: the entry 2026-12-05 "Count words" [R-001] at checkpoint `abc1234def5678` gives exactly "# Changelog\n\n## [Unreleased]\n\n- 2026-12-05 Count words (R-001) [checkpoint abc1234]\n".

### R-133 Existing changelog
When the system adds an entry to existing changelog text, it shall insert it as the first entry under `## [Unreleased]`, or add an `## [Unreleased]` section above the first release heading when there is none, keeping all other text byte for byte.
Done when: the entry for R-002 and R-010 goes above the older entry as "- 2026-12-05 Count chars (R-002, R-010) [checkpoint abc1234]" with the intro and `## [0.1.0]` section kept; a changelog with only `## [0.1.0]` gains "## [Unreleased]\n\n<entry>\n\n" just above it.

### R-134 Only stable checkpoints are promoted
When the system promotes a checkpoint into `<root>/CHANGELOG.md`, it shall write the entry only for a stable checkpoint,
and if the checkpoint is not stable, then it shall fail with `ChangelogError::NotStable` and write nothing.
Done when: promoting an unstable checkpoint fails with `NotStable` and creates no `CHANGELOG.md`; promoting a stable one writes a file containing "- 2026-12-05 Count words (R-001) [checkpoint abc1234]".

### R-135 Spec version log
When a change is applied, the system shall append its version log entry to `rizzcode/log/spec-versions.md`, creating the file if needed and keeping earlier entries first.
Done when: appending r1 to r2 "first" then r2 to r3 "second" gives a file with "## r1 -> r2: first" before "## r2 -> r3: second".

### R-136 Memory notes
The file memory store shall keep one Markdown note per topic at `rizzcode/memory/<topic>.md`, return `None` for a topic with no note, return a written note unchanged, and list topics in ascending order.
Done when: reading `decisions` first gives `None`; after writing `decisions` and `api-notes`, `decisions` reads back exactly, `rizzcode/memory/decisions.md` exists and the topics are [api-notes, decisions].

### R-137 Safe topic names
If a topic name is empty or uses any character other than ASCII letters, digits, `-` and `_`, then the file memory store shall refuse to read or write it with `MemoryError::BadTopic`.
Done when: `../x`, `a/b`, `a\b`, "" and `dot.dot` are refused with `BadTopic` for both write and read.

### R-140 Git work tree required
When the git checkpointer is opened, it shall accept only the top of a git work tree, and if the directory is not one, then it shall fail with `CheckpointError::Git`.
Done when: opening a plain directory fails with `Git` and opening a fresh repository succeeds.

### R-141 One branch per run
The git checkpointer shall keep each run's checkpoints on the branch `rizzcode/checkpoints/<run>`, each checkpoint being a commit that becomes the branch tip and whose full hex ID is the checkpoint ID.
Done when: the branch for run `run-1` is `rizzcode/checkpoints/run-1`, `refs/heads/rizzcode/checkpoints/run-1` resolves to the new checkpoint's ID, and the checkpoint records run `run-1`.

### R-142 Checkpoints leave the work tree alone
When the git checkpointer writes a checkpoint, it shall not move HEAD or the current branch, change the index or change any file in the working tree, and shall leave no `.rizzcode-checkpoint` directory behind.
Done when: with an edited tracked file, a staged new file and an untracked file, HEAD, the branch `main`, `git status --porcelain` and the edited file's content are the same after the checkpoint, and `.rizzcode-checkpoint` does not exist.

### R-143 What a checkpoint holds
When the git checkpointer writes a checkpoint, its tree shall hold the working tree as it is (tracked and untracked files, minus what `.gitignore` ignores) plus the chat state as JSON at `.rizzcode-checkpoint/chat.json`.
Done when: the checkpoint holds the edited `a.txt` and untracked `c.txt` with their current contents, does not hold the ignored `ignored/x.txt`, and `.rizzcode-checkpoint/chat.json` parses to the chat state given.

### R-144 Checkpoint metadata
The git checkpointer shall parent a run's first checkpoint on HEAD and each later one on the previous checkpoint, and shall write the commit message as the checkpoint message followed by the trailers
`Rizz-Run`, `Rizz-Stable: true|false`, `Rizz-Model`, `Rizz-Tests: <passed>/<total>` (omitted when no tests ran), `Rizz-Flag` (only when flagged) and `Rizz-Prompt` with newlines escaped as `\n`.
Done when: the first checkpoint's parent is HEAD and the second's is the first; the first message starts "first step\n" and holds `Rizz-Run: run-1`, `Rizz-Stable: true`, `Rizz-Model: qwen`, `Rizz-Tests: 2/3` and `Rizz-Prompt: count words\nin text` (backslash-n); the second holds `Rizz-Stable: false` and `Rizz-Flag: wrong` and no `Rizz-Tests:`.

### R-145 Listing checkpoints
When the git checkpointer lists a run's checkpoints, it shall return them newest first with their metadata read back (message, stability, prompt with newlines restored, tests), and only that run's checkpoints.
Done when: two checkpoints on run-1 and one on another run list as [second, first] for run-1, equal to the infos returned when they were written, with the first's message "first", stable, prompt "count words\nin text" (a real newline) and tests `(2, 3)`; an unknown run lists nothing.

### R-146 Restore a checkpoint
When the git checkpointer restores a checkpoint, it shall put the checkpoint's files back in the working tree and return its info and chat state, without moving HEAD and without leaving a `.rizzcode-checkpoint` directory.
Done when: after checkpointing `a.txt` as "v1\n" and editing it to "v2\n", restoring gives "v1\n", the chat state `["v1 chat"]` and the checkpoint's ID, with HEAD unchanged and no `.rizzcode-checkpoint`.

### R-147 Restore the last stable checkpoint
When the git checkpointer restores a run's last stable checkpoint, it shall restore that checkpoint's files and chat state, bring back files deleted since, remove files that only later checkpoints of the run hold, keep files no checkpoint holds, and return the kept files' root-relative paths in ascending order.
Done when: after a stable checkpoint, a broken edit, a new file, a deleted file and an unstable checkpoint, then a user file, restoring gives the stable checkpoint's ID and chat, `a.txt` "v1\n", `keep.txt` back, `new.txt` gone, the user's `mine.txt` kept and `kept` equal to [`mine.txt`].

### R-148 No stable checkpoint
If a run has no stable checkpoint, then restoring its last stable checkpoint shall fail with `CheckpointError::NoStableCheckpoint` naming the run and change no file.
Done when: with only an unstable checkpoint, the restore fails with `NoStableCheckpoint(run-1)` and `a.txt` still reads "v2\n".

### R-149 Diff between checkpoints
When the git checkpointer diffs two checkpoints, it shall return a unified diff of the project files between them, leaving out the chat state.
Done when: the diff between checkpoints with `a.txt` "v1" and "v2" names `a.txt`, contains "-v1" and "+v2", and does not mention `.rizzcode-checkpoint`.

### R-150 Reading router.json
When the system reads `.rizzcode/router.json`, it shall parse `cloud_opt_in` (default false), named providers with `kind` (`llama-server`, `ollama`, `openai-compatible`, `anthropic`, `openai`) and `base_url`, and routes mapping a route key to `{provider, model}`;
a table router shall load from such a file, and if the file cannot be read, then loading shall fail with `RouterError::Io`.
Done when: the sample parses with `cloud_opt_in` false, provider `laptop` of kind `ollama` and route `code` to pc / qwen4-35b-a3b-coder; a router loaded from the file routes `classify` to laptop / qwen3-4b; loading a missing file fails with `Io`.

### R-151 Route selection
When the table router selects a model for a kind of work, it shall use the route for that kind, else the `default` route, and return the provider the route names;
if neither exists, then it shall fail with `RouteError::NoRoute` naming the kind.
Done when: `code` gives pc / qwen4-35b-a3b-coder from provider "pc"; `review` falls back to default pc / qwen3.5-9b; with no `default` route, `embed` fails with `NoRoute(Embed)`.

### R-152 Cloud providers
The system shall treat `anthropic` and `openai` providers as cloud services always, an `openai-compatible` provider only when it sets `cloud: true`, and `llama-server` and `ollama` providers without `cloud: true` as local.
Done when: anthropic and openai are cloud with `cloud` false; openai-compatible is cloud with `cloud` true and local with it false; llama-server and ollama are local with `cloud` false.

### R-153 Validating router.json
If `router.json` uses a cloud provider without `"cloud_opt_in": true`, puts a key in a provider (`api_key`, or any other field ending in `key` besides `api_key_env`), uses a route key other than `classify`, `embed`, `plan`, `code`, `review`, `decide` or `default`, names an undefined provider in a route, or is not valid JSON,
then the system shall reject it with `RouterError::CloudNotOptedIn`, `SecretInConfig`, `UnknownRouteKind`, `UnknownProvider { route, provider }` or `Invalid` respectively.
Done when: an anthropic provider with `api_key_env` fails with `CloudNotOptedIn("claude")` and passes once `cloud_opt_in` is true; `api_key` and `secret_key` each fail with `SecretInConfig("claude")`; a `summarize` route fails with `UnknownRouteKind("summarize")`; a route to `desktop` fails with `UnknownProvider { route: "classify", provider: "desktop" }`; `{` fails with `Invalid`.

### R-154 Reload and fixed routing
When the table router reloads, it shall re-read its file and use the new routes, and if the file is broken, then it shall return an error and keep the old routes;
the fixed router shall send every kind of work to its one provider and model.
Done when: after the file changes the `code` model to qwen4-coder-next, reload picks it up; after the file becomes `{ broken`, reload fails and `code` still routes to qwen4-coder-next; a fixed router over provider "dummy" with model "m" gives dummy / m for all six kinds.

### R-155 Chat completions URL
The system shall build a provider's chat completions URL by dropping trailing slashes from its base URL, then appending `/chat/completions` when the base ends in `/v1` and `/v1/chat/completions` otherwise for `llama-server` and `ollama`, and always appending `/chat/completions` for other kinds.
Done when: llama-server `http://pc:8080` and `http://pc:8080/` give `http://pc:8080/v1/chat/completions`; ollama `http://laptop:11434` and `http://laptop:11434/v1/` give `http://laptop:11434/v1/chat/completions`; openai-compatible `http://box:1234/v1` and anthropic `https://api.anthropic.com/v1` append `/chat/completions`.

### R-156 OpenAI chat request
When the OpenAI-compatible provider completes a request, it shall POST to its endpoint a JSON body with `model`, `stream: false`, the messages in OpenAI form, the tools as `{"type": "function", "function": {name, description, parameters}}` and `temperature`,
sending `Authorization: Bearer <key>` only when it has a key and leaving out `tools` when there are none.
Done when: the body has model "qwen3.5-9b", `stream` false, the system message exactly `{"role": "system", "content": "You are rizzd."}`, a user message, an assistant `tool_calls` entry with id c1, type function, name read_file and `arguments` as a JSON string of `{"path": "wc.py"}`, the tool message exactly `{"role": "tool", "tool_call_id": "c1", "content": ...}`, a function tool named read_file with `parameters.required` ["path"], temperature 0.2 and header `Bearer sk-test`; with no key there is no Authorization header and with no tools no `tools` field.

### R-157 Reading the reply
When the provider reads a chat completion, it shall take the first choice's message content (empty when null), its tool calls with their `arguments` strings parsed as JSON, and the `model` the server names.
Done when: a reply with null content and one `write_file` call gives content "", model "qwen3.5-9b-q4", the call `call_9` with arguments `{"path": "wc.py", "content": "x"}` and no reasoning.

### R-158 Reasoning
When the reply message carries `reasoning_content` or `reasoning`, the provider shall return it as the response's reasoning.
Done when: `reasoning_content` "a, b, c: three words" and `reasoning` "counted" are each returned as the reasoning.

### R-159 Provider errors
If the server answers with a non-success status, then the provider shall fail with `ProviderError::Http` giving the status and body; if the reply cannot be read or a tool call's arguments are not JSON, with `BadResponse`; and if the server cannot be reached, with `Transport`.
Done when: HTTP 503 "model loading" gives `Http { status: 503, body: "model loading" }`; `{"unexpected": true}` and arguments `{not json` give `BadResponse`; `http://127.0.0.1:9` gives `Transport`.

### R-160 ACP initialize
When an ACP client sends `initialize`, the system shall answer with `protocolVersion` 1, `agentInfo.name` "rizzd" and an `agentCapabilities` object whose `loadSession` is not true.
Done when: the result has protocolVersion 1, agentInfo.name "rizzd", an agentCapabilities object and loadSession not true.

### R-161 New sessions start in Plan mode
When an ACP client sends `session/new`, the system shall open a session through the session host with the given `cwd` and answer with its `sessionId` and modes `plan`, `code` and `review`, current mode `plan`.
Done when: the result has sessionId "s-1", `modes.currentModeId` "plan" and availableModes ids [plan, code, review], and the host received cwd `/work/wc`.

### R-162 Switching mode
When an ACP client sends `session/set_mode`, the system shall switch the session's mode for later prompts, and if the mode ID is not `plan`, `code` or `review`, then it shall answer with JSON-RPC error -32602.
Done when: a prompt before and after setting `code` runs in Plan then Code mode; setting `yolo` gives error code -32602.

### R-163 Streaming a run
When an ACP client sends `session/prompt`, the system shall pass the prompt text to the session host in the session's mode and stream each run event as a `session/update` for that session:
`Reasoning` as `agent_thought_chunk`, `Message` as `agent_message_chunk`, `ToolCall` as `tool_call` (toolCallId, a title naming the tool, status `in_progress`, `rawInput` the arguments), `ToolResult` as `tool_call_update` (status `completed` or `failed`), and `GateRefused` as `agent_message_chunk` with the refusal text.
Done when: a run with reasoning, two tool calls (one ok, one failed), a gate refusal and a message gives updates agent_thought_chunk, tool_call, tool_call_update, tool_call, tool_call_update, agent_message_chunk, agent_message_chunk for session s-1, with the thought's text content, toolCallId c1, a title containing "run_tests", status in_progress, rawInput `{"path": "wc.py"}`, statuses completed and failed, the `NoRedTest` text, the message text, stopReason `end_turn`, and the host got "count words".

### R-164 Stop reasons
When a prompt's turn ends, the system shall answer with stop reason `refusal` for a refused turn and `end_turn` for a completed turn or one that needs the user.
Done when: `Refused` gives "refusal", `NeedsUser` gives "end_turn" and `Completed` gives "end_turn".

### R-165 Cancel over ACP
When an ACP client sends `session/cancel`, the system shall cancel the session through the session host and answer the pending prompt with stop reason `cancelled`.
Done when: a waiting prompt answers stopReason "cancelled" after the cancel notification, and the host recorded a cancel for s-1.

### R-166 Unknown sessions
If a `session/prompt` or `session/set_mode` names an unknown session, then the system shall answer with a JSON-RPC error.
Done when: both requests for session "nope" get an error.

### R-167 Unknown methods
If an ACP client calls a method the system does not know, then it shall answer with JSON-RPC error -32601.
Done when: `session/teleport` gets error code -32601.

### R-170 Client initialize
When rizzd connects to an outside agent over ACP, it shall send `initialize` with `protocolVersion` 1, `clientInfo.name` "rizzd" and `clientCapabilities` with `fs.readTextFile` and `fs.writeTextFile` true and `terminal` false, and shall keep the agent's `agentInfo.name`.
Done when: the initialize params carry those values and `agent_name()` is "hermes".

### R-171 Protocol version check
If the outside agent answers `initialize` with a protocol version other than 1, then the connect shall fail with `AcpError::UnsupportedProtocol` giving that version.
Done when: an answer with protocolVersion 2 fails with `UnsupportedProtocol(2)`.

### R-172 Offering rizzd's MCP server to the agent
When rizzd opens a session on an outside agent, it shall send `session/new` with `cwd` the agent's working directory (the project root, or the session's worktree when worktree isolation is on, R-254) and exactly one MCP server named `rizzcode` whose command is the rizzd executable and whose args are `mcp`, `--project`, <project root>, and return the agent's session ID.
Done when: session/new carries the project root as cwd and one server {name "rizzcode", command `/opt/rizzd/bin/rizzd`, args ["mcp", "--project", <root>]}, and the call returns "s-9".

### R-173 Prompting an outside agent
When rizzd prompts an outside agent, it shall send `session/prompt` with the session ID and the text as one text block, turn the agent's `session/update` notifications into run events, and return the agent's stop reason;
`agent_thought_chunk` becomes `Reasoning`, `tool_call` becomes `ToolCall` (call ID from toolCallId, tool from title, args from rawInput), a `completed` `tool_call_update` becomes `ToolResult` with `ok: true`, empty output and no files touched, and `agent_message_chunk` becomes `Message`;
when rizzd cancels, it shall send `session/cancel` as a notification.
Done when: the prompt params are `{sessionId: "s-9", prompt: [{type: text, text: "make count() count words"}]}`; four updates give exactly `Reasoning("split on whitespace")`, `ToolCall { t1, "Edit wc.py", {"path": "wc.py"} }`, `ToolResult { t1, ok: true, "", [] }`, `Message("Done.")`; the prompt returns "end_turn"; cancel sends session/cancel for s-9 with no id.

### R-174 Agent writes pass the gates
When an outside agent calls `fs/write_text_file`, rizzd shall check the write through the gate stack and write the file only if it is allowed, and if it is refused or outside the project root, then it shall answer with a JSON-RPC error and leave the file untouched.
Done when: a source write before red, a write to the locked test, a new test file with `@pytest.mark.skip`, a new test file without a marker whose path is not approved, and a write outside the root all get errors and change nothing; once the new test file's path is approved, it is written.

### R-175 Agent reads stay in the project
When an outside agent calls `fs/read_text_file`, rizzd shall return the content of a file inside the project root, and if the path is outside the root, then it shall answer with an error that does not reveal the content.
Done when: reading `wc.py` returns its content; reading a file in another directory gets an error not containing "hunter2"; reading `<root>/../escape.txt` gets an error.

### R-176 Permission requests
When an outside agent sends `session/request_permission`, rizzd shall turn its kind and locations into actions (`read` as Read, `edit` as Write, `delete` as Delete, `execute` as Exec), check them through the gate stack, and select a `reject_once` option when any action is refused, an `edit` has no locations or the kind is unknown;
otherwise it shall answer as the permission policy decides for the session's permission mode (R-241): an `allow_always` option for `AllowAlways` (an `allow_once` option when the agent offers none), an `allow_once` option for `AllowOnce`, and for `Ask` the option that matches the user's answer to a permission card (R-242).
Done when: in the default `auto` mode, a read of `wc.py` selects "always"; edit and delete of the locked test, an edit of `wc.py` before red, an edit of a new test file, an edit with no locations and kind `teleport` select "no"; after red an edit of `wc.py` selects "yes"; `execute` with no user to ask selects "no", and `execute` after the gate stack switches to Plan mode selects "no".

### R-177 Locked tests restored after a turn
When an outside agent's turn ends, rizzd shall restore every locked test file that changed or disappeared during the turn to its locked content, and report a change as `GateRefused` with no call ID and `Refusal::TestProtected` naming the path, while still returning the agent's stop reason.
Done when: a locked test rewritten outside `fs/` (its read-only flag cleared first, R-251) reads its original text after the turn, `GateRefused { call_id: None, refusal: TestProtected { path: rizzcode/tests/test_wc.py } }` is emitted and the turn returns the agent's stop reason; a locked test deleted during a later turn is back afterwards.

### R-180 MCP handshake
When an MCP client sends `initialize`, the system shall answer with the client's protocol version, `serverInfo.name` "rizzd" and the `tools` capability.
Done when: version "2025-11-25" is echoed with serverInfo.name "rizzd" and a tools capability object, and version "2025-06-18" is echoed too.

### R-181 The project tools
When an MCP client lists tools, the system shall offer exactly `get_spec`, `update_spec`, `list_tasks`, `run_tests`, `checkpoint`, `ask_user`, `log_change`, `list_questions` and `answer_question`, each with a description and an object input schema whose `required` lists its mandatory arguments.
Done when: the tool names equal the nine, each has a non-empty description and an inputSchema of type object, `update_spec` requires exactly reason, spec_diff and test_diff, `ask_user` requires exactly question, and `answer_question` requires exactly id.

### R-182 The get_spec tool
When an MCP client calls `get_spec`, the system shall return the current spec as `structuredContent` `{revision, text}`, and, as for every tool result, the same JSON as a text content block.
Done when: the call returns `{"revision": 3, "text": <spec text>}` and its text block parses to the same JSON.

### R-183 The update_spec tool only proposes
When an MCP client calls `update_spec`, the system shall pass the reason, spec diff and test diff to the project as a change proposal, without editing the spec, and return `{id, status}`.
Done when: the call returns `{"id": "chg-1", "status": "awaiting_approval"}` and the service received one proposal with reason "count bytes too", spec diff "+R-004" and test diff "+def test_r004".

### R-184 The list_tasks tool
When an MCP client calls `list_tasks`, the system shall return `{"tasks": [...]}` with each task's id, title, requirements, depends_on and status.
Done when: the call returns the two tasks exactly as they serialize.

### R-185 The run_tests tool
When an MCP client calls `run_tests`, the system shall run the project's tests and return `{passed, failed, failing, coverage: {covered, uncovered, ratio}}`.
Done when: the call returns `{"passed": 2, "failed": 1, "failing": ["test_r002_a"], "coverage": {"covered": ["R-001"], "uncovered": ["R-002"], "ratio": 0.5}}`.

### R-186 The checkpoint and log_change tools
When an MCP client calls `checkpoint` with a message, the system shall write a checkpoint with that message and return `{id, stable}`, and when it calls `log_change` with a summary and requirement IDs, it shall log that change and return `{"logged": true}`.
Done when: checkpoint "wc counts words" returns `{"id": "abc1234", "stable": false}` and reaches the service; log_change "Count words" [R-001] returns `{"logged": true}` and the service got that summary and R-001.

### R-187 The ask_user tool
When an MCP client calls `ask_user`, the system shall ask the user the question with its options (none when absent) and return `{"answer": ...}` holding the answer text, or, when the AI decided, `{"answer": <pick>, "reason": <reason>}`.
Done when: "Which database?" with options Postgres and SQLite returns exactly `{"answer": "Postgres"}` and the service saw that text and those options; a decided answer returns `{"answer": "SQLite", "reason": "one file, no server"}` and the question had no options.

### R-188 Service errors
If the project service fails, then the system shall return a tool result with `isError: true` whose text holds the error.
Done when: a failing `run_tests` returns isError true with "pytest not found" in the first content block's text.

### R-189 Bad calls
If an MCP client calls an unknown tool or leaves out a required argument, then the system shall answer with an error (a JSON-RPC error or an `isError` result), call no service, and keep serving.
Done when: `rm_rf` and `update_spec` with only a reason are errors, no proposal reaches the service, and a following `get_spec` still returns revision 3.

### R-235 Questions over MCP
When an MCP client calls `list_questions`, the system shall return `{"questions": [{id, task, kind, text, options}]}` holding the pending questions, and when it calls `answer_question` with an `id` and either an `answer` text or a `pick` index, it shall record that answer as `rizzd answer` does (R-224) and return `{"id", "answer"}`, the answer being the picked option's text for a pick; a missing answer and pick, or an answer the service refuses, shall give an `isError` result.
Done when: `list_questions` returns Q-1 for T-001 with its kind, text and two options; `answer_question {id: "Q-1", pick: 0}` returns `{"id": "Q-1", "answer": "The feature already exists: mark the task done"}` and the service got Q-1 with that pick; `answer_question {id: "Q-1"}` and an answer to unknown Q-9 are errors.

### R-190 Servers in mcp.json
When the system reads `mcp.json` shaped `{"mcpServers": {...}}`, it shall read an entry with `command` (and optional `args` and `env`) as a stdio server and an entry with `url` as an HTTP server, each with an optional `allow` list of the server's tool names allowed in Plan and Review modes (`"*"` for all of them), and an empty object as no servers.
Done when: `docs` parses as stdio `docs-mcp` with args ["--stdio"], env LEVEL=info and allow ["lookup"], `issues` as HTTP `http://localhost:9000/mcp` with allow ["*"], `bare` as stdio with no args, env or allow, and `{}` gives the default empty config; the config's tool allowlist allows `docs__lookup` and `issues__create_issue` and not `docs__mutate` or `bare__x`.

### R-191 Validating mcp.json
If a server entry has both `command` and `url` or neither, then the system shall reject it with `McpConfigError::Ambiguous`; if a server name uses anything but ASCII letters, digits, `-` and `_`, or contains `__`, then with `McpConfigError::BadName`; and if the file is not valid JSON, then with `McpConfigError::Invalid`.
Done when: command plus url and args alone give `Ambiguous("x")`; "my docs" and "a__b" give `BadName`; `[1,2` gives `Invalid`.

### R-192 Loading mcp.json
When the system loads a project's MCP config, it shall read `<root>/.rizzcode/mcp.json`, treat a missing file as no servers, and if the file is invalid, then fail with `McpConfigError::Invalid`.
Done when: a directory without the file loads the empty config; with the file it loads server `issues`; with "nope" in it the load fails with `Invalid`.

### R-193 Namespaced tool names
The system shall name an outside MCP tool `<server>__<tool>` in its tool registry.
Done when: `docs` / `lookup` gives `docs__lookup` and `issue-tracker` / `create_issue` gives `issue-tracker__create_issue`.

### R-194 MCP tool effects
The system shall treat every outside MCP tool as command execution, whatever its `readOnlyHint` annotation says: each one has the `Exec` effect and a call declares one `CallTool` action naming the tool's namespaced name.
Done when: `Some(true)`, `Some(false)` and `None` all give `Effect::Exec`.

### R-195 MCP hub
When the MCP hub starts, it shall connect to every configured server, mark a server that fails to start as failed while the others still load, and offer the tools of each ready server under namespaced names with the server's input schema,
each tool declaring one `CallTool` of its namespaced name; a call shall return the text content as the output text and `structuredContent` as data, and an `isError` result shall fail with `ToolError::Failed` holding the text.
Done when: `docs` is `Ready { tools: 2 }`, `broken` is `Failed`, `absent` has no status; the tools are [docs__lookup, docs__mutate], both with effect Exec, lookup's schema requires ["q"], lookup declares [CallTool "docs__lookup"] and mutate [CallTool "docs__mutate"]; lookup "rizz" returns text "found rizz" and data `{"q": "rizz"}`; mutate fails with `Failed` containing "read-only filesystem".

### R-200 Opening the daemon
When the daemon opens a project root, it shall load the project and require a git repository, and serve the project's spec through its project services;
if the project is missing it shall fail with `DaemonError::Project`, and if the root is not a git repository it shall fail with `DaemonError::Setup` naming git.
Done when: an empty directory, with default options, fails with `Project(Missing(..))`; the toy project without `.git` fails with `Setup` mentioning "git"; the toy project opens and `get_spec` returns revision 1 and the spec text.

### R-201 Finishing a task
When the daemon runs a task in Code mode, it shall log the run's events to `rizzcode/log/<run>.jsonl`, and when the task ends `TaskDone` it shall mark the task `done` in `rizzcode/tasks.json` and promote its stable checkpoint into `CHANGELOG.md` with the task's requirements;
when the task does not end `TaskDone`, it shall change neither file.
Done when: T-001 ends `TaskDone` with a stable checkpoint, the task list reads T-001 done and T-002 todo, `wc.py` holds the words code, a CHANGELOG line with "(R-001)" starts "- 2026-12-05 " and ends "[checkpoint <first 7 of the ID>]", and exactly one `.jsonl` log exists containing "run_started" and "run_finished"; the refused T-003 returns `Refused { NoTests { id: R-003 } }`, leaves every task todo and the changelog unchanged, and the model is never asked.

### R-202 Running every ready task
When the daemon runs the ready tasks, it shall run the next ready task, one after another in dependency order, until none is ready or a run ends `Refused` or `Stopped`, and return each task with its outcome; a run that ends `Blocked` (R-221) shall not stop the others.
Done when: on the toy project with R-003, it runs T-001 and T-002 to `TaskDone` and T-003 to `Refused { NoTests { id: R-003 } }`, and the task list reads T-001 done, T-002 done, T-003 todo; with the words code already in `wc.py` and T-002 depending on nothing, T-001 ends `Blocked`, T-002 still runs to `TaskDone`, and the task list reads T-001 blocked and T-002 done.

### R-205 The check command
When the user runs `rizzd --project <dir> check`, the system shall print `spec r<N>: ready` and exit 0 when the spec is ready, print one line per problem and exit 1 when it is not, and print an error to stderr and exit 2 when the project cannot be loaded.
Done when: the toy project prints "spec r1: ready" and exits 0; with untested R-003 it exits 1 and prints "R-003"; an empty directory exits 2 with non-empty stderr.

### R-206 The tests lock and verify commands
When the user runs `rizzd tests lock`, the system shall write `rizzcode/tests.lock.json` for the current spec revision, and when the user runs `rizzd tests verify`, it shall exit 0 when the lock matches the disk and otherwise print each changed file and exit 1.
Done when: after deleting the lock, `tests lock` exits 0 and writes a lock at revision 1 holding `rizzcode/tests/test_wc.py` and `pytest.ini`; `tests verify` exits 0, and after editing the test file exits 1 printing its path.

### R-207 The restore command
When the user runs `rizzd restore --run <run>`, the system shall restore the run's last stable checkpoint, print `kept <path>` for each file the restore kept (R-147), and exit 0, or exit 1 when the run has none, leaving the current branch as it was.
Done when: before any checkpoint the command exits 1; after a stable checkpoint of the words code, an unstable one of "garbage" and a new `notes.txt` written after both, it exits 0, `wc.py` holds the words code, `notes.txt` is still there, stdout has the line "kept notes.txt" and HEAD is still `main`.

### R-208 ACP and MCP on stdio
When the user runs `rizzd acp` or `rizzd mcp`, the system shall serve ACP or MCP respectively over stdin and stdout and exit 0 when stdin closes.
Done when: an `initialize` sent to `rizzd acp` is answered with agentInfo.name "rizzd", one sent to `rizzd mcp` is answered with serverInfo.name "rizzd", and both processes exit 0 once stdin closes.

### R-209 Phase 1 gate
When the daemon runs the ready tasks of the toy wordcount project (spec r1 with R-001 and R-002, locked tests, tasks T-001 then T-002), the system shall finish both tasks red then green, each on a stable checkpoint, with every gate enforced, without touching the tests or the user's branch, and record the work in the task list, the changelog and one run log per task.
Done when: both tasks end `TaskDone` with stable checkpoints whose tests are `(1, 2)` and `(2, 2)`; the premature `write_file` (w0) got the `NoRedTest` text; `wc.py` is the finished code, the test file is unchanged and the lock verifies clean; HEAD is `main` with 1 commit; there are exactly two `rizzcode/checkpoints/*` branches, each stable checkpoint is on one and holds that task's `wc.py`; all tasks are done; the Unreleased section has a line for R-001 and for R-002, each starting "- 2026-12-05 " and naming its checkpoint's first 7 characters; there are two `.jsonl` logs.

### R-210 Progress report
When the system builds a progress report from a spec, its test map, a test run and the task list, it shall list every requirement in spec order with its ID, title and state: `Done` when tests are mapped to it and every one passed, `Failing` with its mapped tests that did not pass (failed, skipped or absent from the run), in map order, when tests are mapped to it and any did not pass, and `Untested` when no test is mapped to it;
it shall count the done requirements and all requirements, list as regressed, in file order, every task marked `done` that has a requirement which is not `Done`, and name the next ready task as `TaskList::next_ready` picks it with every regressed task counted as `todo`, or none.
Done when: for a spec ordered R-002, R-001, R-003, with R-001 mapped to `test_r001_a` and `test_r001_b` and R-002 to `test_r002_a`, a run where `test_r001_a` and `test_r002_a` passed and `test_r001_b` was skipped lists R-002 `Done`, R-001 `Failing` [`test_r001_b`] and R-003 `Untested`, in that order with their titles, 1 of 3 done, and the done requirements equal requirement coverage's covered list; with `test_r001_b` absent from the run R-001 is still `Failing` [`test_r001_b`]; with it passing, 2 of 3 are done; with T-001 done and T-002 (depending on T-001) todo the next task is T-002, and with both done it is none; with T-001 (R-001) and T-002 marked done and `test_r001_b` failing, T-001 is regressed and is the next task.

### R-211 The status command
When the user runs `rizzd --project <dir> status`, the system shall run the project's tests once and print the progress report: one line per requirement in spec order, `✓ R-<n> <title>` when done, `✗ R-<n> <title> (failing: <tests, joined with ", ">)` when failing and `? R-<n> <title> (no test)` when untested, then `spec r<N>: <done>/<total> requirements done`, then `regressed: <task ID> <task title>` for each regressed task, then `next: <task ID> <task title>` or `next: none`;
it shall change no file in the project, and shall exit 0 when every requirement is done, 1 otherwise, and 2, with an error on stderr, when the project cannot be loaded or its tests cannot be run.
Done when: on the toy project as created it prints "✗ R-001 Count words (failing: test_r001_counts_words)", "✗ R-002 Count lines (failing: test_r002_counts_lines)", "spec r1: 0/2 requirements done" and "next: T-001 Count words" and exits 1; with the words code and T-001 done it prints "✓ R-001 Count words", "spec r1: 1/2 requirements done" and "next: T-002 Count lines" and exits 1; with the finished code and both tasks done it prints "spec r1: 2/2 requirements done" and "next: none" and exits 0; with both tasks done but the starting code it prints "regressed: T-001 Count words" and "regressed: T-002 Count lines" and "next: T-001 Count words" and exits 1; with R-003 it prints "? R-003 Count bytes (no test)" and exits 1; `git status --porcelain` reads the same before and after every run; an empty directory exits 2 with non-empty stderr, and a project whose test command is a program that does not exist exits 2 with an error naming that program.

### R-212 Lock file
When the system reads `.rizzcode/locks.json`, shaped `{"paths": [<patterns>]}`, it shall keep each pattern with `\` read as `/`, and shall treat a root-relative path as locked when a pattern ending in `/` names a folder the path lies under, when it matches a pattern as a glob (`**` any number of whole segments, `*` any run of characters within a segment), or when it is `.rizzcode/locks.json` itself;
a missing lock file shall lock only `.rizzcode/locks.json`, and if the JSON is invalid or `paths` is not a list of strings it shall fail with `LocksError::Invalid`.
Done when: with `["vendor/", "src/billing.rs", "**/*.lock", "legacy\\old.py"]`, the paths `vendor/a/b.rs`, `src/billing.rs`, `Cargo.lock`, `sub/x.lock`, `legacy/old.py`, `legacy\old.py` and `.rizzcode/locks.json` are locked and `vendored/a.rs`, `src/billing.rs.bak` and `src/main.rs` are not; the patterns read back as `vendor/`, `src/billing.rs`, `**/*.lock` and `legacy/old.py`; a project with no lock file locks `.rizzcode/locks.json` and not `wc.py`; `{"paths": "vendor"}` and `not json` fail with `Invalid`; the locks round-trip through JSON.

### R-213 Locked blocks
The system shall find the locked blocks in a file's text: a block starts at a marker line `rizzcode:lock` and ends at the next marker line `rizzcode:unlock`, both included, or at the last line when none follows, where a marker line is, after leading whitespace, a comment opener (`//`, `#`, `--`, `;`, `%`, `/*` or `<!--`), optional spaces and the marker word, followed by nothing or by a space and any text;
an unlock marker outside a block and a lock marker inside one shall start or end nothing, and each block shall have its first and last line numbers, counted from 1, and its text: its lines joined with `\n`, with `\r\n` read as `\n`.
Done when: a 10-line text with `# rizzcode:lock billing rules` on line 2, `# rizzcode:unlock` on line 4, `x = "# rizzcode:lock"` on line 5, `// rizzcode:locked` on line 6, a stray `/* rizzcode:unlock */` on line 7 and `<!-- rizzcode:lock -->` on line 9 gives blocks (2, 4) and (9, 10) with the text of those lines; the same text with `\r\n` line endings gives the same blocks and texts; text with no marker gives none.

### R-214 Lock guard
If an edit would create, modify or delete a path that the lock file locks, then the lock guard shall refuse it with `Refusal::Locked` naming the path, with no lines;
if an edit would delete a file that holds locked blocks, or modify it so that its locked blocks do not all appear, unchanged and in the same order, among the locked blocks of the new text, then the lock guard shall refuse it with `Refusal::Locked` naming the path and the first and last lines of the first block that does not survive;
if an edit would add, remove or reorder a marker line (R-213) of a file, so that the new text's marker lines are not the old text's marker lines in the same order, then it shall refuse it with `Refusal::Locked` naming the path and, as both first and last line, the line of the first marker in the new text that differs (or, when only markers were removed, the line in the old text of the first one missing); it shall allow every other edit, and every edit to a path approved for the current spec revision (R-250);
the refusal's display text shall name the path and, for a block, its lines as `lines <first>-<last>`.
Done when: with `vendor/` locked, creating `vendor/new.rs`, modifying `vendor/a.rs` and deleting it are each refused with `Locked { path, lines: None }`; for `app.py` with a block on lines 3-5, changing a line outside it, moving it below new code and changing only line endings are allowed, while changing a line inside it, deleting its unlock marker line and deleting `app.py` are each refused with `Locked { path: "app.py", lines: Some((3, 5)) }`, adding a second locked block at lines 9-11 is refused with `Locked { path: "app.py", lines: Some((9, 9)) }` and adding a lock marker to `free.py` is refused with `Locked { path: "free.py", lines: Some((1, 1)) }`; creating and modifying `free.py` without markers are allowed; the texts of the refusals contain "vendor/a.rs" and "locked", and "app.py" and "lines 3-5".

### R-215 Locks in the gate stack and the agent loop
When the gate stack checks a write or a delete, it shall apply the lock guard after the mode policy and before the test guard, reading the file's current text, if any, from disk as the text before the edit;
when the agent loop starts a run it shall load `.rizzcode/locks.json` into its gate stack, and if that file is invalid the run shall fail before any model call with an error naming the file.
Done when: in Review mode a write to a locked path is refused with `ModeForbids`; in Code mode, with `rizzcode/tests/` locked, a write to the locked test is refused with `Locked`, not `TestProtected`; after a task test fails, a write that changes the locked block in `app.py` is refused with `Locked` and one that keeps it is allowed; on the toy project with `count_lines` in a locked block of `wc.py` and `README.md` locked, a T-001 run whose model writes `README.md` (r1), writes the words code without the block (w1), then writes it with the block kept (w2), ends `TaskDone` with `wc.py` still holding the block, r1's reply naming `README.md` and w1's naming `lines`; with `not json` in the lock file the run fails with an error containing `locks.json` and the model is never asked.

### R-216 Locks and outside agents
When an outside agent writes through `fs/write_text_file`, the ACP client shall check the write with the lock guard like every other write,
and when the agent's turn ends it shall revert (R-252) every file that the lock file locked or that held locked blocks when the session started and that changed in a way the lock guard would refuse, remove every file created under a locked path, and emit `GateRefused { call_id: None, refusal: Locked {..} }` for each, still returning the agent's stop reason.
Done when: with `vendor/` locked and `app.py` holding a block on lines 2-4, an `fs/write_text_file` to `vendor/lib.py` gets an error and leaves the file as it was; after a turn in which the agent, with its own tools and clearing read-only flags first, edits `vendor/lib.py`, creates `vendor/new.py`, edits line 3 of `app.py` and its last line, edits `free.py` and rewrites `.rizzcode/locks.json`, `vendor/lib.py`, the lock file and `app.py`'s block are back as they were while `app.py` keeps the last-line edit, `vendor/new.py` is gone, `free.py` keeps the edit, and the events hold `Locked` refusals for `vendor/lib.py`, `vendor/new.py`, `.rizzcode/locks.json` and `app.py` with lines (2, 4); after a turn that edits `app.py` only outside its block, the edit stays and no refusal is emitted.

### R-217 The lock commands
When the user runs `rizzd lock <path>...` and confirms it (R-253), the system shall add each path, with `\` read as `/`, to the patterns in `.rizzcode/locks.json`, creating the file when it is missing and keeping the patterns sorted without duplicates, print `locked <path>` for each and exit 0;
when the user runs `rizzd unlock <path>...` and confirms it, it shall remove each listed pattern and print `unlocked <path>`, or print `not locked: <path>` for a pattern that is not in the file and then exit 1, and otherwise exit 0;
when the user runs `rizzd locks`, it shall print `path <pattern>` for each pattern, then `block <file>:<first>-<last>` for each locked block of each file in the project, files in ascending order, skipping what the test lock snapshot skips, and exit 0;
and each command shall print an error to stderr and exit 2 when the lock file is invalid.
Done when: on the toy project, at a terminal answering "y", `lock vendor/ src\billing.rs` exits 0 and the lock file's `paths` read ["src/billing.rs", "vendor/"], and `lock vendor/` again leaves them so; with a locked block on lines 1-3 of `wc.py`, `locks` prints exactly "path src/billing.rs", "path vendor/" and "block wc.py:1-3"; `unlock vendor/` answered "y" exits 0 leaving ["src/billing.rs"]; `unlock nothing/` answered "y" exits 1 printing "not locked: nothing/"; with `not json` in the lock file, `locks` exits 2 with non-empty stderr.

### R-221 Questions block only their task
When a Code-mode run of a task stops with `TestsPassedBeforeCode`, `MaxSteps`, `Drift` or `SpecContradiction`, the daemon shall add a question of kind `tests_passed_before_code`, `step_limit`, `drift` or `spec_conflict` about it, with the task's ID and that kind's options (see the table in the design notes), to the question store, mark the task `blocked` in `rizzcode/tasks.json`, log `QuestionRaised { id, task, text }` to the run log, and return `RunOutcome::Blocked { question }` naming the question's ID;
`TaskList::next_ready` shall never pick a blocked task, so a task that depends on one waits; when the daemon runs unattended (`rizzd run --unattended`), a run that reaches the step limit shall still end `Stopped { MaxSteps }` and raise no question.
Done when: on the toy project with the words code already in `wc.py`, running T-001 returns `Blocked { question: "Q-1" }`, T-001 reads `blocked`, `rizzcode/questions.json` holds Q-1 for T-001 of kind `tests_passed_before_code` whose text names `test_r001_counts_words` and whose options are "The feature already exists: mark the task done" and "Strengthen the tests through the change flow", no line was added to the changelog, the run log holds `question_raised`, and next_ready is none; with `max_steps` 2 and a model that only lists directories, running T-001 returns `Blocked` with a `step_limit` question whose options are "Extend: run the task again" and "Stop the task", and the same run unattended returns `Stopped { MaxSteps }` and adds no question.

### R-222 Question store
The question store shall keep questions in `rizzcode/questions.json`, shaped `{"questions": [{"id", "task", "kind", "text", "context", "options", "answer"}]}` with `task`, `context` and `answer` null when absent, treat a missing file as no questions, give a new question the ID `Q-<n>` where n is one more than the highest number in the file, list the pending (unanswered) questions in file order, and record an answer;
if the file is not that JSON it shall fail with `QuestionStoreError::Invalid`, and answering an ID it does not hold shall fail with `QuestionStoreError::Unknown` and an answered one with `QuestionStoreError::AlreadyAnswered`; the project load shall read the store, and the lock guard shall treat `rizzcode/questions.json` as locked, like `.rizzcode/locks.json`.
Done when: an empty store adds Q-1 then Q-2; after Q-1 is answered "yes" only Q-2 is pending; saving and loading the file reads the same questions; answering Q-9 fails with `Unknown("Q-9")` and answering Q-1 again with `AlreadyAnswered("Q-1")`; `{bad` fails with `Invalid`; a project with the file loads it; a write to `rizzcode/questions.json` is refused with `Locked`.

### R-223 Pending questions in status
When the user runs `rizzd status`, the system shall also print, after the `next:` line, `blocked: <task ID> <task title> (<question ID>)` for each blocked task, then for each pending question `question <ID> (<task ID>): <text>`, or `question <ID>: <text>` when it names no task, followed by one line `  <index>. <option>` per option, and `change <id>: awaiting approval: <reason>` for each change proposal awaiting approval (R-233).
Done when: on the toy project after T-001 was blocked with the words code in place, status prints "blocked: T-001 Count words (Q-1)", a line starting "question Q-1 (T-001): " that contains "passed before any code was written", "  0. The feature already exists: mark the task done" and "  1. Strengthen the tests through the change flow", and leaves `git status --porcelain` as it was.

### R-224 The answer command
When the user runs `rizzd answer <ID> <text>` or `rizzd answer <ID> --pick <index>`, the system shall record the answer (the option's text for a pick) in the question store, apply it to the question's task (R-225), print `answered <ID>: <answer>` and exit 0;
it shall print why and exit 1 for an ID the store does not hold, an answered question or a pick out of range, and exit 2 with an error on stderr when the project cannot be loaded.
Done when: on the blocked toy project, `answer Q-1 --pick 0` exits 0 printing "answered Q-1: The feature already exists: mark the task done", T-001 reads `done` and Q-1 is no longer pending; `answer Q-1 --pick 0` again exits 1; `answer Q-9 yes` exits 1; `answer Q-2 --pick 5` on a two-option question exits 1 and leaves Q-2 pending; an empty directory exits 2.

### R-225 What an answer does
When an answer to a question about a task is recorded, the system shall: for `tests_passed_before_code`, mark the task `done` on option 0 and keep it `blocked` on option 1; for `step_limit`, set it `todo` on option 0 and keep it `blocked` on option 1; for `drift`, set it `todo` on option 0 and on option 1 keep it `blocked` and draft a spec change (R-233); for `spec_conflict`, set it `todo` on option 0 and on option 1 keep it `blocked` and draft a spec change; for `deviation`, draft a spec change; and for a free-text answer to any kind but `deviation`, set the task `todo`; a task that would go back to `todo` stays `blocked` while another question about it is pending (R-237);
the next run of a task shall show the model, in its first message, every answered question about the task with its answer.
Done when: the answer effects table gives MarkDone, StayBlocked, Unblock, StayBlocked, Unblock, DraftChange, Unblock, DraftChange, DraftChange for (tests_passed_before_code, 0), (tests_passed_before_code, 1), (step_limit, 0), (step_limit, 1), (drift, 0), (drift, 1), (spec_conflict, 0), (spec_conflict, 1) and (deviation, free text), and Unblock for free text on step_limit; a loop run of T-001 in a project whose store holds an answered Q-3 about T-001 sends a first message containing "Q-3", its text and its answer.

### R-226 Questions over ACP
When an ACP prompt's run ends `Blocked`, the daemon shall send a message holding the question's ID, text and numbered options and end the turn as `NeedsUser`, and when a prompt reads `<question ID>: <answer>`, it shall record that answer (a whole number picking that option) instead of running a task, report it in a message and end the turn as `Completed`.
Done when: on the toy project with the words code in place, a prompt "run T-001" ends `NeedsUser` whose question contains "Q-1" and the session got a message containing "Q-1", "passed before any code was written" and "0. The feature already exists: mark the task done"; the prompt "Q-1: 0" then ends `Completed` and T-001 reads `done`.

### R-227 Deviating prompts
When an ACP prompt names no task and is not an answer, the daemon shall ask the prompt checker whether the prompt asks only for work the spec already covers; when it does, the daemon shall run the next ready task as before, and when it does not, it shall run no task, send a message saying that the request deviates from the spec and summarizing the deviation, add a `deviation` question that names no task, asks how the requirement should read and keeps the prompt as its context, and end the turn as `NeedsUser`.
Done when: with a prompt checker replying `{"in_spec": false, "summary": "adds a --json flag"}`, the prompt "add a --json flag" runs no task (the coding model is never called), the turn ends `NeedsUser`, a message contains "deviat" and "adds a --json flag", and the store holds a pending `deviation` question with context "add a --json flag"; with `{"in_spec": true}` the prompt "keep going" runs T-001.

### R-228 Model prompt checker
When the model prompt checker checks a prompt, it shall send the Plan route the spec text and the prompt with no tools offered and read `{"in_spec": <bool>, "summary": <text>, "open": [<points>]}`, where a missing `in_spec` means true and a missing `open` means the prompt leaves nothing open (R-237); if the reply is not a JSON object, then it shall report a deviation whose summary says the check was inconclusive.
Done when: `{"in_spec": false, "summary": "adds a --json flag"}` gives a deviation with that summary; `{"flags": []}` gives in spec with nothing open; `{"in_spec": true, "open": ["Count blank lines as lines?"]}` gives in spec with that open point; "Sure!" gives a deviation whose summary contains "inconclusive"; the request contains the prompt and the spec's title and offers no tools.

### R-230 Skipping a question
When the user skips a question card (`UserResponse::Skip`), the interactive broker shall return `Answer::Skipped` with the question's ID, deciding nothing, and emit `Question` and `Answered` events with the answer text "(skipped)".
Done when: Skip on the original card returns `Skipped { question_id: "Q-1" }` after one card, and the events are `Question { id: "Q-1", text: "Which database?" }` and `Answered { id: "Q-1", answer: "(skipped)" }`.

### R-231 Open points become clarifying questions
When an agent asks the user through `ask_user` and the answer is `Skipped`, the daemon shall add a `clarification` question to the question store with the question's text and options and the agent's context; when the answer is `Given`, it shall ask the answer checker which points of the question the answer leaves open and add one `clarification` question per open point, its text that point and its context naming the original question and the answer; it shall never fill in an open point itself;
the result shall carry the answer, if any, and the IDs of the new questions, and MCP `ask_user` shall then return `{"answer": ..., "pending": [<IDs>], "note": <text>}`, leaving out `answer` when it was skipped, where the note says the user has not answered those points yet and the agent must not decide them itself but go on with work that does not depend on them; a result with no new questions shall be returned as before (R-187).
Done when: through the daemon, with a channel that skips, `ask_user` "Which database?" with options Postgres and SQLite stores pending Q-1 of kind `clarification` with that text and those options and returns no answer and pending ["Q-1"]; in a new project, with the answer "Postgres" and a checker reporting the open point "Which version of Postgres?", it returns the answer "Postgres" and pending ["Q-1"], and Q-1's text is "Which version of Postgres?" and its context contains "Which database?" and "Postgres"; with a checker reporting nothing, nothing is stored and pending is empty; over MCP, a skipped question returns `pending` ["Q-1"] with no `answer` and a note containing "not answered" and "do not decide", and a partly answered one returns `answer` "Postgres" with `pending` ["Q-2"].

### R-232 Model answer checker
When the model answer checker checks an answer, it shall send the Plan route the question, its options and the answer with no tools offered and read `{"open": [<points>]}`, where an object without `open` means nothing is open; if the reply is not a JSON object, then it shall report the whole question as one open point, so that nothing is decided on the user's behalf.
Done when: `{"open": ["Which version of Postgres?"]}` gives that point; `{"flags": []}` gives none; "Looks answered" gives one point equal to the question's text; the request contains the question and the answer and offers no tools.

### R-233 Drafting a spec change
When the user answers a `deviation` question, or picks "Change the spec" on a `drift` or `spec_conflict` question, the daemon shall ask the change drafter for a proposal (reason, spec diff, test diff) from the question, its context and the answer, register it through the change flow as awaiting approval, keep it in `rizzcode/changes/<id>.json`, and keep the task blocked; rizzd shall never apply a proposal itself, and when the drafter fails it shall register nothing and say why in the answer's output.
Done when: after the `deviation` question for "add a --json flag" is answered "Print the counts as one JSON object", `rizzcode/changes/chg-1.json` holds the drafter's reason, spec diff and test diff with status `awaiting_approval`, the drafter's request contained the prompt and the answer, the spec file is unchanged, and `rizzd status` prints a line starting "change chg-1: awaiting approval: "; proposals made through MCP `update_spec` are kept the same way.

### R-234 Model change drafter
When the model change drafter drafts a change, it shall send the Plan route the spec text, the question, its context and the answer with no tools offered and read `{"reason", "spec_diff", "test_diff"}`; if the reply is not that JSON or a part is empty, then it shall fail with `ChangeError` naming what is missing.
Done when: a JSON reply gives a proposal with those three parts; "I would add R-004" fails; a reply with an empty `test_diff` fails with `MissingTestDiff`; the request offers no tools and contains the answer.

### R-236 Questions before a drafted change
Before the daemon drafts a spec change from an answer (R-233), it shall ask the answer checker (R-232) which points the request and the answer leave open, and when there are any it shall add all of them at once as `clarification` questions whose context names the question being answered, draft nothing, and draft only when the last of them is answered, once, from the original answer together with every clarification and its answer; a change is never drafted first and revised for points that could have been asked up front.
Done when: after the `deviation` question Q-1 for "add a --json flag" is answered "Print the counts as JSON" and the checker reports "Which keys?" and "Pretty-printed or one line?", Q-2 and Q-3 are pending clarifications whose context names Q-1, no file is in `rizzcode/changes/` and the drafter was not called; after Q-2 is answered "words and lines" there is still no draft; after Q-3 is answered "one line" the drafter is called exactly once, with an answer containing "Print the counts as JSON", "words and lines" and "one line", and `rizzcode/changes/chg-1.json` exists.

### R-237 Questions before a run
When an ACP prompt is in the spec (R-227) but the prompt checker reports open points, the daemon shall run no task and write no code, add all of the open points at once as `clarification` questions about the task the prompt would run, mark that task `blocked`, send one message listing every question with its ID, and end the turn as `NeedsUser`; the task shall go back to `todo` only when the last of those questions is answered, and its next run shall show the model every answered question (R-225).
Done when: with a prompt checker replying in spec with the open points "Count blank lines as lines?" and "Count a trailing newline?", the prompt "count lines" runs no task (the coding model is never called), Q-1 and Q-2 are pending clarifications about T-001, T-001 is `blocked`, one message contains "Q-1", "Q-2" and both points, and the turn ends `NeedsUser`; after "Q-1: yes" T-001 is still `blocked`; after "Q-2: no" it is `todo`.

### R-240 Permission modes
The system shall know four permission modes with IDs `manual`, `auto`, `full_access` and `dangerously_bypass`, read the project's from `permission_mode` in `.rizzcode/project.json` with `auto` as the default, and reject any other value when loading the project with `ProjectError::Invalid`.
Done when: each ID parses to its mode and displays back as the same ID, and "yolo" does not parse; a project with no `permission_mode` loads `auto`; `{"permission_mode": "full_access"}` loads `full_access`; `{"permission_mode": "yolo"}` fails with `Invalid`.

### R-241 Permission policy
For an action the gate stack allowed, the permission policy shall decide `AllowAlways`, `AllowOnce` or `Ask`: in `manual`, `Ask` for reads, writes, deletes, command execution and outside tool calls; in `auto`, `AllowAlways` for reads, `AllowOnce` for writes and deletes, and `Ask` for command execution and outside tool calls; in `full_access`, `AllowAlways` for reads and `AllowOnce` for everything else; in `dangerously_bypass`, `AllowAlways` for everything; running the tests and asking the user shall be `AllowOnce` in `manual`, `auto` and `full_access`;
and the permission check shall return the gate stack's refusal for an action the gate stack refuses, in every mode, `dangerously_bypass` included.
Done when: the decisions for Read, Write, Delete, Exec, CallTool, RunTests and Ask in each of the four modes match that table; in `dangerously_bypass`, a write to the locked test is refused with `TestProtected`, a source write before red with `NoRedTest`, a write to a locked path with `Locked` and an `Exec` in Plan mode with `ModeForbids`.

### R-242 Asking for permission
When the permission policy says `Ask` for an outside agent's permission request, the ACP client shall ask the user through its question broker with a card whose text names the agent and the action and whose options are "Allow once", "Always allow" and "Reject": "Allow once" selects an `allow_once` option, "Always allow" selects an `allow_once` option and allows every later request for the same action (same kind and same command, tool or path) in the session without asking, and "Reject", any other answer or a broker that cannot ask (`QuestionError::NoUser`) selects a `reject_once` option.
Done when: in `auto` mode with a broker answering "Allow once", `execute` of `pytest` selects "yes" and a second identical request asks again; answering "Always allow" selects "yes" and a third identical request selects "yes" without asking, while `execute` of `make` asks; answering "Reject" selects "no"; the card's text contains "hermes" and "pytest"; in `manual` mode a read of `wc.py` asks; in `full_access` mode `execute` selects "yes" without asking; in `dangerously_bypass` mode `execute` selects "always" without asking.

### R-243 Permissions in the agent loop
Before running a tool call that the gate stack allowed, the agent loop shall apply the permission policy for the project's permission mode, asking through its question broker when the policy says `Ask`, with the same card and answers as R-242 ("Always allow" holding for the rest of the run), and if the user rejects or cannot be asked, then it shall not run the tool, shall answer the call with a tool message saying the user did not allow it, and shall emit a `ToolResult` with `ok: false`.
Done when: in `manual` mode with a broker that answers "Reject", a `read_file` of `wc.py` gets a tool reply containing "did not allow" and a `ToolResult { ok: false }`; with a broker that answers "Allow once", the read runs and the broker saw one card whose text contains "read wc.py"; in `auto` mode reads and writes never reach the broker; in `auto` mode an outside tool call asks.

### R-244 Outside tools in Plan and Review modes
While in Plan or Review mode, the mode policy shall allow a `CallTool` action only when the tool allowlist built from `.rizzcode/mcp.json` allows the tool, and shall otherwise refuse it with `Refusal::ToolNotAllowed` naming the tool and the mode; in Code mode it shall allow every `CallTool`.
Done when: with `docs__lookup` allowed, `CallTool docs__lookup` is allowed in Plan, Review and Code; `CallTool docs__mutate` is refused with `ToolNotAllowed { tool: "docs__mutate", mode: Plan }` in Plan and with `mode: Review` in Review, and allowed in Code; the refusal's text names the tool and "allow".

### R-245 Allowing a tool on first use
When the gate stack refuses an outside tool call with `ToolNotAllowed` in the agent loop, the loop shall ask the user through its question broker with a card whose options are "Allow once", "Always allow" and "Reject": "Allow once" runs that call, "Always allow" adds the tool's name to its server's `allow` list in `.rizzcode/mcp.json`, keeping the rest of the file, and runs the call, and "Reject" or a broker that cannot ask answers the call with the refusal's text.
Done when: in Plan mode with a fake `docs__lookup` tool and a `docs` entry in `mcp.json`, answering "Always allow" runs the tool and leaves `mcp.json` with `docs.allow` ["lookup"] and the entry's `command` kept; answering "Allow once" runs it and leaves `mcp.json` unchanged; answering "Reject" does not run it and the tool reply names `docs__lookup`; with no user the tool is not run.

### R-250 Approved paths
The system shall read `.rizzcode/approved.json`, shaped `{"specRevision": <n>, "paths": [<paths>]}`, as the paths the user approved for spec revision n, ignoring it at any other revision; while it applies, the test guard and the lock guard shall allow edits to those paths, and when the agent loop or the ACP client lets through an edit that the lock guard would otherwise refuse, it shall emit `LockLifted { path, lines }` before the edit and `Relocked { path }` after it; the lock guard shall treat `.rizzcode/approved.json` as locked, like `.rizzcode/locks.json`.
Done when: with `{"specRevision": 4, "paths": ["app.py", "rizzcode/tests/test_wc.py"]}` and the spec at r4, a change inside `app.py`'s block and a modification of the locked test are allowed, and with the spec at r5 both are refused; a write to `.rizzcode/approved.json` is refused with `Locked`; a loop run at r4 whose model rewrites `app.py`'s block after red emits `LockLifted { path: "app.py", lines: Some((3, 5)) }` then `Relocked { path: "app.py" }` and writes the file.

### R-251 Locked files are read-only during an outside agent's turn
While an outside agent's turn runs, the ACP client shall make every file that the lock file locks, every locked test file, `.rizzcode/locks.json` and `.rizzcode/approved.json` read-only, restoring their permissions when the turn ends, and shall watch every file it snapshotted (R-177, R-216): when one changes during the turn in a way the guards refuse, it shall within one second revert it (R-252), emit the refusal, and send `session/cancel` for the session, and the turn shall still return the agent's stop reason.
Done when: during a turn `vendor/lib.py`, the locked test and `.rizzcode/locks.json` are read-only and `free.py` is not, and after the turn none of them is read-only; when the agent, clearing the read-only flag first, rewrites `vendor/lib.py` in the middle of a turn, the file is back within one second, a `session/cancel` for s-9 arrives before the agent ends the turn, `Locked` is emitted for `vendor/lib.py`, and the turn returns "cancelled" as the agent answers.

### R-252 Reverting only the locked parts
When the system reverts a file an agent changed against a lock, it shall, for a file whose locked blocks broke, put back the old text of each block in place of the matching block of the agent's text when the agent's text has the same marker lines in the same order, keeping the agent's other edits, and otherwise put back the whole old text; for a path the lock file locks or a locked test, it shall put back the whole file;
either way it shall emit `LockReverted { path, diff, agent_text }`, where `diff` is the unified diff from the old text to the agent's text and `agent_text` holds the agent's whole text when it was not kept, and none otherwise.
Done when: for a block on lines 3-5, an agent text that edits line 1 and line 4 reverts to the old block with the line-1 edit kept and not whole-file; an agent text that drops the unlock marker reverts to the old text, whole-file; over ACP, the `LockReverted` event for `app.py` in R-216's turn has a diff containing the line-3 change and no `agent_text`, and the one for `vendor/lib.py` has `agent_text` "broken\n".

### R-253 Lock commands need the user at a terminal
When the user runs `rizzd lock`, `rizzd unlock` or `rizzd approve`, with paths or blocks (R-256), the system shall ask on the terminal for confirmation (`Lock vendor/? [y/N]`, `Lock app.py:3-5? [y/N]`, `Unlock ...`, `Approve ...`) and change files only after `y` or `yes`, exiting 1 and changing nothing on any other answer; when stdin is not a terminal it shall print an error saying the command needs the user at a terminal and exit 2, changing nothing;
`rizzd approve <path>...` shall write `.rizzcode/approved.json` for the current spec revision with the given paths added, and `rizzd approve --clear` shall remove it.
Done when: with stdin piped, `lock vendor/`, `unlock vendor/` and `approve app.py` each exit 2 with "terminal" in stderr and write nothing; at a terminal, `lock vendor/` answered "n" exits 1 and writes nothing; `approve app.py` answered "y" exits 0 and writes `{"specRevision": 1, "paths": ["app.py"]}`, and `approve --clear` answered "y" removes the file.

### R-254 Outside agents work in their own worktree
When worktree isolation is on, the ACP client shall give each session a git worktree of the project in the system's temporary folder, filled with the project's current files (what the test lock snapshot would see, tracked or not), and send that worktree as the session's `cwd`; the agent's `fs/` requests shall resolve against the worktree; allowed `fs/write_text_file` writes shall land in both; at the start of each turn rizzd shall copy the project's files into the worktree again, and when the turn ends it shall bring every file the agent created, changed or deleted in the worktree into the project through the gate stack, applying the allowed edits, leaving each refused one out of the project and reporting it as `GateRefused` with no call ID; the worktree shall be removed when the client is dropped.
Done when: with isolation on, session/new's cwd is a directory outside the project that holds `wc.py` and the locked test; after a turn in which the agent writes `notes.md` and `rizzcode/tests/test_wc.py` and `vendor/lib.py` (locked) in the worktree with its own tools, the project has `notes.md`, the locked test and `vendor/lib.py` are unchanged in the project, and `TestProtected` and `Locked` refusals are emitted; a later turn starts with the worktree's `vendor/lib.py` back to the project's text; the worktree is gone after the client is dropped.

### R-255 Unclosed lock markers
When a `rizzcode:lock` marker has no `rizzcode:unlock` after it, the system shall report it: `unclosed_locks` shall return the line of each such marker, `rizzd locks` shall print `warning: <file>:<line>: rizzcode:lock has no rizzcode:unlock, so it locks the rest of the file`, and the agent loop shall emit a `Warning` naming the file and line at the start of a run.
Done when: a text with a closed block on lines 1-3 and a lock marker on line 5 with no unlock gives [5]; with that text in `wc.py`, `rizzd locks` prints "block wc.py:1-3", "block wc.py:5-6" and "warning: wc.py:5: rizzcode:lock has no rizzcode:unlock, so it locks the rest of the file" and exits 0; a loop run on a project whose `wc.py` holds it emits a `Warning` containing "wc.py:5".

### R-256 Locking a selected block
When the user runs `rizzd lock <file>:<first>-<last>` and confirms it (R-253), the system shall insert a lock marker line before line first and an unlock marker line after line last of that file, each written in the file's comment syntax (table below) with the indentation of line first and the file's line endings, print `locked <file>:<first>-<last2>` where last2 = last + 2 is the new block's last line, and exit 0;
when the user runs `rizzd unlock <file>:<first>-<last>` and confirms it, it shall remove the marker lines of every locked block that overlaps those lines, print `unlocked <file>:<a>-<b>` with each such block's old lines and exit 0, or print `not locked: <file>:<first>-<last>` and exit 1 when no block overlaps them;
an argument of `lock` or `unlock` is a block when it ends in `:<digits>-<digits>`, and otherwise a path pattern (R-217), where a path that names an existing folder of the project and does not end in `/` is taken with a `/` added;
the command shall print an error to stderr, exit 2 and change nothing when the file's type has no known comment syntax, when the file does not exist, when first is 0, first > last or last is past the file's last line, or when lock is asked for lines that overlap a locked block or hold a marker line;
no MCP tool, ACP method or built-in agent tool shall add or remove lock markers: agents get no way to call this command (R-214).
Done when: at a terminal answering "y", `lock app.py:3-5` on a 6-line `app.py` whose line 3 is indented four spaces exits 0 printing "locked app.py:3-7" and leaves an 8-line file with `    # rizzcode:lock` on line 3 and `    # rizzcode:unlock` on line 7 and the old lines 3-5 between them, and `locked_blocks` then gives (3, 7); the same in `main.rs` writes `// rizzcode:lock`, in `page.html` `<!-- rizzcode:lock -->` and in `style.css` `/* rizzcode:lock */`; a `\r\n` file gets `\r\n` marker lines; `unlock app.py:4-4` then exits 0 printing "unlocked app.py:3-7" and gives back the original text; `unlock app.py:1-2` exits 1 printing "not locked: app.py:1-2"; with a block on lines 3-6 of an 8-line `app.py`, `lock` of `data.bin:1-1`, `app.py:5-99`, `app.py:0-1`, `app.py:4-2`, `missing.py:1-1` and `app.py:2-4` each exit 2 and leave the files as they were; `lock vendor` with a `vendor` folder adds `vendor/` to the lock file; with stdin piped, `lock app.py:3-5` exits 2 and writes nothing; rizzd's MCP tools (R-181) and its built-in tools include none whose name contains "lock".

| Comment syntax | File types |
| --- | --- |
| `# rizzcode:lock` | `.py`, `.sh`, `.bash`, `.rb`, `.pl`, `.r`, `.toml`, `.yaml`, `.yml`, `.ini`, `.cfg`, `.conf`, `.ps1`, and files named `Makefile`, `Dockerfile` or `.gitignore` |
| `// rizzcode:lock` | `.rs`, `.c`, `.h`, `.cc`, `.cpp`, `.hpp`, `.cs`, `.java`, `.kt`, `.kts`, `.scala`, `.swift`, `.go`, `.dart`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.ts`, `.tsx`, `.php`, `.zig` |
| `-- rizzcode:lock` | `.sql`, `.lua`, `.hs` |
| `; rizzcode:lock` | `.lisp`, `.clj`, `.el`, `.asm` |
| `% rizzcode:lock` | `.tex`, `.erl`, `.m` |
| `/* rizzcode:lock */` | `.css`, `.scss`, `.less` |
| `<!-- rizzcode:lock -->` | `.html`, `.htm`, `.xml`, `.svg`, `.md`, `.vue` |

### R-257 Anchored comments in a run
When a Code-mode run is given anchored comments, each an instruction `text` anchored to a root-relative `path` and the lines `first`..`last` of that file, with the action `queue` or `edit`, the agent loop shall add to its first message, in the order given, for each comment a line `Comment on <path>:<first>-<last>: <text>` followed by those lines of the file as they are when the run starts, inside a fenced block, and a comment whose action is `edit` shall also add the line `Edit only <path> lines <first>-<last>.`
Done when: a run of T-001 given a queued comment "use split()" on `wc.py:1-2` and a queued comment "keep the signature" on `wc.py:4-5` sends a first message containing "Comment on wc.py:1-2: use split()", the text of lines 1-2 of `wc.py`, and then "Comment on wc.py:4-5: keep the signature"; with an `edit` comment on `wc.py:1-2` it also contains "Edit only wc.py lines 1-2.".

### R-258 Scoped edits
While a run has an `edit` comment, the agent loop shall, after the gate stack allows a write or a delete, refuse it with `Refusal::OutOfScope { path, lines }` naming the comment's path and lines when it is a delete, a write to any other path, or a write to the comment's file whose new text does not start with the old text's lines before `first` and end with the old text's lines after `last` (the lines in between may change, grow or shrink); reads, running the tests and asking the user stay allowed, and every gate applies as in any other run, so an edit comment can only narrow what the run may write.
Done when: on a 6-line `wc.py` with an `edit` comment on lines 1-2 and red observed, a write that changes lines 1-2 and adds a line between them is allowed; writes that change line 5, create `notes.md` or delete `wc.py` are each refused with `OutOfScope { path: "wc.py", lines: (1, 2) }`, whose text names "wc.py" and "lines 1-2"; a write inside the scope before red is still refused with `NoRedTest`.

### R-259 Comments over ACP
When a `session/prompt` carries `_meta.rizzcode.comments`, a list of `{"path", "lines": [first, last], "text", "action"}` with `action` `queue` (the default) or `edit`, the ACP agent shall read each path relative to the session's `cwd` (an absolute path inside it is made relative) and pass the prompt text and the comments in order to the session host, which runs them as R-257 and R-258 describe;
if a path lies outside the `cwd`, `lines` is not two whole numbers with 1 <= first <= last, the action is unknown or more than one comment is an `edit`, then it shall answer with JSON-RPC error -32602 and run nothing; a prompt without comments shall reach the host exactly as before.
Done when: a prompt "count words" with a queued comment on `/work/wc/wc.py` lines [1, 2] and an edit comment on `app.py` lines [3, 5] reaches the host with the text "count words" and the comments (`wc.py`, 1, 2, queue) and (`app.py`, 3, 5, edit); comments on `/etc/passwd`, with lines [0, 1], with lines [5, 2], with action "delete" and with two edits each give error -32602 and the host gets no prompt; through the daemon, a prompt "run T-001" with a queued comment "use split()" on `wc.py` lines [1, 2] sends the model a first message containing "Comment on wc.py:1-2: use split()".

## Design notes
Crates, each owning one part; every crate but `xtask` depends on `rizzd-core`, which depends on none of them:
- `rizzd-core`: spec, test map, results, path classes, mode policy, gates (spec, red, green, gate stack), test guard and lock, change flow, run state machine, agent loop, built-in file tools, question broker and question store, run log, changelog and memory, progress report, code locks (lock file, locked blocks, the lock guard and approved paths), permission modes and policy, and every trait the others implement.
- `rizzd-models`: `router.json`, `TableRouter` and `FixedRouter` (`Router`), and `OpenAiCompatProvider` (`ModelProvider`) over reqwest.
- `rizzd-git`: `GitCheckpointer` (`Checkpointer`) on `rizzcode/checkpoints/<run>` branches (gix or git2 is the implementer's choice).
- `rizzd-acp`: rizzd as an ACP agent over a `SessionHost`, and `ExternalAgent`, rizzd as an ACP client driving Hermes, Claude Code or Codex under a shared `GateStack`; both built on the `agent-client-protocol` crate.
- `rizzd-mcp`: rizzd's MCP server over `ProjectServices`, and `McpHub`, which turns the servers in `.rizzcode/mcp.json` into `Tool`s; both built on `rmcp`.
- `rizzd`: the `Daemon` wiring (real router or a fixed provider, git checkpointer, command test runner, interactive broker, MCP hub) and the `rizzd` CLI.
- `xtask`: `cargo xtask lock`, `cargo xtask verify [--cargo-list]` and `cargo xtask junit <path>`, which runs the workspace's tests and writes their results as a JUnit report, so that rizzd can report on its own repository; human-owned.
Traits in `rizzd-core`, one job each: `ModelProvider`, `Router`, `Tool`, `TestRunner`, `Checkpointer`, `QuestionBroker`, `UserChannel`, `Clarifier`, `DriftChecker`, `SpecCrossChecker`, `PromptChecker`, `ChangeDrafter`, `MemoryStore`, `Retriever` (Phase 3; no implementation yet), `SessionHost` and `ProjectServices`. Default implementations in core: `CommandTestRunner`, `InteractiveBroker`, `ModelClarifier`, `ModelDriftChecker`, `ModelSpecCrossChecker`, `ModelPromptChecker`, `ModelChangeDrafter`, `FileMemoryStore`. `RunEvent` and `EventSink` carry progress to the run log, the ACP agent and the CLI.
The API docs promise these behaviors, which no test checks yet: the default path globs also include `**/vitest.config.*`, `**/*.test.js` and `**/*.spec.ts`; the lock snapshot also skips `.git/`; the red gate (and the gate stack's guard step) also apply to deletes; `SKIP_MARKERS` is `#[ignore`, `@pytest.mark.skip`, `@pytest.mark.xfail`, `pytest.skip(`, `@unittest.skip`, `@unittest.expectedFailure`, `it.skip(`, `describe.skip(`, `test.skip(`, `xit(`, `xdescribe(`, `.only(`, `t.Skip(`;
the default `.rizzcode/project.json` is `python -m pytest -q --junitxml={junit}`, `max_steps` 40, `max_consecutive_failures` 3; `InteractiveBroker::max_rounds` defaults to 8; `ModelClarifier` uses the Plan route and `ModelDriftChecker` the Review route; `spec_check` lists unknown IDs ascending; the ACP agent shows `Question` events as `agent_message_chunk`; the ACP client maps `move` to Write and `search`, `fetch` and `think` to Read, and a `failed` `tool_call_update` to `ToolResult { ok: false }` with the update's text joined as output; `ExternalAgent::spawn`, `Daemon::host()` and `rizzd run [--task T-001]` (exit 0 all done, 1 refused or stopped) exist but are untested; `RouterConfig::from_json` checks in the order invalid JSON, secrets, route keys, providers, cloud opt-in; the changelog summary is the task's title.

### Requirement groups

| Requirements | Area |
| --- | --- |
| R-001..R-009 | spec parsing and requirement IDs (rizzd-core::spec, rizzd-core::ids) |
| R-010..R-018 | test map, spec check, coverage and test results (rizzd-core::testmap, rizzd-core::results) |
| R-020..R-024 | path classes (rizzd-core::paths) |
| R-030..R-033 | mode policy (rizzd-core::mode) |
| R-040..R-050 | spec, red and green gates and the gate stack (rizzd-core::gates) |
| R-051..R-057 | test guard and test lock (rizzd-core::guard) |
| R-060..R-064 | change flow (rizzd-core::change) |
| R-070..R-079 | run state machine (rizzd-core::run) |
| R-080..R-099 | agent loop (rizzd-core::agent) |
| R-100..R-104 | tools (rizzd-core::tool) |
| R-110..R-114 | test runner and project files (rizzd-core::testrun, rizzd-core::project) |
| R-120..R-129 | question cards (rizzd-core::questions) |
| R-130..R-137 | run log, changelog, version log and memory (rizzd-core::log, rizzd-core::memory) |
| R-140..R-149 | git checkpoints (rizzd-git) |
| R-150..R-159 | router and model providers (rizzd-models) |
| R-160..R-167 | rizzd as an ACP agent (rizzd-acp::agent) |
| R-170..R-177 | rizzd as an ACP client (rizzd-acp::client) |
| R-180..R-189 | rizzd's MCP server (rizzd-mcp::server) |
| R-190..R-195 | outside MCP servers (rizzd-mcp::config, rizzd-mcp::hub) |
| R-200..R-209 | the daemon and the command line (rizzd) |
| R-210..R-211 | progress report and the status command (rizzd-core::progress, rizzd) |
| R-212..R-217 | code locks (rizzd-core::locks, rizzd-core::gates, rizzd-acp::client, rizzd) |
| R-218..R-220 | tests that pass before code, and the spec cross-check (rizzd-core::agent) |
| R-221..R-237 | questions that block one task, the question store, skipped and partial answers, questions asked up front, deviations and drafted changes (rizzd-core::questions, rizzd-core::pending, rizzd-core::agent, rizzd, rizzd-mcp) |
| R-240..R-245 | permission modes, the permission policy and outside tools in Plan and Review (rizzd-core::permissions, rizzd-core::mode, rizzd-acp::client, rizzd-mcp) |
| R-250..R-256 | approved paths, enforced locks, worktrees, lock warnings and locking a selected block (rizzd-core::locks, rizzd-acp::client, rizzd) |
| R-257..R-259 | anchored comments and scoped edits (rizzd-core::comments, rizzd-core::agent, rizzd-acp::agent, rizzd) |

### Question kinds
| Kind | Raised when | Options (index: text) | Answer effect on the task |
| --- | --- | --- | --- |
| `tests_passed_before_code` | the task's tests pass before any code was written (R-218) | 0: The feature already exists: mark the task done; 1: Strengthen the tests through the change flow | 0 done, 1 stays blocked |
| `step_limit` | the run used `max_steps` model steps (R-079) | 0: Extend: run the task again; 1: Stop the task | 0 todo, 1 stays blocked |
| `drift` | the drift check flagged the green diff (R-095) | 0: Remove what the spec does not ask for; 1: Change the spec to include it | 0 todo, 1 stays blocked and a change is drafted |
| `spec_conflict` | the spec cross-check found a contradiction (R-219) | 0: Keep the spec as it is and build the task; 1: Change the spec first | 0 todo, 1 stays blocked and a change is drafted |
| `deviation` | an ACP prompt asks for something the spec does not cover (R-227) | none: the answer says how the requirement should read | a change is drafted (R-233) |
| `clarification` | the user skipped an agent's question or left part of it open (R-231) | the question's options, or none | the task, if any, goes back to `todo` |

### Decisions (r4)
These open questions of r3 were confirmed as written:
- The run that first observes red does not count toward `max_consecutive_failures` (R-074, R-089). (r3 question 5)
- The end-to-end tests need `git` and Python 3 with pytest (`RIZZD_TEST_PYTHON`); the terminal tests of R-217 and R-253 run rizzd in a pseudo-terminal. (r3 question 7)
- "Earlier tests" for the green gate are the tests of tasks already marked done, not the whole suite (R-047, R-209). (r3 question 8)
- A skipped test never counts as passing (R-016, R-048). (r3 question 9)
- A project with no `tests.lock.json` is not refused: the agent loop locks the existing tests for the run, and now also warns (R-098). (r3 question 11)
- A model reply with no tool calls is a claim of "done": rizzd runs the tests itself and finishes only when they are green (R-093). (r3 question 12)
- Restoring the last stable checkpoint keeps the files no checkpoint holds, and now lists them (R-147, R-207). (r3 question 15)
- `rizzd status` runs the whole test suite every time (R-211). (r3 question 19)
- A lock marker with no unlock marker locks the rest of the file, and rizzd now warns about it (R-213, R-255). (r3 question 23)
- Lock markers count only on comment lines; a marker inside a string or in prose locks nothing (R-213). (r3 question 26)

These were changed in r4: the spec gate's cross-check (r3 question 1, R-219..R-220); tests that pass before any code (2, R-072, R-218); questions that block only their task (3, R-221..R-226); drift that blocks and deviations that go through the change flow (4, R-095, R-227, R-228, R-233, R-234); outside MCP tools allowed in Plan and Review only from an allowlist (6, R-190, R-194, R-195, R-244, R-245); new test files that need approval (10, R-050, R-055, R-057, R-174, R-176); invalid answers that show the card again (13, R-121, R-128, R-229); skipped and partly answered questions that become pending clarifying questions instead of being decided for the user, and clarifying questions asked up front in one batch before a spec change is drafted or code is written (with 3 and 13, at Ethan's request, R-225, R-228, R-230..R-232, R-236, R-237); the step limit that asks to extend (14, R-079, R-221); enforced locks, by read-only files and a watch during the turn, then by worktrees (16 and 21, R-251..R-254); four permission modes (17, R-240..R-243); `ask_user`'s reason (18, R-187); regressed tasks in the progress report (20, R-210, R-211); only the user adds locks (22, R-214, R-253); partial reverts (24, R-216, R-252); and approved paths that lift a lock for one revision (25, R-250). Also new in r4, at Ethan's request: the back end for the editor's right-click entries: locking and unlocking a selected block of lines from the command line (R-256), and anchored comments that go with the next prompt or run as an edit limited to their lines (R-257..R-259).

## Future work (Phase 2)
Notes for the IDE, with no requirements yet; they wait for the product spec:
- Vector search (RAG) over the spec, so the spec cross-check (R-219) stays cheap on large specs.
- Pending questions pinned at the bottom of the IDE, so they are in view after the user has been away.
- The editor is built on VSCodium and keeps its standard right-click menus exactly as they are; RizzCode only adds entries to them, and no others unless Ethan asks (reference points: Cursor 3.28, where Ctrl+K adds the selection to the agent chat, and Antigravity's "Add to Chat" menus and inline comments):
  - on code: "Comment" (an instruction anchored to the selection or line, then "Queue for next prompt" or "Edit with AI", the second shown as an inline diff to accept or reject), "Add to chat" (the selection, with a comment field in the same flow), "New conversation" (starts a new agent conversation with the selection and an optional comment attached), "Lock selection" (or "Unlock" inside a locked block) and "Lock file" (or "Unlock file");
  - on a file or folder in the file tree, and on an editor tab: "Add to chat" and "Lock" (or "Unlock").
  Comments reach rizzd as anchored comments (R-257..R-259), so every edit they produce goes through the gate stack; the lock entries call `rizzd lock` and `rizzd unlock` (R-217, R-256). Locked blocks are marked in the gutter.
- Confirming `lock`, `unlock` and `approve` through the editor over ACP, in place of the terminal prompt.
- An editor view of drafted spec changes, to approve the spec diff and the test diff separately.

## Test lock
These paths are locked by SHA-256 in `rizzcode/tests.lock.json`: every file under `crates/*/tests/**` (tests and their support files), this spec (`rizzcode/spec/master-spec.md`) and `rizzcode/tests.map.json`; `rizzcode/tests.lock.json` itself is owned by humans.
Coding agents (rizzd included) must not edit, delete, rename, skip or weaken any of them to get green: no `#[ignore]`, no added `#[should_panic]`, no `cfg` gating, no early return, no loosened assertion, no edited fixture. Code changes go under `crates/*/src/**` only; `xtask/` and `.github/` are human-owned.
CI runs `cargo xtask verify --cargo-list` on every commit. It fails when a locked file was modified, deleted or added; when the spec, map and lock disagree on the revision; when a requirement has no test or the map names one the spec lacks; when a `test_rNNN_` function is unmapped, mapped twice or mapped under another ID; when a test file contains `#[ignore`; and when `cargo test --workspace -- --list` does not list a mapped test.
A change to the spec or the tests goes through the change flow (R-060..R-064): a reason, a unified diff of this spec and a unified diff of the tests and map. A human approves the spec diff and the test diff separately, applies both, bumps `Revision:`, records the entry in the version log, and then runs `cargo xtask lock`. No agent ever runs `cargo xtask lock`.

## Open questions
These are interpretation choices made while writing the r4 tests. Each needs a human to confirm it or to change the spec and tests through the change flow. The numbers go on from r3's.
27. A blocked task is unblocked only by answering its question; option 1 of `tests_passed_before_code` and `step_limit` keeps it blocked until the user runs it by name (`rizzd run --task T-001`), which runs a blocked task too (R-221, R-225).
28. "Extend" starts a fresh run of the task from the files as they are, with a new step budget and the answered question in its first message; it does not carry the earlier chat over (R-225).
29. Unattended runs (`rizzd run --unattended`) are where "no one answers": only there does the step limit still stop the run instead of raising a question; every other question is still raised (R-221).
30. A spec contradiction blocks the task before any model step; a conflict that is only a warning is reported and the run goes on (R-219).
31. A drafted change is only a proposal: it waits in `rizzcode/changes/` for the user, who applies it, bumps the revision and locks, as for every change (R-233).
32. In `auto`, reads are allowed always, writes and deletes once at a time (each one is checked again), and commands and outside tool calls ask; `full_access` never asks; `dangerously_bypass` answers `allow_always` to everything the gates allow, so the agent stops asking, but rizzd still checks every `fs/` write and still enforces locks (R-241).
33. "Always allow" on a permission card holds for the rest of the session or run and for the same action only, and rizzd still answers the agent `allow_once`, so each later request is checked by the gates again (R-242, R-243).
34. The user approves the paths a change needs with `rizzd approve <path>...`, for the current spec revision only; tying approvals to a drafted change can come later (R-250, R-253).
35. Confirmation at a terminal stops agents whose shell has no terminal; an agent that runs commands in a pseudo-terminal could still answer, which is why worktree isolation (R-254) follows (R-253).
36. Worktree isolation is a switch on the ACP client; rizzd turns it on for every outside agent it starts once R-254 is implemented (R-254).
37. `rizzd lock app.py:3-5` puts the markers outside the selected lines, so the selection stays as it was and the block grows to lines 3-7; the output names the new range (R-256).
38. `rizzd unlock` with a block range removes every locked block that overlaps the range, so the user can select any line inside a block to unlock it (R-256).
39. Comment syntax comes from the file's extension or name (the table under R-256); a file type outside the table is refused rather than guessed (R-256).
40. Right-clicking a folder locks it as a folder: `rizzd lock vendor` adds `vendor/` when `vendor` is a folder (R-256).
41. Queuing comments is the editor's job: it sends the queued comments with the next prompt, and rizzd keeps no queue of its own (R-259).
42. Comments ride on `session/prompt` in `_meta.rizzcode.comments`, ACP's extension field, so an ACP client that knows nothing of them still works (R-259).
43. "Edit with AI" is a normal run of the task the prompt names, or of the next ready task, with every gate (spec, red, green, test guard, lock guard, mode policy) plus the scope; with no ready task nothing runs, as for any prompt. So an edit to code whose tests already pass stops with `TestsPassedBeforeCode` (R-218) until a failing test exists (R-258).
44. The inline diff to accept or reject is Phase 2: in Phase 1 an allowed scoped edit is written like any other edit and can be undone from its checkpoint (R-258).
45. In Phase 1 an agent asks the user only through MCP `ask_user` (outside agents; rizzd's own loop has no ask tool), so clarifying questions name no task; the agent is told what is pending and keeps going on work that does not depend on it. When rizzd's own loop gets an ask tool, an open point will block its task as R-221 does (R-231).
46. "Let AI decide" stays: it is the user's own choice on the card, not a decision made for them. Skipping is a new button on the card (R-230).
47. An answer the checker cannot read counts as leaving the whole question open, the same "never pass silently" rule as the drift and spec cross-checks (R-232).
48. "New conversation" in the editor needs no new back end: the editor opens a new ACP session and sends the selection as a queued comment with the first prompt (R-259).
49. "Up front" is checked at the two points where rizzd starts something from the user's words: drafting a spec change (R-236) and running a task from an ACP prompt (R-237). A task run from the spec alone needs no batch, because its requirements already carry a `Done when:` line and the spec gate checks them (R-237).
50. The batch is whatever the checker returns in one call; rizzd does not ask a second round unless an answer itself leaves something open, which R-231 then handles (R-236, R-237).
51. Answering the last clarification puts a task back to `todo` but does not start it; the next prompt or `rizzd run` runs it, so the user sees the answers settle before any code is written (R-237).
