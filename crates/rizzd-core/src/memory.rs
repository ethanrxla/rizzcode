//! Memory and retrieval. Phase 1 ships plain Markdown memory per topic in
//! `rizzcode/memory/`; retrieval over the memory hub and RAG come in Phase 3,
//! so `Retriever` has no implementation yet.

use async_trait::async_trait;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MemoryError {
    #[error("{0:?} is not a valid topic: use letters, digits, '-' and '_'")]
    BadTopic(String),
    #[error("{0}")]
    Io(String),
}

#[async_trait]
pub trait MemoryStore: Send + Sync {
    /// The note for `topic`, or `None` if there is none.
    async fn read(&self, topic: &str) -> Result<Option<String>, MemoryError>;
    async fn write(&self, topic: &str, markdown: &str) -> Result<(), MemoryError>;
    /// Topics, ascending.
    async fn topics(&self) -> Result<Vec<String>, MemoryError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetrievedChunk {
    pub source: String,
    pub text: String,
    pub score: f32,
}

#[async_trait]
pub trait Retriever: Send + Sync {
    async fn retrieve(&self, query: &str, limit: usize) -> Result<Vec<RetrievedChunk>, MemoryError>;
}

/// `rizzcode/memory/<topic>.md`.
#[derive(Debug, Clone)]
pub struct FileMemoryStore {
    dir: PathBuf,
}

impl FileMemoryStore {
    pub fn new(root: &Path) -> Self {
        Self { dir: root.join("rizzcode").join("memory") }
    }
}

#[async_trait]
impl MemoryStore for FileMemoryStore {
    async fn read(&self, topic: &str) -> Result<Option<String>, MemoryError> {
        let _ = (topic, &self.dir);
        todo!("R-136")
    }
    async fn write(&self, topic: &str, markdown: &str) -> Result<(), MemoryError> {
        let _ = (topic, markdown);
        todo!("R-136..R-137")
    }
    async fn topics(&self) -> Result<Vec<String>, MemoryError> {
        todo!("R-136")
    }
}
