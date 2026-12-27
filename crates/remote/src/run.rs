//! One agent turn on a saved conversation, the way the remote server and the micro-app API both run it (R1.4): the
//! coding toolbox and the project's settings, project memory, recorded changes, the thread lease, a checkpoint before
//! every step, and the conversation saved at the end whatever happened.

use std::path::Path;
use std::sync::Arc;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use vivianne_core::{Message, Mode, Role, Thinking};
use vivianne_providers::Provider;
use vivianne_runtime::{Agent, AgentEvent, coding_system_prompt, store};
use vivianne_tools::Toolbox;

use crate::memory::ProjectMemory;

#[allow(missing_debug_implementations)] // The agent and memory have no Debug.
pub struct Built {
    pub agent: Arc<Agent>,
    pub memory: Option<ProjectMemory>,
}

/// The agent for `workdir`, with the project's settings, memory and change recording.
pub fn build(
    workdir: &Path,
    provider: Arc<dyn Provider>,
    provider_name: &str,
    model: &str,
) -> Built {
    let memory = ProjectMemory::new(workdir, provider_name, model);
    assemble(workdir, provider, model, Some(memory), None, true)
}

/// [`build`] for a micro-app's session: `filter` over every tool result confines what it may look at, `network: false`
/// takes away every tool that reaches the network, and it has no memory, which is the person's.
pub fn build_for_app(
    workdir: &Path,
    provider: Arc<dyn Provider>,
    model: &str,
    filter: vivianne_runtime::ResultFilter,
    network: bool,
) -> Built {
    assemble(workdir, provider, model, None, Some(filter), network)
}

fn assemble(
    workdir: &Path,
    provider: Arc<dyn Provider>,
    model: &str,
    memory: Option<ProjectMemory>,
    filter: Option<vivianne_runtime::ResultFilter>,
    network: bool,
) -> Built {
    let settings = vivianne_runtime::config::resolve(workdir, None);
    let mut toolbox = Toolbox::coding(workdir);
    if !network {
        toolbox.without_network();
    }
    if let Some(warning) = vivianne_runtime::surface::prepare(&mut toolbox, workdir, &settings) {
        eprintln!("viv: {warning}");
    }
    if let Some(memory) = &memory {
        memory.equip(&mut toolbox);
    }
    let mut built = Agent::new(
        provider,
        model,
        Some(coding_system_prompt(workdir)),
        toolbox,
    )
    .with_max_steps(settings.max_agent_steps.value)
    // The project's instruction files, the clock and the terminal's place, as the app adds them.
    .with_instructions(vec![workdir.display().to_string()]);
    if let Some(filter) = filter {
        built = built.with_result_filter(filter);
    }
    if let Ok(recorder) =
        vivianne_runtime::changes::Recorder::new(workdir, settings.change_limits())
    {
        built = built.with_changes(Arc::new(recorder));
    }
    let built = vivianne_runtime::attachments::equip(built);
    let mut agent = vivianne_runtime::edits::attach(built, workdir);
    if let Some(memory) = &memory {
        agent = memory.attach(agent);
    }
    Built {
        agent: Arc::new(agent),
        memory,
    }
}

/// What one turn is.
#[derive(Debug)]
pub struct Turn<'a> {
    pub thread_id: &'a str,
    pub workspace: &'a str,
    pub provider: &'a str,
    pub model: &'a str,
    pub mode: Mode,
    pub prompt: &'a str,
}

/// Runs one turn. Events go to `tx`, which is dropped when the turn ends. A turn refused by the thread lease changes
/// nothing; any other turn saves the conversation, so a client that comes back finds it.
pub async fn turn(
    built: &Built,
    t: &Turn<'_>,
    tx: mpsc::UnboundedSender<AgentEvent>,
    cancel: &CancellationToken,
) -> Result<(), String> {
    // One writer per conversation: a run is refused while another Vivianne is writing this one.
    let _lease = store::lease(t.thread_id).map_err(|why| why.to_string())?;
    let agent = &built.agent;
    agent.set_thread(t.thread_id);
    agent.set_mode(t.mode);
    // Saved before every model request and before a step's tools run, so a crash loses at most the step in flight.
    {
        let (id, workspace, provider, model, mode) = (
            t.thread_id.to_owned(),
            t.workspace.to_owned(),
            t.provider.to_owned(),
            t.model.to_owned(),
            t.mode,
        );
        agent.set_checkpoint(Some(vivianne_runtime::Checkpoint::new(move |history| {
            store::checkpoint(&id, &workspace, &provider, &model, mode, history)
        })));
    }
    let mut history = store::load(t.thread_id)
        .map(|s| s.history)
        .unwrap_or_default();
    let first = history.is_empty();
    history.push(Message::new(Role::User, t.prompt.to_owned()));
    let mut asked = String::new();
    if let Some(memory) = &built.memory {
        asked = memory.bring(&mut history, t.thread_id).await;
    }
    let result = agent
        .run_until(&mut history, &tx, Thinking::default(), cancel)
        .await
        .map_err(|e| e.to_string());
    drop(tx);
    if let Some(memory) = built.memory.as_ref().filter(|_| !cancel.is_cancelled()) {
        memory.note(&history, t.thread_id, &asked).await;
    }
    let title = if first {
        vivianne_runtime::title::fallback_title(t.prompt)
    } else {
        store::load(t.thread_id)
            .map(|s| s.title)
            .unwrap_or_default()
    };
    let _ = store::save(&store::SavedThread {
        origin: vivianne_runtime::origin::Origin::default(),
        id: t.thread_id.to_owned(),
        workspace: t.workspace.to_owned(),
        title,
        title_source: "auto".to_owned(),
        provider: t.provider.to_owned(),
        model: t.model.to_owned(),
        mode: t.mode,
        updated_at: store::now(),
        history,
        parent: None,
    });
    result
}
