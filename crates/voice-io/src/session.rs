//! The two voice sessions, driven over a [`Link`]: dictation (words for the composer while the person speaks) and live
//! (a spoken conversation that hands work to the agent). Audio comes in as device samples on a channel and speech goes
//! out through an [`OutputMix`], so both run in tests with no sound hardware; `devices.rs` fills the same slots with
//! a real microphone and speaker.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::mpsc;
use vivianne_voice::bargein::{Edge, Voice};
use vivianne_voice::dictation::{self, Dictation};
use vivianne_voice::live::{self, Action, Live};
use vivianne_voice::pcm::{self, Capture};

use crate::mix::OutputMix;
use crate::socket::Link;

/// How long dictation waits for the service to finish the last words after the person stops.
const SETTLE: Duration = Duration::from_secs(10);

/// Interleaved samples from the microphone, with the device's rate and channel count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub rate: u32,
    pub channels: usize,
}

/// What dictation tells the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dictated {
    /// The words so far (they grow and may be corrected).
    Text(String),
    /// The person stopped and the words are final.
    Final(String),
    Failed(String),
}

/// Dictate until `mic` closes (the person stopped), then wait for the last words and finish.
pub async fn dictate(
    mut link: Link,
    mut mic: mpsc::Receiver<Vec<f32>>,
    format: Format,
    model: &str,
    mut out: impl FnMut(Dictated) + Send,
) {
    let mut words = Dictation::new();
    let mut capture = Capture::new(format.rate, format.channels);
    if link
        .send
        .send(dictation::session_update(model, None))
        .await
        .is_err()
    {
        out(Dictated::Failed("the connection closed".into()));
        return;
    }
    let mut shown = String::new();
    loop {
        tokio::select! {
            samples = mic.recv() => match samples {
                Some(samples) => {
                    for frame in capture.push(&samples) {
                        if link.send.send(dictation::append_audio(&frame)).await.is_err() {
                            break;
                        }
                    }
                }
                None => break,
            },
            text = link.heard.recv() => {
                let Some(text) = text else {
                    out(Dictated::Final(words.text()));
                    return;
                };
                if let Ok(heard) = dictation::parse(&text) {
                    words.hear(heard);
                }
                if let Some(why) = words.error() {
                    out(Dictated::Failed(why.to_owned()));
                    return;
                }
                let now = words.text();
                if now != shown {
                    shown = now;
                    out(Dictated::Text(shown.clone()));
                }
            },
        }
    }
    if let Some(rest) = capture.finish() {
        let _ = link.send.send(dictation::append_audio(&rest)).await;
    }
    let _ = link.send.send(words.finish()).await;
    let waited = tokio::time::timeout(SETTLE, async {
        while !words.settled() {
            let Some(text) = link.heard.recv().await else {
                break;
            };
            if let Ok(heard) = dictation::parse(&text) {
                words.hear(heard);
            }
        }
    })
    .await;
    if let Some(why) = words.error() {
        out(Dictated::Failed(why.to_owned()));
    } else {
        let _ = waited;
        out(Dictated::Final(words.text()));
    }
}

/// What a live session tells the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveEvent {
    Started,
    /// Words of what the person said.
    You(String),
    /// Words of what the model is saying.
    Said(String),
    /// The model handed work over: run the agent on `task`, then answer with the same `call_id`.
    Task {
        call_id: String,
        task: String,
    },
    /// Seconds used so far.
    Usage(u64),
    Closed(String),
    Failed(String),
}

