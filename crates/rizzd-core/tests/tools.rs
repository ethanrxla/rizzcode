//! Built-in tools and the registry: R-100..R-104.

use rizzd_core::mode::{Action, Mode};
use rizzd_core::tool::{DuplicateTool, Effect, ReadFileTool, Tool, ToolContext, ToolError, ToolRegistry, WriteFileTool, resolve_in_root};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

fn ctx(dir: &tempfile::TempDir) -> ToolContext {
    ToolContext { root: dir.path().to_path_buf(), mode: Mode::Code }
}

#[test]
fn test_r100_registry_has_the_file_tools() {
    let reg = ToolRegistry::with_file_tools();
    let names: Vec<String> = reg.specs().into_iter().map(|s| s.name).collect();
    assert_eq!(names, vec!["list_dir", "read_file", "write_file"]);
    assert_eq!(reg.get("read_file").unwrap().effect(), Effect::Read);
    assert_eq!(reg.get("list_dir").unwrap().effect(), Effect::Read);
    assert_eq!(reg.get("write_file").unwrap().effect(), Effect::Write);
    for spec in reg.specs() {
        assert_eq!(spec.input_schema["type"], "object", "{}", spec.name);
        let required = spec.input_schema["required"].as_array().expect("required list");
        assert!(required.contains(&json!("path")), "{} requires path", spec.name);
    }
}

#[test]
fn test_r100_tools_declare_their_actions() {
    assert_eq!(
        WriteFileTool.actions(&json!({"path": "src/a.py", "content": "x"})).unwrap(),
        vec![Action::Write { path: PathBuf::from("src/a.py") }]
    );
    assert_eq!(ReadFileTool.actions(&json!({"path": "a.py"})).unwrap(), vec![Action::Read { path: PathBuf::from("a.py") }]);
    assert!(matches!(WriteFileTool.actions(&json!({"content": "x"})), Err(ToolError::InvalidArgs(_))));
    assert!(matches!(WriteFileTool.actions(&json!({"path": "a.py"})), Err(ToolError::InvalidArgs(_))));
}

#[test]
fn test_r101_paths_must_stay_inside_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert_eq!(resolve_in_root(root, "a/b.txt").unwrap(), root.join("a").join("b.txt"));
    assert_eq!(resolve_in_root(root, "a/../b.txt").unwrap(), root.join("b.txt"));
    for bad in ["../x", "a/../../x", "/etc/passwd", "C:\\Windows\\win.ini", "\\\\server\\share\\x"] {
        assert!(matches!(resolve_in_root(root, bad), Err(ToolError::OutsideRoot(_))), "{bad}");
    }
    let absolute_inside = root.join("a.txt");
    assert!(
        matches!(resolve_in_root(root, absolute_inside.to_str().unwrap()), Err(ToolError::OutsideRoot(_))),
        "absolute paths are refused even inside the root"
    );
}

/// A directory link inside `dir` pointing at `target`: a symlink on Unix, a
/// junction on Windows (no privilege needed).
fn link_dir(target: &std::path::Path, link: &std::path::Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "mklink /J");
    }
}

#[test]
fn test_r101_symlinks_out_of_the_root_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    link_dir(outside.path(), &dir.path().join("escape"));
    assert!(matches!(resolve_in_root(dir.path(), "escape/secret.txt"), Err(ToolError::OutsideRoot(_))));
}

#[tokio::test]
async fn test_r102_read_and_list() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src/sub")).unwrap();
    std::fs::write(dir.path().join("src/b.py"), "print('b')\n").unwrap();
    std::fs::write(dir.path().join("src/a.py"), "").unwrap();
    let reg = ToolRegistry::with_file_tools();

    let read = reg.get("read_file").unwrap().call(json!({"path": "src/b.py"}), &ctx(&dir)).await.unwrap();
    assert_eq!(read.text, "print('b')\n");
    assert!(read.files_touched.is_empty());

    let list = reg.get("list_dir").unwrap().call(json!({"path": "src"}), &ctx(&dir)).await.unwrap();
    assert_eq!(list.text.lines().collect::<Vec<_>>(), vec!["a.py", "b.py", "sub/"]);

    let missing = reg.get("read_file").unwrap().call(json!({"path": "nope.py"}), &ctx(&dir)).await;
    assert!(matches!(missing, Err(ToolError::Io(_))));
    let escape = reg.get("read_file").unwrap().call(json!({"path": "../x"}), &ctx(&dir)).await;
    assert!(matches!(escape, Err(ToolError::OutsideRoot(_))));
}

#[tokio::test]
async fn test_r103_write_creates_parents_and_reports_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = WriteFileTool.call(json!({"path": "pkg/deep/wc.py", "content": "x = 1\n"}), &ctx(&dir)).await.unwrap();
    assert_eq!(std::fs::read_to_string(dir.path().join("pkg/deep/wc.py")).unwrap(), "x = 1\n");
    assert_eq!(out.files_touched, vec![PathBuf::from("pkg/deep/wc.py")]);
    let again = WriteFileTool.call(json!({"path": "pkg/deep/wc.py", "content": "x = 2\n"}), &ctx(&dir)).await.unwrap();
    assert_eq!(std::fs::read_to_string(dir.path().join("pkg/deep/wc.py")).unwrap(), "x = 2\n");
    assert_eq!(again.files_touched, vec![PathBuf::from("pkg/deep/wc.py")]);
}

#[test]
fn test_r104_registry_refuses_duplicate_names() {
    let mut reg = ToolRegistry::new();
    reg.register(Arc::new(ReadFileTool)).unwrap();
    assert_eq!(reg.register(Arc::new(ReadFileTool)).err(), Some(DuplicateTool("read_file".into())));
    assert!(reg.get("read_file").is_some());
    assert!(reg.get("write_file").is_none());
}
