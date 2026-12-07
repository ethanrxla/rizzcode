//! The run state machine: R-070..R-078.

use rizzd_core::gates::{GateDecision, Refusal};
use rizzd_core::ids::TestName;
use rizzd_core::results::{TestOutcome, TestResults};
use rizzd_core::run::{RunConfig, RunEventIn, RunMachine, RunState, StopReason};

fn t(n: &str) -> TestName {
    TestName::new(n)
}

fn tests_ran(entries: &[(&str, bool)]) -> RunEventIn {
    let mut results = TestResults::new();
    for (name, pass) in entries {
        let o = if *pass { TestOutcome::Passed } else { TestOutcome::Failed { message: None } };
        results.record(t(name), o).unwrap();
    }
    RunEventIn::TestsRan { results, task_tests: vec![t("test_task")], earlier_tests: vec![t("test_old")] }
}

fn machine(max_steps: u32, max_failures: u32) -> RunMachine {
    RunMachine::new(RunConfig { max_steps, max_consecutive_failures: max_failures })
}

fn to_red() -> RunMachine {
    let mut m = machine(50, 3);
    m.handle(RunEventIn::Start).unwrap();
    m.handle(RunEventIn::Gate(GateDecision::Allow)).unwrap();
    m
}

fn to_green() -> RunMachine {
    let mut m = to_red();
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    m
}

#[test]
fn test_r070_starts_idle_and_start_moves_to_gating() {
    let mut m = machine(10, 3);
    assert_eq!(m.state(), &RunState::Idle);
    assert_eq!(m.handle(RunEventIn::Start).unwrap(), &RunState::Gating);
}

#[test]
fn test_r070_terminal_states() {
    assert!(RunState::TaskDone.is_terminal());
    assert!(RunState::Stopped { reason: StopReason::Cancelled }.is_terminal());
    assert!(RunState::Refused { refusal: Refusal::NoRequirement }.is_terminal());
    for live in [RunState::Idle, RunState::Gating, RunState::Red, RunState::Green, RunState::Checkpointing] {
        assert!(!live.is_terminal(), "{live:?}");
    }
}

#[test]
fn test_r071_gate_decides_refused_or_red() {
    let mut m = machine(10, 3);
    m.handle(RunEventIn::Start).unwrap();
    let state = m.handle(RunEventIn::Gate(GateDecision::refuse(Refusal::NoRequirement))).unwrap();
    assert_eq!(state, &RunState::Refused { refusal: Refusal::NoRequirement });
    assert_eq!(to_red().state(), &RunState::Red);
}

#[test]
fn test_r072_red_moves_to_green_when_a_task_test_fails() {
    let mut m = to_red();
    m.handle(tests_ran(&[("test_task", true), ("test_old", false)])).unwrap();
    assert_eq!(m.state(), &RunState::Red, "an earlier test failing is not red for this task");
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    assert_eq!(m.state(), &RunState::Green);
}

#[test]
fn test_r072_red_with_everything_passing_stops_tests_passed_before_code() {
    let mut m = to_red();
    m.handle(tests_ran(&[("test_task", true), ("test_old", true)])).unwrap();
    assert_eq!(m.state(), &RunState::Stopped { reason: StopReason::TestsPassedBeforeCode { tests: vec![t("test_task")] } });
}

#[test]
fn test_r073_green_to_checkpointing_to_task_done() {
    let mut m = to_green();
    m.handle(tests_ran(&[("test_task", true), ("test_old", false)])).unwrap();
    assert_eq!(m.state(), &RunState::Green, "earlier tests must pass too");
    m.handle(tests_ran(&[("test_task", true), ("test_old", true)])).unwrap();
    assert_eq!(m.state(), &RunState::Checkpointing);
    m.handle(RunEventIn::Checkpointed { stable: true }).unwrap();
    assert_eq!(m.state(), &RunState::TaskDone);
}

