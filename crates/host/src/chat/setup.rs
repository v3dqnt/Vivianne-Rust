//! Builds the agent a thread talks to. Configuration comes from the environment
//! for now (see `vivianne_providers::env`); settings and the keychain replace it later.

use std::sync::Arc;

use tokio::runtime::Runtime;
use vivianne_ai::host::ModelRef;
use vivianne_providers::Provider;
use vivianne_providers::env::{self, Selection};
use vivianne_runtime::advisor::{Counsel, of_target};
use vivianne_runtime::council::AcpCounsel;
use vivianne_runtime::orchestration::Installed;
use vivianne_runtime::{Agent, ContextSource, Target, coding_system_prompt};
use vivianne_tools::Toolbox;
use vivianne_tools::confinement::Confinement;

use super::demo::Demo;
use super::session::Session as ChatSession;

/// A ready session and the provider and model it uses, or what is wrong with the setup.
pub type Setup = Result<(ChatSession, Selection), String>;

/// One session per thread, all sharing the same tokio runtime and project folder.
pub fn new_session(runtime: &Arc<Runtime>, workspace: &std::path::Path) -> Setup {
    let (provider, selection) = if std::env::var_os("VIV_DEMO").is_some() {
        let demo: Arc<dyn Provider> = Arc::new(Demo);
        (
            demo,
            Selection {
                provider: "demo".to_owned(),
                model: "demo".to_owned(),
            },
        )
    } else {
        let selection = last_used().map_or_else(|| selected(runtime).map_err(|p| hint(&p)), Ok)?;
        (
            env::provider_for(&selection.provider).map_err(|p| hint(&p))?,
            selection,
        )
    };
    let fallbacks = if selection.provider == "demo" {
        Vec::new()
    } else {
        fallback_targets(&selection)
    };
    let agent = build_agent(provider, &selection.model, workspace, fallbacks, None, None);
    Ok((
        ChatSession::new(agent, runtime.clone(), workspace.to_path_buf()),
        selection,
    ))
}

/// The settings' model, else one a key reaches. With keys and no list of models yet (a fresh install, a key that has
/// just synced), the list is fetched first, on a thread of its own: `block_on` may not be called from the runtime.
fn selected(runtime: &Runtime) -> Result<Selection, String> {
    env::selection().or_else(|problem| {
        if !vivianne_providers::auto::any_key() {
            return Err(problem);
        }
        std::thread::scope(|scope| {
            scope.spawn(|| runtime.block_on(vivianne_ai::host::discover_models(true)));
        });
        env::selection().map_err(|_| {
            "a key is saved, but no model could be listed with it; check the key and your connection, or pick a \
             model under Settings, Providers"
                .to_owned()
        })
    })
}

/// The model a new thread would have.
pub(crate) fn usual_model() -> Option<Selection> {
    last_used().or_else(|| env::selection().ok())
}

/// The model the person last picked, when it still works (its provider still has a key). A model named in the
/// environment (`VIV_MODEL`) wins over it: that is a deliberate choice for this run.
fn last_used() -> Option<Selection> {
    if std::env::var_os("VIV_MODEL").is_some() {
        return None;
    }
    let (provider, model) = crate::saved::ui_state::load().model?;
    env::provider_for(&provider).ok()?;
    Some(Selection { provider, model })
}

/// An agent for `model` of `provider`, for switching a thread to another model. `team` is what the thread was set
/// to and `access` its standing file mode; `None` takes the settings'.
pub fn agent_for(
    provider: &str,
    model: &str,
    workspace: &std::path::Path,
    team: Option<bool>,
    access: Option<Confinement>,
) -> Result<Agent, String> {
    let chosen = Selection {
        provider: provider.to_owned(),
        model: model.to_owned(),
    };
    // The offline provider is no saved key's: it is there whenever a thread is already on it.
    let provider: Arc<dyn Provider> = if provider == "demo" {
        Arc::new(Demo)
    } else {
        env::provider_for(provider)?
    };
    let agent = build_agent(
        provider,
        model,
        workspace,
        fallback_targets(&chosen),
        team,
        access,
    );
    agent.set_helper(quick_target(&chosen));
    Ok(agent)
}

/// The quick model from Routing, for titles and summaries: when routing is on, one is chosen, it has a key, and it is
/// not the model already chosen.
fn quick_target(chosen: &Selection) -> Option<Target> {
    let config = vivianne_ai::inference::routing::parse_config(
        vivianne_ai::host::settings_blocking().get("routing"),
    );
    let quick = config.quick.filter(|_| config.enabled)?;
    if quick.provider == chosen.provider && quick.id == chosen.model {
        return None;
    }
    Some(Target::new(
        env::provider_for(&quick.provider).ok()?,
        &quick.id,
    ))
}

