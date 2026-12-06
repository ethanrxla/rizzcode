//! The OpenAI-compatible provider: R-155..R-159.

use rizzd_core::model::{ChatMessage, ChatRequest, ModelProvider, ProviderError, ToolCallRequest, ToolSpec};
use rizzd_models::config::ProviderKind;
use rizzd_models::openai::{OpenAiCompatProvider, chat_endpoint};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn test_r155_builds_the_chat_completions_url() {
    use ProviderKind::*;
    assert_eq!(chat_endpoint(LlamaServer, "http://pc:8080"), "http://pc:8080/v1/chat/completions");
    assert_eq!(chat_endpoint(LlamaServer, "http://pc:8080/"), "http://pc:8080/v1/chat/completions");
    assert_eq!(chat_endpoint(Ollama, "http://laptop:11434"), "http://laptop:11434/v1/chat/completions");
    assert_eq!(chat_endpoint(Ollama, "http://laptop:11434/v1/"), "http://laptop:11434/v1/chat/completions");
    assert_eq!(chat_endpoint(OpenaiCompatible, "http://box:1234/v1"), "http://box:1234/v1/chat/completions");
    assert_eq!(chat_endpoint(Anthropic, "https://api.anthropic.com/v1"), "https://api.anthropic.com/v1/chat/completions");
}

fn request() -> ChatRequest {
    ChatRequest {
        model: "qwen3.5-9b".into(),
        messages: vec![
            ChatMessage::system("You are rizzd."),
            ChatMessage::user("Count words."),
            ChatMessage::assistant(
                "",
                vec![ToolCallRequest { id: "c1".into(), name: "read_file".into(), arguments: json!({"path": "wc.py"}) }],
            ),
            ChatMessage::tool("c1", "def count(): ..."),
        ],
        tools: vec![ToolSpec {
            name: "read_file".into(),
            description: "Read a file".into(),
            input_schema: json!({"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}),
        }],
        temperature: Some(0.2),
    }
}

fn completion(message: Value) -> Value {
    json!({"id": "x", "object": "chat.completion", "model": "qwen3.5-9b-q4", "choices": [{"index": 0, "message": message, "finish_reason": "stop"}]})
}

async fn server_replying(body: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    server
}

fn provider(server: &MockServer, key: Option<&str>) -> OpenAiCompatProvider {
    OpenAiCompatProvider::new("pc", format!("{}/v1/chat/completions", server.uri()), key.map(str::to_owned))
}

#[tokio::test]
async fn test_r156_sends_an_openai_chat_request() {
    let server = server_replying(completion(json!({"role": "assistant", "content": "ok"}))).await;
    provider(&server, Some("sk-test")).complete(request()).await.unwrap();
    let received = server.received_requests().await.unwrap();
    assert_eq!(received.len(), 1);
    let auth = received[0].headers.get("authorization").map(|v| v.to_str().unwrap().to_owned());
    assert_eq!(auth.as_deref(), Some("Bearer sk-test"));
    let body: Value = serde_json::from_slice(&received[0].body).unwrap();
    assert_eq!(body["model"], "qwen3.5-9b");
    assert_eq!(body["stream"], false);
    assert_eq!(body["messages"][0], json!({"role": "system", "content": "You are rizzd."}));
    assert_eq!(body["messages"][1]["role"], "user");
    let call = &body["messages"][2]["tool_calls"][0];
    assert_eq!(call["id"], "c1");
    assert_eq!(call["type"], "function");
    assert_eq!(call["function"]["name"], "read_file");
    let args: Value = serde_json::from_str(call["function"]["arguments"].as_str().expect("arguments is a JSON string")).unwrap();
    assert_eq!(args, json!({"path": "wc.py"}));
    assert_eq!(body["messages"][3], json!({"role": "tool", "tool_call_id": "c1", "content": "def count(): ..."}));
    assert_eq!(body["tools"][0]["type"], "function");
    assert_eq!(body["tools"][0]["function"]["name"], "read_file");
    assert_eq!(body["tools"][0]["function"]["parameters"]["required"], json!(["path"]));
    assert!((body["temperature"].as_f64().unwrap() - 0.2).abs() < 1e-6);
}

#[tokio::test]
async fn test_r156_no_key_means_no_authorization_header_and_no_tools_means_no_tools_field() {
    let server = server_replying(completion(json!({"role": "assistant", "content": "ok"}))).await;
    let mut req = request();
    req.tools.clear();
    provider(&server, None).complete(req).await.unwrap();
    let received = server.received_requests().await.unwrap();
    assert!(received[0].headers.get("authorization").is_none());
    let body: Value = serde_json::from_slice(&received[0].body).unwrap();
    assert!(body.get("tools").is_none());
}

#[tokio::test]
async fn test_r157_reads_content_and_tool_calls() {
    let server = server_replying(completion(json!({
        "role": "assistant",
        "content": null,
        "tool_calls": [{"id": "call_9", "type": "function", "function": {"name": "write_file", "arguments": "{\"path\": \"wc.py\", \"content\": \"x\"}"}}]
    })))
    .await;
    let resp = provider(&server, None).complete(request()).await.unwrap();
    assert_eq!(resp.content, "");
    assert_eq!(resp.model, "qwen3.5-9b-q4");
    assert_eq!(
        resp.tool_calls,
        vec![ToolCallRequest { id: "call_9".into(), name: "write_file".into(), arguments: json!({"path": "wc.py", "content": "x"}) }]
    );
    assert_eq!(resp.reasoning, None);
}

#[tokio::test]
async fn test_r158_reads_reasoning() {
    let server =
        server_replying(completion(json!({"role": "assistant", "content": "3", "reasoning_content": "a, b, c: three words"}))).await;
    let resp = provider(&server, None).complete(request()).await.unwrap();
    assert_eq!(resp.reasoning.as_deref(), Some("a, b, c: three words"));
    let server = server_replying(completion(json!({"role": "assistant", "content": "3", "reasoning": "counted"}))).await;
    let resp = provider(&server, None).complete(request()).await.unwrap();
    assert_eq!(resp.reasoning.as_deref(), Some("counted"));
}

#[tokio::test]
async fn test_r159_reports_http_transport_and_format_errors() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).respond_with(ResponseTemplate::new(503).set_body_string("model loading")).mount(&server).await;
    assert_eq!(provider(&server, None).complete(request()).await, Err(ProviderError::Http { status: 503, body: "model loading".into() }));

    let bad_json = server_replying(json!({"unexpected": true})).await;
    assert!(matches!(provider(&bad_json, None).complete(request()).await, Err(ProviderError::BadResponse(_))));

    let bad_args = server_replying(completion(json!({
        "role": "assistant", "content": "",
        "tool_calls": [{"id": "c", "type": "function", "function": {"name": "x", "arguments": "{not json"}}]
    })))
    .await;
    assert!(matches!(provider(&bad_args, None).complete(request()).await, Err(ProviderError::BadResponse(_))));

    let closed = OpenAiCompatProvider::new("pc", "http://127.0.0.1:9/v1/chat/completions", None);
    assert!(matches!(closed.complete(request()).await, Err(ProviderError::Transport(_))));
}
