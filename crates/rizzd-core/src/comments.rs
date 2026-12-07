//! Anchored comments: instructions tied to lines of a file, queued with a
//! prompt or run as an edit limited to those lines (R-257..R-259).

use crate::gates::GateDecision;
use crate::mode::Action;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What to do with a comment: send it with the prompt, or edit only its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentAction {
    #[default]
    Queue,
    Edit,
}

/// An instruction anchored to lines `first..=last` (from 1) of a root-relative path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchoredComment {
    pub path: PathBuf,
    pub first: usize,
    pub last: usize,
    pub text: String,
    pub action: CommentAction,
}

/// The first-message text for `comments`, reading each file under `root` (R-257).
pub fn comments_message(root: &std::path::Path, comments: &[AnchoredComment]) -> String {
    let _ = (root, comments);
    todo!("R-257: scaffold, implemented after the r4 lock")
}

/// Whether an edit stays inside an edit comment's lines (R-258). `old` and
/// `new` are the file's text before and after a write.
pub fn scope_check(scope: &AnchoredComment, action: &Action, old: Option<&str>, new: Option<&str>) -> GateDecision {
    let _ = (scope, action, old, new);
    todo!("R-258: scaffold, implemented after the r4 lock")
}
