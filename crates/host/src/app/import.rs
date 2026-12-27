//! Bringing a coding agent's earlier session into Vivianne as a thread that can be gone on with.

use std::collections::BTreeSet;

use vivianne_core::{Message, Mode};
use vivianne_providers::acp::{AgentSession, PROVIDER};
use vivianne_runtime::store::{self, SavedThread};

const NO_SERVICES: &str = "Coding agents are not running.";

/// The sessions `agent` remembers for `workspace`.
pub async fn sessions(agent: &str, workspace: &str) -> Result<Vec<AgentSession>, String> {
    let services = crate::services::get().ok_or(NO_SERVICES)?;
    services.acp.list_sessions(agent, workspace).await
}

/// How many of an agent's newest sessions one pass brings in.
const MOST: usize = 20;

/// Every session ever brought in, so one deleted here is not brought back.
fn ledger_path() -> std::path::PathBuf {
    vivianne_ai::paths::viv_home_path(&["agent", "imported-sessions.json"])
}

fn ledger() -> BTreeSet<String> {
    std::fs::read_to_string(ledger_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Saves what was said as a thread of `workspace`, tied to the agent's session so the next message goes on there.
async fn keep(
    agent: &str,
    session: &AgentSession,
    history: Vec<Message>,
    workspace: &str,
) -> Result<String, String> {
    let services = crate::services::get().ok_or(NO_SERVICES)?;
    let id = vivianne_runtime::orchestration::new_thread_id();
    let asked = history
        .iter()
        .find(|m| m.role == vivianne_core::Role::User)
        .map(|m| m.text.as_str());
    let title = if session.title.trim().is_empty() {
        asked
            .unwrap_or("Imported session")
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .take(60)
            .collect()
    } else {
        session.title.trim().to_owned()
    };
    let seen = history.len();
    store::save(&SavedThread {
        origin: vivianne_runtime::origin::Origin::default(),
        id: id.clone(),
        workspace: workspace.to_owned(),
        title,
        title_source: "user".to_owned(),
        provider: PROVIDER.to_owned(),
        model: agent.to_owned(),
        mode: Mode::Ask,
        updated_at: when(&session.updated_at),
        history,
        parent: None,
    })?;
    services.acp.adopt_session(&id, agent, &session.id, seen);
    let name = vivianne_providers::acp::find(agent)
        .await
        .map_or_else(|_| agent.to_owned(), |found| found.name);
    store::mark_imported(&id, &name)?;
    let mut all = ledger();
    all.insert(session.id.clone());
    vivianne_ai::paths::write_json_atomic(&ledger_path(), &all).map_err(|e| e.to_string())?;
    Ok(id)
}

/// When the agent last touched the session, so the list keeps its order; now, if it does not say.
fn when(updated_at: &str) -> u64 {
    chrono::DateTime::parse_from_rfc3339(updated_at)
        .ok()
        .and_then(|at| u64::try_from(at.timestamp()).ok())
        .unwrap_or_else(store::now)
}

/// Brings in one session picked by hand; the thread's id.
pub async fn import(
    agent: &str,
    session: &str,
    name: &str,
    workspace: &str,
) -> Result<String, String> {
    let services = crate::services::get().ok_or(NO_SERVICES)?;
    // A session's folder may since have gone; the agent cannot start in one that is not there.
    let home = std::env::home_dir().filter(|_| !std::path::Path::new(workspace).is_dir());
    let home = home.map(|home| home.display().to_string());
    let workspace = home.as_deref().unwrap_or(workspace);
    let history = services.acp.read_session(agent, session, workspace).await?;
    let session = AgentSession {
        id: session.to_owned(),
        title: name.to_owned(),
        cwd: workspace.to_owned(),
        updated_at: String::new(),
    };
    keep(agent, &session, history, workspace).await
}

/// Brings in what the ready agents remember of `workspace` and Vivianne does not have yet, unless the setting is
/// off. Returns how many threads it made.
pub async fn auto(workspace: &str) -> Result<usize, String> {
    // Two passes at once would bring the same sessions in twice.
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    // Tests and demos start no agents.
    if std::env::var_os("VIV_DEMO").is_some() || !crate::saved::ui_state::import_sessions() {
        return Ok(0);
    }
    let _one = ONE.lock().await;
    let services = crate::services::get().ok_or(NO_SERVICES)?;
    let mut skip: std::collections::HashSet<String> = services.acp.tied_sessions();
    skip.extend(ledger());
    let mut made = 0;
    for agent in vivianne_providers::acp::harnesses().await {
        if !agent.ready {
            continue;
        }
        // An agent that cannot list or replay is simply not imported from.
        let found = services
            .acp
            .new_sessions(&agent.id, workspace, &skip, MOST)
            .await;
        for (session, history) in found.unwrap_or_default() {
            keep(&agent.id, &session, history, workspace).await?;
            made += 1;
        }
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_keeps_its_own_time() {
        assert_eq!(when("1970-01-02T00:00:00Z"), 86_400);
        assert!(when("not a time") > 1_000_000);
    }
}
