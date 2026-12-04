//! The bookkeeping around one turn: usage on record, the task ledger, and the finished-turn note.

use std::time::Instant;

use serde_json::json;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use vivianne_ai::ai::types::{CostBreakdown, Usage};
use vivianne_ai::inference::usage_store;
use vivianne_runtime::AgentEvent;

/// What a turn did, as the watcher saw it go by.
#[derive(Debug, Default)]
pub(super) struct TurnStats {
    pub(super) tools: u32,
    /// The provider and model that answered last (a fallback may have answered), from its usage.
    model: Option<(String, String)>,
}

/// Sits between a turn and the chat: records each model call's usage against `thread` (so it is on disk before
/// the chat hears of it), counts tool calls and notes them, and passes every event on. Returns the sender the
/// turn writes to, and the watcher to finish once the turn is over.
pub(super) fn watch_turn(
    runtime: &tokio::runtime::Handle,
    thread: String,
    chat: mpsc::UnboundedSender<AgentEvent>,
) -> (mpsc::UnboundedSender<AgentEvent>, Watcher) {
    let (tx, mut rx) = mpsc::unbounded_channel::<AgentEvent>();
    let task = runtime.spawn(async move {
        let mut stats = TurnStats::default();
        while let Some(event) = rx.recv().await {
            match &event {
                AgentEvent::Usage {
                    provider, model, ..
                } => {
                    stats.model = Some((provider.clone(), model.clone()));
                    record_usage(&thread, &event).await;
                    if let AgentEvent::Usage {
                        input,
                        output,
                        cache_read,
                        cost,
                        ..
                    } = &event
                    {
                        vivianne_runtime::ledger::record_usage(
                            &thread,
                            model,
                            input + cache_read,
                            *output,
                            *cost,
                        );
                    }
                }
                AgentEvent::ToolEnd { name, is_error, .. } => {
                    stats.tools += 1;
                    vivianne_runtime::ledger::record_step(&thread);
                    vivianne_telemetry::track(
                        "tool.call",
                        json!({ "tool": name, "ok": !is_error }),
                    );
                }
                _ => {}
            }
            // A chat that has gone away must not stop the rest being recorded.
            let _ = chat.send(event);
        }
        stats
    });
    (tx, Watcher(task))
}

/// The watcher's task: ends once every sender is dropped and everything sent has been recorded.
pub(super) struct Watcher(pub(super) JoinHandle<TurnStats>);

impl Watcher {
    /// Waits for the last events to be recorded, then notes the finished turn. `error` is why it failed, if it did.
    pub(super) async fn finish(self, started: Instant, error: Option<&str>) {
        let stats = self.0.await.unwrap_or_default();
        let mut props = json!({
            "outcome": error.map_or("ok", error_kind),
            "ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "tools": stats.tools,
        });
        if let (Some((provider, model)), Some(object)) = (stats.model, props.as_object_mut()) {
            object.insert("provider".to_owned(), json!(provider));
            object.insert("model".to_owned(), json!(model));
        }
        vivianne_telemetry::track("turn.complete", props);
    }
}

/// What a resumed task is told, when the message that resumes it is this one.
pub const RESUME_PROMPT: &str = "Carry on with the task that was interrupted.";

/// Opens the ledger for the task a message starts. The message that resumes a cut-off task carries on under its
/// ledger (spend and checkpoints stay) and goes to the model with where the task stood; any other message is a new
/// task, with the limits from settings.
pub(super) fn begin_task(thread: &str, folder: &std::path::Path, text: String) -> String {
    use vivianne_runtime::ledger;
    if text.trim() == RESUME_PROMPT
        && let Some(old) = ledger::get(thread).filter(|l| !l.status.is_over())
    {
        let resumed = ledger::resume(thread).unwrap_or(old);
        return format!("{}\n\n{RESUME_PROMPT}", resumed.briefing());
    }
    let settings = vivianne_ai::host::settings_blocking();
    let limit = |key: &str| settings["runLimits"][key].as_f64().filter(|v| *v > 0.0);
    // What it returns is read back from the ledger when the run ends.
    let _ = ledger::begin(
        thread,
        &text,
        Some(&folder.display().to_string()),
        limit("capUsd"),
        limit("capHours"),
    );
    text
}

