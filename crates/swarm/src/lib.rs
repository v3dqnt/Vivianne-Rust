//! Many people's agents on one project (`docs/plans/shared-agents.md`). Everything here is pure: no network, no disk, the
//! clock passed in. The Realtime client is `vivianne-realtime`; the host wires both.

pub mod brief;
pub mod claims;
pub mod conflict;
pub mod envelope;
pub mod memory;
pub mod moved;
pub mod presence;
pub mod signature;
pub mod text;

#[cfg(test)]
mod sql_guard;
