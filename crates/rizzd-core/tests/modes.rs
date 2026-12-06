//! Mode policy: R-030..R-033.

use rizzd_core::gates::{GateDecision, Refusal};
use rizzd_core::mode::{Action, Mode, ModePolicy};
use std::path::PathBuf;

fn policy() -> ModePolicy {
    ModePolicy::default()
}

fn write(p: &str) -> Action {
    Action::Write { path: PathBuf::from(p) }
}

fn delete(p: &str) -> Action {
    Action::Delete { path: PathBuf::from(p) }
}

fn exec() -> Action {
    Action::Exec { command: "rm -rf build".into() }
}

fn assert_forbidden(mode: Mode, action: &Action) {
    match policy().check(mode, action) {
        GateDecision::Refuse { refusal: Refusal::ModeForbids { mode: m, .. } } => assert_eq!(m, mode),
        other => panic!("{mode:?} should forbid {action:?}, got {other:?}"),
    }
}

#[test]
fn test_r030_read_run_tests_and_ask_are_allowed_in_every_mode() {
    for mode in [Mode::Plan, Mode::Code, Mode::Review] {
        for action in [Action::Read { path: "wc.py".into() }, Action::RunTests, Action::Ask] {
            assert_eq!(policy().check(mode, &action), GateDecision::Allow, "{mode:?} {action:?}");
        }
    }
}

#[test]
fn test_r031_plan_mode_writes_only_plan_and_test_files() {
    for p in [
        "rizzcode/spec/master-spec.md",
        "rizzcode/diagrams/a.mmd",
        "rizzcode/tests/test_wc.py",
        "rizzcode/tests.map.json",
        "rizzcode/tasks.json",
    ] {
        assert_eq!(policy().check(Mode::Plan, &write(p)), GateDecision::Allow, "{p}");
    }
    assert_forbidden(Mode::Plan, &write("wc.py"));
    assert_forbidden(Mode::Plan, &delete("wc.py"));
    assert_forbidden(Mode::Plan, &exec());
}

#[test]
fn test_r032_code_mode_allows_writes_deletes_and_exec() {
    for action in [write("wc.py"), delete("old.py"), exec(), write("rizzcode/tests/test_new.py")] {
        assert_eq!(policy().check(Mode::Code, &action), GateDecision::Allow, "{action:?}");
    }
}

#[test]
fn test_r033_review_mode_writes_only_annotations() {
    assert_eq!(policy().check(Mode::Review, &write("rizzcode/annotations/wc.md")), GateDecision::Allow);
    assert_forbidden(Mode::Review, &write("wc.py"));
    assert_forbidden(Mode::Review, &write("rizzcode/spec/master-spec.md"));
    assert_forbidden(Mode::Review, &write("rizzcode/tests/test_wc.py"));
    assert_forbidden(Mode::Review, &delete("wc.py"));
    assert_forbidden(Mode::Review, &exec());
}
