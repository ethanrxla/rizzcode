//! Path classes: R-020..R-024.

use rizzd_core::paths::{PathClass, PathPolicy};
use std::path::Path;

fn class(p: &str) -> PathClass {
    PathPolicy::default().classify(Path::new(p))
}

#[test]
fn test_r020_classifies_test_files() {
    for p in [
        "rizzcode/tests/test_cli.py",
        "rizzcode/tests/fixtures/input.txt",
        "tests/test_x.py",
        "src/pkg/tests/helpers.py",
        "pkg/foo_test.py",
        "test_top.py",
        "web/app.test.ts",
        "web/app.spec.js",
        "go/thing_test.go",
    ] {
        assert_eq!(class(p), PathClass::Test, "{p}");
    }
}

#[test]
fn test_r020_test_config_wins_over_test() {
    for p in [
        "conftest.py",
        "rizzcode/tests/conftest.py",
        "pytest.ini",
        "tox.ini",
        "setup.cfg",
        "jest.config.js",
        "rizzcode/tests.map.json",
        "rizzcode/tests.lock.json",
    ] {
        assert_eq!(class(p), PathClass::TestConfig, "{p}");
    }
}

#[test]
fn test_r021_classifies_plan_and_annotation_files() {
    for p in [
        "rizzcode/spec/master-spec.md",
        "rizzcode/notes/ideas.md",
        "rizzcode/research/objectives.md",
        "rizzcode/diagrams/system.mmd",
        "rizzcode/tasks.json",
    ] {
        assert_eq!(class(p), PathClass::Plan, "{p}");
    }
    assert_eq!(class("rizzcode/annotations/wc.py.md"), PathClass::Annotation);
}

#[test]
fn test_r022_classifies_other_metadata() {
    for p in [
        ".rizzcode/router.json",
        "rizzcode/log/run-1.jsonl",
        "rizzcode/memory/topic.md",
        ".git/config",
        "README.md",
        "docs/guide.md",
        "CHANGELOG.md",
    ] {
        assert_eq!(class(p), PathClass::Other, "{p}");
    }
}

#[test]
fn test_r023_everything_else_is_source() {
    for p in ["wc.py", "src/app/main.rs", "pyproject.toml", "Cargo.toml", "web/app.ts", "testing_utils.py"] {
        assert_eq!(class(p), PathClass::Source, "{p}");
    }
}

#[test]
fn test_r024_backslashes_are_path_separators() {
    assert_eq!(class("rizzcode\\tests\\test_a.py"), PathClass::Test);
    assert_eq!(class("rizzcode\\spec\\master-spec.md"), PathClass::Plan);
}
