//! Questions that respect you: every question card offers Answer, Rephrase,
//! Help me flesh this out, and Let AI decide.

use crate::events::EventSink;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub text: String,
    pub context: Option<String>,
    /// Suggested answers, if the asker has any.
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleshOption {
    pub label: String,
    pub tradeoffs: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiPick {
    pub pick: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CardKind {
    Original,
    Rephrased,
    FleshedOut { options: Vec<FleshOption> },
    ConfirmAiPick { pick: AiPick },
}

/// What the user is shown. `question_id` stays the same through every
/// rephrase, flesh-out and confirm round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionCard {
    pub question_id: String,
    pub text: String,
    pub kind: CardKind,
    /// Choices the user can pick by index: the question's options, or the
    /// fleshed-out option labels.
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "response", rename_all = "snake_case")]
pub enum UserResponse {
    Answer { text: String },
    Pick { index: usize },
    Rephrase,
    FleshOut,
    LetAiDecide,
    Confirm,
    Reject,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Answer {
    Given {
        question_id: String,
        text: String,
    },
    /// The AI's pick, confirmed by the user.
    Decided {
        question_id: String,
        pick: String,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QuestionError {
    #[error("the user did not answer after {0} rounds")]
    TooManyRounds(usize),
    #[error("pick {index} is out of range for {len} options")]
    BadPick { index: usize, len: usize },
    #[error("{0} is not a valid response to this card")]
    UnexpectedResponse(String),
    #[error("no user is connected to answer")]
    NoUser,
    #[error("the model could not help with this question: {0}")]
    Clarifier(String),
}

/// Where cards go: the terminal, an ACP client, the extension.
#[async_trait]
pub trait UserChannel: Send + Sync {
    async fn present(&self, card: QuestionCard) -> Result<UserResponse, QuestionError>;
}

/// The model side of a question.
#[async_trait]
pub trait Clarifier: Send + Sync {
    async fn rephrase(&self, question: &Question) -> Result<String, QuestionError>;
    async fn flesh_out(&self, question: &Question) -> Result<Vec<FleshOption>, QuestionError>;
    async fn decide(&self, question: &Question) -> Result<AiPick, QuestionError>;
}

#[async_trait]
pub trait QuestionBroker: Send + Sync {
    async fn ask(&self, question: Question) -> Result<Answer, QuestionError>;
}

/// The default broker: shows cards on a `UserChannel`, uses a `Clarifier`
/// for the three helper buttons, and logs `Question` and `Answered` events.
pub struct InteractiveBroker {
    pub channel: Arc<dyn UserChannel>,
    pub clarifier: Arc<dyn Clarifier>,
    pub events: EventSink,
    /// Cards shown per question before giving up. Default 8.
    pub max_rounds: usize,
}

impl InteractiveBroker {
    pub fn new(channel: Arc<dyn UserChannel>, clarifier: Arc<dyn Clarifier>, events: EventSink) -> Self {
        Self { channel, clarifier, events, max_rounds: 8 }
    }
}

#[async_trait]
impl QuestionBroker for InteractiveBroker {
    async fn ask(&self, question: Question) -> Result<Answer, QuestionError> {
        let _ = question;
        todo!("R-120..R-127")
    }
}

/// A `Clarifier` backed by the model on the `Plan` route. It asks for JSON
/// and reads `{"text": ...}` for a rephrase, `{"options": [{"label", "tradeoffs"}]}`
/// for flesh-out, and `{"pick", "reason"}` for a decision. A reply that is not
/// that JSON is a `QuestionError::Clarifier`.
pub struct ModelClarifier {
    pub router: Arc<dyn crate::model::Router>,
}

#[async_trait]
impl Clarifier for ModelClarifier {
    async fn rephrase(&self, question: &Question) -> Result<String, QuestionError> {
        let _ = (question, &self.router);
        todo!("R-129")
    }
    async fn flesh_out(&self, question: &Question) -> Result<Vec<FleshOption>, QuestionError> {
        let _ = question;
        todo!("R-129")
    }
    async fn decide(&self, question: &Question) -> Result<AiPick, QuestionError> {
        let _ = question;
        todo!("R-129")
    }
}
