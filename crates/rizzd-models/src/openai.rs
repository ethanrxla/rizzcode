//! An OpenAI-compatible chat completions client.

use crate::config::ProviderKind;
use async_trait::async_trait;
use rizzd_core::model::{ChatRequest, ChatResponse, ModelProvider, ProviderError};

/// The chat completions URL for a provider. Trailing slashes on `base_url`
/// are ignored. `llama-server` and `ollama` append `/v1/chat/completions`
/// unless the base already ends in `/v1`, in which case they append
/// `/chat/completions`; the other kinds always append `/chat/completions`.
pub fn chat_endpoint(kind: ProviderKind, base_url: &str) -> String {
    let _ = (kind, base_url);
    todo!("R-155")
}

pub struct OpenAiCompatProvider {
    name: String,
    endpoint: String,
    api_key: Option<String>,
}

impl OpenAiCompatProvider {
    /// `endpoint` is the full chat completions URL.
    pub fn new(name: impl Into<String>, endpoint: impl Into<String>, api_key: Option<String>) -> Self {
        Self { name: name.into(), endpoint: endpoint.into(), api_key }
    }
}

#[async_trait]
impl ModelProvider for OpenAiCompatProvider {
    fn name(&self) -> &str {
        &self.name
    }

    async fn complete(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let _ = (request, &self.endpoint, &self.api_key);
        todo!("R-156..R-159")
    }
}
