//! The agent a subagent of Vivianne's own runs as, the same on every surface (R1.4).

use vivianne_core::Mode;
use vivianne_providers::env;
use vivianne_tools::Toolbox;

use super::{AgentSpec, Spawner};
use crate::Agent;
use crate::config::Resolved;
use crate::sections::order;

/// A read-only subagent runs in Plan mode, for what Plan mode allows. The person's Plan mode text would tell it to
/// write a plan and stop, which is not what it was started for.
const READ_ONLY: &str = "# Read-only
You can only read and search: change no project files. Do the task you were given, not a plan for it, and answer with what you found. The task board tools, if you have them, still work: claim and complete your tasks.";

fn set_standing(agent: &Agent, mode: Mode) {
    agent.set_mode(mode);
    if mode == Mode::Plan {
        // Replaces the built-in section of the same name.
        agent.set_section("mode", order::MODE, READ_ONLY);
    }
}

/// The parent's tools and sandbox mode, without the tools that start more agents. What the parent thread was set
/// to wins over what the settings say now.
fn tools_for(spec: &AgentSpec, mut settings: Resolved) -> Toolbox {
    let mut tools = Toolbox::coding_under(&spec.folder, spec.confinement.clone());
    settings.team.value = spec.team;
    crate::surface::prepare_child(&mut tools, &spec.folder, &settings);
    // A subagent is told which board task to claim, so the board is open from its first step.
    if spec.team {
        let _ = tools.on_demand().open("subagents");
    }
    if spec.foreman {
        tools.add(super::Task);
        tools.add(super::TaskOutput);
        tools.add(super::WaitTasks);
        tools.add(super::KillTask);
        tools.add(super::CombRead);
    }
    tools
}

/// Builds subagents from the keys and settings on this machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct Standard;

impl Spawner for Standard {
    fn build(&self, spec: &AgentSpec) -> Result<Agent, String> {
        let (provider, model) = spec
            .model
            .clone()
            .ok_or("there is no model to give the subagent")?;
        // The parent's own connection when there is one, so a subagent bills and reaches exactly as its parent does.
        let provider = match &spec.provider {
            Some(parent) => parent.0.clone(),
            // An OpenAI-compatible server at its own address answers as `local`, and is asked for as `openai`.
            None => env::provider_for(if provider == "local" {
                "openai"
            } else {
                &provider
            })?,
        };
        let settings = crate::config::resolve(&spec.folder, None);
        let tools = tools_for(spec, settings.clone());
        let system = format!(
            "You are a subagent working in {}. Do the task you are given and answer with what you found or did.\n{}",
            spec.folder.display(),
            spec.system
        );
        let agent = Agent::new(provider, &model, Some(system), tools)
            .with_max_steps(settings.max_agent_steps.value)
            .with_instructions(vec![spec.folder.display().to_string()]);
        set_standing(&agent, spec.mode);
        Ok(match crate::edits::current() {
            Some(recording) => agent.with_edits(recording),
            None => agent,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use vivianne_core::{Message, Role, Thinking};
    use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};
    use vivianne_tools::confinement::{Confinement, SandboxMode};

    use super::*;

    /// Keeps the system prompt it was last sent.
    #[derive(Default)]
    struct Records(Mutex<String>);

    #[async_trait]
    impl Provider for Records {
        fn id(&self) -> &'static str {
            "records"
        }

        async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
            *self.0.lock().unwrap() = request.system.clone().unwrap_or_default();
            Ok(Box::pin(futures::stream::iter([Ok(ChatEvent::Done)])))
        }
    }

    #[test]
    fn a_subagent_keeps_its_parents_mode_and_board_whatever_the_settings_say() {
        let folder = std::env::temp_dir();
        let settings = crate::config::resolve_with(
            &folder,
            None,
            &|_| None,
            &serde_json::json!({ "sandbox": "danger-full-access", "team": false }),
            &crate::config::ProjectConfig::default(),
        );
        let parent = Confinement::default();
        parent.set(SandboxMode::ReadOnly);
        let spec = AgentSpec {
            folder,
            mode: Mode::Auto,
            system: String::new(),
            model: None,
            provider: None,
            confinement: parent,
            team: true,
            foreman: false,
        };
        let tools = tools_for(&spec, settings);
        assert_eq!(tools.confinement().get(), SandboxMode::ReadOnly);
        assert!(tools.get("team_task_list").is_some() && tools.get("task").is_none());
    }

