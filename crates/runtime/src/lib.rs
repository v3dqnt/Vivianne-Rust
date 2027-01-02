//! The single agent loop, used by chats and (later) 24/7 agents (ADR 0006).
//!
//! One turn: stream the model, run the tools it asks for, feed results back,
//! repeat until it answers without tools. No UI types here: callers watch
//! [`AgentEvent`]s on a channel. Retry, compaction and repetition guards from
//! the old loop are ported on top of this: retrying, backing off and falling back to
//! other models live in [`resilience`].

pub mod activity;
pub mod advisor;
mod agent;
pub mod attachments;
pub mod automation;
pub mod bar;
pub mod changes;
pub mod checkpoints;
pub mod config;
mod controls;
pub mod council;
pub mod damaged;
#[cfg(test)]
mod damaged_tests;
pub mod deliverables;
pub mod dormant;
pub mod edits;
pub mod eyes;
pub mod hivemind;
pub mod ledger;
pub mod media_tool;
pub mod mentions;
pub mod orchestration;
pub mod pack;
pub mod profiler;
pub mod profiles;
pub mod projects;
pub mod query;
pub mod quotes;
pub mod resilience;
pub mod review;
pub mod schedule;
pub mod secrets;
pub mod seen;
pub mod source_control;
pub mod surface;
pub mod thread_refs;
pub mod thread_tools;
pub mod title;
pub mod watch;

mod threads;
mod turn;

pub use threads::{
    archive, export, export_bundle, formats, lease, log, projection, session, session_stats, store,
};
use turn::{attempts, compact, condensed, event, prompt, repeats, write_cap};
pub use turn::{context, history, sections, workspace_context};

pub use agent::{Agent, AgentError, Checkpoint, ContextSource, ResultFilter, Target};
pub use condensed::Condensed;
pub use event::AgentEvent;
pub use prompt::coding_system_prompt;
