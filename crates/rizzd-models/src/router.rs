//! The table router: routes come from `router.json`, not code.

use crate::config::{RouterConfig, RouterError, route_key};
use crate::openai::{OpenAiCompatProvider, chat_endpoint};
use rizzd_core::model::{ModelProvider, Route, RouteError, RouteKind, Router};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

pub struct TableRouter {
    path: Option<PathBuf>,
    table: RwLock<Table>,
}

/// A validated config with a provider client per entry.
struct Table {
    routes: BTreeMap<String, Route>,
    providers: BTreeMap<String, Arc<dyn ModelProvider>>,
}

impl Table {
    fn build(config: RouterConfig) -> Self {
        let providers = config
            .providers
            .iter()
            .map(|(name, p)| {
                // Keys come from the environment, never from router.json.
                let key = p.api_key_env.as_deref().and_then(|var| std::env::var(var).ok()).filter(|k| !k.trim().is_empty());
                let provider: Arc<dyn ModelProvider> =
                    Arc::new(OpenAiCompatProvider::new(name.clone(), chat_endpoint(p.kind, &p.base_url), key));
                (name.clone(), provider)
            })
            .collect();
        Table { routes: config.routes, providers }
    }
}

impl TableRouter {
    pub fn load(path: &Path) -> Result<Self, RouterError> {
        let table = Table::build(read_config(path)?);
        Ok(Self { path: Some(path.to_path_buf()), table: RwLock::new(table) })
    }

    pub fn from_config(config: RouterConfig) -> Result<Self, RouterError> {
        // Re-validate: a config built in code passes the same checks as a file.
        let json = serde_json::to_string(&config).map_err(|e| RouterError::Invalid(e.to_string()))?;
        let config = RouterConfig::from_json(&json)?;
        Ok(Self { path: None, table: RwLock::new(Table::build(config)) })
    }

    /// Re-read the file this router was loaded from. On error the old table
    /// stays in force.
    pub fn reload(&self) -> Result<(), RouterError> {
        let Some(path) = &self.path else {
            return Err(RouterError::Io("this router was not loaded from a file".into()));
        };
        let table = Table::build(read_config(path)?);
        *self.table.write().unwrap_or_else(|e| e.into_inner()) = table;
        Ok(())
    }
}

fn read_config(path: &Path) -> Result<RouterConfig, RouterError> {
    let text = std::fs::read_to_string(path).map_err(|e| RouterError::Io(format!("{}: {e}", path.display())))?;
    RouterConfig::from_json(&text)
}

impl Router for TableRouter {
    /// The route for `kind`, else the `default` route, else `NoRoute`.
    fn select(&self, kind: RouteKind) -> Result<(Route, Arc<dyn ModelProvider>), RouteError> {
        let table = self.table.read().unwrap_or_else(|e| e.into_inner());
        let route = table.routes.get(route_key(kind)).or_else(|| table.routes.get("default")).ok_or(RouteError::NoRoute(kind))?;
        let provider = table.providers.get(&route.provider).cloned().ok_or(RouteError::NoRoute(kind))?;
        Ok((route.clone(), provider))
    }
}

/// Routes every kind to one provider and model. Used when a caller supplies
/// its own provider (tests, `--model` on the command line).
pub struct FixedRouter {
    pub provider: Arc<dyn ModelProvider>,
    pub model: String,
}

impl Router for FixedRouter {
    fn select(&self, _kind: RouteKind) -> Result<(Route, Arc<dyn ModelProvider>), RouteError> {
        Ok((Route { provider: self.provider.name().to_owned(), model: self.model.clone() }, self.provider.clone()))
    }
}
