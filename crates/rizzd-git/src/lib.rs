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
//! This implementation drives the `git` CLI. Every tree is built in a
//! private index file (`GIT_INDEX_FILE`), so the user's index is never
//! written, and files are restored with `checkout-index` from a private
//! index, so HEAD never moves.

use async_trait::async_trait;
use rizzd_core::checkpoint::{CheckpointError, CheckpointInfo, CheckpointInput, Checkpointer, Restored};
use rizzd_core::ids::{CheckpointId, RunId};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::AsyncWriteExt;

/// Path of the chat state inside a checkpoint tree.
pub const CHAT_STATE_PATH: &str = ".rizzcode-checkpoint/chat.json";

const CHAT_DIR: &str = ".rizzcode-checkpoint";

pub struct GitCheckpointer {
    root: PathBuf,
}

impl GitCheckpointer {
    /// `root` must be the top of a git work tree.
    pub fn open(root: &Path) -> Result<Self, CheckpointError> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["rev-parse", "--show-toplevel"])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| CheckpointError::Git(format!("could not run git: {e}")))?;
        if !out.status.success() {
            return Err(CheckpointError::Git(format!("{} is not a git work tree", root.display())));
        }
        let top = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        let same = match (std::fs::canonicalize(&top), std::fs::canonicalize(root)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if !same {
            return Err(CheckpointError::Git(format!("{} is inside a git work tree but not its top ({})", root.display(), top.display())));
        }
        Ok(Self { root: root.to_path_buf() })
    }

    /// `rizzcode/checkpoints/<run>`.
    pub fn branch_for(run: &RunId) -> String {
        format!("rizzcode/checkpoints/{}", run.as_str())
    }

    fn branch_ref(run: &RunId) -> String {
        format!("refs/heads/{}", Self::branch_for(run))
    }

    /// Run git in the work tree. `index` swaps in a private index file.
    async fn git(&self, args: &[&str], index: Option<&Path>, stdin: Option<&[u8]>) -> Result<GitOut, CheckpointError> {
        let mut cmd = tokio::process::Command::new("git");
        cmd.arg("-C").arg(&self.root).args(args).kill_on_drop(true).stdout(Stdio::piped()).stderr(Stdio::piped());
        cmd.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
        if let Some(index) = index {
            cmd.env("GIT_INDEX_FILE", index);
        }
        let mut child = cmd.spawn().map_err(|e| CheckpointError::Git(format!("could not run git: {e}")))?;
        if let Some(bytes) = stdin {
            let mut pipe = child.stdin.take().expect("stdin is piped");
            pipe.write_all(bytes).await.map_err(|e| CheckpointError::Git(e.to_string()))?;
            drop(pipe);
        }
        let out = child.wait_with_output().await.map_err(|e| CheckpointError::Git(e.to_string()))?;
        Ok(GitOut {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        })
    }

    /// Run git and fail on a non-zero exit.
    async fn git_ok(&self, args: &[&str], index: Option<&Path>, stdin: Option<&[u8]>) -> Result<String, CheckpointError> {
        let out = self.git(args, index, stdin).await?;
        if out.ok { Ok(out.stdout) } else { Err(CheckpointError::Git(format!("git {}: {}", args.join(" "), out.stderr))) }
    }

    /// The commit a ref or revision names, if it exists.
    async fn resolve(&self, rev: &str) -> Result<Option<String>, CheckpointError> {
        let spec = format!("{rev}^{{commit}}");
        let out = self.git(&["rev-parse", "--verify", "--quiet", &spec], None, None).await?;
        Ok(out.ok.then(|| out.stdout.trim().to_owned()))
    }

    /// A fresh private index path inside the git directory.
    async fn private_index(&self) -> Result<TempIndex, CheckpointError> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let git_dir = self.git_ok(&["rev-parse", "--absolute-git-dir"], None, None).await?;
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
        Ok(TempIndex(PathBuf::from(git_dir.trim()).join(format!("rizzcode-index-{}-{nanos}-{n}", std::process::id()))))
    }

    /// The real index file, if there is one.
    async fn real_index(&self) -> Result<Option<PathBuf>, CheckpointError> {
        let p = self.git_ok(&["rev-parse", "--path-format=absolute", "--git-path", "index"], None, None).await?;
        let p = PathBuf::from(p.trim());
        Ok(p.exists().then_some(p))
    }

    /// Commits on the run's branch that belong to the run, newest first.
    async fn run_commits(&self, run: &RunId) -> Result<Vec<(String, String)>, CheckpointError> {
        let Some(_) = self.resolve(&Self::branch_ref(run)).await? else {
            return Ok(vec![]);
        };
        let log = self.git_ok(&["log", "--first-parent", "--format=%H%x00%B%x1e", &Self::branch_ref(run)], None, None).await?;
        let mut out = Vec::new();
        for record in log.split('\u{1e}') {
            let record = record.trim_start_matches(['\n', '\r']);
            let Some((id, body)) = record.split_once('\0') else { continue };
            // The branch starts at HEAD; stop at the first commit that is not this run's.
            if trailer(body, "Rizz-Run").as_deref() != Some(run.as_str()) {
                break;
            }
            out.push((id.trim().to_owned(), body.to_owned()));
        }
        Ok(out)
    }

    async fn info_of(&self, id: &CheckpointId) -> Result<CheckpointInfo, CheckpointError> {
        let Some(commit) = self.resolve(id.as_str()).await? else {
            return Err(CheckpointError::NotFound(id.clone()));
        };
        let body = self.git_ok(&["log", "-1", "--format=%B", &commit], None, None).await?;
        parse_info(&commit, &body).ok_or_else(|| CheckpointError::NotFound(id.clone()))
    }

    async fn files_of(&self, commit: &str) -> Result<BTreeSet<String>, CheckpointError> {
        let list = self.git_ok(&["ls-tree", "-r", "-z", "--name-only", commit], None, None).await?;
        Ok(list.split('\0').filter(|p| !p.is_empty() && !p.starts_with(&format!("{CHAT_DIR}/"))).map(str::to_owned).collect())
    }

    /// Write `info`'s files into the work tree, remove `stale` files, and
    /// read back its chat state.
    async fn restore_files(&self, info: CheckpointInfo, stale: BTreeSet<String>) -> Result<Restored, CheckpointError> {
        let commit = info.id.as_str().to_owned();
        let chat_text = self.git_ok(&["show", &format!("{commit}:{CHAT_STATE_PATH}")], None, None).await.unwrap_or_default();
        let chat_state = if chat_text.trim().is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_str(&chat_text).map_err(|e| CheckpointError::Git(format!("bad chat state in {commit}: {e}")))?
        };

        let index = self.private_index().await?;
        self.git_ok(&["read-tree", &commit], Some(index.path()), None).await?;
        self.git_ok(&["update-index", "--force-remove", CHAT_STATE_PATH], Some(index.path()), None).await?;
        self.git_ok(&["checkout-index", "--all", "--force"], Some(index.path()), None).await?;
        drop(index);

        for rel in stale {
            let path = self.root.join(&rel);
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(CheckpointError::Io(format!("{}: {e}", path.display()))),
            }
        }
        // Listing kept files (R-147, r4): scaffold, implemented after the r4 lock.
        Ok(Restored { checkpoint: info, chat_state, kept: Vec::new() })
    }

    /// Restore `target`, removing files that only later checkpoints of its run hold.
    async fn restore_in_run(&self, info: CheckpointInfo, commits: &[(String, String)]) -> Result<Restored, CheckpointError> {
        let target_files = self.files_of(info.id.as_str()).await?;
        let mut later = BTreeSet::new();
        for (id, _) in commits {
            if id == info.id.as_str() {
                break;
            }
            later.extend(self.files_of(id).await?);
        }
        let stale = later.difference(&target_files).cloned().collect();
        self.restore_files(info, stale).await
    }

    /// Author details for checkpoint commits when git has none configured.
    async fn identity_env(&self) -> Vec<(&'static str, &'static str)> {
        let has = |key: &'static str| async move { self.git(&["config", "--get", key], None, None).await.map(|o| o.ok).unwrap_or(false) };
        let mut env = Vec::new();
        if !has("user.name").await {
            env.extend([("GIT_AUTHOR_NAME", "rizzd"), ("GIT_COMMITTER_NAME", "rizzd")]);
        }
        if !has("user.email").await {
            env.extend([("GIT_AUTHOR_EMAIL", "rizzd@localhost"), ("GIT_COMMITTER_EMAIL", "rizzd@localhost")]);
        }
        env
    }
}

