//! Local, versioned API that micro-apps (separate processes) talk to (ADR 0012, 0013).
//!
//! - [`wire`]: the JSON-RPC messages.
//! - [`grants`]: what the person allowed each app (pairing, approval, the kill switch).
//! - [`audit`]: the append-only log of every call and tool run.
//! - [`server`]: the WebSocket server on 127.0.0.1. It runs agents through a [`server::Runner`] it is handed, so this
//!   crate depends on no other workspace crate.

pub mod approvals;
pub mod audit;
pub mod broker;
pub mod grants;
pub mod mcp;
pub mod panels;
pub mod server;
pub mod store;
pub mod wire;

use serde::{Deserialize, Serialize};

/// Bumped on any breaking change to the wire format.
pub const API_VERSION: u32 = 1;

/// What a micro-app may ask for. Declared up front, approved per app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    AgentSessions,
    Tools,
    Memory,
    ModelRouting,
    Panels,
    Network,
    WriteOutsideProject,
}

impl Capability {
    /// Capabilities that need an explicit extra grant even for approved apps.
    #[must_use]
    pub fn is_sensitive(self) -> bool {
        matches!(
            self,
            Self::Network | Self::WriteOutsideProject | Self::ModelRouting
        )
    }

    #[must_use]
    pub fn wire_name(self) -> &'static str {
        match self {
            Self::AgentSessions => "agent_sessions",
            Self::Tools => "tools",
            Self::Memory => "memory",
            Self::ModelRouting => "model_routing",
            Self::Panels => "panels",
            Self::Network => "network",
            Self::WriteOutsideProject => "write_outside_project",
        }
    }

    #[must_use]
    pub fn from_wire(name: &str) -> Option<Self> {
        [
            Self::AgentSessions,
            Self::Tools,
            Self::Memory,
            Self::ModelRouting,
            Self::Panels,
            Self::Network,
            Self::WriteOutsideProject,
        ]
        .into_iter()
        .find(|c| c.wire_name() == name)
    }
}

/// What an app says about itself in `hello`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The name it is approved under: lowercase letters, digits, `-` and `.`.
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    /// A name from the desktop app's icon set, for its tile on the Apps page; unknown names get a letter. At most 24
    /// letters, digits and `-`; anything else is dropped.
    #[serde(default)]
    pub icon: Option<String>,
}

/// An icon name as stored: short, plain, or nothing.
#[must_use]
pub fn clean_icon(icon: Option<&str>) -> Option<String> {
    let icon = icon?.trim();
    (!icon.is_empty()
        && icon.len() <= 24
        && icon.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
    .then(|| icon.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_names_are_snake_case() {
        let s = serde_json::to_string(&Capability::WriteOutsideProject).unwrap();
        assert_eq!(s, r#""write_outside_project""#);
        for c in [
            Capability::AgentSessions,
            Capability::ModelRouting,
            Capability::WriteOutsideProject,
        ] {
            assert_eq!(
                serde_json::to_string(&c).unwrap(),
                format!("\"{}\"", c.wire_name())
            );
            assert_eq!(Capability::from_wire(c.wire_name()), Some(c));
        }
    }

    #[test]
    fn only_network_outside_writes_and_models_are_sensitive() {
        assert!(Capability::Network.is_sensitive());
        assert!(Capability::WriteOutsideProject.is_sensitive());
        // It spends the person's keys.
        assert!(Capability::ModelRouting.is_sensitive());
        assert!(!Capability::Memory.is_sensitive());
    }
}
