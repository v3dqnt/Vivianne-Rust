//! Coding agents run over the Agent Client Protocol. The list is the protocol's public registry; each starts through
//! Node or uv and downloads the first time it is set up.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use vivianne_providers::acp::{self, AuthKind, AuthState, Depth};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub description: String,
    pub launcher: String,
    /// The launcher is on this computer.
    pub available: bool,
    /// It has been downloaded and started here before.
    pub ready: bool,
    /// It was last found signed in.
    pub signed_in: bool,
    pub status: String,
}

#[must_use]
pub fn status(available: bool, ready: bool) -> &'static str {
    if !available {
        "Not installed"
    } else if ready {
        "Ready"
    } else {
        "Needs setup"
    }
}

pub async fn list() -> Vec<Agent> {
    acp::harnesses()
        .await
        .into_iter()
        .map(|h| {
            let signed_in = h.ready && acp::remembered_sign_in(&h.id);
            Agent {
                status: status(h.available, h.ready).to_owned(),
                signed_in,
                id: h.id,
                name: h.name,
                description: h.description,
                launcher: h.launcher,
                available: h.available,
                ready: h.ready,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Method {
    pub id: String,
    pub name: String,
    pub description: String,
    /// `agent` is run for the person; `terminal` is a command they run.
    pub kind: String,
    pub command: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Auth {
    SignedIn,
    NeedsSignIn { methods: Vec<Method> },
    Failed { why: String },
}

#[must_use]
pub fn auth_of(result: Result<AuthState, String>) -> Auth {
    match result {
        Ok(AuthState::SignedIn) => Auth::SignedIn,
        Ok(AuthState::NeedsSignIn(methods)) => Auth::NeedsSignIn {
            methods: methods
                .into_iter()
                .map(|m| Method {
                    id: m.id,
                    name: m.name,
                    description: m.description,
                    kind: match m.kind {
                        AuthKind::Agent => "agent",
                        AuthKind::Terminal => "terminal",
                    }
                    .to_owned(),
                    command: m.command,
                })
                .collect(),
        },
        Ok(AuthState::Failed(why)) | Err(why) => Auth::Failed { why },
    }
}

/// Records how a sign-in ended: which agent and the outcome, nothing about the account.
pub fn note_sign_in(agent: &str, result: &Result<AuthState, String>) {
    let outcome = match result {
        Ok(AuthState::SignedIn) => "signed_in",
        Ok(AuthState::NeedsSignIn(_)) => "needs_sign_in",
        Ok(AuthState::Failed(_)) | Err(_) => "failed",
    };
    vivianne_telemetry::track(
        "agent.sign_in",
        serde_json::json!({ "agent": agent, "outcome": outcome }),
    );
}

/// Asks the agent whether it is signed in. `thorough` asks it a real question, which takes a few seconds.
pub async fn check(id: &str, thorough: bool) -> Auth {
    auth_of(
        acp::check_auth(
            id,
            if thorough {
                Depth::Thorough
            } else {
                Depth::Quick
            },
        )
        .await,
    )
}

/// Signs the agent in the way it offered, which may open a browser.
pub async fn sign_in(id: &str, method: &str) -> Auth {
    let result = acp::sign_in(id, method).await;
    note_sign_in(id, &result);
    auth_of(result)
}

/// What each running set up last reported.
static PROGRESS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn progress_map() -> std::sync::MutexGuard<'static, BTreeMap<String, String>> {
    PROGRESS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[must_use]
pub fn progress_text(line: &str, bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let megabytes = bytes as f64 / 1_048_576.0;
    format!("{line} ({megabytes:.0} MB on disk)")
}

/// What setting the agent up is doing now; none when it is not being set up.
#[must_use]
pub fn progress(id: &str) -> Option<String> {
    progress_map().get(id).cloned()
}

/// Downloads the agent. [`progress`] says how far it is meanwhile.
///
/// # Errors
/// Why it could not be installed.
pub async fn set_up(id: &str) -> Result<(), String> {
    progress_map().insert(id.to_owned(), "Starting…".to_owned());
    let result = acp::install(id, &|p| {
        progress_map().insert(id.to_owned(), progress_text(&p.line, p.bytes));
    })
    .await;
    progress_map().remove(id);
    result.map(|_| ())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub name: String,
    pub ok: bool,
    pub seconds: f64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub steps: Vec<Step>,
    pub reply: String,
    pub trace: Vec<String>,
}

/// Starts the agent fresh and walks it through what a turn needs.
///
/// # Errors
/// When there is nothing to test.
pub async fn test(id: &str) -> Result<Report, String> {
    let report = acp::debug(id, None).await?;
    Ok(Report {
        steps: report
            .steps
            .into_iter()
            .map(|s| {
                #[allow(clippy::cast_precision_loss)]
                let seconds = s.millis as f64 / 1000.0;
                Step {
                    name: s.name,
                    ok: s.ok,
                    seconds,
                    detail: s.detail,
                }
            })
            .collect(),
        reply: report.reply,
        trace: report.trace,
    })
}

/// What has passed between Vivianne and the agents lately.
#[must_use]
pub fn log() -> Vec<String> {
    acp::trace_lines()
}

/// Stops the agents that are running and says how many there were.
pub fn stop_running(running: &acp::Acp) -> usize {
    running.reset()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_is_missing_until_its_launcher_is_here_then_needs_setup_until_it_has_run() {
        assert_eq!(status(false, false), "Not installed");
        assert_eq!(status(true, false), "Needs setup");
        assert_eq!(status(true, true), "Ready");
    }

    #[test]
    fn a_check_that_could_not_run_is_a_failure_with_its_reason() {
        assert_eq!(
            auth_of(Err("no node".into())),
            Auth::Failed {
                why: "no node".into()
            }
        );
        assert_eq!(auth_of(Ok(AuthState::SignedIn)), Auth::SignedIn);
    }

    #[test]
    fn progress_says_the_line_and_how_much_is_on_disk() {
        assert_eq!(
            progress_text("added 3 packages", 5 * 1_048_576),
            "added 3 packages (5 MB on disk)"
        );
        assert_eq!(progress("nobody"), None);
    }
}
