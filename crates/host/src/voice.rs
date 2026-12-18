//! Voice: dictation into the composer and a live spoken conversation. The microphone, the speaker and the socket to
//! OpenAI run here; the interface gets events as JSON and, in live, answers the tasks the voice hands over. One session
//! at a time. The OpenAI key comes from the app's keystore and is never put in an event or a log.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use tokio::sync::mpsc;
use vivianne_voice::live;
use vivianne_voice_io::devices::{self, Running};
use vivianne_voice_io::mix::OutputMix;
use vivianne_voice_io::session::{self, Dictated, LiveEvent};

const DICTATION_URL: &str = "wss://api.openai.com/v1/realtime?intent=transcription";
const LIVE_URL: &str = "wss://api.openai.com/v1/live/sessions";

/// Where the interface hears about the session, one JSON object per event.
pub type Listener = Arc<dyn Fn(String) + Send + Sync>;

/// What is running: dropping it closes the microphone (which ends the session) and the speaker.
struct Active {
    /// Which session this is, so one that ends late does not close the next one.
    id: u64,
    _mic: Running,
    _speaker: Option<Running>,
    answers: Option<mpsc::Sender<(String, String)>>,
}

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

fn active() -> std::sync::MutexGuard<'static, Option<Active>> {
    ACTIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An event for the interface.
#[must_use]
pub fn dictation_json(event: &Dictated) -> String {
    match event {
        Dictated::Text(text) => json!({"kind": "text", "text": text}),
        Dictated::Final(text) => json!({"kind": "final", "text": text}),
        Dictated::Failed(message) => json!({"kind": "failed", "message": message}),
    }
    .to_string()
}

/// An event for the interface.
#[must_use]
pub fn live_json(event: &LiveEvent) -> String {
    let value: Value = match event {
        LiveEvent::Started => json!({"kind": "started"}),
        LiveEvent::You(text) => json!({"kind": "you", "text": text}),
        LiveEvent::Said(text) => json!({"kind": "said", "text": text}),
        LiveEvent::Task { call_id, task } => {
            json!({"kind": "task", "callId": call_id, "task": task})
        }
        LiveEvent::Usage(seconds) => json!({"kind": "usage", "seconds": seconds}),
        LiveEvent::Closed(reason) => json!({"kind": "closed", "reason": reason}),
        LiveEvent::Failed(message) => json!({"kind": "failed", "message": message}),
    };
    value.to_string()
}

fn key() -> Result<String, String> {
    vivianne_ai::host::stored_api_key("openai")
        .ok_or_else(|| "Voice needs an OpenAI key. Add one under Settings, Providers.".to_owned())
}

/// Starts dictating. Words arrive as `text` events while the person speaks; `stop` makes the last one `final`.
///
/// # Errors
/// There is no OpenAI key, no microphone, or the background services did not start.
pub fn start_dictation(listener: Listener) -> Result<(), String> {
    let services = crate::services::get().ok_or("The background services did not start.")?;
    let key = key()?;
    stop();
    let (mic, format, samples) = devices::microphone()?;
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    *active() = Some(Active {
        id,
        _mic: mic,
        _speaker: None,
        answers: None,
    });
    services.handle().spawn(async move {
        let sink = listener.clone();
        match vivianne_voice_io::socket::open(DICTATION_URL, &key).await {
            Ok(link) => {
                session::dictate(
                    link,
                    samples,
                    format,
                    vivianne_voice::dictation::DEFAULT_MODEL,
                    move |event| sink(dictation_json(&event)),
                )
                .await;
            }
            Err(why) => listener(dictation_json(&Dictated::Failed(why))),
        }
        end(id);
    });
    Ok(())
}

/// Starts a live conversation. The voice's hand-overs arrive as `task` events; answer each with [`answer`].
///
/// # Errors
/// There is no OpenAI key, no microphone or speaker, or the background services did not start.
pub fn start_live(listener: Listener) -> Result<(), String> {
    let services = crate::services::get().ok_or("The background services did not start.")?;
    let key = key()?;
    stop();
    let (mic, format, samples) = devices::microphone()?;
    let (speaker, mix) = devices::speaker(|rate| Arc::new(Mutex::new(OutputMix::new(rate))))?;
    let (answers_tx, answers_rx) = mpsc::channel(8);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    *active() = Some(Active {
        id,
        _mic: mic,
        _speaker: Some(speaker),
        answers: Some(answers_tx),
    });
    services.handle().spawn(async move {
        let sink = listener.clone();
        match vivianne_voice_io::socket::open(LIVE_URL, &key).await {
            Ok(link) => {
                session::converse(
                    link,
                    samples,
                    format,
                    live::Settings::default(),
                    mix,
                    answers_rx,
                    move |event| sink(live_json(&event)),
                )
                .await;
            }
            Err(why) => listener(live_json(&LiveEvent::Failed(why))),
        }
        end(id);
    });
    Ok(())
}

/// The agent's reply to a `task` event.
pub fn answer(call_id: &str, text: &str) {
    let sender = active().as_ref().and_then(|a| a.answers.clone());
    if let Some(sender) = sender {
        let _ = sender.try_send((call_id.to_owned(), text.to_owned()));
    }
}

/// Stops the session. Dictation finishes the last words first and says `final`; live closes.
pub fn stop() {
    drop(active().take());
}

/// A session that ended on its own (an error, the service closing) releases the devices, unless a newer one has begun.
fn end(id: u64) {
    let mut now = active();
    if now.as_ref().is_some_and(|a| a.id == id) {
        drop(now.take());
    }
}

/// Whether a session is running.
#[must_use]
pub fn running() -> bool {
    active().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_plain_json_the_interface_can_switch_on() {
        let task = live_json(&LiveEvent::Task {
            call_id: "c1".into(),
            task: "list files".into(),
        });
        let task: Value = serde_json::from_str(&task).expect("json");
        assert_eq!(
            (
                task["kind"].as_str(),
                task["callId"].as_str(),
                task["task"].as_str()
            ),
            (Some("task"), Some("c1"), Some("list files"))
        );
        let text: Value =
            serde_json::from_str(&dictation_json(&Dictated::Text("hi".into()))).expect("json");
        assert_eq!(
            (text["kind"].as_str(), text["text"].as_str()),
            (Some("text"), Some("hi"))
        );
        let usage: Value = serde_json::from_str(&live_json(&LiveEvent::Usage(7))).expect("json");
        assert_eq!(usage["seconds"], 7);
    }

    #[test]
    fn nothing_runs_until_started_and_stop_is_harmless() {
        stop();
        assert!(!running());
        answer("c", "x");
    }
}
