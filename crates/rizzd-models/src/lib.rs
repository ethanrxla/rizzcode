//! Model providers and the table router.
//!
//! Every provider speaks the OpenAI-compatible chat completions API, which
//! llama-server and Ollama both serve. Cloud providers are refused unless
//! `router.json` opts in: rizzd reaches a third party only if you connect one.

pub mod config;
pub mod openai;
pub mod router;
