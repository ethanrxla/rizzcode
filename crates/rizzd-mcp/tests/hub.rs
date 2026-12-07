//! mcp.json, its tool allowlist and the MCP hub: R-190..R-195.

use rizzd_core::mode::{Action, Mode};
use rizzd_core::tool::{Effect, ToolContext, ToolError};
use rizzd_mcp::config::{McpConfig, McpConfigError, ServerEntry};
use rizzd_mcp::hub::{McpHub, ServerStatus, effect_from_annotations, namespaced_tool_name};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn python() -> String {
    std::env::var("RIZZD_TEST_PYTHON").unwrap_or_else(|_| "python".into())
}

fn echo_server() -> ServerEntry {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/support/echo_mcp.py");
    ServerEntry::Stdio { command: python(), args: vec!["-u".into(), script.to_string_lossy().into_owned()], env: BTreeMap::new() }
}

#[test]
fn test_r190_parses_stdio_and_http_servers() {
    let cfg = McpConfig::from_json(
        r#"{"mcpServers": {
            "docs": {"command": "docs-mcp", "args": ["--stdio"], "env": {"LEVEL": "info"}, "allow": ["lookup"]},
            "issues": {"url": "http://localhost:9000/mcp", "allow": ["*"]},
            "bare": {"command": "bare-mcp"}
        }}"#,
    )
    .unwrap();
    assert_eq!(
        cfg.servers["docs"],
        ServerEntry::Stdio {
            command: "docs-mcp".into(),
            args: vec!["--stdio".into()],
            env: BTreeMap::from([("LEVEL".into(), "info".into())])
        }
    );
    assert_eq!(cfg.servers["issues"], ServerEntry::Http { url: "http://localhost:9000/mcp".into() });
    assert_eq!(cfg.servers["bare"], ServerEntry::Stdio { command: "bare-mcp".into(), args: vec![], env: BTreeMap::new() });
    assert_eq!(cfg.allow["docs"], vec!["lookup".to_owned()]);
    assert_eq!(cfg.allow["issues"], vec!["*".to_owned()]);
    assert!(!cfg.allow.contains_key("bare"));
    let allowlist = cfg.tool_allowlist();
    assert!(allowlist.allows("docs__lookup"));
    assert!(allowlist.allows("issues__create_issue"));
    assert!(!allowlist.allows("docs__mutate"));
    assert!(!allowlist.allows("bare__x"));
    assert_eq!(McpConfig::from_json("{}").unwrap(), McpConfig::default());
}

#[test]
fn test_r191_rejects_ambiguous_entries_and_bad_names() {
    assert_eq!(
        McpConfig::from_json(r#"{"mcpServers": {"x": {"command": "a", "url": "http://b"}}}"#),
        Err(McpConfigError::Ambiguous("x".into()))
    );
    assert_eq!(McpConfig::from_json(r#"{"mcpServers": {"x": {"args": ["a"]}}}"#), Err(McpConfigError::Ambiguous("x".into())));
    assert_eq!(McpConfig::from_json(r#"{"mcpServers": {"my docs": {"command": "a"}}}"#), Err(McpConfigError::BadName("my docs".into())));
    assert_eq!(
        McpConfig::from_json(r#"{"mcpServers": {"a__b": {"command": "a"}}}"#),
        Err(McpConfigError::BadName("a__b".into())),
        "'__' would make namespaced tool names ambiguous"
    );
    assert!(matches!(McpConfig::from_json("[1,2"), Err(McpConfigError::Invalid(_))));
}

#[test]
fn test_r192_load_reads_rizzcode_mcp_json_and_tolerates_absence() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(McpConfig::load(dir.path()).unwrap(), McpConfig::default());
    std::fs::create_dir_all(dir.path().join(".rizzcode")).unwrap();
    std::fs::write(dir.path().join(".rizzcode/mcp.json"), r#"{"mcpServers": {"issues": {"url": "http://localhost:9000/mcp"}}}"#).unwrap();
    let cfg = McpConfig::load(dir.path()).unwrap();
    assert_eq!(cfg.servers.keys().collect::<Vec<_>>(), vec!["issues"]);
    std::fs::write(dir.path().join(".rizzcode/mcp.json"), "nope").unwrap();
    assert!(matches!(McpConfig::load(dir.path()), Err(McpConfigError::Invalid(_))));
}

#[test]
fn test_r193_tool_names_are_namespaced_by_server() {
    assert_eq!(namespaced_tool_name("docs", "lookup"), "docs__lookup");
    assert_eq!(namespaced_tool_name("issue-tracker", "create_issue"), "issue-tracker__create_issue");
}

#[test]
fn test_r194_every_outside_tool_is_command_execution() {
    assert_eq!(effect_from_annotations(Some(true)), Effect::Exec, "readOnlyHint alone is not trusted");
    assert_eq!(effect_from_annotations(Some(false)), Effect::Exec);
    assert_eq!(effect_from_annotations(None), Effect::Exec);
}

#[tokio::test]
async fn test_r195_hub_loads_working_servers_and_isolates_broken_ones() {
    let mut servers = BTreeMap::new();
    servers.insert("docs".to_owned(), echo_server());
    servers.insert(
        "broken".to_owned(),
        ServerEntry::Stdio { command: "rizzd-test-no-such-mcp-server".into(), args: vec![], env: BTreeMap::new() },
    );
    let hub = McpHub::start(&McpConfig { servers, ..Default::default() }).await;

    assert_eq!(hub.status("docs"), Some(ServerStatus::Ready { tools: 2 }));
    assert!(matches!(hub.status("broken"), Some(ServerStatus::Failed { .. })));
    assert_eq!(hub.status("absent"), None);

    let tools = hub.tools();
    let mut names: Vec<String> = tools.iter().map(|t| t.spec().name).collect();
    names.sort();
    assert_eq!(names, vec!["docs__lookup", "docs__mutate"]);

    let lookup = tools.iter().find(|t| t.spec().name == "docs__lookup").unwrap();
    let mutate = tools.iter().find(|t| t.spec().name == "docs__mutate").unwrap();
    assert_eq!(lookup.effect(), Effect::Exec);
    assert_eq!(mutate.effect(), Effect::Exec);
    assert_eq!(lookup.spec().input_schema["required"], json!(["q"]));
    assert_eq!(lookup.actions(&json!({"q": "x"})).unwrap(), vec![Action::CallTool { tool: "docs__lookup".into() }]);
    assert_eq!(mutate.actions(&json!({})).unwrap(), vec![Action::CallTool { tool: "docs__mutate".into() }]);

    let dir = tempfile::tempdir().unwrap();
    let ctx = ToolContext { root: dir.path().to_path_buf(), mode: Mode::Code };
    let out = lookup.call(json!({"q": "rizz"}), &ctx).await.unwrap();
    assert_eq!(out.text, "found rizz");
    assert_eq!(out.data, Some(json!({"q": "rizz"})));
    let err = mutate.call(json!({}), &ctx).await.unwrap_err();
    assert!(matches!(&err, ToolError::Failed(m) if m.contains("read-only filesystem")), "{err:?}");
}
