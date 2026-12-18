//! Dictation over a [`Link`]: words for the composer while the person speaks. Audio comes in as device samples on a
//! channel, so it runs in tests with no sound hardware; `devices.rs` fills the same slot with a real microphone. Also
//! the loudness both sessions show.

use std::time::Duration;

use tokio::sync::mpsc;
use vivianne_voice::dictation::{self, Dictation};
use vivianne_voice::pcm::Capture;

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

/// A root mean square (0 to 1) on a 0 to 100 scale, lifted so ordinary speech reaches the top.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn scale(rms: f32) -> u8 {
    ((rms * 4.0).clamp(0.0, 1.0) * 100.0) as u8
}

/// Loudness of a block of samples, 0 to 100.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn level(samples: &[i16]) -> u8 {
    if samples.is_empty() {
        return 0;
    }
    let sum: f32 = samples
        .iter()
        .map(|&s| (f32::from(s) / 32_768.0).powi(2))
        .sum();
    scale((sum / samples.len() as f32).sqrt())
}

#[cfg(test)]
mod tests {
    #[test]
    fn loudness_runs_from_silence_to_full_and_stays_in_range() {
        assert_eq!(level(&[]), 0);
        assert_eq!(level(&[0; 480]), 0);
        assert_eq!(level(&[i16::MAX; 480]), 100);
        let speech = level(&[3000, -3000, 2500, -2500]);
        assert!((10..90).contains(&speech), "{speech}");
    }

    use super::*;
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use crate::testing::{kinds, serve};

    const FORMAT: Format = Format {
        rate: 24_000,
        channels: 1,
    };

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
}
