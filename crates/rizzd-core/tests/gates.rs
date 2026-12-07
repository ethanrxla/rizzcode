//! Spec gate, red gate, green gate, refusal text and the gate stack:
//! R-040..R-050.

use rizzd_core::gates::{GateDecision, GateStack, GreenGate, RedGate, Refusal, SpecGate, StepVerdict};
use rizzd_core::guard::{TestGuard, TestLock};
use rizzd_core::ids::{ReqId, TaskId, TestName};
use rizzd_core::locks::LockGuard;
use rizzd_core::mode::{Action, Mode, ModePolicy};
use rizzd_core::paths::PathPolicy;
use rizzd_core::project::{Task, TaskStatus};
use rizzd_core::results::{TestOutcome, TestResults};
use rizzd_core::spec::{MasterSpec, Requirement};
use rizzd_core::testmap::TestMap;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn t(name: &str) -> TestName {
    TestName::new(name)
}

fn spec() -> MasterSpec {
    let req = |n: u32, done: bool| Requirement {
        id: ReqId::new(n),
        title: format!("R{n}"),
        text: "When x, the system shall y.".into(),
        done_when: done.then(|| "y happens".to_owned()),
    };
    MasterSpec {
        title: "Toy".into(),
        revision: 1,
        goal: Some("Goal.".into()),
        constraints: vec!["One".into()],
        requirements: vec![req(1, true), req(2, false), req(3, true)],
    }
}

fn map() -> TestMap {
    let mut requirements = BTreeMap::new();
    requirements.insert(ReqId::new(1), vec![t("test_r001_a")]);
    requirements.insert(ReqId::new(2), vec![t("test_r002_a")]);
    TestMap { spec_revision: 1, requirements }
}

fn task(reqs: &[u32]) -> Task {
    Task {
        id: TaskId::new("T-001"),
        title: "Task".into(),
        requirements: reqs.iter().copied().map(ReqId::new).collect(),
        depends_on: vec![],
        status: TaskStatus::Todo,
    }
}

fn refused(d: GateDecision) -> Refusal {
    match d {
        GateDecision::Refuse { refusal } => refusal,
        GateDecision::Allow => panic!("expected a refusal"),
    }
}

fn results(entries: &[(&str, bool)]) -> TestResults {
    let mut r = TestResults::new();
    for (name, pass) in entries {
        let outcome = if *pass { TestOutcome::Passed } else { TestOutcome::Failed { message: None } };
        r.record(t(name), outcome).unwrap();
    }
    r
}

#[test]
fn test_r040_spec_gate_refuses_a_task_with_no_requirement() {
    assert_eq!(refused(SpecGate::check(&task(&[]), &spec(), &map())), Refusal::NoRequirement);
}

#[test]
fn test_r041_spec_gate_refuses_an_unknown_requirement() {
    assert_eq!(refused(SpecGate::check(&task(&[1, 9]), &spec(), &map())), Refusal::UnknownRequirement { id: ReqId::new(9) });
}

#[test]
fn test_r042_spec_gate_refuses_a_requirement_without_done_condition() {
    assert_eq!(refused(SpecGate::check(&task(&[2]), &spec(), &map())), Refusal::NoDoneCondition { id: ReqId::new(2) });
}

#[test]
fn test_r043_spec_gate_refuses_a_requirement_without_tests() {
    assert_eq!(refused(SpecGate::check(&task(&[3]), &spec(), &map())), Refusal::NoTests { id: ReqId::new(3) });
}

#[test]
fn test_r044_spec_gate_refuses_when_spec_has_no_goal_or_constraint() {
    let mut no_goal = spec();
    no_goal.goal = None;
    assert_eq!(refused(SpecGate::check(&task(&[1]), &no_goal, &map())), Refusal::SpecNotReady);
    let mut no_constraints = spec();
    no_constraints.constraints.clear();
    assert_eq!(refused(SpecGate::check(&task(&[1]), &no_constraints, &map())), Refusal::SpecNotReady);
}

#[test]
fn test_r044_spec_gate_allows_a_ready_task() {
    assert_eq!(SpecGate::check(&task(&[1]), &spec(), &map()), GateDecision::Allow);
}

#[test]
fn test_r045_red_gate_refuses_source_edits_until_a_task_test_fails() {
    let mut red = RedGate::new(vec![t("test_r001_a")], PathPolicy::default());
    assert!(!red.is_red_observed());
    assert_eq!(refused(red.check_write(Path::new("wc.py"))), Refusal::NoRedTest);

    red.observe(&results(&[("test_r001_a", true), ("test_other", false)]));
    assert_eq!(refused(red.check_write(Path::new("wc.py"))), Refusal::NoRedTest, "only task tests count");

    red.observe(&results(&[("test_r001_a", false)]));
    assert!(red.is_red_observed());
    assert_eq!(red.check_write(Path::new("wc.py")), GateDecision::Allow);

    red.observe(&results(&[("test_r001_a", true)]));
    assert_eq!(red.check_write(Path::new("wc.py")), GateDecision::Allow, "red stays observed");
}

