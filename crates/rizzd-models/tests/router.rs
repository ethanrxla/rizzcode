//! router.json and the table router: R-150..R-154.

use rizzd_core::model::{ChatRequest, ChatResponse, ModelProvider, ProviderError, Route, RouteError, RouteKind, Router};
use rizzd_models::config::{ProviderConfig, ProviderKind, RouterConfig, RouterError};
use rizzd_models::router::{FixedRouter, TableRouter};
use std::sync::Arc;

const ROUTER: &str = r#"{
  "providers": {
    "pc":     { "kind": "llama-server", "base_url": "http://pc:8080" },
    "laptop": { "kind": "ollama",       "base_url": "http://laptop:11434" }
  },
  "routes": {
    "classify": { "provider": "laptop", "model": "qwen3-4b" },
    "code":     { "provider": "pc",     "model": "qwen4-35b-a3b-coder" },
    "default":  { "provider": "pc",     "model": "qwen3.5-9b" }
  }
}"#;

fn route(provider: &str, model: &str) -> Route {
    Route { provider: provider.into(), model: model.into() }
}

#[test]
fn test_r150_parses_router_json() {
    let cfg = RouterConfig::from_json(ROUTER).unwrap();
    assert!(!cfg.cloud_opt_in);
    assert_eq!(cfg.providers["laptop"].kind, ProviderKind::Ollama);
    assert_eq!(cfg.routes["code"], route("pc", "qwen4-35b-a3b-coder"));
}

#[test]
fn test_r150_loads_from_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("router.json");
    std::fs::write(&path, ROUTER).unwrap();
    let router = TableRouter::load(&path).unwrap();
    assert_eq!(router.select(RouteKind::Classify).unwrap().0, route("laptop", "qwen3-4b"));
    assert!(matches!(TableRouter::load(&dir.path().join("missing.json")), Err(RouterError::Io(_))));
}

#[test]
fn test_r151_routes_by_kind_then_default() {
    let router = TableRouter::from_config(RouterConfig::from_json(ROUTER).unwrap()).unwrap();
    let (r, provider) = router.select(RouteKind::Code).unwrap();
    assert_eq!(r, route("pc", "qwen4-35b-a3b-coder"));
    assert_eq!(provider.name(), "pc");
    let (r, provider) = router.select(RouteKind::Review).unwrap();
    assert_eq!(r, route("pc", "qwen3.5-9b"), "falls back to default");
    assert_eq!(provider.name(), "pc");
}

#[test]
fn test_r151_no_route_and_no_default_is_an_error() {
    let src =
        ROUTER.replace(r#""default":  { "provider": "pc",     "model": "qwen3.5-9b" }"#, r#""plan": { "provider": "pc", "model": "x" }"#);
    let router = TableRouter::from_config(RouterConfig::from_json(&src).unwrap()).unwrap();
    assert_eq!(router.select(RouteKind::Embed).err(), Some(RouteError::NoRoute(RouteKind::Embed)));
}

#[test]
fn test_r152_knows_which_providers_are_cloud() {
    let p = |kind, cloud| ProviderConfig { kind, base_url: "http://x".into(), cloud, api_key_env: None };
    assert!(p(ProviderKind::Anthropic, false).is_cloud());
    assert!(p(ProviderKind::Openai, false).is_cloud());
    assert!(p(ProviderKind::OpenaiCompatible, true).is_cloud());
    assert!(!p(ProviderKind::OpenaiCompatible, false).is_cloud());
    assert!(!p(ProviderKind::LlamaServer, false).is_cloud());
    assert!(!p(ProviderKind::Ollama, false).is_cloud());
}

#[test]
fn test_r153_rejects_cloud_providers_without_opt_in() {
    let src = r#"{
      "providers": { "claude": { "kind": "anthropic", "base_url": "https://api.anthropic.com/v1", "api_key_env": "ANTHROPIC_API_KEY" } },
      "routes": { "review": { "provider": "claude", "model": "claude-x" } }
    }"#;
    assert_eq!(RouterConfig::from_json(src).err(), Some(RouterError::CloudNotOptedIn("claude".into())));
    let opted = src.replacen('{', r#"{ "cloud_opt_in": true,"#, 1);
    assert!(RouterConfig::from_json(&opted).is_ok());
}

#[test]
fn test_r153_rejects_secrets_in_the_file() {
    let src = r#"{ "cloud_opt_in": true,
      "providers": { "claude": { "kind": "anthropic", "base_url": "https://api.anthropic.com/v1", "api_key": "sk-ant-123" } },
      "routes": { "review": { "provider": "claude", "model": "claude-x" } } }"#;
    assert_eq!(RouterConfig::from_json(src).err(), Some(RouterError::SecretInConfig("claude".into())));
    let other_key = src.replace("\"api_key\"", "\"secret_key\"");
    assert_eq!(RouterConfig::from_json(&other_key).err(), Some(RouterError::SecretInConfig("claude".into())));
}

#[test]
fn test_r153_rejects_bad_routes() {
    let unknown_kind = ROUTER.replace("\"classify\"", "\"summarize\"");
    assert_eq!(RouterConfig::from_json(&unknown_kind).err(), Some(RouterError::UnknownRouteKind("summarize".into())));
    let unknown_provider = ROUTER.replace(r#""provider": "laptop""#, r#""provider": "desktop""#);
    assert_eq!(
        RouterConfig::from_json(&unknown_provider).err(),
        Some(RouterError::UnknownProvider { route: "classify".into(), provider: "desktop".into() })
    );
    assert!(matches!(RouterConfig::from_json("{"), Err(RouterError::Invalid(_))));
}

#[test]
fn test_r154_reload_picks_up_changes_and_keeps_the_old_table_on_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("router.json");
    std::fs::write(&path, ROUTER).unwrap();
    let router = TableRouter::load(&path).unwrap();
    std::fs::write(&path, ROUTER.replace("qwen4-35b-a3b-coder", "qwen4-coder-next")).unwrap();
    router.reload().unwrap();
    assert_eq!(router.select(RouteKind::Code).unwrap().0.model, "qwen4-coder-next");
    std::fs::write(&path, "{ broken").unwrap();
    assert!(router.reload().is_err());
    assert_eq!(router.select(RouteKind::Code).unwrap().0.model, "qwen4-coder-next");
}

struct Dummy;

#[async_trait::async_trait]
impl ModelProvider for Dummy {
    fn name(&self) -> &str {
        "dummy"
    }
    async fn complete(&self, _r: ChatRequest) -> Result<ChatResponse, ProviderError> {
        Err(ProviderError::Transport("unused".into()))
    }
}

#[test]
fn test_r154_fixed_router_sends_every_kind_to_one_model() {
    let router = FixedRouter { provider: Arc::new(Dummy), model: "m".into() };
    for kind in [RouteKind::Classify, RouteKind::Embed, RouteKind::Plan, RouteKind::Code, RouteKind::Review, RouteKind::Decide] {
        let (r, p) = router.select(kind).unwrap();
        assert_eq!(r, route("dummy", "m"));
        assert_eq!(p.name(), "dummy");
    }
}
