//! Code locks: R-212..R-215 (lock file, locked blocks, lock guard, gate stack), and R-250, R-252, R-255
//! (approved paths, reverting only the locked parts, unclosed markers).
//! Marker lines are built from strings so that this file holds no marker line.

use rizzd_core::gates::{GateDecision, GateStack, RedGate, Refusal};
use rizzd_core::guard::{EditKind, TestGuard, TestLock};
use rizzd_core::ids::TestName;
use rizzd_core::locks::{ApprovedPaths, CodeLocks, LockGuard, LocksError, locked_blocks, revert_locked, unclosed_locks};
use rizzd_core::mode::{Action, Mode, ModePolicy};
use rizzd_core::paths::PathPolicy;
use rizzd_core::results::{TestOutcome, TestResults};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LOCK: &str = "rizzcode:lock";
const UNLOCK: &str = "rizzcode:unlock";

fn locks(json: &str) -> CodeLocks {
    CodeLocks::from_json(json).expect("valid lock file")
}

fn refused(d: GateDecision) -> Refusal {
    d.refusal().cloned().unwrap_or_else(|| panic!("expected a refusal"))
}

fn locked(path: &str, lines: Option<(usize, usize)>) -> Refusal {
    Refusal::Locked { path: PathBuf::from(path), lines }
}

