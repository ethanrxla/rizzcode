//! Questions that block one task: R-222 (the question store) and R-225 (what an answer does).

use rizzd_core::ids::TaskId;
use rizzd_core::pending::{AnswerEffect, QUESTIONS_PATH, QuestionAnswer, QuestionKind, QuestionStore, QuestionStoreError};
use rizzd_core::project::Project;
use std::path::Path;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

#[test]
fn test_r222_adds_lists_and_answers_questions() {
    let mut store = QuestionStore::default();
    let q1 = store.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "T-001 used its 40 steps.".into(), None);
    let q2 = store.add(None, QuestionKind::Deviation, "How should the requirement read?".into(), Some("add a --json flag".into()));
    assert_eq!((q1.as_str(), q2.as_str()), ("Q-1", "Q-2"));
    assert_eq!(store.pending().iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), vec!["Q-1", "Q-2"]);
    assert_eq!(store.get("Q-1").unwrap().options, QuestionKind::StepLimit.options());

    let answered = store.answer("Q-1", QuestionAnswer::Text("yes".into())).unwrap();
    assert_eq!(answered.answer.as_deref(), Some("yes"));
    assert_eq!(store.pending().iter().map(|q| q.id.as_str()).collect::<Vec<_>>(), vec!["Q-2"]);

    assert_eq!(store.answer("Q-9", QuestionAnswer::Text("x".into())).unwrap_err(), QuestionStoreError::Unknown("Q-9".into()));
    assert_eq!(store.answer("Q-1", QuestionAnswer::Text("x".into())).unwrap_err(), QuestionStoreError::AlreadyAnswered("Q-1".into()));

    // A pick records the option's text; a pick out of range records nothing.
    assert_eq!(store.answer("Q-2", QuestionAnswer::Pick(0)).unwrap_err(), QuestionStoreError::BadPick { index: 0, len: 0 });
    let q3 = store.add(Some(TaskId::new("T-002")), QuestionKind::TestsPassedBeforeCode, "These tests passed.".into(), None);
    assert_eq!(q3, "Q-3", "one more than the highest number");
    let answered = store.answer("Q-3", QuestionAnswer::Pick(1)).unwrap();
    assert_eq!(answered.answer.as_deref(), Some("Strengthen the tests through the change flow"));
}

#[test]
fn test_r222_the_store_lives_in_rizzcode_questions_json() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let empty = QuestionStore::load(root).expect("a missing file is no questions");
    assert!(empty.questions.is_empty());

    let mut store = QuestionStore::default();
    store.add(Some(TaskId::new("T-001")), QuestionKind::Drift, "The code does more.".into(), Some("wc.py: prints debug output".into()));
    store.add(None, QuestionKind::Deviation, "How should it read?".into(), None);
    store.answer("Q-2", QuestionAnswer::Text("as JSON".into())).unwrap();
    store.save(root).unwrap();
    assert!(root.join(QUESTIONS_PATH).exists());
    assert_eq!(QuestionStore::load(root).unwrap(), store);

    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join(QUESTIONS_PATH)).unwrap()).unwrap();
    let first = &json["questions"][0];
    assert_eq!(first["id"], "Q-1");
    assert_eq!(first["task"], "T-001");
    assert_eq!(first["kind"], "drift");
    assert_eq!(first["context"], "wc.py: prints debug output");
    assert_eq!(first["answer"], serde_json::Value::Null);
    assert_eq!(json["questions"][1]["task"], serde_json::Value::Null);

    write(root, QUESTIONS_PATH, "{bad");
    assert!(matches!(QuestionStore::load(root), Err(QuestionStoreError::Invalid(_))));
}

#[test]
fn test_r222_the_project_loads_its_questions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "rizzcode/spec/master-spec.md", "# Toy\nRevision: 1\n\n## Goal\nA toy.\n\n## Constraints\n- none\n\n## Requirements\n");
    write(root, "rizzcode/tests.map.json", r#"{"specRevision": 1, "requirements": {}}"#);
    write(root, "rizzcode/tasks.json", r#"{"tasks": []}"#);
    assert!(Project::load(root).unwrap().questions.questions.is_empty());
    let mut store = QuestionStore::default();
    store.add(Some(TaskId::new("T-001")), QuestionKind::StepLimit, "Extend?".into(), None);
    store.save(root).unwrap();
    assert_eq!(Project::load(root).unwrap().questions, store);
}

#[test]
fn test_r225_each_kind_and_answer_has_an_effect() {
    use AnswerEffect::*;
    use QuestionKind::*;
    let option = |kind: QuestionKind, i: usize| kind.options()[i].clone();
    let cases = [
        (TestsPassedBeforeCode, option(TestsPassedBeforeCode, 0), MarkDone),
        (TestsPassedBeforeCode, option(TestsPassedBeforeCode, 1), StayBlocked),
        (StepLimit, option(StepLimit, 0), Unblock),
        (StepLimit, option(StepLimit, 1), StayBlocked),
        (Drift, option(Drift, 0), Unblock),
        (Drift, option(Drift, 1), DraftChange),
        (SpecConflict, option(SpecConflict, 0), Unblock),
        (SpecConflict, option(SpecConflict, 1), DraftChange),
        (Deviation, "Print the counts as one JSON object".to_owned(), DraftChange),
        (StepLimit, "keep going, but skip the docs".to_owned(), Unblock),
        (Clarification, "Postgres 17".to_owned(), Unblock),
    ];
    for (kind, answer, effect) in cases {
        assert_eq!(kind.effect(&answer), effect, "{kind:?} answered {answer:?}");
    }
    assert_eq!(
        TestsPassedBeforeCode.options(),
        vec!["The feature already exists: mark the task done".to_owned(), "Strengthen the tests through the change flow".to_owned()]
    );
    assert_eq!(StepLimit.options(), vec!["Extend: run the task again".to_owned(), "Stop the task".to_owned()]);
    assert_eq!(Drift.options(), vec!["Remove what the spec does not ask for".to_owned(), "Change the spec to include it".to_owned()]);
    assert_eq!(SpecConflict.options(), vec!["Keep the spec as it is and build the task".to_owned(), "Change the spec first".to_owned()]);
    assert!(Deviation.options().is_empty());
}