struct GitOut {
    ok: bool,
    stdout: String,
    stderr: String,
}

/// A private index file, deleted when dropped.
struct TempIndex(PathBuf);

impl TempIndex {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let mut lock = self.0.clone().into_os_string();
        lock.push(".lock");
        let _ = std::fs::remove_file(PathBuf::from(lock));
    }
}

#[async_trait]
impl Checkpointer for GitCheckpointer {
    async fn checkpoint(&self, run: &RunId, input: CheckpointInput) -> Result<CheckpointInfo, CheckpointError> {
        // Build the tree in a private index seeded from the real one (for speed), then sync it to the work tree.
        let index = self.private_index().await?;
        match self.real_index().await? {
            Some(real) => {
                std::fs::copy(&real, index.path()).map_err(|e| CheckpointError::Io(format!("copying the index: {e}")))?;
            }
            None => {
                if self.resolve("HEAD").await?.is_some() {
                    self.git_ok(&["read-tree", "HEAD"], Some(index.path()), None).await?;
                }
            }
        }
        self.git_ok(&["add", "--all", "--", "."], Some(index.path()), None).await?;
        self.git_ok(&["rm", "-r", "--cached", "--quiet", "--ignore-unmatch", "--", CHAT_DIR], Some(index.path()), None).await?;

        let chat = serde_json::to_vec_pretty(&input.chat_state).map_err(|e| CheckpointError::Io(e.to_string()))?;
        let blob = self.git_ok(&["hash-object", "-w", "--stdin"], None, Some(&chat)).await?;
        let cacheinfo = format!("100644,{},{CHAT_STATE_PATH}", blob.trim());
        self.git_ok(&["update-index", "--add", "--cacheinfo", &cacheinfo], Some(index.path()), None).await?;
        let tree = self.git_ok(&["write-tree"], Some(index.path()), None).await?;
        drop(index);

        let branch = Self::branch_ref(run);
        let previous = self.resolve(&branch).await?;
        let parent = match &previous {
            Some(p) => Some(p.clone()),
            None => self.resolve("HEAD").await?,
        };

        let info = CheckpointInfo {
            id: CheckpointId::new(""),
            run: run.clone(),
            stable: input.stable,
            message: one_line(&input.message),
            prompt: input.prompt.clone(),
            model: one_line(&input.model),
            tests: input.tests,
            flag: input.flag.as_deref().map(one_line),
        };
        let message = commit_message(&info);

        let mut args = vec!["commit-tree", tree.trim()];
        if let Some(p) = &parent {
            args.extend(["-p", p.as_str()]);
        }
        args.extend(["-F", "-"]);
        let env = self.identity_env().await;
        let commit = {
            let mut cmd = tokio::process::Command::new("git");
            cmd.arg("-C").arg(&self.root).args(&args).envs(env).kill_on_drop(true);
            cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut child = cmd.spawn().map_err(|e| CheckpointError::Git(format!("could not run git: {e}")))?;
            let mut pipe = child.stdin.take().expect("stdin is piped");
            pipe.write_all(message.as_bytes()).await.map_err(|e| CheckpointError::Git(e.to_string()))?;
            drop(pipe);
            let out = child.wait_with_output().await.map_err(|e| CheckpointError::Git(e.to_string()))?;
            if !out.status.success() {
                return Err(CheckpointError::Git(format!("git commit-tree: {}", String::from_utf8_lossy(&out.stderr).trim())));
            }
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };

        // Move the branch only if nobody else moved it meanwhile.
        let old = previous.unwrap_or_else(|| "0".repeat(commit.len()));
        let reason = format!("rizzd checkpoint: {}", info.message);
        self.git_ok(&["update-ref", "-m", &reason, &branch, &commit, &old], None, None).await?;

        Ok(CheckpointInfo { id: CheckpointId::new(commit), ..info })
    }