#[test]
fn test_r046_red_gate_never_blocks_non_source_files() {
    let red = RedGate::new(vec![t("test_r001_a")], PathPolicy::default());
    for p in ["rizzcode/tests/test_wc.py", "rizzcode/spec/master-spec.md", "README.md", "rizzcode/annotations/a.md"] {
        assert_eq!(red.check_write(Path::new(p)), GateDecision::Allow, "{p}");
    }
}

#[test]
fn test_r047_green_gate_done_when_task_and_earlier_tests_pass() {
    let r = results(&[("test_new", true), ("test_old", true), ("test_unrelated", false)]);
    assert_eq!(GreenGate::evaluate(&[t("test_new")], &[t("test_old")], &r), StepVerdict::Done);
}

#[test]
fn test_r048_green_gate_lists_failing_and_missing_tests() {
    let mut r = results(&[("test_b", false), ("test_old", false)]);
    r.record(t("test_s"), TestOutcome::Skipped).unwrap();
    let verdict = GreenGate::evaluate(&[t("test_b"), t("test_s"), t("test_a")], &[t("test_old"), t("test_gone")], &r);
    assert_eq!(
        verdict,
        StepVerdict::NotDone { failing: vec![t("test_b"), t("test_old"), t("test_s")], missing: vec![t("test_a"), t("test_gone")] }
    );
}

#[test]
fn test_r049_refusals_explain_themselves() {
    let cases = [
        (Refusal::NoTests { id: ReqId::new(3) }, "R-003"),
        (Refusal::NoDoneCondition { id: ReqId::new(2) }, "R-002"),
        (Refusal::UnknownRequirement { id: ReqId::new(9) }, "R-009"),
        (Refusal::NoRedTest, "failing test"),
        (Refusal::TestProtected { path: PathBuf::from("rizzcode/tests/test_wc.py") }, "rizzcode/tests/test_wc.py"),
        (Refusal::SkipMarker { path: PathBuf::from("t.py"), marker: "@pytest.mark.skip".into() }, "@pytest.mark.skip"),
        (Refusal::ModeForbids { mode: Mode::Plan, action: "write wc.py".into() }, "plan"),
        (Refusal::OutsideRoot { path: PathBuf::from("../x") }, "../x"),
    ];
    for (refusal, needle) in cases {
        let text = refusal.to_string();
        assert!(text.contains(needle), "{refusal:?} -> {text:?} should mention {needle:?}");
    }
}

fn stack(dir: &Path, mode: Mode) -> GateStack {
    let mut files = BTreeMap::new();
    files.insert("rizzcode/tests/test_wc.py".to_owned(), "0".repeat(64));
    let lock = TestLock { spec_revision: 1, files };
    GateStack {
        root: dir.to_path_buf(),
        mode,
        mode_policy: ModePolicy::default(),
        locks: LockGuard::default(),
        guard: TestGuard::new(lock, PathPolicy::default()),
        red: RedGate::new(vec![t("test_r001_a")], PathPolicy::default()),
    }
}

#[test]
fn test_r050_gate_stack_applies_mode_then_guard_then_red() {
    let dir = tempfile::tempdir().unwrap();
    let w = |p: &str| Action::Write { path: PathBuf::from(p) };

    let review = stack(dir.path(), Mode::Review);
    assert!(matches!(refused(review.check(&w("rizzcode/tests/test_wc.py"), Some("x"))), Refusal::ModeForbids { .. }), "mode first");

    let mut code = stack(dir.path(), Mode::Code);
    assert!(matches!(refused(code.check(&w("rizzcode/tests/test_wc.py"), Some("x"))), Refusal::TestProtected { .. }));
    assert_eq!(refused(code.check(&w("wc.py"), Some("print(1)"))), Refusal::NoRedTest);
    assert_eq!(code.check(&Action::Read { path: "wc.py".into() }, None), GateDecision::Allow);
    assert_eq!(
        refused(code.check(&w("rizzcode/tests/test_new.py"), Some("def test_r001_b(): pass"))),
        Refusal::TestNotApproved { path: PathBuf::from("rizzcode/tests/test_new.py") }
    );
    code.guard.approve("rizzcode/tests/test_new.py");
    assert_eq!(code.check(&w("rizzcode/tests/test_new.py"), Some("def test_r001_b(): pass")), GateDecision::Allow);

    code.red.observe(&results(&[("test_r001_a", false)]));
    assert_eq!(code.check(&w("wc.py"), Some("print(1)")), GateDecision::Allow);
}
