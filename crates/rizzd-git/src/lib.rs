//! Git checkpoints.
//!
//! Each run gets a branch `rizzcode/checkpoints/<run>`. A checkpoint is a
//! commit on that branch whose tree is the whole working tree (tracked and
//! untracked files, minus what `.gitignore` ignores) plus the chat state at
//! `.rizzcode-checkpoint/chat.json`. Checkpoints never move HEAD, never touch
//! the index and never change the files in the working tree. Metadata is kept
//! in commit-message trailers:
//!
//! ```text
//! <message>
//!
//! Rizz-Run: <run>
//! Rizz-Stable: true|false
//! Rizz-Model: <model>
//! Rizz-Tests: <passed>/<total>      (omitted when no tests ran)
//! Rizz-Flag: <flag>                 (omitted when unflagged)
//! Rizz-Prompt: <prompt, newlines escaped as \n>
//! ```
//!
//! Whether to implement this with `gix` or `git2` is the implementer's call;
//! the tests only use the `Checkpointer` trait and the `git` CLI.

use async_trait::async_trait;
use rizzd_core::checkpoint::{CheckpointError, CheckpointInfo, CheckpointInput, Checkpointer, Restored};
use rizzd_core::ids::{CheckpointId, RunId};
use std::path::{Path, PathBuf};

/// Path of the chat state inside a checkpoint tree.
pub const CHAT_STATE_PATH: &str = ".rizzcode-checkpoint/chat.json";

pub struct GitCheckpointer {
    root: PathBuf,
}

impl GitCheckpointer {
    /// `root` must be the top of a git work tree.
    pub fn open(root: &Path) -> Result<Self, CheckpointError> {
        let _ = root;
        todo!("R-140")
    }

    /// `rizzcode/checkpoints/<run>`.
    pub fn branch_for(run: &RunId) -> String {
        let _ = run;
        todo!("R-141")
    }
}

#[async_trait]
impl Checkpointer for GitCheckpointer {
    async fn checkpoint(&self, run: &RunId, input: CheckpointInput) -> Result<CheckpointInfo, CheckpointError> {
        let _ = (run, input, &self.root);
        todo!("R-141..R-144")
    }

    async fn list(&self, run: &RunId) -> Result<Vec<CheckpointInfo>, CheckpointError> {
        let _ = run;
        todo!("R-145")
    }

    async fn restore(&self, id: &CheckpointId) -> Result<Restored, CheckpointError> {
        let _ = id;
        todo!("R-146")
    }

    async fn restore_last_stable(&self, run: &RunId) -> Result<Restored, CheckpointError> {
        let _ = run;
        todo!("R-147..R-148")
    }

    async fn diff(&self, from: &CheckpointId, to: &CheckpointId) -> Result<String, CheckpointError> {
        let _ = (from, to);
        todo!("R-149")
    }
}
