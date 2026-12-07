//! Permission modes and outside tools in Plan and Review: R-241 (the permission policy) and R-244 (the tool allowlist).

use rizzd_core::gates::{GateDecision, GateStack, RedGate, Refusal};
use rizzd_core::guard::{TestGuard, TestLock};
use rizzd_core::ids::TestName;
use rizzd_core::locks::{CodeLocks, LockGuard};
use rizzd_core::mode::{Action, Mode, ModePolicy, ToolAllowlist};
use rizzd_core::paths::PathPolicy;
use rizzd_core::permissions::{Permission, PermissionMode, PermissionPolicy, permit};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn actions() -> Vec<(&'static str, Action)> {
    vec![
        ("read", Action::Read { path: "wc.py".into() }),
        ("write", Action::Write { path: "wc.py".into() }),
        ("delete", Action::Delete { path: "old.py".into() }),
        ("exec", Action::Exec { command: "pytest".into() }),
        ("tool", Action::CallTool { tool: "docs__lookup".into() }),
        ("tests", Action::RunTests),
        ("ask", Action::Ask),
    ]
}

#[test]
fn test_r241_the_policy_table() {
    use Permission::*;
    let table: [(PermissionMode, [Permission; 7]); 4] = [
        (PermissionMode::Manual, [Ask, Ask, Ask, Ask, Ask, AllowOnce, AllowOnce]),
        (PermissionMode::Auto, [AllowAlways, AllowOnce, AllowOnce, Ask, Ask, AllowOnce, AllowOnce]),
        (PermissionMode::FullAccess, [AllowAlways, AllowOnce, AllowOnce, AllowOnce, AllowOnce, AllowOnce, AllowOnce]),
        (PermissionMode::DangerouslyBypass, [AllowAlways; 7]),
    ];
    for (mode, expected) in table {
        for ((name, action), want) in actions().into_iter().zip(expected) {
            assert_eq!(PermissionPolicy::decide(mode, &action), want, "{mode:?} {name}");
        }
    }
}

fn stack(root: &Path, mode: Mode) -> GateStack {
    let mut files = BTreeMap::new();
    files.insert("rizzcode/tests/test_wc.py".to_owned(), "0".repeat(64));
    GateStack {
        root: root.to_path_buf(),
        mode,
        mode_policy: ModePolicy::default(),
        locks: LockGuard::new(CodeLocks::from_json(r#"{"paths": ["vendor/"]}"#).unwrap()),
        guard: TestGuard::new(TestLock { spec_revision: 1, files }, PathPolicy::default()),
        red: RedGate::new(vec![TestName::new("test_r001_a")], PathPolicy::default()),
    }
}

#[test]
fn test_r241_no_mode_lets_a_refused_action_through() {
    let dir = tempfile::tempdir().unwrap();
    let code = stack(dir.path(), Mode::Code);
    let plan = stack(dir.path(), Mode::Plan);
    let w = |p: &str| Action::Write { path: PathBuf::from(p) };
    for mode in [PermissionMode::Manual, PermissionMode::Auto, PermissionMode::FullAccess, PermissionMode::DangerouslyBypass] {
        assert!(matches!(permit(&code, mode, &w("rizzcode/tests/test_wc.py"), Some("x")), Err(Refusal::TestProtected { .. })), "{mode:?}");
        assert_eq!(permit(&code, mode, &w("wc.py"), Some("x")), Err(Refusal::NoRedTest), "{mode:?}");
        assert!(matches!(permit(&code, mode, &w("vendor/a.py"), Some("x")), Err(Refusal::Locked { .. })), "{mode:?}");
        assert!(
            matches!(
                permit(&plan, mode, &Action::Exec { command: "make".into() }, None),
                Err(Refusal::ModeForbids { mode: Mode::Plan, .. })
            ),
            "{mode:?}"
        );
    }
    assert_eq!(permit(&code, PermissionMode::DangerouslyBypass, &Action::Read { path: "wc.py".into() }, None), Ok(Permission::AllowAlways));
    assert_eq!(permit(&code, PermissionMode::Auto, &Action::Exec { command: "make".into() }, None), Ok(Permission::Ask));
}

#[test]
fn test_r244_outside_tools_in_plan_and_review_need_the_allowlist() {
    let mut allow = ToolAllowlist::default();
    allow.allow("docs", "lookup");
    let policy = ModePolicy { tools: allow, ..ModePolicy::default() };
    let call = |tool: &str| Action::CallTool { tool: tool.into() };
    for mode in [Mode::Plan, Mode::Review, Mode::Code] {
        assert_eq!(policy.check(mode, &call("docs__lookup")), GateDecision::Allow, "{mode:?}");
    }
    for mode in [Mode::Plan, Mode::Review] {
        let refusal = Refusal::ToolNotAllowed { tool: "docs__mutate".into(), mode };
        assert_eq!(policy.check(mode, &call("docs__mutate")), GateDecision::refuse(refusal.clone()));
        let text = refusal.to_string();
        assert!(text.contains("docs__mutate") && text.contains("allow"), "{text}");
    }
    assert_eq!(policy.check(Mode::Code, &call("docs__mutate")), GateDecision::Allow);

    let mut all = ToolAllowlist::default();
    all.allow("issues", "*");
    assert!(all.allows("issues__create_issue"));
    assert!(!all.allows("docs__lookup"));
}
