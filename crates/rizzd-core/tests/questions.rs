//! Question cards: R-120..R-129, R-229 and R-230.

mod support;

use async_trait::async_trait;
use rizzd_core::events::{EventSink, RunEvent};
use rizzd_core::model::RouteKind;
use rizzd_core::questions::*;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use support::{FakeRouter, ScriptedProvider, say};

struct ScriptedUser {
    responses: Mutex<VecDeque<UserResponse>>,
    cards: Mutex<Vec<QuestionCard>>,
}

impl ScriptedUser {
    fn new(responses: Vec<UserResponse>) -> Arc<Self> {
        Arc::new(Self { responses: Mutex::new(responses.into()), cards: Mutex::new(vec![]) })
    }
    fn cards(&self) -> Vec<QuestionCard> {
        self.cards.lock().unwrap().clone()
    }
}

#[async_trait]
impl UserChannel for ScriptedUser {
    async fn present(&self, card: QuestionCard) -> Result<UserResponse, QuestionError> {
        self.cards.lock().unwrap().push(card);
        Ok(self.responses.lock().unwrap().pop_front().unwrap_or(UserResponse::Rephrase))
    }
}

struct FakeClarifier {
    options: Vec<FleshOption>,
}

fn opt(label: &str) -> FleshOption {
    FleshOption { label: label.into(), tradeoffs: format!("{label} costs something") }
}

#[async_trait]
impl Clarifier for FakeClarifier {
    async fn rephrase(&self, q: &Question) -> Result<String, QuestionError> {
        Ok(format!("In other words: {}", q.text))
    }
    async fn flesh_out(&self, _q: &Question) -> Result<Vec<FleshOption>, QuestionError> {
        Ok(self.options.clone())
    }
    async fn decide(&self, _q: &Question) -> Result<AiPick, QuestionError> {
        Ok(AiPick { pick: "SQLite".into(), reason: "one file, no server".into() })
    }
}

fn question() -> Question {
    Question { id: "Q-1".into(), text: "Which database?".into(), context: None, options: vec!["SQLite".into(), "Postgres".into()] }
}

fn broker(user: Arc<ScriptedUser>, options: Vec<FleshOption>) -> (InteractiveBroker, tokio::sync::mpsc::UnboundedReceiver<RunEvent>) {
    let (sink, rx) = EventSink::channel();
    (InteractiveBroker::new(user, Arc::new(FakeClarifier { options }), sink), rx)
}

fn three() -> Vec<FleshOption> {
    vec![opt("SQLite"), opt("Postgres"), opt("Files")]
}

#[tokio::test]
async fn test_r120_an_answer_is_returned_with_the_question_id() {
    let user = ScriptedUser::new(vec![UserResponse::Answer { text: "Postgres".into() }]);
    let (b, _rx) = broker(user.clone(), three());
    let a = b.ask(question()).await.unwrap();
    assert_eq!(a, Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });
    let cards = user.cards();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].kind, CardKind::Original);
    assert_eq!(cards[0].text, "Which database?");
    assert_eq!(cards[0].options, vec!["SQLite".to_owned(), "Postgres".to_owned()]);
}

#[tokio::test]
async fn test_r121_picking_an_option_answers_with_its_text() {
    let user = ScriptedUser::new(vec![UserResponse::Pick { index: 1 }]);
    let (b, _rx) = broker(user, three());
    assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });

    let user = ScriptedUser::new(vec![UserResponse::Pick { index: 5 }, UserResponse::Pick { index: 1 }]);
    let (b, _rx) = broker(user.clone(), three());
    assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });
    let cards = user.cards();
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0].notice, None);
    assert_eq!(cards[1].kind, CardKind::Original, "the same card again");
    let notice = cards[1].notice.clone().expect("a notice says why the card is back");
    assert!(notice.contains('5') && notice.contains('2'), "{notice}");
}