#[test]
fn test_r073_unstable_checkpoints_do_not_finish_the_task() {
    let mut m = to_green();
    m.handle(RunEventIn::Checkpointed { stable: false }).unwrap();
    assert_eq!(m.state(), &RunState::Green);
    let mut red = to_red();
    red.handle(RunEventIn::Checkpointed { stable: false }).unwrap();
    assert_eq!(red.state(), &RunState::Red);
    let mut c = to_green();
    c.handle(tests_ran(&[("test_task", true), ("test_old", true)])).unwrap();
    c.handle(RunEventIn::Checkpointed { stable: false }).unwrap();
    assert_eq!(c.state(), &RunState::Green);
}

#[test]
fn test_r074_stops_when_a_task_test_keeps_failing() {
    let mut m = to_green(); // the red run does not count
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    assert_eq!(m.state(), &RunState::Green);
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    assert_eq!(m.state(), &RunState::Stopped { reason: StopReason::TestKeepsFailing { test: t("test_task"), attempts: 3 } });
}

#[test]
fn test_r074_a_pass_resets_the_failure_count() {
    let mut m = to_green();
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    m.handle(tests_ran(&[("test_task", true), ("test_old", false)])).unwrap();
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    m.handle(tests_ran(&[("test_task", false), ("test_old", true)])).unwrap();
    assert_eq!(m.state(), &RunState::Green);
}

#[test]
fn test_r075_stops_at_the_step_limit() {
    let mut m = machine(2, 3);
    m.handle(RunEventIn::Start).unwrap();
    m.handle(RunEventIn::Gate(GateDecision::Allow)).unwrap();
    m.handle(RunEventIn::StepTaken).unwrap();
    assert_eq!(m.state(), &RunState::Red);
    assert_eq!(m.steps(), 1);
    m.handle(RunEventIn::StepTaken).unwrap();
    assert_eq!(m.state(), &RunState::Stopped { reason: StopReason::MaxSteps });
}

#[test]
fn test_r076_cancel_stops_any_live_state() {
    for mut m in [machine(9, 3), to_red(), to_green()] {
        m.handle(RunEventIn::Cancel).unwrap();
        assert_eq!(m.state(), &RunState::Stopped { reason: StopReason::Cancelled });
    }
    let mut waiting = to_green();
    waiting.handle(RunEventIn::QuestionAsked).unwrap();
    waiting.handle(RunEventIn::Cancel).unwrap();
    assert_eq!(waiting.state(), &RunState::Stopped { reason: StopReason::Cancelled });
}

#[test]
fn test_r077_questions_pause_and_resume() {
    let mut m = to_green();
    m.handle(RunEventIn::QuestionAsked).unwrap();
    assert_eq!(m.state(), &RunState::AwaitingUser { resume: Box::new(RunState::Green) });
    m.handle(RunEventIn::QuestionAnswered).unwrap();
    assert_eq!(m.state(), &RunState::Green);
    assert!(m.handle(RunEventIn::QuestionAnswered).is_err(), "nothing to answer");
}

#[test]
fn test_r078_invalid_events_leave_the_state_unchanged() {
    let mut idle = machine(9, 3);
    assert!(idle.handle(tests_ran(&[("test_task", false)])).is_err());
    assert_eq!(idle.state(), &RunState::Idle);

    let mut gating = machine(9, 3);
    gating.handle(RunEventIn::Start).unwrap();
    assert!(gating.handle(RunEventIn::StepTaken).is_err());
    assert!(gating.handle(RunEventIn::Start).is_err());
    assert_eq!(gating.state(), &RunState::Gating);

    let mut done = to_green();
    done.handle(tests_ran(&[("test_task", true), ("test_old", true)])).unwrap();
    done.handle(RunEventIn::Checkpointed { stable: true }).unwrap();
    for e in [RunEventIn::Cancel, RunEventIn::StepTaken, RunEventIn::Start] {
        assert!(done.handle(e).is_err());
    }
    assert_eq!(done.state(), &RunState::TaskDone);
}
