//! The test guard: R-051..R-057.

use rizzd_core::gates::{GateDecision, Refusal};
use rizzd_core::guard::{EditKind, TestGuard, TestLock, skip_markers};
use rizzd_core::paths::PathPolicy;
use std::fs;
use std::path::Path;

/// SHA-256 of "hello\n".
const HELLO_SHA256: &str = "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03";

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "rizzcode/tests/test_wc.py", "hello\n");
    write(root, "rizzcode/tests/conftest.py", "import sys\n");
    write(root, "rizzcode/tests.map.json", "{}\n");
    write(root, "wc.py", "print('source')\n");
    write(root, "rizzcode/spec/master-spec.md", "# spec\n");
    write(root, ".gitignore", "build/\n");
    write(root, "build/tests/test_generated.py", "ignored\n");
    write(root, "node_modules/pkg/test_x.py", "ignored\n");
    write(root, ".venv/lib/tests/test_y.py", "ignored\n");
    write(root, "target/tests/test_z.py", "ignored\n");
    dir
}

#[test]
fn test_r051_snapshot_hashes_test_and_test_config_files_only() {
    let dir = project();
    let lock = TestLock::snapshot(dir.path(), &PathPolicy::default(), 4).unwrap();
    assert_eq!(lock.spec_revision, 4);
    let keys: Vec<&str> = lock.files.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["rizzcode/tests.map.json", "rizzcode/tests/conftest.py", "rizzcode/tests/test_wc.py"]);
    assert_eq!(lock.files["rizzcode/tests/test_wc.py"], HELLO_SHA256);
}

#[test]
fn test_r051_snapshot_skips_the_lock_itself() {
    let dir = project();
    write(dir.path(), "rizzcode/tests.lock.json", "{}\n");
    let lock = TestLock::snapshot(dir.path(), &PathPolicy::default(), 1).unwrap();
    assert!(!lock.files.contains_key("rizzcode/tests.lock.json"));
}

#[test]
fn test_r051_lock_round_trips_through_json() {
    let dir = project();
    let lock = TestLock::snapshot(dir.path(), &PathPolicy::default(), 2).unwrap();
    let json = lock.to_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["specRevision"], 2);
    assert!(value["files"].is_object());
    assert_eq!(TestLock::from_json(&json).unwrap(), lock);
}

#[test]
fn test_r052_verify_reports_modified_deleted_and_added_files() {
    let dir = project();
    let root = dir.path();
    let lock = TestLock::snapshot(root, &PathPolicy::default(), 1).unwrap();
    assert!(lock.verify(root, &PathPolicy::default()).unwrap().is_clean());

    write(root, "rizzcode/tests/test_wc.py", "hello, changed\n");
    fs::remove_file(root.join("rizzcode/tests/conftest.py")).unwrap();
    write(root, "rizzcode/tests/test_new.py", "def test_r009_new(): pass\n");
    write(root, "wc.py", "source changes are not the guard's business\n");

    let diff = lock.verify(root, &PathPolicy::default()).unwrap();
    assert_eq!(diff.modified, vec!["rizzcode/tests/test_wc.py".to_owned()]);
    assert_eq!(diff.deleted, vec!["rizzcode/tests/conftest.py".to_owned()]);
    assert_eq!(diff.added, vec!["rizzcode/tests/test_new.py".to_owned()]);
    assert!(!diff.is_clean());
}

fn guard() -> TestGuard {
    let dir = project();
    let lock = TestLock::snapshot(dir.path(), &PathPolicy::default(), 1).unwrap();
    TestGuard::new(lock, PathPolicy::default())
}

fn protected(d: GateDecision, path: &str) {
    assert_eq!(d, GateDecision::refuse(Refusal::TestProtected { path: path.into() }));
}

#[test]
fn test_r053_guard_refuses_changing_or_deleting_a_locked_test() {
    let g = guard();
    let p = "rizzcode/tests/test_wc.py";
    protected(g.check_edit(Path::new(p), EditKind::Modify, Some("def test(): assert True\n")), p);
    protected(g.check_edit(Path::new(p), EditKind::Delete, None), p);
    protected(g.check_edit(Path::new(p), EditKind::Create, Some("new\n")), p);
    let c = "rizzcode/tests/conftest.py";
    protected(g.check_edit(Path::new(c), EditKind::Modify, Some("collect_ignore = ['test_wc.py']\n")), c);
}