#[tokio::test]
async fn test_r122_rephrase_shows_the_rephrased_question() {
    let user = ScriptedUser::new(vec![UserResponse::Rephrase, UserResponse::Answer { text: "SQLite".into() }]);
    let (b, _rx) = broker(user.clone(), three());
    b.ask(question()).await.unwrap();
    let cards = user.cards();
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[1].kind, CardKind::Rephrased);
    assert_eq!(cards[1].text, "In other words: Which database?");
    assert_eq!(cards[1].question_id, "Q-1");
}

#[tokio::test]
async fn test_r123_flesh_out_offers_two_or_three_options() {
    let user = ScriptedUser::new(vec![UserResponse::FleshOut, UserResponse::Pick { index: 2 }]);
    let (b, _rx) = broker(user.clone(), vec![opt("SQLite"), opt("Postgres"), opt("Files"), opt("Redis")]);
    let a = b.ask(question()).await.unwrap();
    assert_eq!(a, Answer::Given { question_id: "Q-1".into(), text: "Files".into() });
    let card = &user.cards()[1];
    assert_eq!(card.kind, CardKind::FleshedOut { options: vec![opt("SQLite"), opt("Postgres"), opt("Files")] }, "truncated to three");
    assert_eq!(card.options, vec!["SQLite".to_owned(), "Postgres".to_owned(), "Files".to_owned()]);
}

#[tokio::test]
async fn test_r123_too_few_options_fall_back_to_the_original_card() {
    let user = ScriptedUser::new(vec![UserResponse::FleshOut, UserResponse::Answer { text: "SQLite".into() }]);
    let (b, _rx) = broker(user.clone(), vec![opt("Only one")]);
    b.ask(question()).await.unwrap();
    assert_eq!(user.cards()[1].kind, CardKind::Original);
}

#[tokio::test]
async fn test_r124_let_ai_decide_needs_a_confirm() {
    let user = ScriptedUser::new(vec![UserResponse::LetAiDecide, UserResponse::Confirm]);
    let (b, _rx) = broker(user.clone(), three());
    let a = b.ask(question()).await.unwrap();
    assert_eq!(a, Answer::Decided { question_id: "Q-1".into(), pick: "SQLite".into(), reason: "one file, no server".into() });
    assert_eq!(
        user.cards()[1].kind,
        CardKind::ConfirmAiPick { pick: AiPick { pick: "SQLite".into(), reason: "one file, no server".into() } }
    );
}

#[tokio::test]
async fn test_r125_rejecting_the_ai_pick_asks_again() {
    let user = ScriptedUser::new(vec![UserResponse::LetAiDecide, UserResponse::Reject, UserResponse::Answer { text: "Postgres".into() }]);
    let (b, _rx) = broker(user.clone(), three());
    assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });
    assert_eq!(user.cards()[2].kind, CardKind::Original);
}

#[tokio::test]
async fn test_r126_gives_up_after_max_rounds() {
    let user = ScriptedUser::new(vec![]); // always asks to rephrase
    let (mut b, _rx) = broker(user.clone(), three());
    b.max_rounds = 3;
    assert_eq!(b.ask(question()).await, Err(QuestionError::TooManyRounds(3)));
    assert_eq!(user.cards().len(), 3);
}

#[tokio::test]
async fn test_r127_logs_the_question_and_the_final_answer() {
    let user = ScriptedUser::new(vec![UserResponse::Rephrase, UserResponse::Answer { text: "Postgres".into() }]);
    let (b, mut rx) = broker(user, three());
    b.ask(question()).await.unwrap();
    let mut events = vec![];
    while let Ok(e) = rx.try_recv() {
        events.push(e);
    }
    assert_eq!(
        events,
        vec![
            RunEvent::Question { id: "Q-1".into(), text: "Which database?".into() },
            RunEvent::Answered { id: "Q-1".into(), answer: "Postgres".into() },
        ]
    );
}

