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
pub mod archive;
pub mod attachments;
mod attempts;
pub mod automation;
pub mod bar;
pub mod changes;
pub mod checkpoints;
mod compact;
mod condensed;
pub mod config;
pub mod context;
mod controls;
pub mod council;
pub mod deliverables;
pub mod dormant;
pub mod edits;
mod event;
pub mod export;
pub mod export_bundle;
pub mod eyes;
pub mod formats;
pub mod history;
pub mod hivemind;
pub mod lease;
pub mod ledger;
pub mod log;
pub mod media_tool;
pub mod mentions;
pub mod orchestration;
pub mod pack;
pub mod profiler;
pub mod profiles;
pub mod projection;
pub mod projects;
mod prompt;
pub mod query;
pub mod quotes;
mod repeats;
pub mod resilience;
pub mod review;
pub mod schedule;
pub mod secrets;
pub mod sections;
pub mod seen;
pub mod session;
pub mod session_stats;
pub mod source_control;
pub mod store;
pub mod surface;
pub mod thread_refs;
pub mod thread_tools;
pub mod title;
pub mod watch;
pub mod workspace_context;
mod write_cap;

pub use agent::{Agent, AgentError, Checkpoint, ContextSource, ResultFilter, Target};
pub use condensed::Condensed;
pub use event::AgentEvent;
pub use prompt::coding_system_prompt;