    async fn list(&self, run: &RunId) -> Result<Vec<CheckpointInfo>, CheckpointError> {
        Ok(self.run_commits(run).await?.iter().filter_map(|(id, body)| parse_info(id, body)).collect())
    }

    async fn restore(&self, id: &CheckpointId) -> Result<Restored, CheckpointError> {
        let info = self.info_of(id).await?;
        let commits = self.run_commits(&info.run).await?;
        if commits.iter().any(|(c, _)| c == info.id.as_str()) {
            self.restore_in_run(info, &commits).await
        } else {
            self.restore_files(info, BTreeSet::new()).await
        }
    }

    async fn restore_last_stable(&self, run: &RunId) -> Result<Restored, CheckpointError> {
        let commits = self.run_commits(run).await?;
        let stable = commits
            .iter()
            .filter_map(|(id, body)| parse_info(id, body))
            .find(|info| info.stable)
            .ok_or_else(|| CheckpointError::NoStableCheckpoint(run.clone()))?;
        self.restore_in_run(stable, &commits).await
    }

    async fn diff(&self, from: &CheckpointId, to: &CheckpointId) -> Result<String, CheckpointError> {
        for id in [from, to] {
            if self.resolve(id.as_str()).await?.is_none() {
                return Err(CheckpointError::NotFound(id.clone()));
            }
        }
        let exclude = format!(":(exclude){CHAT_DIR}");
        self.git_ok(&["diff", "--no-color", "--no-ext-diff", from.as_str(), to.as_str(), "--", ".", &exclude], None, None).await
    }
}

