//! Run log, changelog, spec version log and memory: R-130..R-137.

use rizzd_core::change::VersionLogEntry;
use rizzd_core::checkpoint::CheckpointInfo;
use rizzd_core::events::RunEvent;
use rizzd_core::ids::{CheckpointId, ReqId, RunId};
use rizzd_core::log::{ChangelogEntry, ChangelogError, RunLog, append_version_log, insert_changelog_entry, promote_to_changelog};
use rizzd_core::memory::{FileMemoryStore, MemoryError, MemoryStore};

fn events() -> Vec<RunEvent> {
    vec![
        RunEvent::Reasoning { text: "first".into() },
        RunEvent::Message { text: "second".into() },
        RunEvent::RunFinished { outcome: "task_done".into() },
    ]
}

#[test]
fn test_r130_appends_one_json_line_per_event() {
    let dir = tempfile::tempdir().unwrap();
    let log = RunLog::open(dir.path(), &RunId::new("run-7")).unwrap();
    assert_eq!(log.path(), dir.path().join("rizzcode/log/run-7.jsonl"));
    for e in events() {
        log.append(&e).unwrap();
    }
    let text = std::fs::read_to_string(log.path()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3);
    for line in lines {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(v["ts"].as_str().unwrap().contains('T'), "RFC 3339 timestamp");
        assert!(v["event"]["type"].is_string());
    }
}

#[test]
fn test_r131_reads_back_in_order_and_reopening_appends() {
    let dir = tempfile::tempdir().unwrap();
    let run = RunId::new("run-7");
    let log = RunLog::open(dir.path(), &run).unwrap();
    log.append(&events()[0]).unwrap();
    let again = RunLog::open(dir.path(), &run).unwrap();
    again.append(&events()[1]).unwrap();
    again.append(&events()[2]).unwrap();
    let read: Vec<RunEvent> = again.read().unwrap().into_iter().map(|l| l.event).collect();
    assert_eq!(read, events());
}

fn checkpoint(stable: bool) -> CheckpointInfo {
    CheckpointInfo {
        id: CheckpointId::new("abc1234def5678"),
        run: RunId::new("run-1"),
        stable,
        message: "green".into(),
        prompt: "count words".into(),
        model: "qwen".into(),
        tests: Some((2, 2)),
        flag: None,
    }
}

fn entry(summary: &str, reqs: &[u32]) -> ChangelogEntry {
    ChangelogEntry { date: "2026-12-05".into(), summary: summary.into(), requirements: reqs.iter().copied().map(ReqId::new).collect() }
}

#[test]
fn test_r132_creates_a_changelog_from_nothing() {
    assert_eq!(
        insert_changelog_entry("", &entry("Count words", &[1]), &checkpoint(true)),
        "# Changelog\n\n## [Unreleased]\n\n- 2026-12-05 Count words (R-001) [checkpoint abc1234]\n"
    );
}

#[test]
fn test_r133_newest_entry_goes_first_under_unreleased() {
    let existing = "# Changelog\n\nAll notable changes.\n\n## [Unreleased]\n\n- 2026-12-04 Older (R-001) [checkpoint 1111111]\n\n## [0.1.0]\n\n- Initial\n";
    let out = insert_changelog_entry(existing, &entry("Count chars", &[2, 10]), &checkpoint(true));
    assert_eq!(
        out,
        "# Changelog\n\nAll notable changes.\n\n## [Unreleased]\n\n- 2026-12-05 Count chars (R-002, R-010) [checkpoint abc1234]\n- 2026-12-04 Older (R-001) [checkpoint 1111111]\n\n## [0.1.0]\n\n- Initial\n"
    );
}

#[test]
fn test_r133_adds_unreleased_above_the_first_release() {
    let existing = "# Changelog\n\n## [0.1.0]\n\n- Initial\n";
    let out = insert_changelog_entry(existing, &entry("Count words", &[1]), &checkpoint(true));
    assert_eq!(out, "# Changelog\n\n## [Unreleased]\n\n- 2026-12-05 Count words (R-001) [checkpoint abc1234]\n\n## [0.1.0]\n\n- Initial\n");
}

#[test]
fn test_r134_only_stable_checkpoints_are_promoted() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(promote_to_changelog(dir.path(), &checkpoint(false), &entry("Count words", &[1])), Err(ChangelogError::NotStable(_))));
    assert!(!dir.path().join("CHANGELOG.md").exists());
    promote_to_changelog(dir.path(), &checkpoint(true), &entry("Count words", &[1])).unwrap();
    let text = std::fs::read_to_string(dir.path().join("CHANGELOG.md")).unwrap();
    assert!(text.contains("- 2026-12-05 Count words (R-001) [checkpoint abc1234]"));
}

#[test]
fn test_r135_appends_to_the_spec_version_log() {
    let dir = tempfile::tempdir().unwrap();
    let e = |from: u32, reason: &str| VersionLogEntry {
        from_revision: from,
        to_revision: from + 1,
        reason: reason.into(),
        spec_diff: "+spec\n".into(),
        test_diff: "+test\n".into(),
    };
    append_version_log(dir.path(), &e(1, "first")).unwrap();
    append_version_log(dir.path(), &e(2, "second")).unwrap();
    let text = std::fs::read_to_string(dir.path().join("rizzcode/log/spec-versions.md")).unwrap();
    let first = text.find("## r1 -> r2: first").expect("first entry");
    let second = text.find("## r2 -> r3: second").expect("second entry");
    assert!(first < second);
}

#[tokio::test]
async fn test_r136_memory_notes_per_topic() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileMemoryStore::new(dir.path());
    assert_eq!(store.read("decisions").await.unwrap(), None);
    store.write("decisions", "# Decisions\n- SQLite\n").await.unwrap();
    store.write("api-notes", "x").await.unwrap();
    assert_eq!(store.read("decisions").await.unwrap().as_deref(), Some("# Decisions\n- SQLite\n"));
    assert!(dir.path().join("rizzcode/memory/decisions.md").exists());
    assert_eq!(store.topics().await.unwrap(), vec!["api-notes".to_owned(), "decisions".to_owned()]);
}

#[tokio::test]
async fn test_r137_topic_names_cannot_escape_the_memory_folder() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileMemoryStore::new(dir.path());
    for bad in ["../x", "a/b", "a\\b", "", "dot.dot"] {
        assert!(matches!(store.write(bad, "x").await, Err(MemoryError::BadTopic(_))), "{bad:?}");
        assert!(matches!(store.read(bad).await, Err(MemoryError::BadTopic(_))), "{bad:?}");
    }
}
