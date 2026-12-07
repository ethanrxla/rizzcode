//! rizzd's MCP server.
//!
//! Answers `initialize` for protocol versions with a handshake (2025-11-25 and
//! earlier), echoing the client's version, with `serverInfo.name: "rizzd"` and
//! the `tools` capability. Each tool maps onto one `ProjectServices` call; a
//! service error becomes a tool result with `isError: true` and the error text.
//!
//! | Tool | Arguments | Result (`structuredContent`) |
//! | --- | --- | --- |
//! | `get_spec` | none | `{revision, text}` |
//! | `update_spec` | `{reason, spec_diff, test_diff}` | `{id, status}`; never edits the spec |
//! | `list_tasks` | none | `{tasks: [{id, title, requirements, depends_on, status}]}` |
//! | `run_tests` | none | `{passed, failed, failing, coverage: {covered, uncovered, ratio}}` |
//! | `checkpoint` | `{message}` | `{id, stable}` |
//! | `ask_user` | `{question, options?}` | `{answer}` |
//! | `log_change` | `{summary, requirements}` | `{logged: true}` |
//!
//! Every result also carries the same JSON as one text content block.
//!
//! `update_spec` passes a `ChangeProposal` with an empty `id` (the service
//! assigns it). `ask_user` passes a `Question` with an empty `id`, no
//! context and `options` (empty when absent); its `answer` is the given text,
//! or the pick of a decided answer. Every tool's `inputSchema` is an object
//! schema whose `required` lists its mandatory arguments; a call with a
//! missing argument or an unknown tool name is an error and calls no service.

use crate::McpError;
use rizzd_core::change::ChangeProposal;
use rizzd_core::host::{LogChange, ProjectServices};
use rizzd_core::ids::ReqId;
use rizzd_core::questions::{Answer, Question};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};

pub const SERVER_NAME: &str = "rizzd";

pub const TOOL_NAMES: [&str; 7] = ["get_spec", "update_spec", "list_tasks", "run_tests", "checkpoint", "ask_user", "log_change"];

/// Serve one MCP connection until the reader closes.
pub async fn serve<R, W>(services: Arc<dyn ProjectServices>, reader: R, writer: W) -> Result<(), McpError>
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let running = RizzServer { services }.serve((reader, writer)).await.map_err(|e| McpError::Protocol(e.to_string()))?;
    running.waiting().await.map_err(|e| McpError::Protocol(e.to_string()))?;
    Ok(())
}

struct RizzServer {
    services: Arc<dyn ProjectServices>,
}

/// The tool list: name, description, properties, required arguments.
fn tool_list() -> Value {
    let string = |description: &str| json!({"type": "string", "description": description});
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "name": name,
            "description": description,
            "inputSchema": {"type": "object", "properties": properties, "required": required}
        })
    };
    json!([
        tool("get_spec", "Read the project's master spec: its revision and full text.", json!({}), &[]),
        tool(
            "update_spec",
            "Propose a change to the spec and its tests. Never edits the spec: the user approves or rejects the change.",
            json!({
                "reason": string("Why the spec should change."),
                "spec_diff": string("Unified diff of rizzcode/spec/master-spec.md."),
                "test_diff": string("Unified diff of the test files and rizzcode/tests.map.json.")
            }),
            &["reason", "spec_diff", "test_diff"],
        ),
        tool("list_tasks", "List the project's tasks with their requirements, dependencies and status.", json!({}), &[]),
        tool("run_tests", "Run the project's tests and report pass/fail counts, failing tests and requirement coverage.", json!({}), &[]),
        tool(
            "checkpoint",
            "Save a checkpoint of the working tree with a message.",
            json!({"message": string("What the checkpoint holds.")}),
            &["message"]
        ),
        tool(
            "ask_user",
            "Ask the user a question and wait for the answer.",
            json!({
                "question": string("The question."),
                "options": {"type": "array", "items": {"type": "string"}, "description": "Suggested answers."}
            }),
            &["question"],
        ),
        tool(
            "log_change",
            "Record a finished change in the project log.",
            json!({
                "summary": string("One line describing the change."),
                "requirements": {"type": "array", "items": {"type": "string"}, "description": "Requirement IDs such as R-001."}
            }),
            &["summary", "requirements"],
        ),
    ])
}

fn typed<T: DeserializeOwned>(v: Value) -> Result<T, ErrorData> {
    serde_json::from_value(v).map_err(|e| ErrorData::internal_error(e.to_string(), None))
}

