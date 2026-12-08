//! The Supabase Realtime client for a shared project (`docs/plans/shared-agents.md`). `phoenix` and `session` are pure;
//! the socket, the REST calls and the outbox are the only parts that touch the world.

pub mod link;
pub mod outbox;
pub mod phoenix;
pub mod rest;
pub mod session;