/// An agent that is never asked: a session needs one, but a coding agent answers instead.
pub fn placeholder_agent(workspace: &std::path::Path) -> Result<Agent, String> {
    Ok(build_agent(
        Arc::new(Demo),
        "none",
        workspace,
        Vec::new(),
        None,
        None,
    ))
}

/// An agent for `provider` with the project's tools and settings, and no fallback models.
#[must_use]
pub fn agent_with(provider: Arc<dyn Provider>, model: &str, workspace: &std::path::Path) -> Agent {
    build_agent(provider, model, workspace, Vec::new(), None, None)
}

pub(crate) fn build_agent(
    provider: Arc<dyn Provider>,
    model: &str,
    workspace: &std::path::Path,
    fallbacks: Vec<Target>,
    team: Option<bool>,
    access: Option<Confinement>,
) -> Agent {
    // Its folder has its own agent, with no tool of a coding one, whoever asks.
    if crate::superbot::is_folder(workspace) {
        return crate::superbot::agent(provider, model, workspace);
    }
    let mut tools = Toolbox::coding_under(workspace, access.clone().unwrap_or_default());
    // Work the Superbot handed over has every tool, asks before it reaches past its folder, and can say it needs a
    // project instead.
    if crate::superbot::is_job(workspace) {
        tools.confinement().set_apart();
        tools.add(crate::superbot::NeedsProject);
    }
    let stored = vivianne_ai::host::settings_blocking();
    vivianne_runtime::watch::set_enabled(env::watch_in(&stored));
    vivianne_runtime::profiler::set_enabled(env::profiler_in(&stored));
    vivianne_runtime::profiler::set_advice(env::profiler_advice_in(&stored));
    vivianne_runtime::watch::ledger::set_enabled(env::watch_ledger_in(&stored));
    if env::tool_tuning() {
        tools = tools.with_tuning(vivianne_tools::tuning::Tuning::load());
    }
    tools.add(vivianne_runtime::automation::CreateAutomation);
    tools.add(vivianne_runtime::automation::ListAutomations);
    tools.add(vivianne_runtime::automation::DeleteAutomation);
    tools.add(vivianne_runtime::automation::SetAutomationEnabled);
    if vivianne_runtime::media_tool::GenerateMedia::available() {
        tools.add(vivianne_runtime::media_tool::GenerateMedia);
    }
    let root = workspace.display().to_string();
    // The project's memory: tools the model can use, and the standing facts that are in every prompt.
    let thinking_with = ModelRef {
        id: model.to_owned(),
        name: model.to_owned(),
        provider: provider.id().to_owned(),
        ..ModelRef::default()
    };
    vivianne_memory::agent::add_tools(&mut tools, &root);
    let condensed = super::remembering::when_condensed(root.clone(), thinking_with);
    let mut system = coding_system_prompt(workspace);
    // Only this chat draws cards, so only its agents are told of them.
    system.push_str(super::cards::parse::GUIDE);
    system.push_str(super::cards::chart::guide(
        crate::saved::appearance::get().visuals,
    ));
    if vivianne_tools::computer::enabled() {
        system.push_str(
            "

",
        );
        system.push_str(vivianne_tools::computer::GUIDE);
        system.push_str(&vivianne_tools::reflect::learned::guide(
            vivianne_tools::reflect::Kind::Computer,
        ));
    }
    if vivianne_tools::browser::enabled() {
        system.push_str(
            "

",
        );
        system.push_str(vivianne_tools::browser::guide());
        system.push_str(&vivianne_tools::reflect::learned::guide(
            vivianne_tools::reflect::Kind::Browser,
        ));
    }
    // The layered settings (flag, environment, settings.json, the repository's .viv.json, default) for this project.
    let mut settings = vivianne_runtime::config::resolve(workspace, None);
    settings.team.value = team.unwrap_or(settings.team.value);
    if let Some(access) = access {
        // The thread's mode stands; the settings must not widen it.
        settings.sandbox.value = Some(access.get().as_str().to_owned());
    }
    vivianne_tools::results::set_limit(settings.max_tool_result_bytes.value);
    if let Some(warning) = vivianne_runtime::surface::prepare(&mut tools, workspace, &settings) {
        vivianne_core::debuglog::log("app", warning);
    }
    // Only the window can reach its threads, so only its agents are offered these (the app says how, once, at start).
    tools.add(vivianne_runtime::orchestration::MessageThread);
    tools.add(vivianne_runtime::orchestration::AskThread);
    tools.add(vivianne_runtime::orchestration::SpawnThread);
    for warning in &settings.warnings {
        vivianne_core::debuglog::log("app", warning.clone());
    }
    let agent = Agent::new(provider, model, Some(system), tools)
        .with_vision(super::pictures::vision())
        .with_max_steps(settings.max_agent_steps.value)
        .with_context(ContextSource::new(move || {
            let root = root.clone();
            Box::pin(async move { vivianne_memory::agent::core_block(&root).await })
        }))
        .with_condensed(condensed)
        .with_instructions(vec![workspace.display().to_string()])
        .with_fallbacks(fallbacks)
        .with_rules(crate::settings::failure_rules::run_rules())
        // A person is at the window, so the agent may ask them questions.
        .with_questions();
    // A council, if the person set one up: several reviewers, API models and coding agents alike, shown finished
    // work at once. Otherwise a lone advisor, if they picked one: a bigger model this one consults while it works.
    // The two are different modules (`vivianne_runtime::council` and `::advisor`); a thread uses at most one.
    let agent = match council_members(workspace) {
        Some(members) => agent.with_council(members),
        None => {
            // A coding agent may advise too, run read-only in this project's folder like a council seat.
            let picked = env::advisor_in(&vivianne_ai::host::settings_blocking());
            match picked {
                Some(a) if a.provider == vivianne_providers::acp::PROVIDER => agent
                    .with_advisor_counsel(Arc::new(AcpCounsel {
                        agent: a.model,
                        folder: workspace.to_path_buf(),
                        agents: Arc::new(Installed),
                    })),
                _ => match env::advisor()
                    .and_then(|a| Some(Target::new(env::provider_for(&a.provider).ok()?, &a.model)))
                {
                    Some(advisor) => agent.with_advisor(advisor),
                    None => agent,
                },
            }
        }
    };
    // Attached pictures and the ones a tool saw reach the model through the store under `~/.viv`.
    let agent = match vivianne_runtime::attachments::default_store() {
        Some(store) => agent.with_attachments(store),
        None => agent,
    };
    // Every change a run makes is kept in the project's edit history.
    let agent = vivianne_runtime::edits::attach(agent, workspace);
    // What each run changed, per file with line counts, kept for as long as the conversation's agent lives.
    match vivianne_runtime::changes::Recorder::new(workspace, settings.change_limits()) {
        Ok(recorder) => agent.with_changes(std::sync::Arc::new(recorder)),
        Err(error) => {
            vivianne_core::debuglog::log("app", error);
            agent
        }
    }
}