#[tokio::test]
async fn test_r128_confirm_or_reject_without_an_ai_pick_shows_the_card_again() {
    for response in [UserResponse::Confirm, UserResponse::Reject] {
        let user = ScriptedUser::new(vec![response.clone(), UserResponse::Answer { text: "Postgres".into() }]);
        let (b, _rx) = broker(user.clone(), three());
        assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "Postgres".into() });
        let cards = user.cards();
        assert_eq!(cards.len(), 2, "{response:?}");
        assert_eq!(cards[1].kind, CardKind::Original);
        let notice = cards[1].notice.clone().expect("a notice says why the card is back");
        assert!(notice.contains("no AI pick"), "{notice}");
    }
}

#[tokio::test]
async fn test_r229_three_invalid_answers_in_a_row_fail() {
    let picks = |i: &[usize]| i.iter().map(|&index| UserResponse::Pick { index }).collect::<Vec<_>>();
    let user = ScriptedUser::new(picks(&[5, 6, 7]));
    let (b, _rx) = broker(user.clone(), three());
    assert_eq!(b.ask(question()).await, Err(QuestionError::BadPick { index: 7, len: 2 }));
    assert_eq!(user.cards().len(), 3);

    let user = ScriptedUser::new(vec![UserResponse::Confirm, UserResponse::Confirm, UserResponse::Reject]);
    let (b, _rx) = broker(user, three());
    assert!(matches!(b.ask(question()).await, Err(QuestionError::UnexpectedResponse(_))));

    // A valid response resets the count.
    let user = ScriptedUser::new(vec![
        UserResponse::Pick { index: 5 },
        UserResponse::Rephrase,
        UserResponse::Pick { index: 5 },
        UserResponse::Pick { index: 5 },
        UserResponse::Pick { index: 0 },
    ]);
    let (b, _rx) = broker(user.clone(), three());
    assert_eq!(b.ask(question()).await.unwrap(), Answer::Given { question_id: "Q-1".into(), text: "SQLite".into() });
    assert_eq!(user.cards().len(), 5);
}

#[tokio::test]
async fn test_r129_model_clarifier_reads_json_replies() {
    let provider = ScriptedProvider::new(vec![
        Ok(say(r#"{"text": "Where should the data live?"}"#)),
        Ok(say(r#"{"options": [{"label": "SQLite", "tradeoffs": "simple"}, {"label": "Postgres", "tradeoffs": "a server"}]}"#)),
        Ok(say(r#"{"pick": "SQLite", "reason": "one file"}"#)),
        Ok(say("I would go with SQLite.")),
    ]);
    let c = ModelClarifier { router: Arc::new(FakeRouter(provider.clone())) };
    assert_eq!(c.rephrase(&question()).await.unwrap(), "Where should the data live?");
    assert_eq!(
        c.flesh_out(&question()).await.unwrap(),
        vec![
            FleshOption { label: "SQLite".into(), tradeoffs: "simple".into() },
            FleshOption { label: "Postgres".into(), tradeoffs: "a server".into() }
        ]
    );
    assert_eq!(c.decide(&question()).await.unwrap(), AiPick { pick: "SQLite".into(), reason: "one file".into() });
    assert!(matches!(c.decide(&question()).await, Err(QuestionError::Clarifier(_))));
    let sent = provider.requests.lock().unwrap()[0].messages.iter().map(|m| m.content.clone()).collect::<String>();
    assert!(sent.contains("Which database?"));
    let _ = RouteKind::Plan;
}

#[tokio::test]
async fn test_r230_skipping_decides_nothing() {
    let user = ScriptedUser::new(vec![UserResponse::Skip]);
    let (b, mut rx) = broker(user.clone(), three());
    assert_eq!(b.ask(question()).await.unwrap(), Answer::Skipped { question_id: "Q-1".into() });
    assert_eq!(user.cards().len(), 1);
    let mut events = vec![];
    while let Ok(e) = rx.try_recv() {
        events.push(e);
    }
    assert_eq!(
        events,
        vec![
            RunEvent::Question { id: "Q-1".into(), text: "Which database?".into() },
            RunEvent::Answered { id: "Q-1".into(), answer: "(skipped)".into() },
        ]
    );
}
