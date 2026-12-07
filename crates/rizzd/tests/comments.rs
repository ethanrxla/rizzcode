//! Anchored comments through the daemon: R-259.

mod support;

use rizzd::{Daemon, DaemonOptions};
use rizzd_core::comments::{AnchoredComment, CommentAction};
use rizzd_core::events::EventSink;
use rizzd_core::mode::Mode;
use rizzd_core::model::Role;
use std::path::PathBuf;
use std::sync::Arc;
use support::*;

#[tokio::test]
async fn test_r259_the_daemon_runs_a_prompt_with_its_comments() {
    let project = wc_project(false);
    let root = project.path();
    let model = WcModel::new(honest_script()[..4].to_vec());
    let options = DaemonOptions { provider: Some(model.clone()), channel: Some(Arc::new(NoOneThere)), today: Some(TODAY.into()) };
    let daemon = Daemon::open(root, options).await.unwrap();
    let host = daemon.host();
    let session = host.new_session(root.to_path_buf()).await.unwrap();
    let comment =
        AnchoredComment { path: PathBuf::from("wc.py"), first: 1, last: 2, text: "use split()".into(), action: CommentAction::Queue };
    host.prompt_with_comments(&session, Mode::Code, "run T-001".into(), vec![comment], EventSink::discard()).await.unwrap();

    let requests = model.requests.lock().unwrap();
    let first: String =
        requests[0].messages.iter().filter(|m| m.role != Role::System).map(|m| m.content.clone()).collect::<Vec<_>>().join("\n");
    assert!(first.contains("Comment on wc.py:1-2: use split()"), "{first}");
}