    /// Writes one file, then says it is done.
    struct Writes(Mutex<bool>);

    #[async_trait]
    impl Provider for Writes {
        fn id(&self) -> &'static str {
            "writes"
        }

        async fn stream(&self, _request: &ChatRequest) -> Result<EventStream, ProviderError> {
            let wrote = std::mem::replace(&mut *self.0.lock().unwrap(), true);
            let call = ChatEvent::ToolCall(vivianne_core::ToolCall {
                id: "w".into(),
                name: "write".into(),
                args: serde_json::json!({ "path": "by-child.txt", "content": "child" }),
            });
            let said = if wrote { vec![] } else { vec![Ok(call)] };
            Ok(Box::pin(futures::stream::iter(
                said.into_iter().chain([Ok(ChatEvent::Done)]),
            )))
        }
    }

    /// A subagent is built while the parent's tool runs and then works on a task of its own.
    #[tokio::test]
    async fn a_subagent_built_during_a_tool_call_records_under_the_parents_message() {
        let base =
            std::env::temp_dir().join(format!("viv-spawn-edits-{}", uuid::Uuid::new_v4().simple()));
        let dir = base.join("work");
        std::fs::create_dir_all(&dir).expect("made");
        let project = crate::edits::Project::open_at(
            &dir,
            base.join("history"),
            crate::edits::Limits::default(),
        )
        .expect("history");
        let recording = crate::edits::Recording::of(project, dir.clone());
        let spec = AgentSpec {
            folder: dir.clone(),
            mode: Mode::Auto,
            system: String::new(),
            model: Some(("writes".into(), "m".into())),
            provider: Some(crate::orchestration::ParentProvider(Arc::new(Writes(
                Mutex::new(false),
            )))),
            confinement: Confinement::default(),
            team: false,
            foreman: false,
        };
        let history = [Message::new(Role::User, "Parent asks")];
        let turn = recording.turn(Some("t1".to_owned()), &history).await;
        let mut built = None;
        turn.around("task", &serde_json::json!({}), async {
            built = Some(Standard.build(&spec).expect("built"));
        })
        .await;
        let child = built.expect("built");
        tokio::spawn(async move {
            let (events, _seen) = tokio::sync::mpsc::unbounded_channel();
            let mut history = vec![Message::new(Role::User, "write it")];
            child
                .run(&mut history, &events, Thinking::Off)
                .await
                .expect("runs");
        })
        .await
        .expect("joined");
        turn.finish().await;
        let made = recording.project().expect("opens").entries().expect("read");
        let said: Vec<_> = made
            .iter()
            .map(|e| (e.path.as_str(), e.source, e.origin.prompt.as_deref()))
            .collect();
        assert_eq!(
            said,
            [(
                "by-child.txt",
                crate::edits::Source::Tool,
                Some("Parent asks")
            )]
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn a_read_only_subagent_is_told_to_do_its_task_not_to_write_a_plan() {
        let provider = Arc::new(Records::default());
        let agent = Agent::new(
            provider.clone(),
            "m",
            None,
            Toolbox::new(std::path::Path::new(".")),
        );
        set_standing(&agent, Mode::Plan);
        let (events, _seen) = tokio::sync::mpsc::unbounded_channel();
        let mut history = vec![Message::new(Role::User, "go")];
        agent
            .run(&mut history, &events, Thinking::Off)
            .await
            .expect("runs");
        let told = provider.0.lock().unwrap().clone();
        assert!(told.contains("# Read-only"), "{told}");
        assert!(!told.contains("PLAN MODE"), "{told}");
    }
}
