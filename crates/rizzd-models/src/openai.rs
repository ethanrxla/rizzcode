//! An OpenAI-compatible chat completions client.

use crate::config::ProviderKind;
use async_trait::async_trait;
use rizzd_core::model::{ChatMessage, ChatRequest, ChatResponse, ModelProvider, ProviderError, Role, ToolCallRequest};
use serde_json::{Value, json};
use std::time::Duration;

/// The chat completions URL for a provider. Trailing slashes on `base_url`
/// are ignored. `llama-server` and `ollama` append `/v1/chat/completions`
/// unless the base already ends in `/v1`, in which case they append
/// `/chat/completions`; the other kinds always append `/chat/completions`.
pub fn chat_endpoint(kind: ProviderKind, base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    match kind {
        ProviderKind::LlamaServer | ProviderKind::Ollama if !base.ends_with("/v1") => format!("{base}/v1/chat/completions"),
        _ => format!("{base}/chat/completions"),
    }
}

pub struct OpenAiCompatProvider {
    name: String,
    endpoint: String,
    api_key: Option<String>,
    client: reqwest::Client,
}

impl OpenAiCompatProvider {
    /// `endpoint` is the full chat completions URL.
    pub fn new(name: impl Into<String>, endpoint: impl Into<String>, api_key: Option<String>) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // Local models can take minutes on a long prompt; a hung server should not hang a run forever.
            .timeout(Duration::from_secs(30 * 60))
            .build()
            .unwrap_or_default();
        Self { name: name.into(), endpoint: endpoint.into(), api_key, client }
    }
}

#[async_trait]
impl ModelProvider for OpenAiCompatProvider {
    fn name(&self) -> &str {
        &self.name
    }

    async fn complete(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let body = request_body(&request);
        let mut post = self.client.post(&self.endpoint).json(&body);
        if let Some(key) = &self.api_key {
            post = post.bearer_auth(key);
        }
        let response = post.send().await.map_err(|e| ProviderError::Transport(error_chain(&e)))?;
        let status = response.status();
        let text = response.text().await.map_err(|e| ProviderError::Transport(error_chain(&e)))?;
        if !status.is_success() {
            return Err(ProviderError::Http { status: status.as_u16(), body: text });
        }
        parse_response(&text, &request.model)
    }
}

/// The OpenAI chat completions request body.
fn request_body(request: &ChatRequest) -> Value {
    let mut body = json!({
        "model": request.model,
        "stream": false,
        "messages": request.messages.iter().map(message_json).collect::<Vec<_>>(),
    });
    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.input_schema}}))
            .collect();
    }
    if let Some(t) = request.temperature {
        body["temperature"] = json!(t);
    }
    body
}

fn message_json(m: &ChatMessage) -> Value {
    match m.role {
        Role::System => json!({"role": "system", "content": m.content}),
        Role::User => json!({"role": "user", "content": m.content}),
        Role::Tool => json!({"role": "tool", "tool_call_id": m.tool_call_id.clone().unwrap_or_default(), "content": m.content}),
        Role::Assistant if m.tool_calls.is_empty() => json!({"role": "assistant", "content": m.content}),
        Role::Assistant => json!({
            "role": "assistant",
            "content": if m.content.is_empty() { Value::Null } else { json!(m.content) },
            "tool_calls": m.tool_calls.iter().map(|c| json!({
                "id": c.id,
                "type": "function",
                "function": {"name": c.name, "arguments": c.arguments.to_string()},
            })).collect::<Vec<_>>(),
        }),
    }
}

fn parse_response(text: &str, requested_model: &str) -> Result<ChatResponse, ProviderError> {
    let bad = |what: &str| ProviderError::BadResponse(what.to_owned());
    let v: Value = serde_json::from_str(text).map_err(|e| ProviderError::BadResponse(format!("not JSON: {e}")))?;
    let message = v.pointer("/choices/0/message").and_then(Value::as_object).ok_or_else(|| bad("no choices[0].message"))?;
    let content = match message.get("content") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(bad("message content is not a string")),
    };
    let reasoning = ["reasoning_content", "reasoning"]
        .iter()
        .find_map(|k| message.get(*k).and_then(Value::as_str))
        .filter(|r| !r.trim().is_empty())
        .map(str::to_owned);
    let mut tool_calls = Vec::new();
    if let Some(calls) = message.get("tool_calls").filter(|c| !c.is_null()) {
        let calls = calls.as_array().ok_or_else(|| bad("tool_calls is not a list"))?;
        for call in calls {
            let id = call.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
            let function = call.get("function").ok_or_else(|| bad("a tool call has no function"))?;
            let name = function.get("name").and_then(Value::as_str).ok_or_else(|| bad("a tool call has no name"))?.to_owned();
            let arguments = match function.get("arguments") {
                None | Some(Value::Null) => json!({}),
                Some(Value::String(s)) if s.trim().is_empty() => json!({}),
                Some(Value::String(s)) => serde_json::from_str(s)
                    .map_err(|e| ProviderError::BadResponse(format!("the arguments of tool call {id:?} ({name}) are not JSON: {e}")))?,
                Some(obj @ Value::Object(_)) => obj.clone(),
                Some(_) => return Err(bad("tool call arguments are neither a JSON string nor an object")),
            };
            tool_calls.push(ToolCallRequest { id, name, arguments });
        }
    }
    let model = v.get("model").and_then(Value::as_str).filter(|m| !m.is_empty()).unwrap_or(requested_model).to_owned();
    Ok(ChatResponse { content, reasoning, tool_calls, model })
}

/// An error and its causes on one line, e.g. "error sending request: connection refused".
fn error_chain(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut source = e.source();
    while let Some(cause) = source {
        let c = cause.to_string();
        if !s.contains(&c) {
            s.push_str(": ");
            s.push_str(&c);
        }
        source = cause.source();
    }
    s
}
