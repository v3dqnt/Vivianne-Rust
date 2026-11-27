//! What a person changes about one thread's agent while it exists: the file access mode, and whether it has the
//! shared task board (fixed when the agent is built, so changing it means building another).

use vivianne_tools::confinement::{Confinement, SandboxMode};

use crate::Agent;

impl Agent {
    /// The file mode `shell`, `write` and `edit` are held to now.
    #[must_use]
    pub fn sandbox(&self) -> SandboxMode {
        self.confinement().get()
    }

    /// The standing mode itself. An agent built to replace this one is built under it, so narrowing it still reaches
    /// whatever this one started.
    #[must_use]
    pub fn access(&self) -> Confinement {
        self.confinement().clone()
    }

    /// Takes effect from the next tool call, for this agent and the subagents it started.
    pub fn set_sandbox(&self, mode: SandboxMode) {
        self.confinement().set(mode);
    }

    /// Whether it was built with the task board tools.
    #[must_use]
    pub fn has_team(&self) -> bool {
        self.has_tool("team_task_list")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;
    use vivianne_providers::{ChatRequest, EventStream, Provider, ProviderError};
    use vivianne_tools::Toolbox;

    use super::*;

    struct Silent;

    #[async_trait]
    impl Provider for Silent {
        fn id(&self) -> &'static str {
            "silent"
        }

        async fn stream(&self, _request: &ChatRequest) -> Result<EventStream, ProviderError> {
            Ok(Box::pin(futures::stream::empty()))
        }
    }

    #[test]
    fn the_mode_set_on_the_agent_is_the_one_its_subagents_are_handed() {
        let tools = Toolbox::coding(&std::env::temp_dir());
        let agent = Agent::new(Arc::new(Silent), "m", None, tools);
        agent.set_thread("t");
        assert_eq!(agent.sandbox(), SandboxMode::DangerFullAccess);
        assert!(!agent.has_team());
        agent.set_sandbox(SandboxMode::ReadOnly);
        let caller = agent.caller().expect("a caller");
        assert_eq!(caller.confinement.get(), SandboxMode::ReadOnly);
        // The same standing mode, not a copy: narrowing later reaches a subagent already working.
        agent.set_sandbox(SandboxMode::WorkspaceWrite);
        assert_eq!(caller.confinement.get(), SandboxMode::WorkspaceWrite);
        assert!(!caller.team);
    }
}