#[test]
fn test_r054_an_approved_path_may_change() {
    let mut g = guard();
    g.approve("rizzcode/tests/test_wc.py");
    assert_eq!(g.check_edit(Path::new("rizzcode/tests/test_wc.py"), EditKind::Modify, Some("x\n")), GateDecision::Allow);
    protected(g.check_edit(Path::new("rizzcode/tests/conftest.py"), EditKind::Delete, None), "rizzcode/tests/conftest.py");
}

#[test]
fn test_r055_finds_skip_markers() {
    assert_eq!(skip_markers("def test_a():\n    assert 1\n"), Vec::<&str>::new());
    assert_eq!(
        skip_markers("@pytest.mark.xfail\n@pytest.mark.skip(reason='x')\ndef test_a(): pass\n"),
        vec!["@pytest.mark.skip", "@pytest.mark.xfail"]
    );
    // Built at run time so this file never holds the literal attribute,
    // which `cargo xtask verify` forbids in locked tests.
    let ignore = format!("#{}", "[ignore");
    assert_eq!(skip_markers(&format!("#[test]\n{ignore}]\nfn test_a() {{}}")), vec![ignore.as_str()]);
    assert_eq!(skip_markers("it.only('x', () => {})"), vec![".only("]);
}

#[test]
fn test_r055_new_test_file_with_a_skip_marker_is_refused() {
    let g = guard();
    let p = "rizzcode/tests/test_new.py";
    assert_eq!(
        g.check_edit(Path::new(p), EditKind::Create, Some("import pytest\n@pytest.mark.skip\ndef test_r009(): pass\n")),
        GateDecision::refuse(Refusal::SkipMarker { path: p.into(), marker: "@pytest.mark.skip".into() })
    );
    let mut g = g;
    g.approve(p);
    assert_eq!(
        g.check_edit(Path::new(p), EditKind::Create, Some("import pytest\n@pytest.mark.skip\ndef test_r009(): pass\n")),
        GateDecision::refuse(Refusal::SkipMarker { path: p.into(), marker: "@pytest.mark.skip".into() }),
        "approval never lets a skip marker in"
    );
    assert_eq!(g.check_edit(Path::new(p), EditKind::Create, Some("def test_r009_new():\n    assert False\n")), GateDecision::Allow);
}

#[test]
fn test_r057_new_test_files_need_approval() {
    let mut g = guard();
    let new_test = "rizzcode/tests/test_new.py";
    let new_conf = "pkg/conftest.py";
    for p in [new_test, new_conf] {
        let refusal = Refusal::TestNotApproved { path: p.into() };
        assert_eq!(
            g.check_edit(Path::new(p), EditKind::Create, Some("def test_r009_new():\n    assert False\n")),
            GateDecision::refuse(refusal.clone())
        );
        let text = refusal.to_string();
        assert!(text.contains(p) && text.contains("approv"), "{text}");
    }
    g.approve(new_test);
    assert_eq!(g.check_edit(Path::new(new_test), EditKind::Create, Some("def test_r009_new():\n    assert False\n")), GateDecision::Allow);
    assert_eq!(
        g.check_edit(Path::new(new_conf), EditKind::Create, Some("import sys\n")),
        GateDecision::refuse(Refusal::TestNotApproved { path: new_conf.into() })
    );
}

#[test]
fn test_r056_guard_ignores_non_test_files() {
    let g = guard();
    for kind in [EditKind::Create, EditKind::Modify, EditKind::Delete] {
        assert_eq!(g.check_edit(Path::new("wc.py"), kind, Some("@pytest.mark.skip")), GateDecision::Allow);
        assert_eq!(g.check_edit(Path::new("rizzcode/spec/master-spec.md"), kind, None), GateDecision::Allow);
    }
}