/// Notes how a run ended in its ledger: done, paused on a cap or an error, or waiting out a rate limit.
pub(super) fn note_outcome(thread: &str, error: Option<&str>) {
    use vivianne_runtime::ledger::{self, Outcome};
    const RATE_LIMIT_WAIT_MS: u64 = 5 * 60 * 1000;
    let outcome = match error {
        Some(e) if error_kind(e) == "rate_limit" => Outcome::Waiting(
            ledger::now_ms() + RATE_LIMIT_WAIT_MS,
            "rate limited".to_owned(),
        ),
        // The ledger keeps a short reason; the transcript's notice has the whole error.
        Some(e) => Outcome::Paused(crate::chat::text::shorten(e, 200)),
        None => match ledger::get(thread).and_then(|l| l.cap_reached(ledger::now_ms())) {
            Some(why) => Outcome::Paused(why),
            None => Outcome::Done,
        },
    };
    ledger::finish(thread, outcome);
}

/// A coarse, content-free name for why a turn failed. The message itself is never recorded.
pub(super) fn error_kind(error: &str) -> &'static str {
    let error = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| error.contains(word));
    if has(&[
        "401",
        "403",
        "unauthorized",
        "api key",
        "sign in",
        "signed in",
        "authentication",
    ]) {
        "auth"
    } else if has(&["429", "rate limit", "quota"]) {
        "rate_limit"
    } else if has(&["timed out", "timeout"]) {
        "timeout"
    } else if has(&["connect", "dns", "network", "unreachable"]) {
        "network"
    } else {
        "error"
    }
}

/// A usage event as what the usage store takes, with the provider and model it names.
pub(super) fn usage_of(event: &AgentEvent) -> Option<(Usage, &str, &str)> {
    let AgentEvent::Usage {
        provider,
        model,
        input,
        output,
        cache_read,
        cache_write,
        cost,
    } = event
    else {
        return None;
    };
    let clamp = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    let usage = Usage {
        input: clamp(*input),
        output: clamp(*output),
        cache_read: clamp(*cache_read),
        cache_write: clamp(*cache_write),
        total_tokens: clamp(input.saturating_add(*output)),
        cost: cost.map(|total| CostBreakdown {
            total,
            ..CostBreakdown::default()
        }),
    };
    Some((usage, provider, model))
}

/// Records a model call's usage for the day, the model and the thread (`main:<thread>`).
pub(super) async fn record_usage(thread: &str, event: &AgentEvent) {
    let Some((usage, provider, model)) = usage_of(event) else {
        return;
    };
    usage_store::record_usage(&usage, provider, model).await;
    usage_store::record_usage_tagged(&usage, provider, model, &format!("main:{thread}")).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usage_event_becomes_the_stores_usage_and_an_unknown_cost_stays_unknown() {
        let event = |cost| AgentEvent::Usage {
            provider: "p".into(),
            model: "m".into(),
            input: 100,
            output: 20,
            cache_read: 3,
            cache_write: 4,
            cost,
        };
        let with_cost = event(Some(0.5));
        let (usage, provider, model) = usage_of(&with_cost).unwrap();
        assert_eq!(
            (
                usage.input,
                usage.output,
                usage.cache_read,
                usage.cache_write,
                usage.total_tokens
            ),
            (100, 20, 3, 4, 120)
        );
        assert_eq!(usage.cost.map(|c| c.total), Some(0.5));
        assert_eq!((provider, model), ("p", "m"));
        let unknown = event(None);
        assert_eq!(usage_of(&unknown).unwrap().0.cost, None);
        assert!(usage_of(&AgentEvent::Done).is_none());
    }

    #[test]
    fn a_failed_turn_is_noted_by_kind_and_never_by_message() {
        assert_eq!(error_kind("401 Unauthorized: bad key sk-secret"), "auth");
        assert_eq!(error_kind("429 Too Many Requests"), "rate_limit");
        assert_eq!(error_kind("request timed out"), "timeout");
        assert_eq!(error_kind("something odd in /home/me/project"), "error");
    }

    #[tokio::test]
    async fn the_watcher_passes_every_event_on_and_counts_the_tools() {
        let (chat, mut seen) = mpsc::unbounded_channel();
        let (tx, watcher) = watch_turn(
            &tokio::runtime::Handle::current(),
            "thread-test".to_owned(),
            chat,
        );
        tx.send(AgentEvent::Text("hi".into())).unwrap();
        tx.send(AgentEvent::Done).unwrap();
        drop(tx);
        let stats = watcher.0.await.unwrap();
        assert_eq!(stats.tools, 0);
        assert_eq!(seen.recv().await, Some(AgentEvent::Text("hi".into())));
        assert_eq!(seen.recv().await, Some(AgentEvent::Done));
        assert_eq!(
            seen.recv().await,
            None,
            "the chat's channel closes when the turn's does"
        );
    }
}
