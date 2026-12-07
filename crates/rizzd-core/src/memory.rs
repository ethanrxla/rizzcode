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
        let path = self.note_path(topic)?;
        match tokio::fs::read_to_string(&path).await {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(MemoryError::Io(format!("{}: {e}", path.display()))),
        }
    }
    async fn write(&self, topic: &str, markdown: &str) -> Result<(), MemoryError> {
        let path = self.note_path(topic)?;
        let io = |e: std::io::Error| MemoryError::Io(format!("{}: {e}", path.display()));
        tokio::fs::create_dir_all(&self.dir).await.map_err(io)?;
        tokio::fs::write(&path, markdown).await.map_err(io)
    }
    async fn topics(&self) -> Result<Vec<String>, MemoryError> {
        let mut rd = match tokio::fs::read_dir(&self.dir).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(MemoryError::Io(e.to_string())),
        };
        let mut topics = Vec::new();
        while let Some(entry) = rd.next_entry().await.map_err(|e| MemoryError::Io(e.to_string()))? {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(topic) = name.strip_suffix(".md")
                && is_valid_topic(topic)
            {
                topics.push(topic.to_owned());
            }
        }
        topics.sort();
        Ok(topics)
    }
}

impl FileMemoryStore {
    fn note_path(&self, topic: &str) -> Result<PathBuf, MemoryError> {
        if !is_valid_topic(topic) {
            return Err(MemoryError::BadTopic(topic.to_owned()));
        }
        Ok(self.dir.join(format!("{topic}.md")))
    }
}

fn is_valid_topic(topic: &str) -> bool {
    !topic.is_empty() && topic.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