/// The council seats the person set up, each resolved to something that can be consulted: an api member over the
/// provider it names, a coding agent over the Agent Client Protocol (run read-only, in this project's folder). A
/// setting that breaks a rule is logged and treated as no council, same as any other settings problem here.
fn council_members(workspace: &std::path::Path) -> Option<Vec<(String, Arc<dyn Counsel>)>> {
    use vivianne_core::council::Member;
    let members = match env::council() {
        Ok(Some(members)) => members,
        Ok(None) => return None,
        Err(why) => {
            vivianne_core::debuglog::log("app", format!("council: {why}"));
            return None;
        }
    };
    let seats = members
        .into_iter()
        .filter_map(|member| {
            let name = member.name();
            let counsel: Arc<dyn Counsel> = match member {
                Member::Api { provider, model } => {
                    of_target(Target::new(env::provider_for(&provider).ok()?, &model))
                }
                Member::Acp { agent } => Arc::new(AcpCounsel {
                    agent,
                    folder: workspace.to_path_buf(),
                    agents: Arc::new(Installed),
                }),
            };
            Some((name, counsel))
        })
        .collect();
    Some(seats)
}

/// The saved fallback models other than the one chosen, as places to send a request.
fn fallback_targets(chosen: &Selection) -> Vec<Target> {
    env::fallbacks()
        .into_iter()
        .filter(|fallback| fallback != chosen)
        .filter_map(|fallback| {
            Some(Target::new(
                env::provider_for(&fallback.provider).ok()?,
                &fallback.model,
            ))
        })
        .collect()
}

fn hint(problem: &str) -> String {
    format!("Nothing can answer yet: {problem}.")
}
