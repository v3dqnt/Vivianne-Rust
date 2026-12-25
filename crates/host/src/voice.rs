//! Voice: dictation into the composer and a live spoken conversation. The microphone, the speaker and the socket to
//! OpenAI run here; the interface gets events as JSON and, in live, answers the tasks the voice hands over. One session
//! at a time. The OpenAI key comes from the app's keystore and is never put in an event or a log.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use tokio::sync::mpsc;
use vivianne_voice::live;
use vivianne_voice_io::devices::{self, Running};
use vivianne_voice_io::mix::OutputMix;
use vivianne_voice_io::recorder::Recorder;
use vivianne_voice_io::session::{self, Dictated};
use vivianne_voice_io::talk::{self, LiveEvent, Sound, Told};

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
    answers: Option<mpsc::Sender<Told>>,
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
        LiveEvent::Call {
            call_id,
            name,
            args,
        } => json!({"kind": "call", "callId": call_id, "name": name, "args": args}),
        LiveEvent::Warned(message) => json!({"kind": "warned", "message": message}),
        LiveEvent::Usage(seconds) => json!({"kind": "usage", "seconds": seconds}),
        LiveEvent::Level { level, voice } => {
            json!({"kind": "level", "level": level, "voice": voice})
        }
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
    let connecting = services
        .handle()
        .spawn(async move { vivianne_voice_io::socket::open(DICTATION_URL, &key).await });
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
        match connecting
            .await
            .unwrap_or_else(|_| Err("the connection task ended".to_owned()))
        {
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
    // The connection is opened while the microphone and speaker are made ready, so neither waits for the other. What
    // the microphone hears in the meantime waits in its channel.
    let connecting = services
        .handle()
        .spawn(async move { vivianne_voice_io::socket::open(LIVE_URL, &key).await });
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
        match connecting
            .await
            .unwrap_or_else(|_| Err("the connection task ended".to_owned()))
        {
            Ok(link) => {
                // The call is recorded as it goes. No recorder is no recording, never no call.
                let recorder = Recorder::start().ok();
                let sound = Sound {
                    mic: samples,
                    format,
                    mix,
                    tape: recorder.as_ref().map(Recorder::tape),
                };
                // The end of the call is told after the recording is kept, so the interface hears of it first.
                let closing: Arc<Mutex<Option<String>>> = Arc::default();
                let held = closing.clone();
                talk::converse(
                    link,
                    sound,
                    live::Settings::default(),
                    answers_rx,
                    move |event| {
                        let json = live_json(&event);
                        if matches!(event, LiveEvent::Closed(_) | LiveEvent::Failed(_)) {
                            *held.lock().unwrap_or_else(PoisonError::into_inner) = Some(json);
                        } else {
                            sink(json);
                        }
                    },
                )
                .await;
                if let Some(recorder) = recorder {
                    let kept = tokio::task::spawn_blocking(move || keep(recorder)).await;
                    if let Ok(Some(json)) = kept {
                        listener(json);
                    }
                }
                let last = closing
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take();
                if let Some(json) = last {
                    listener(json);
                }
            }
            Err(why) => listener(live_json(&LiveEvent::Failed(why))),
        }
        end(id);
    });
    Ok(())
}

/// Writes the recording where the chat can open it from and says so. `None` when nothing was recorded.
fn keep(recorder: Recorder) -> Option<String> {
    let recording = recorder.finish().ok()?;
    let id = format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis()),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    );
    let file = crate::chat::calls::inbox_file(&id)?;
    std::fs::create_dir_all(file.parent()?).ok()?;
    std::fs::write(&file, &recording.mp3).ok()?;
    Some(json!({"kind": "recorded", "id": id, "seconds": recording.seconds}).to_string())
}

fn tell(told: Told) {
    let sender = active().as_ref().and_then(|a| a.answers.clone());
    if let Some(sender) = sender {
        let _ = sender.try_send(told);
    }
}

/// What a tool answered, for a `call` event.
pub fn answer(call_id: &str, text: &str) {
    tell(Told::Answer {
        call_id: call_id.to_owned(),
        text: text.to_owned(),
    });
}

/// News of work started earlier, for the voice to say.
pub fn report(text: &str) {
    tell(Told::Report(text.to_owned()));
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
        let task = live_json(&LiveEvent::Call {
            call_id: "c1".into(),
            name: "ask_vivianne".into(),
            args: json!({"task": "list files"}),
        });
        let task: Value = serde_json::from_str(&task).expect("json");
        assert_eq!(
            (
                task["kind"].as_str(),
                task["callId"].as_str(),
                task["args"]["task"].as_str()
            ),
            (Some("call"), Some("c1"), Some("list files"))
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