/// Run a live conversation until `mic` closes or the service ends it. `answers` carries the agent's replies as
/// `(call_id, text)`. Speech goes to `mix`; the person speaking over it drops what is queued.
pub async fn converse(
    mut link: Link,
    mut mic: mpsc::Receiver<Vec<f32>>,
    format: Format,
    settings: live::Settings,
    mix: Arc<Mutex<OutputMix>>,
    mut answers: mpsc::Receiver<(String, String)>,
    mut out: impl FnMut(LiveEvent) + Send,
) {
    let mut state = Live::new();
    let mut capture = Capture::new(format.rate, format.channels);
    let mut voice = Voice::new();
    let mut started = false;
    if link
        .send
        .send(live::session_start(&settings))
        .await
        .is_err()
    {
        out(LiveEvent::Failed("the connection closed".into()));
        return;
    }
    loop {
        tokio::select! {
            samples = mic.recv() => {
                let Some(samples) = samples else {
                    let _ = link.send.send(live::close()).await;
                    out(LiveEvent::Closed("stopped".into()));
                    return;
                };
                for frame in capture.push(&samples) {
                    if let Ok(block) = pcm::decode(&frame) {
                        let playing = mix.lock().unwrap_or_else(PoisonError::into_inner).playing();
                        if voice.hear(&block, playing) == Some(Edge::Started) && playing {
                            mix.lock().unwrap_or_else(PoisonError::into_inner).flush();
                        }
                    }
                    if started && link.send.send(live::append_audio(&frame)).await.is_err() {
                        out(LiveEvent::Closed("the connection closed".into()));
                        return;
                    }
                }
            },
            text = link.heard.recv() => {
                let Some(text) = text else {
                    out(LiveEvent::Closed("the connection ended".into()));
                    return;
                };
                let Ok(heard) = live::parse(&text) else { continue };
                match &heard {
                    live::Heard::Started { .. } => {
                        started = true;
                        out(LiveEvent::Started);
                    }
                    live::Heard::You { text } => out(LiveEvent::You(text.clone())),
                    live::Heard::Said { text } => out(LiveEvent::Said(text.clone())),
                    live::Heard::Audio { samples } => {
                        mix.lock().unwrap_or_else(PoisonError::into_inner).push(samples);
                    }
                    live::Heard::Usage { seconds } => out(LiveEvent::Usage(*seconds)),
                    live::Heard::Closed { reason } => {
                        out(LiveEvent::Closed(reason.clone()));
                        return;
                    }
                    live::Heard::Failed { message, .. } => {
                        out(LiveEvent::Failed(message.clone()));
                        return;
                    }
                    live::Heard::Call { .. } | live::Heard::Other => {}
                }
                for action in state.hear(&heard) {
                    match action {
                        Action::Send(event) => {
                            let _ = link.send.send(event).await;
                        }
                        Action::RunAgent { call_id, task } => out(LiveEvent::Task { call_id, task }),
                    }
                }
            },
            answer = answers.recv() => {
                if let Some((call_id, text)) = answer {
                    for event in state.answer(&call_id, &text) {
                        let _ = link.send.send(event).await;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use tokio::net::TcpListener;
    use tokio_websockets::{Message, ServerBuilder};

    const FORMAT: Format = Format {
        rate: 24_000,
        channels: 1,
    };

    async fn serve() -> (
        String,
        tokio::task::JoinHandle<Vec<Value>>,
        mpsc::Sender<Value>,
    ) {
        // A fake service: it records every event it gets and sends whatever the test pushes.
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let url = format!("ws://{}", listener.local_addr().expect("addr"));
        let (push, mut pushed) = mpsc::channel::<Value>(16);
        let task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let (_, mut ws) = ServerBuilder::new()
                .accept(stream)
                .await
                .expect("handshake");
            let mut got = Vec::new();
            loop {
                tokio::select! {
                    frame = ws.next() => match frame {
                        Some(Ok(m)) if m.is_text() => {
                            got.push(serde_json::from_str(m.as_text().unwrap_or("{}")).unwrap_or(Value::Null));
                        }
                        Some(Ok(m)) if m.is_close() => break,
                        Some(Ok(_)) => {}
                        _ => break,
                    },
                    event = pushed.recv() => {
                        if let Some(event) = event {
                            let _ = ws.send(Message::text(event.to_string())).await;
                        }
                    },
                }
            }
            got
        });
        (url, task, push)
    }

    fn kinds(events: &[Value]) -> Vec<String> {
        events
            .iter()
            .map(|e| e["type"].as_str().unwrap_or("?").to_owned())
            .collect()
    }

    #[tokio::test]
    async fn dictation_streams_words_then_commits_and_finishes_with_the_final_text() {
        let (url, server, push) = serve().await;
        let link = crate::socket::open(&url, "k").await.expect("opens");
        let (mic_tx, mic_rx) = mpsc::channel(8);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let run = tokio::spawn(dictate(link, mic_rx, FORMAT, "m", move |d| {
            sink.lock().expect("lock").push(d);
        }));
        mic_tx.send(vec![0.1; 2_400]).await.expect("mic");
        push.send(json!({"type": "conversation.item.input_audio_transcription.delta", "item_id": "a", "delta": "hello "})).await.expect("push");
        push.send(json!({"type": "conversation.item.input_audio_transcription.delta", "item_id": "a", "delta": "there"})).await.expect("push");
        tokio::time::sleep(Duration::from_millis(200)).await;
        drop(mic_tx);
        push.send(json!({"type": "conversation.item.input_audio_transcription.completed", "item_id": "a", "transcript": "hello there"})).await.expect("push");
        push.send(json!({"type": "input_audio_buffer.committed", "item_id": "a"}))
            .await
            .expect("push");
        tokio::time::timeout(Duration::from_secs(5), run)
            .await
            .expect("finishes")
            .expect("task");
        drop(push);
        let seen = seen.lock().expect("lock").clone();
        assert!(
            seen.contains(&Dictated::Text("hello".into()))
                || seen.contains(&Dictated::Text("hello there".into())),
            "{seen:?}"
        );
        assert_eq!(seen.last(), Some(&Dictated::Final("hello there".into())));
        let got = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("server done")
            .expect("server");
        let kinds = kinds(&got);
        assert_eq!(kinds.first().map(String::as_str), Some("session.update"));
        assert!(
            kinds.contains(&"input_audio_buffer.append".to_owned()),
            "{kinds:?}"
        );
        assert_eq!(
            kinds.last().map(String::as_str),
            Some("input_audio_buffer.commit")
        );
    }

    #[tokio::test]
    async fn dictation_reports_a_service_error() {
        let (url, _server, push) = serve().await;
        let link = crate::socket::open(&url, "k").await.expect("opens");
        let (_mic_tx, mic_rx) = mpsc::channel(8);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let run = tokio::spawn(dictate(link, mic_rx, FORMAT, "m", move |d| {
            sink.lock().expect("lock").push(d);
        }));
        push.send(
            json!({"type": "error", "error": {"code": "invalid_api_key", "message": "bad key"}}),
        )
        .await
        .expect("push");
        tokio::time::timeout(Duration::from_secs(5), run)
            .await
            .expect("finishes")
            .expect("task");
        assert_eq!(
            seen.lock().expect("lock").last(),
            Some(&Dictated::Failed("bad key".into()))
        );
    }

    #[tokio::test]
    async fn live_starts_plays_speech_hands_a_task_over_and_returns_the_answer() {
        let (url, server, push) = serve().await;
        let link = crate::socket::open(&url, "k").await.expect("opens");
        let (mic_tx, mic_rx) = mpsc::channel(8);
        let (answer_tx, answer_rx) = mpsc::channel(4);
        let mix = Arc::new(Mutex::new(OutputMix::new(24_000)));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let run = tokio::spawn(converse(
            link,
            mic_rx,
            FORMAT,
            live::Settings::default(),
            mix.clone(),
            answer_rx,
            move |e| {
                sink.lock().expect("lock").push(e);
            },
        ));
        push.send(json!({"type": "session.started", "session": {"id": "s1"}}))
            .await
            .expect("push");
        tokio::time::sleep(Duration::from_millis(150)).await;
        mic_tx.send(vec![0.0; 7_200]).await.expect("mic");
        push.send(
            json!({"type": "session.output_audio.delta", "delta": pcm::encode(&[1000; 480])}),
        )
        .await
        .expect("push");
        push.send(json!({"type": "response.event", "event": {"type": "response.output_item.done", "item": {"type": "function_call", "call_id": "c1", "name": "ask_vivianne", "arguments": "{\"task\":\"list files\"}"}}})).await.expect("push");
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert!(
            mix.lock().expect("lock").playing(),
            "the speech is waiting to play"
        );
        answer_tx
            .send(("c1".into(), "three files".into()))
            .await
            .expect("answer");
        tokio::time::sleep(Duration::from_millis(250)).await;
        push.send(json!({"type": "session.closed", "reason": "done"}))
            .await
            .expect("push");
        tokio::time::timeout(Duration::from_secs(5), run)
            .await
            .expect("finishes")
            .expect("task");
        let seen = seen.lock().expect("lock").clone();
        assert!(seen.contains(&LiveEvent::Started), "{seen:?}");
        assert!(
            seen.contains(&LiveEvent::Task {
                call_id: "c1".into(),
                task: "list files".into()
            }),
            "{seen:?}"
        );
        assert_eq!(seen.last(), Some(&LiveEvent::Closed("done".into())));
        drop(mic_tx);
        drop(push);
        let got = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("server done")
            .expect("server");
        let kinds = kinds(&got);
        assert_eq!(kinds.first().map(String::as_str), Some("session.start"));
        assert!(
            kinds.contains(&"session.input_audio.append".to_owned()),
            "audio flows once started: {kinds:?}"
        );
        let output = got
            .iter()
            .find(|e| e["type"] == "response.item.create")
            .expect("the answer is sent");
        assert_eq!(output["item"]["output"], "three files");
        assert_eq!(kinds.last().map(String::as_str), Some("response.create"));
    }

    #[tokio::test]
    async fn the_person_speaking_over_playback_drops_what_is_queued() {
        let (url, _server, push) = serve().await;
        let link = crate::socket::open(&url, "k").await.expect("opens");
        let (mic_tx, mic_rx) = mpsc::channel(8);
        let (_answer_tx, answer_rx) = mpsc::channel(4);
        let mix = Arc::new(Mutex::new(OutputMix::new(24_000)));
        let run = tokio::spawn(converse(
            link,
            mic_rx,
            FORMAT,
            live::Settings::default(),
            mix.clone(),
            answer_rx,
            |_| {},
        ));
        push.send(json!({"type": "session.started", "session": {"id": "s"}}))
            .await
            .expect("push");
        push.send(
            json!({"type": "session.output_audio.delta", "delta": pcm::encode(&vec![500; 48_000])}),
        )
        .await
        .expect("push");
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert!(mix.lock().expect("lock").playing());
        // A loud voice: 0.5 of full scale for a quarter second.
        mic_tx.send(vec![0.5; 6_000]).await.expect("mic");
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert!(
            !mix.lock().expect("lock").playing(),
            "the queue was dropped"
        );
        drop(mic_tx);
        let _ = tokio::time::timeout(Duration::from_secs(5), run).await;
    }
}
