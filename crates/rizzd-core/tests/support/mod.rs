//! Fakes shared by the agent loop and question tests. Locked with the tests.
#![allow(dead_code)]

use async_trait::async_trait;
use rizzd_core::agent::{DriftChecker, DriftError, DriftReport};
use rizzd_core::checkpoint::{CheckpointError, CheckpointInfo, CheckpointInput, Checkpointer, Restored};
use rizzd_core::ids::{CheckpointId, RunId, TestName};
use rizzd_core::model::{ChatRequest, ChatResponse, ModelProvider, ProviderError, Route, RouteError, RouteKind, Router, ToolCallRequest};
use rizzd_core::questions::{Answer, Question, QuestionBroker, QuestionError};
use rizzd_core::results::{TestOutcome, TestResults};
use rizzd_core::spec::Requirement;
use rizzd_core::testrun::{TestRunError, TestRunner};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// A model that replays canned responses and records every request.
/// When the script runs out it answers with no tool calls.
pub struct ScriptedProvider {
    script: Mutex<VecDeque<Result<ChatResponse, ProviderError>>>,
    pub requests: Mutex<Vec<ChatRequest>>,
}

impl ScriptedProvider {
    pub fn new(script: Vec<Result<ChatResponse, ProviderError>>) -> Arc<Self> {
        Arc::new(Self { script: Mutex::new(script.into()), requests: Mutex::new(vec![]) })
    }

