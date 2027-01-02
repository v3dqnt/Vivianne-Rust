//! One question to a coding agent over ACP, on a model of the caller's choosing, without leaving that choice behind.
//! For tools that want an answer, not a thread: the harness lab's proposer asks Claude for a candidate this way.

use super::{debug, models};

/// What `agent` answers to `prompt` on `model`. The model is the agent's own id for it (`sonnet`, `opus`, ...); the
/// person's saved choice for that agent is put back afterwards. The agent runs in the current folder, a permission it
/// asks for is refused, and it has 90 seconds.
pub async fn ask(agent: &str, model: &str, prompt: &str) -> Result<String, String> {
    let before = models::preferred_model(agent);
    models::set_preferred(agent, model);
    let report = debug(agent, Some(prompt.to_owned())).await;
    match before {
        Some(old) => models::set_preferred(agent, &old),
        None => models::clear_preferred(agent),
    }
    let report = report?;
    if let Some(failed) = report.steps.iter().find(|s| !s.ok) {
        return Err(format!("{agent}: {}: {}", failed.name, failed.detail));
    }
    Ok(report.reply)
}
