//! Connections to the servers in `.rizzcode/mcp.json`.

use crate::config::{McpConfig, ServerEntry};
use async_trait::async_trait;
use rizzd_core::mode::Action;
use rizzd_core::model::ToolSpec;
use rizzd_core::tool::{Effect, Tool, ToolContext, ToolError, ToolOutput};
use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

/// How long a server may take to start and answer `initialize` and `tools/list`.
const START_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerStatus {
    Ready { tools: usize },
    Failed { error: String },
}

/// `<server>__<tool>`: how an MCP tool is named in rizzd's registry.
pub fn namespaced_tool_name(server: &str, tool: &str) -> String {
    format!("{server}__{tool}")
}

/// Effect of an MCP tool from its annotations: `readOnlyHint: true` -> Read;
/// anything else -> Exec, so Plan and Review modes refuse it.
pub fn effect_from_annotations(read_only_hint: Option<bool>) -> Effect {
    if read_only_hint == Some(true) { Effect::Read } else { Effect::Exec }
}

type Client = RunningService<RoleClient, ()>;

enum Server {
    Ready { tools: Vec<Arc<dyn Tool>> },
    Failed { error: String },
}

pub struct McpHub {
    servers: BTreeMap<String, Server>,
}

impl McpHub {
    /// Connect to every configured server. A server that fails to start or
    /// handshake is marked `Failed`; the others still load.
    pub async fn start(config: &McpConfig) -> Self {
        let mut starting = tokio::task::JoinSet::new();
        for (name, entry) in &config.servers {
            let (name, entry) = (name.clone(), entry.clone());
            starting.spawn(async move {
                let server = match tokio::time::timeout(START_TIMEOUT, connect(&name, &entry)).await {
                    Ok(Ok(tools)) => Server::Ready { tools },
                    Ok(Err(error)) => Server::Failed { error },
                    Err(_) => Server::Failed { error: format!("no answer within {}s", START_TIMEOUT.as_secs()) },
                };
                (name, server)
            });
        }
        let mut servers = BTreeMap::new();
        while let Some(joined) = starting.join_next().await {
            if let Ok((name, server)) = joined {
                servers.insert(name, server);
            }
        }
        Self { servers }
    }

    pub fn status(&self, server: &str) -> Option<ServerStatus> {
        self.servers.get(server).map(|s| match s {
            Server::Ready { tools } => ServerStatus::Ready { tools: tools.len() },
            Server::Failed { error } => ServerStatus::Failed { error: error.clone() },
        })
    }

    /// Tools of every ready server, named with `namespaced_tool_name`, with
    /// the server's description and input schema. A Read tool's `actions` is
    /// empty; an Exec tool's is `[Exec { command: <namespaced name> }]`.
    /// `call` returns the text content joined as `text` and
    /// `structuredContent` as data; an `isError` result is
    /// `ToolError::Failed` with the text.
    pub fn tools(&self) -> Vec<Arc<dyn Tool>> {
        self.servers
            .values()
            .flat_map(|s| match s {
                Server::Ready { tools } => tools.clone(),
                Server::Failed { .. } => Vec::new(),
            })
            .collect()
    }
}

/// Start or reach one server, handshake, and list its tools.
async fn connect(name: &str, entry: &ServerEntry) -> Result<Vec<Arc<dyn Tool>>, String> {
    let client: Client = match entry {
        ServerEntry::Stdio { command, args, env } => {
            let mut cmd = tokio::process::Command::new(command);
            cmd.args(args).envs(env);
            let transport = TokioChildProcess::new(cmd).map_err(|e| format!("cannot start {command}: {e}"))?;
            ().serve(transport).await.map_err(|e| format!("{command}: {e}"))?
        }
        ServerEntry::Http { url } => {
            let transport = StreamableHttpClientTransport::from_uri(url.as_str());
            ().serve(transport).await.map_err(|e| format!("{url}: {e}"))?
        }
    };
    let listed = client.list_all_tools().await.map_err(|e| format!("tools/list: {e}"))?;
    let client = Arc::new(client);
    let mut tools: Vec<Arc<dyn Tool>> = Vec::new();
    for tool in listed {
        let t = serde_json::to_value(&tool).map_err(|e| e.to_string())?;
        let remote = t["name"].as_str().unwrap_or_default().to_owned();
        let name = namespaced_tool_name(name, &remote);
        let effect = effect_from_annotations(t.pointer("/annotations/readOnlyHint").and_then(Value::as_bool));
        let spec = ToolSpec {
            name: name.clone(),
            description: t["description"].as_str().unwrap_or_default().to_owned(),
            input_schema: match &t["inputSchema"] {
                Value::Null => json!({"type": "object"}),
                schema => schema.clone(),
            },
        };
        tools.push(Arc::new(McpTool { spec, effect, remote, client: client.clone() }));
    }
    Ok(tools)
}

/// One outside MCP tool in rizzd's registry.
struct McpTool {
    spec: ToolSpec,
    effect: Effect,
    /// The tool's own name on its server.
    remote: String,
    client: Arc<Client>,
}

#[async_trait]
impl Tool for McpTool {
    fn spec(&self) -> ToolSpec {
        self.spec.clone()
    }

    fn effect(&self) -> Effect {
        self.effect
    }

    fn actions(&self, _args: &Value) -> Result<Vec<Action>, ToolError> {
        Ok(match self.effect {
            Effect::Read => vec![],
            _ => vec![Action::Exec { command: self.spec.name.clone() }],
        })
    }

    async fn call(&self, args: Value, _ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let arguments = match args {
            Value::Null => json!({}),
            obj @ Value::Object(_) => obj,
            _ => return Err(ToolError::InvalidArgs("arguments must be a JSON object".into())),
        };
        let params: CallToolRequestParams = serde_json::from_value(json!({"name": self.remote, "arguments": arguments}))
            .map_err(|e| ToolError::InvalidArgs(e.to_string()))?;
        let result = self.client.call_tool(params).await.map_err(|e| ToolError::Failed(format!("{}: {e}", self.spec.name)))?;
        let result = serde_json::to_value(&result).map_err(|e| ToolError::Failed(e.to_string()))?;
        let text = result["content"]
            .as_array()
            .map(|blocks| blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"))
            .unwrap_or_default();
        if result["isError"] == json!(true) {
            return Err(ToolError::Failed(text));
        }
        let data = match &result["structuredContent"] {
            Value::Null => None,
            v => Some(v.clone()),
        };
        Ok(ToolOutput { text, files_touched: vec![], data })
    }
}
