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
    /// Why the card is shown again, after an invalid response (R-121, R-128).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "response", rename_all = "snake_case")]
pub enum UserResponse {
    Answer {
        text: String,
    },
    Pick {
        index: usize,
    },
    Rephrase,
    FleshOut,
    LetAiDecide,
    Confirm,
    Reject,
    /// Leave the question unanswered for now (R-230).
    Skip,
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
    /// The user skipped the question; nothing was decided (R-230).
    Skipped {
        question_id: String,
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
        use crate::events::RunEvent;
        self.events.emit(RunEvent::Question { id: question.id.clone(), text: question.text.clone() });
        let original = || QuestionCard {
            question_id: question.id.clone(),
            text: question.text.clone(),
            kind: CardKind::Original,
            options: question.options.clone(),
            notice: None,
        };
        let mut card = original();
        let mut shown = 0;
        let answer = loop {
            if shown >= self.max_rounds {
                return Err(QuestionError::TooManyRounds(self.max_rounds));
            }
            shown += 1;
            match self.channel.present(card.clone()).await? {
                UserResponse::Answer { text } => break Answer::Given { question_id: question.id.clone(), text },
                UserResponse::Pick { index } => {
                    let text = card.options.get(index).cloned().ok_or(QuestionError::BadPick { index, len: card.options.len() })?;
                    break Answer::Given { question_id: question.id.clone(), text };
                }
                UserResponse::Rephrase => {
                    let text = self.clarifier.rephrase(&question).await?;
                    card = QuestionCard { text, kind: CardKind::Rephrased, ..original() };
                }
                UserResponse::FleshOut => {
                    let mut options = self.clarifier.flesh_out(&question).await?;
                    options.truncate(3);
                    card = if options.len() < 2 {
                        original()
                    } else {
                        QuestionCard {
                            options: options.iter().map(|o| o.label.clone()).collect(),
                            kind: CardKind::FleshedOut { options },
                            ..original()
                        }
                    };
                }
                UserResponse::LetAiDecide => {
                    let pick = self.clarifier.decide(&question).await?;
                    card = QuestionCard { options: vec![], kind: CardKind::ConfirmAiPick { pick }, ..original() };
                }
                UserResponse::Confirm => match &card.kind {
                    CardKind::ConfirmAiPick { pick } => {
                        break Answer::Decided { question_id: question.id.clone(), pick: pick.pick.clone(), reason: pick.reason.clone() };
                    }
                    _ => return Err(QuestionError::UnexpectedResponse("confirm".into())),
                },
                UserResponse::Reject => match &card.kind {
                    CardKind::ConfirmAiPick { .. } => card = original(),
                    _ => return Err(QuestionError::UnexpectedResponse("reject".into())),
                },
                // Skipping (R-230): scaffold, implemented after the r4 lock.
                UserResponse::Skip => return Err(QuestionError::UnexpectedResponse("skip".into())),
            }
        };
        let text = match &answer {
            Answer::Given { text, .. } => text.clone(),
            Answer::Decided { pick, .. } => pick.clone(),
            Answer::Skipped { .. } => "(skipped)".to_owned(),
        };
        self.events.emit(RunEvent::Answered { id: question.id.clone(), answer: text });
        Ok(answer)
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
        #[derive(Deserialize)]
        struct Reply {
            text: String,
        }
        let reply: Reply = self
            .ask_json(
                question,
                "Rephrase the question so it is easier to answer. Keep its meaning. Reply with only JSON: {\"text\": \"...\"}",
            )
            .await?;
        Ok(reply.text)
    }
    async fn flesh_out(&self, question: &Question) -> Result<Vec<FleshOption>, QuestionError> {
        #[derive(Deserialize)]
        struct Reply {
            options: Vec<FleshOption>,
        }
        let reply: Reply = self
            .ask_json(
                question,
                "Offer two or three concrete answers to the question, each with its tradeoffs. \
                 Reply with only JSON: {\"options\": [{\"label\": \"...\", \"tradeoffs\": \"...\"}]}",
            )
            .await?;
        Ok(reply.options)
    }
    async fn decide(&self, question: &Question) -> Result<AiPick, QuestionError> {
        self.ask_json(
            question,
            "Pick the best answer to the question and say why in one sentence. Reply with only JSON: {\"pick\": \"...\", \"reason\": \"...\"}",
        )
        .await
    }
}

impl ModelClarifier {
    async fn ask_json<T: serde::de::DeserializeOwned>(&self, question: &Question, instruction: &str) -> Result<T, QuestionError> {
        use crate::model::{ChatMessage, ChatRequest, RouteKind};
        let (route, provider) = self.router.select(RouteKind::Plan).map_err(|e| QuestionError::Clarifier(e.to_string()))?;
        let mut prompt = format!("Question: {}", question.text);
        if let Some(context) = question.context.as_deref().filter(|c| !c.trim().is_empty()) {
            prompt.push_str(&format!("\nContext: {context}"));
        }
        if !question.options.is_empty() {
            prompt.push_str(&format!("\nSuggested answers: {}", question.options.join("; ")));
        }
        let request = ChatRequest {
            model: route.model,
            messages: vec![ChatMessage::system(instruction), ChatMessage::user(prompt)],
            tools: vec![],
            temperature: None,
        };
        let response = provider.complete(request).await.map_err(|e| QuestionError::Clarifier(e.to_string()))?;
        serde_json::from_str(strip_fence(&response.content))
            .map_err(|e| QuestionError::Clarifier(format!("the reply was not the JSON asked for ({e})")))
    }
}

/// The text inside a ```json fence, if the model wrapped its reply in one.
pub(crate) fn strip_fence(text: &str) -> &str {
    let t = text.trim();
    match t.strip_prefix("```") {
        Some(rest) => {
            let rest = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
            rest.strip_suffix("```").unwrap_or(rest).trim()
        }
        None => t,
    }
}