    pub fn calls(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

#[async_trait]
impl ModelProvider for ScriptedProvider {
    fn name(&self) -> &str {
        "scripted"
    }
    async fn complete(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.requests.lock().unwrap().push(request);
        self.script.lock().unwrap().pop_front().unwrap_or_else(|| Ok(say("done")))
    }
}

pub fn say(text: &str) -> ChatResponse {
    ChatResponse { content: text.into(), reasoning: None, tool_calls: vec![], model: "fake-model".into() }
}

pub fn call(id: &str, name: &str, args: serde_json::Value) -> Result<ChatResponse, ProviderError> {
    Ok(ChatResponse {
        content: String::new(),
        reasoning: Some(format!("thinking about {name}")),
        tool_calls: vec![ToolCallRequest { id: id.into(), name: name.into(), arguments: args }],
        model: "fake-model".into(),
    })
}

pub struct FakeRouter(pub Arc<dyn ModelProvider>);

impl Router for FakeRouter {
    fn select(&self, _kind: RouteKind) -> Result<(Route, Arc<dyn ModelProvider>), RouteError> {
        Ok((Route { provider: "fake".into(), model: "fake-model".into() }, self.0.clone()))
    }
}

/// Replays test results; repeats the last one when the script runs out.
pub struct ScriptedTests {
    script: Mutex<VecDeque<TestResults>>,
    last: Mutex<Option<TestResults>>,
    pub runs: Mutex<usize>,
}

impl ScriptedTests {
    pub fn new(script: Vec<TestResults>) -> Arc<Self> {
        Arc::new(Self { script: Mutex::new(script.into()), last: Mutex::new(None), runs: Mutex::new(0) })
    }
    pub fn runs(&self) -> usize {
        *self.runs.lock().unwrap()
    }
}

#[async_trait]
impl TestRunner for ScriptedTests {
    async fn run(&self, _root: &Path) -> Result<TestResults, TestRunError> {
        *self.runs.lock().unwrap() += 1;
        let next = self.script.lock().unwrap().pop_front();
        let mut last = self.last.lock().unwrap();
        if let Some(r) = next {
            *last = Some(r);
        }
        Ok(last.clone().unwrap_or_default())
    }
}

pub fn results(entries: &[(&str, bool)]) -> TestResults {
    let mut r = TestResults::new();
    for (name, pass) in entries {
        let o = if *pass { TestOutcome::Passed } else { TestOutcome::Failed { message: Some("assert failed".into()) } };
        r.record(TestName::new(*name), o).unwrap();
    }
    r
}

/// Keeps checkpoints in memory. Ids are `cp-1`, `cp-2`, ...
#[derive(Default)]
pub struct MemCheckpointer {
    pub saved: Mutex<Vec<(RunId, CheckpointInput)>>,
    pub diff_text: Mutex<String>,
    pub diffs_asked: Mutex<Vec<(CheckpointId, CheckpointId)>>,
}

impl MemCheckpointer {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
    pub fn inputs(&self) -> Vec<CheckpointInput> {
        self.saved.lock().unwrap().iter().map(|(_, i)| i.clone()).collect()
    }
    fn info(n: usize, run: &RunId, input: &CheckpointInput) -> CheckpointInfo {
        CheckpointInfo {
            id: CheckpointId::new(format!("cp-{n}")),
            run: run.clone(),
            stable: input.stable,
            message: input.message.clone(),
            prompt: input.prompt.clone(),
            model: input.model.clone(),
            tests: input.tests,
            flag: input.flag.clone(),
        }
    }
}

#[async_trait]
impl Checkpointer for MemCheckpointer {
    async fn checkpoint(&self, run: &RunId, input: CheckpointInput) -> Result<CheckpointInfo, CheckpointError> {
        let mut saved = self.saved.lock().unwrap();
        saved.push((run.clone(), input.clone()));
        Ok(Self::info(saved.len(), run, &input))
    }
    async fn list(&self, run: &RunId) -> Result<Vec<CheckpointInfo>, CheckpointError> {
        let saved = self.saved.lock().unwrap();
        let mut out: Vec<_> =
            saved.iter().enumerate().filter(|(_, (r, _))| r == run).map(|(i, (r, inp))| Self::info(i + 1, r, inp)).collect();
        out.reverse();
        Ok(out)
    }
    async fn restore(&self, id: &CheckpointId) -> Result<Restored, CheckpointError> {
        Err(CheckpointError::NotFound(id.clone()))
    }
    async fn restore_last_stable(&self, run: &RunId) -> Result<Restored, CheckpointError> {
        Err(CheckpointError::NoStableCheckpoint(run.clone()))
    }
    async fn diff(&self, from: &CheckpointId, to: &CheckpointId) -> Result<String, CheckpointError> {
        self.diffs_asked.lock().unwrap().push((from.clone(), to.clone()));
        Ok(self.diff_text.lock().unwrap().clone())
    }
}

pub struct NoUser;

#[async_trait]
impl QuestionBroker for NoUser {
    async fn ask(&self, _q: Question) -> Result<Answer, QuestionError> {
        Err(QuestionError::NoUser)
    }
}

#[derive(Default)]
pub struct FakeDrift {
    pub report: Mutex<DriftReport>,
    pub calls: Mutex<Vec<(Vec<Requirement>, String)>>,
}

#[async_trait]
impl DriftChecker for FakeDrift {
    async fn check(&self, requirements: &[Requirement], diff: &str) -> Result<DriftReport, DriftError> {
        self.calls.lock().unwrap().push((requirements.to_vec(), diff.to_owned()));
        Ok(self.report.lock().unwrap().clone())
    }
}

/// A spec cross-checker that returns set conflicts and records its calls
/// (the task's requirement IDs and the other requirement IDs).
#[derive(Default)]
pub struct FakeCrossCheck {
    pub conflicts: Mutex<Vec<rizzd_core::agent::SpecConflict>>,
    pub calls: Mutex<Vec<(Vec<rizzd_core::ids::ReqId>, Vec<rizzd_core::ids::ReqId>)>>,
}

#[async_trait]
impl rizzd_core::agent::SpecCrossChecker for FakeCrossCheck {
    async fn check(
        &self,
        task: &[Requirement],
        others: &[Requirement],
    ) -> Result<Vec<rizzd_core::agent::SpecConflict>, rizzd_core::agent::CheckError> {
        self.calls.lock().unwrap().push((task.iter().map(|r| r.id).collect(), others.iter().map(|r| r.id).collect()));
        Ok(self.conflicts.lock().unwrap().clone())
    }
}

/// A broker that answers from a script ("Allow once", "Always allow", ...)
/// and records every question; with the script empty it fails with `NoUser`.
#[derive(Default)]
pub struct ScriptedBroker {
    pub answers: Mutex<VecDeque<String>>,
    pub asked: Mutex<Vec<Question>>,
}

impl ScriptedBroker {
    pub fn new(answers: &[&str]) -> Arc<Self> {
        Arc::new(Self { answers: Mutex::new(answers.iter().map(|a| a.to_string()).collect()), asked: Mutex::new(vec![]) })
    }
    pub fn asked(&self) -> Vec<Question> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl QuestionBroker for ScriptedBroker {
    async fn ask(&self, q: Question) -> Result<Answer, QuestionError> {
        self.asked.lock().unwrap().push(q.clone());
        match self.answers.lock().unwrap().pop_front() {
            Some(text) => Ok(Answer::Given { question_id: q.id, text }),
            None => Err(QuestionError::NoUser),
        }
    }
}