fn bad_call(message: String) -> ErrorData {
    ErrorData::invalid_params(message, None)
}

fn str_arg(args: &Map<String, Value>, key: &str) -> Result<String, ErrorData> {
    args.get(key).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| bad_call(format!("`{key}` must be a string")))
}

/// An optional list of strings; absent or null is empty.
fn strings_arg(args: &Map<String, Value>, key: &str) -> Result<Vec<String>, ErrorData> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| bad_call(format!("`{key}` must be a list of strings"))),
    }
}

/// A tool result carrying `value` as structured content and as text.
fn success(value: Value) -> Result<CallToolResult, ErrorData> {
    typed(json!({"content": [{"type": "text", "text": value.to_string()}], "structuredContent": value, "isError": false}))
}

fn failure(message: String) -> Result<CallToolResult, ErrorData> {
    typed(json!({"content": [{"type": "text", "text": message}], "isError": true}))
}

impl RizzServer {
    /// Check the arguments, then call the service. Bad calls are JSON-RPC
    /// errors and reach no service; service failures are `isError` results.
    async fn call(&self, name: &str, args: &Map<String, Value>) -> Result<CallToolResult, ErrorData> {
        let s = &self.services;
        let outcome = match name {
            "get_spec" => s.get_spec().await.map(|spec| json!({"revision": spec.revision, "text": spec.text})),
            "update_spec" => {
                let proposal = ChangeProposal {
                    id: String::new(),
                    reason: str_arg(args, "reason")?,
                    spec_diff: str_arg(args, "spec_diff")?,
                    test_diff: str_arg(args, "test_diff")?,
                };
                s.propose_change(proposal).await.map(|r| json!({"id": r.id, "status": r.status}))
            }
            "list_tasks" => s.list_tasks().await.map(|tasks| json!({"tasks": tasks})),
            "run_tests" => s.run_tests().await.map(|report| {
                let failing = report.results.failing();
                json!({
                    "passed": report.results.passed_count(),
                    "failed": failing.len(),
                    "failing": failing,
                    "coverage": {
                        "covered": report.coverage.covered,
                        "uncovered": report.coverage.uncovered,
                        "ratio": report.coverage.ratio()
                    }
                })
            }),
            "checkpoint" => s.checkpoint(str_arg(args, "message")?).await.map(|cp| json!({"id": cp.id, "stable": cp.stable})),
            "ask_user" => {
                let question =
                    Question { id: String::new(), text: str_arg(args, "question")?, context: None, options: strings_arg(args, "options")? };
                s.ask_user(question).await.map(|answer| match answer {
                    Answer::Given { text, .. } => json!({"answer": text}),
                    Answer::Decided { pick, .. } => json!({"answer": pick}),
                    // Pending clarifying questions (R-231): scaffold, implemented after the r4 lock.
                    Answer::Skipped { .. } => json!({}),
                })
            }
            "log_change" => {
                let summary = str_arg(args, "summary")?;
                if !args.contains_key("requirements") {
                    return Err(bad_call("`requirements` is required".into()));
                }
                let requirements = strings_arg(args, "requirements")?
                    .iter()
                    .map(|r| r.parse::<ReqId>().map_err(|e| bad_call(format!("requirement {r:?}: {e}"))))
                    .collect::<Result<Vec<_>, _>>()?;
                s.log_change(LogChange { summary, requirements }).await.map(|()| json!({"logged": true}))
            }
            other => return Err(bad_call(format!("unknown tool {other:?}; rizzd offers {}", TOOL_NAMES.join(", ")))),
        };
        match outcome {
            Ok(value) => success(value),
            Err(e) => failure(e.to_string()),
        }
    }
}

impl ServerHandler for RizzServer {
    fn get_info(&self) -> ServerConfig {
        serde_json::from_value(json!({
            "protocolVersion": ProtocolVersion::V_2025_11_25,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION")},
            "instructions": "rizzd's project tools: read the spec and tasks, propose spec changes, run tests, checkpoint, ask the user, log changes."
        }))
        .expect("the server info is valid")
    }

    /// Versions that still have an `initialize` handshake; the client's is echoed.
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(ProtocolVersion::known_up_to(&ProtocolVersion::V_2025_11_25))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        typed(json!({"tools": tool_list()}))
    }

    async fn call_tool(&self, request: CallToolRequestParams, _context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let args = request.arguments.clone().unwrap_or_default();
        self.call(&request.name, &args).await.map(CallToolResponse::Complete)
    }
}
