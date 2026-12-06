//! The table router: routes come from `router.json`, not code.

use crate::config::{RouterConfig, RouterError};
use rizzd_core::model::{ModelProvider, Route, RouteError, RouteKind, Router};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct TableRouter {
    path: Option<PathBuf>,
}

impl TableRouter {
    pub fn load(path: &Path) -> Result<Self, RouterError> {
        let _ = path;
        todo!("R-150")
    }

    pub fn from_config(config: RouterConfig) -> Result<Self, RouterError> {
        let _ = config;
        todo!("R-150")
    }

    /// Re-read the file this router was loaded from. On error the old table
    /// stays in force.
    pub fn reload(&self) -> Result<(), RouterError> {
        let _ = &self.path;
        todo!("R-154")
    }
}

impl Router for TableRouter {
    /// The route for `kind`, else the `default` route, else `NoRoute`.
    fn select(&self, kind: RouteKind) -> Result<(Route, Arc<dyn ModelProvider>), RouteError> {
        let _ = kind;
        todo!("R-151")
    }
}

/// Routes every kind to one provider and model. Used when a caller supplies
/// its own provider (tests, `--model` on the command line).
pub struct FixedRouter {
    pub provider: Arc<dyn ModelProvider>,
    pub model: String,
}

impl Router for FixedRouter {
    fn select(&self, kind: RouteKind) -> Result<(Route, Arc<dyn ModelProvider>), RouteError> {
        let _ = kind;
        todo!("R-154")
    }
}
