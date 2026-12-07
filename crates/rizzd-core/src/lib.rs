//! rizzd core.
//!
//! Everything the daemon decides lives here: the master spec and its test map,
//! the gates (spec, red, green, test guard, mode policy), the run state
//! machine, the agent loop and the traits each replaceable part implements.
//! Protocol crates (`rizzd-acp`, `rizzd-mcp`), model providers
//! (`rizzd-models`) and checkpoints (`rizzd-git`) depend on this crate, never
//! the other way round.
//!
//! The requirements this crate must meet are in `rizzcode/spec/master-spec.md`;
//! the tests that prove them are in `crates/rizzd-core/tests/` and are locked
//! (see `AGENTS.md`).

pub mod agent;
pub mod change;
pub mod checkpoint;
pub mod comments;
pub mod deviation;
pub mod events;
pub mod gates;
pub mod guard;
pub mod host;
pub mod ids;
pub mod locks;
pub mod log;
pub mod memory;
pub mod mode;
pub mod model;
pub mod paths;
pub mod pending;
pub mod permissions;
pub mod progress;
pub mod project;
pub mod questions;
pub mod results;
pub mod run;
pub mod spec;
pub mod testmap;
pub mod testrun;
pub mod tool;
