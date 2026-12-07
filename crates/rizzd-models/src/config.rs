//! `.rizzcode/router.json`.
//!
//! ```json
//! {
//!   "cloud_opt_in": false,
//!   "providers": {
//!     "pc":     { "kind": "llama-server", "base_url": "http://pc:8080" },
//!     "laptop": { "kind": "ollama",       "base_url": "http://laptop:11434" }
//!   },
//!   "routes": {
//!     "classify": { "provider": "laptop", "model": "qwen3-4b" },
//!     "plan":     { "provider": "pc",     "model": "qwen3.5-9b" },
//!     "code":     { "provider": "pc",     "model": "qwen4-35b-a3b-coder" },
//!     "default":  { "provider": "pc",     "model": "qwen3.5-9b" }
//!   }
//! }
//! ```
//!
//! Route keys are the `RouteKind` names (`classify`, `embed`, `plan`, `code`,
//! `review`, `decide`) or `default`. Secrets never go in this file: a cloud
//! provider names the environment variable that holds its key in
//! `api_key_env`.

use rizzd_core::model::Route;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    LlamaServer,
    Ollama,
    OpenaiCompatible,
    Anthropic,
    Openai,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub kind: ProviderKind,
    pub base_url: String,
    /// Marks an `openai-compatible` provider as a third-party service.
    #[serde(default)]
    pub cloud: bool,
    /// Name of the environment variable holding the API key.
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl ProviderConfig {
    /// `anthropic` and `openai` are always cloud; others when `cloud` is set.
    pub fn is_cloud(&self) -> bool {
        matches!(self.kind, ProviderKind::Anthropic | ProviderKind::Openai) || self.cloud
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouterConfig {
    #[serde(default)]
    pub cloud_opt_in: bool,
    pub providers: BTreeMap<String, ProviderConfig>,
    pub routes: BTreeMap<String, Route>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RouterError {
    #[error("router.json is not valid: {0}")]
    Invalid(String),
    #[error("route {route:?} names provider {provider:?}, which router.json does not define")]
    UnknownProvider { route: String, provider: String },
    #[error("{0:?} is not a route kind: use classify, embed, plan, code, review, decide or default")]
    UnknownRouteKind(String),
    #[error("provider {0:?} is a cloud service; set \"cloud_opt_in\": true to use it")]
    CloudNotOptedIn(String),
    #[error("provider {0:?} has a key in router.json; put it in an environment variable and name it in api_key_env")]
    SecretInConfig(String),
    #[error("{0}")]
    Io(String),
}

impl RouterConfig {
    /// Parse and validate. Rejects, in this order: invalid JSON, a provider
    /// with an `api_key` (or any field ending in `key` other than
    /// `api_key_env`), unknown route keys, routes naming undefined providers,
    /// and cloud providers without `cloud_opt_in`.
    pub fn from_json(src: &str) -> Result<Self, RouterError> {
        let raw: serde_json::Value = serde_json::from_str(src).map_err(|e| RouterError::Invalid(e.to_string()))?;
        if let Some(providers) = raw.get("providers").and_then(|p| p.as_object()) {
            for (name, provider) in providers {
                let Some(fields) = provider.as_object() else { continue };
                if fields.keys().any(|k| k != "api_key_env" && k.to_ascii_lowercase().ends_with("key")) {
                    return Err(RouterError::SecretInConfig(name.clone()));
                }
            }
        }
        let config: RouterConfig = serde_json::from_value(raw).map_err(|e| RouterError::Invalid(e.to_string()))?;
        for key in config.routes.keys() {
            if !ROUTE_KEYS.contains(&key.as_str()) {
                return Err(RouterError::UnknownRouteKind(key.clone()));
            }
        }
        for (key, route) in &config.routes {
            if !config.providers.contains_key(&route.provider) {
                return Err(RouterError::UnknownProvider { route: key.clone(), provider: route.provider.clone() });
            }
        }
        if !config.cloud_opt_in
            && let Some((name, _)) = config.providers.iter().find(|(_, p)| p.is_cloud())
        {
            return Err(RouterError::CloudNotOptedIn(name.clone()));
        }
        Ok(config)
    }
}

/// The keys `routes` may use.
pub const ROUTE_KEYS: [&str; 7] = ["classify", "embed", "plan", "code", "review", "decide", "default"];

/// The `routes` key for a kind of work.
pub fn route_key(kind: rizzd_core::model::RouteKind) -> &'static str {
    use rizzd_core::model::RouteKind::*;
    match kind {
        Classify => "classify",
        Embed => "embed",
        Plan => "plan",
        Code => "code",
        Review => "review",
        Decide => "decide",
    }
}