#[test]
fn test_r212_reads_patterns_and_matches_paths() {
    let l = locks(r#"{"paths": ["vendor/", "src/billing.rs", "**/*.lock", "legacy\\old.py"]}"#);
    assert_eq!(l.patterns(), ["vendor/", "src/billing.rs", "**/*.lock", "legacy/old.py"]);
    for p in ["vendor/a/b.rs", "src/billing.rs", "Cargo.lock", "sub/x.lock", "legacy/old.py", "legacy\\old.py", ".rizzcode/locks.json"] {
        assert!(l.is_locked(Path::new(p)), "{p} should be locked");
    }
    for p in ["vendored/a.rs", "src/billing.rs.bak", "src/main.rs"] {
        assert!(!l.is_locked(Path::new(p)), "{p} should not be locked");
    }
    assert_eq!(CodeLocks::from_json(&l.to_json()).unwrap(), l);
}

#[test]
fn test_r212_missing_file_locks_only_itself_and_bad_files_fail() {
    let dir = tempfile::tempdir().unwrap();
    let l = CodeLocks::load(dir.path()).expect("no lock file is fine");
    assert!(l.patterns().is_empty());
    assert!(l.is_locked(Path::new(".rizzcode/locks.json")));
    assert!(!l.is_locked(Path::new("wc.py")));

    assert!(matches!(CodeLocks::from_json(r#"{"paths": "vendor"}"#), Err(LocksError::Invalid(_))));
    assert!(matches!(CodeLocks::from_json("not json"), Err(LocksError::Invalid(_))));
}

#[test]
fn test_r213_finds_blocks_between_comment_markers() {
    let lines = [
        "import os".to_owned(),
        format!("# {LOCK} billing rules"),
        "RATE = 3".to_owned(),
        format!("# {UNLOCK}"),
        format!("x = \"# {LOCK}\""),
        format!("// {LOCK}ed"),
        format!("/* {UNLOCK} */"),
        "y = 1".to_owned(),
        format!("<!-- {LOCK} -->"),
        "z = 2".to_owned(),
    ];
    let text = lines.join("\n") + "\n";
    let blocks = locked_blocks(&text);
    let got: Vec<(usize, usize, String)> = blocks.iter().map(|b| (b.first_line, b.last_line, b.text.clone())).collect();
    assert_eq!(got, vec![(2, 4, lines[1..4].join("\n")), (9, 10, lines[8..10].join("\n"))]);

    let crlf = lines.join("\r\n") + "\r\n";
    assert_eq!(locked_blocks(&crlf), blocks);

    assert!(locked_blocks("a = 1\nb = 2\n").is_empty());
}

/// `app.py` with a locked block on lines 3-5.
fn app() -> Vec<String> {
    vec![
        "import math".into(),
        "".into(),
        format!("# {LOCK}"),
        "TAX = 0.2".into(),
        format!("# {UNLOCK}"),
        "".into(),
        "def f():".into(),
        "    return 1".into(),
    ]
}

fn text(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

#[test]
fn test_r214_locked_paths_cannot_be_created_changed_or_deleted() {
    let guard = LockGuard::new(locks(r#"{"paths": ["vendor/"]}"#));
    let edit = |p: &str, kind, old: Option<&str>, new: Option<&str>| guard.check_edit(Path::new(p), kind, old, new);
    assert_eq!(refused(edit("vendor/new.rs", EditKind::Create, None, Some("x"))), locked("vendor/new.rs", None));
    assert_eq!(refused(edit("vendor/a.rs", EditKind::Modify, Some("a"), Some("b"))), locked("vendor/a.rs", None));
    assert_eq!(refused(edit("vendor/a.rs", EditKind::Delete, Some("a"), None)), locked("vendor/a.rs", None));
    assert_eq!(edit("free.py", EditKind::Create, None, Some("x = 1\n")), GateDecision::Allow);
    assert_eq!(edit("free.py", EditKind::Modify, Some("x = 1\n"), Some("x = 2\n")), GateDecision::Allow);

    let text = locked("vendor/a.rs", None).to_string();
    assert!(text.contains("vendor/a.rs") && text.contains("locked"), "{text}");
}

#[test]
fn test_r214_locked_blocks_must_survive_unchanged() {
    let guard = LockGuard::new(CodeLocks::default());
    let old = text(&app());
    let modify = |new: &str| guard.check_edit(Path::new("app.py"), EditKind::Modify, Some(&old), Some(new));
    let block = locked("app.py", Some((3, 5)));

    // Allowed: outside the block, moved down, line endings.
    let mut outside = app();
    outside[7] = "    return 2".into();
    assert_eq!(modify(&text(&outside)), GateDecision::Allow);
    let mut moved = vec!["# header".to_owned(), "".to_owned()];
    moved.extend(app());
    assert_eq!(modify(&text(&moved)), GateDecision::Allow);
    assert_eq!(modify(&(app().join("\r\n") + "\r\n")), GateDecision::Allow);

    // Only the user adds locks: a second block, or a marker in a file that had none.
    let mut second = app();
    second.extend([format!("# {LOCK}"), "PI = 3".into(), format!("# {UNLOCK}")]);
    assert_eq!(refused(modify(&text(&second))), locked("app.py", Some((9, 9))));
    let free_new = format!("# {LOCK}\nx = 1\n");
    assert_eq!(
        refused(guard.check_edit(Path::new("free.py"), EditKind::Modify, Some("x = 1\n"), Some(&free_new))),
        locked("free.py", Some((1, 1)))
    );
    assert_eq!(guard.check_edit(Path::new("free.py"), EditKind::Modify, Some("x = 1\n"), Some("x = 2\n")), GateDecision::Allow);

    // Refused: inside the block, the unlock marker removed, the file deleted.
    let mut inside = app();
    inside[3] = "TAX = 0.0".into();
    assert_eq!(refused(modify(&text(&inside))), block);
    let mut unmarked = app();
    unmarked.remove(4);
    assert_eq!(refused(modify(&text(&unmarked))), block);
    assert_eq!(refused(guard.check_edit(Path::new("app.py"), EditKind::Delete, Some(&old), None)), block);

    let shown = block.to_string();
    assert!(shown.contains("app.py") && shown.contains("lines 3-5"), "{shown}");
}

fn results(failed: &[&str]) -> TestResults {
    let mut r = TestResults::new();
    for name in failed {
        r.record(TestName::new(*name), TestOutcome::Failed { message: None }).unwrap();
    }
    r
}

fn stack(dir: &Path, mode: Mode, lock_file: &str) -> GateStack {
    let mut files = BTreeMap::new();
    files.insert("rizzcode/tests/test_wc.py".to_owned(), "0".repeat(64));
    GateStack {
        root: dir.to_path_buf(),
        mode,
        mode_policy: ModePolicy::default(),
        locks: LockGuard::new(locks(lock_file)),
        guard: TestGuard::new(TestLock { spec_revision: 1, files }, PathPolicy::default()),
        red: RedGate::new(vec![TestName::new("test_r001_a")], PathPolicy::default()),
    }
}

#[test]
fn test_r215_gate_stack_applies_the_lock_guard_after_the_mode_policy() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("app.py"), text(&app())).unwrap();
    let w = |p: &str| Action::Write { path: PathBuf::from(p) };
    let lock_file = r#"{"paths": ["rizzcode/tests/", "vendor/"]}"#;

    let review = stack(dir.path(), Mode::Review, lock_file);
    assert!(matches!(refused(review.check(&w("vendor/a.rs"), Some("x"))), Refusal::ModeForbids { .. }));

    let mut code = stack(dir.path(), Mode::Code, lock_file);
    assert_eq!(refused(code.check(&w("rizzcode/tests/test_wc.py"), Some("x"))), locked("rizzcode/tests/test_wc.py", None));
    assert_eq!(refused(code.check(&Action::Delete { path: "vendor/a.rs".into() }, None)), locked("vendor/a.rs", None));

    code.red.observe(&results(&["test_r001_a"]));
    let mut inside = app();
    inside[3] = "TAX = 0.0".into();
    assert_eq!(refused(code.check(&w("app.py"), Some(&text(&inside)))), locked("app.py", Some((3, 5))));
    let mut outside = app();
    outside[7] = "    return 2".into();
    assert_eq!(code.check(&w("app.py"), Some(&text(&outside))), GateDecision::Allow);
}

fn stack_at(dir: &Path, lock_file: &str, revision: u32) -> GateStack {
    let mut g = stack(dir, Mode::Code, lock_file);
    let approved = ApprovedPaths::load(dir).expect("valid approvals").expect("an approvals file");
    g.apply_approvals(&approved, revision);
    g
}

#[test]
fn test_r250_approved_paths_lift_locks_for_their_revision_only() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("app.py"), text(&app())).unwrap();
    std::fs::create_dir_all(dir.path().join(".rizzcode")).unwrap();
    std::fs::write(dir.path().join(".rizzcode/approved.json"), r#"{"specRevision": 4, "paths": ["app.py", "rizzcode/tests/test_wc.py"]}"#)
        .unwrap();
    let w = |p: &str| Action::Write { path: PathBuf::from(p) };
    let mut inside = app();
    inside[3] = "TAX = 0.25".into();

    let mut at4 = stack_at(dir.path(), "{\"paths\": []}", 4);
    at4.red.observe(&results(&["test_r001_a"]));
    assert_eq!(at4.check(&w("app.py"), Some(&text(&inside))), GateDecision::Allow);
    assert_eq!(at4.lifted_lock(&w("app.py"), Some(&text(&inside))), Some(locked("app.py", Some((3, 5)))));
    assert_eq!(at4.check(&w("rizzcode/tests/test_wc.py"), Some("def test_r001_a(): pass\n")), GateDecision::Allow);

    let mut at5 = stack_at(dir.path(), "{\"paths\": []}", 5);
    at5.red.observe(&results(&["test_r001_a"]));
    assert_eq!(refused(at5.check(&w("app.py"), Some(&text(&inside)))), locked("app.py", Some((3, 5))));
    assert!(matches!(refused(at5.check(&w("rizzcode/tests/test_wc.py"), Some("x"))), Refusal::TestProtected { .. }));

    for p in [".rizzcode/approved.json", "rizzcode/questions.json", ".rizzcode/locks.json"] {
        assert!(CodeLocks::default().is_locked(Path::new(p)), "{p} is always locked");
        assert_eq!(refused(at4.check(&w(p), Some("{}"))), locked(p, None));
    }
}

#[test]
fn test_r252_reverts_only_the_locked_parts() {
    let old = text(&app());
    let mut edited = app();
    edited[0] = "import cmath".into();
    edited[3] = "TAX = 0.0".into();
    let r = revert_locked(&old, &text(&edited));
    let mut expected = app();
    expected[0] = "import cmath".into();
    assert_eq!(r.text, text(&expected), "the block is back, the edit outside it stays");
    assert!(!r.whole_file);

    let mut unmarked = app();
    unmarked.remove(4);
    unmarked[3] = "TAX = 0.0".into();
    let r = revert_locked(&old, &text(&unmarked));
    assert_eq!(r.text, old, "without the same markers, the whole old text comes back");
    assert!(r.whole_file);
}

#[test]
fn test_r255_finds_lock_markers_with_no_unlock() {
    let t =
        [format!("# {LOCK}"), "A = 1".to_owned(), format!("# {UNLOCK}"), "".to_owned(), format!("# {LOCK} the rest"), "B = 2".to_owned()]
            .join("\n")
            + "\n";
    assert_eq!(unclosed_locks(&t), vec![5]);
    assert!(unclosed_locks(&text(&app())).is_empty());
}
