//! The model-backed checkers r4 adds: R-220 (spec cross-checker), R-228 (prompt checker), R-232 (answer checker) and R-234 (change drafter).

mod support;

use rizzd_core::agent::{ModelSpecCrossChecker, SpecConflict, SpecCrossChecker};
use rizzd_core::change::ChangeError;
use rizzd_core::deviation::{ChangeDrafter, ModelChangeDrafter, ModelPromptChecker, PromptChecker};
use rizzd_core::ids::ReqId;
use rizzd_core::pending::{AnswerChecker, ModelAnswerChecker, QuestionKind, QuestionStore};
use rizzd_core::questions::Question;
use rizzd_core::spec::Requirement;
use std::sync::Arc;
use support::{FakeRouter, ScriptedProvider, say};

const SPEC_TEXT: &str = "# Wordcount master spec\nRevision: 1\n\n## Goal\nCount words.\n";

fn req(n: u32, text: &str) -> Requirement {
    Requirement { id: ReqId::new(n), title: format!("Req {n}"), text: text.into(), done_when: Some("it works".into()) }
}

fn sent(provider: &ScriptedProvider, i: usize) -> String {
    provider.requests.lock().unwrap()[i].messages.iter().map(|m| m.content.clone()).collect()
}

#[tokio::test]
async fn test_r220_model_spec_cross_checker_reads_conflicts() {
    let reply =
        r#"{"conflicts": [{"requirement": "R-001", "with": "R-002", "reason": "R-002 counts lines as words", "contradiction": true}]}"#;
    let provider = ScriptedProvider::new(vec![Ok(say(reply)), Ok(say(r#"{"flags": []}"#)), Ok(say("Looks fine!"))]);
    let checker = ModelSpecCrossChecker { router: Arc::new(FakeRouter(provider.clone())) };
    let task = vec![req(1, "the system shall count words")];
    let others = vec![req(2, "the system shall count each line as a word")];

    let conflicts = checker.check(&task, &others).await.unwrap();
    assert_eq!(
        conflicts,
        vec![SpecConflict {
            requirement: ReqId::new(1),
            with: Some(ReqId::new(2)),
            reason: "R-002 counts lines as words".into(),
            contradiction: true
        }]
    );
    let text = sent(&provider, 0);
    assert!(text.contains("the system shall count words") && text.contains("the system shall count each line as a word"), "{text}");
    assert!(provider.requests.lock().unwrap()[0].tools.is_empty(), "no tools offered");

    assert!(checker.check(&task, &others).await.unwrap().is_empty(), "an object without conflicts means none");

    let inconclusive = checker.check(&task, &others).await.unwrap();
    assert_eq!(inconclusive.len(), 1);
    assert!(!inconclusive[0].contradiction);
    assert_eq!(inconclusive[0].with, None);
    assert!(inconclusive[0].reason.contains("inconclusive"), "{:?}", inconclusive[0]);
}

#[tokio::test]
async fn test_r228_model_prompt_checker_spots_deviations() {
    let provider = ScriptedProvider::new(vec![
        Ok(say(r#"{"in_spec": false, "summary": "adds a --json flag"}"#)),
        Ok(say(r#"{"flags": []}"#)),
        Ok(say(r#"{"in_spec": true, "open": ["Count blank lines as lines?"]}"#)),
        Ok(say("Sure!")),
    ]);
    let checker = ModelPromptChecker { router: Arc::new(FakeRouter(provider.clone())) };

    let v = checker.check(SPEC_TEXT, "add a --json flag").await;
    assert!(!v.in_spec);
    assert_eq!(v.summary, "adds a --json flag");
    let text = sent(&provider, 0);
    assert!(text.contains("add a --json flag") && text.contains("Wordcount master spec"), "{text}");
    assert!(provider.requests.lock().unwrap()[0].tools.is_empty());

    let v = checker.check(SPEC_TEXT, "keep going").await;
    assert!(v.in_spec, "a missing in_spec means in spec");
    assert!(v.open.is_empty(), "a missing open means nothing is open");

    let v = checker.check(SPEC_TEXT, "count lines").await;
    assert!(v.in_spec);
    assert_eq!(v.open, vec!["Count blank lines as lines?".to_string()]);

    let v = checker.check(SPEC_TEXT, "do a thing").await;
    assert!(!v.in_spec, "an unreadable reply is treated as a deviation");
    assert!(v.summary.contains("inconclusive"), "{}", v.summary);
}

#[tokio::test]
async fn test_r234_model_change_drafter_reads_a_proposal() {
    let mut store = QuestionStore::default();
    let id = store.add(None, QuestionKind::Deviation, "How should the requirement read?".into(), Some("add a --json flag".into()));
    let question = store.get(&id).unwrap().clone();

    let good = r#"{"reason": "Print JSON on request", "spec_diff": "+### R-003 JSON output", "test_diff": "+def test_r003_json():"}"#;
    let empty_tests = r#"{"reason": "Print JSON", "spec_diff": "+### R-003", "test_diff": " "}"#;
    let provider = ScriptedProvider::new(vec![Ok(say(good)), Ok(say("I would add R-004")), Ok(say(empty_tests))]);
    let drafter = ModelChangeDrafter { router: Arc::new(FakeRouter(provider.clone())) };

    let p = drafter.draft(SPEC_TEXT, &question, "Print the counts as one JSON object").await.unwrap();
    assert_eq!(p.reason, "Print JSON on request");
    assert_eq!(p.spec_diff, "+### R-003 JSON output");
    assert_eq!(p.test_diff, "+def test_r003_json():");
    let text = sent(&provider, 0);
    assert!(text.contains("Print the counts as one JSON object") && text.contains("add a --json flag"), "{text}");
    assert!(provider.requests.lock().unwrap()[0].tools.is_empty());

    assert!(drafter.draft(SPEC_TEXT, &question, "x").await.is_err());
    assert_eq!(drafter.draft(SPEC_TEXT, &question, "x").await, Err(ChangeError::MissingTestDiff));
}

#[tokio::test]
async fn test_r232_model_answer_checker_finds_open_points() {
    let provider = ScriptedProvider::new(vec![
        Ok(say(r#"{"open": ["Which version of Postgres?"]}"#)),
        Ok(say(r#"{"flags": []}"#)),
        Ok(say("Looks answered")),
    ]);
    let checker = ModelAnswerChecker { router: Arc::new(FakeRouter(provider.clone())) };
    let q = Question {
        id: String::new(),
        text: "Which database, and which version?".into(),
        context: None,
        options: vec!["Postgres".into(), "SQLite".into()],
    };

    assert_eq!(checker.open_points(&q, "Postgres").await, vec!["Which version of Postgres?".to_owned()]);
    let text = sent(&provider, 0);
    assert!(text.contains("Which database, and which version?") && text.contains("Postgres"), "{text}");
    assert!(provider.requests.lock().unwrap()[0].tools.is_empty());

    assert!(checker.open_points(&q, "Postgres 17").await.is_empty(), "an object without open means nothing is open");
    assert_eq!(checker.open_points(&q, "Postgres").await, vec![q.text.clone()], "an unreadable reply leaves the whole question open");
}