fn one_line(s: &str) -> String {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\r', "").replace('\n', "\\n")
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn commit_message(info: &CheckpointInfo) -> String {
    let mut m = format!("{}\n\nRizz-Run: {}\nRizz-Stable: {}\nRizz-Model: {}\n", info.message, info.run, info.stable, info.model);
    if let Some((passed, total)) = info.tests {
        m.push_str(&format!("Rizz-Tests: {passed}/{total}\n"));
    }
    if let Some(flag) = &info.flag {
        m.push_str(&format!("Rizz-Flag: {flag}\n"));
    }
    m.push_str(&format!("Rizz-Prompt: {}\n", escape(&info.prompt)));
    m
}

/// The value of the last `key: value` line in the trailer block.
fn trailer(body: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}: ");
    body.lines().rev().find_map(|l| l.strip_prefix(&prefix).map(|v| v.trim_end_matches('\r').to_owned()))
}

fn parse_info(id: &str, body: &str) -> Option<CheckpointInfo> {
    let run = trailer(body, "Rizz-Run")?;
    let tests = trailer(body, "Rizz-Tests").and_then(|t| {
        let (p, n) = t.split_once('/')?;
        Some((p.trim().parse().ok()?, n.trim().parse().ok()?))
    });
    let message = body.split_once("\n\nRizz-Run: ").map(|(m, _)| m).unwrap_or_else(|| body.lines().next().unwrap_or_default());
    Some(CheckpointInfo {
        id: CheckpointId::new(id.trim()),
        run: RunId::new(run),
        stable: trailer(body, "Rizz-Stable").as_deref() == Some("true"),
        message: message.trim().to_owned(),
        prompt: unescape(&trailer(body, "Rizz-Prompt").unwrap_or_default()),
        model: trailer(body, "Rizz-Model").unwrap_or_default(),
        tests,
        flag: trailer(body, "Rizz-Flag"),
    })
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn prompts_round_trip_through_the_trailer() {
        for p in ["count words\nin text", "a \\n literal", "trailing\\", ""] {
            assert_eq!(unescape(&escape(p)), p);
        }
    }
}
