//! The live session over a [`Link`]: a spoken conversation whose voice works the app through tools. Speech goes out
//! through an [`OutputMix`], so it runs in tests with no sound hardware.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::mpsc;
use vivianne_voice::bargein::{Edge, Gate, rms};
use vivianne_voice::live::{self, Action, Live};
use vivianne_voice::pcm::{self, Capture};

use crate::mix::OutputMix;
use crate::session::{Format, level};
use crate::socket::Link;

/// The shortest wait between two level events.
const LEVEL_EVERY: Duration = Duration::from_millis(33);
/// One block of speech on its way to the service: 20 ms at 24 kHz.
const BLOCK: usize = 480;
/// What was said before the service was ready is sent from just before the first sound: at most 3 s, 320 ms before.
const EARLY_BLOCKS: usize = 150;
const BEFORE_BLOCKS: usize = 16;
/// A block this loud (root mean square) is somebody speaking.
const SPEECH: f64 = 600.0;
/// Speech that waits goes out at up to this many times its own speed: the service wants it close to as it was said.
const CATCH_UP: usize = 3;
/// How long after the person took the turn the rest of the old reply is thrown away as it arrives.
const OLD_REPLY: Duration = Duration::from_secs(2);

/// What a live session tells the app.
#[derive(Debug, Clone, PartialEq)]
pub enum LiveEvent {
    Started,
    /// Words of what the person said.
    You(String),
    /// Words of what the model is saying.
    Said(String),
    /// Do what the tool `name` says, then send [`Told::Answer`] with the same `call_id`.
    Call {
        call_id: String,
        name: String,
        args: Value,
    },
    /// Seconds used so far.
    Usage(u64),
    /// How loud the call is right now, 0 to 100, for the picture of it: the model's speech while it plays (`voice`),
    /// the microphone otherwise.
    Level {
        level: u8,
        voice: bool,
    },
    /// The service refused one thing and the call goes on.
    Warned(String),
    Closed(String),
    Failed(String),
}

/// What the app tells a live session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// What a tool answered.
    Answer { call_id: String, text: String },
    /// News of work that was started earlier.
    Report(String),
}

/// A moment of the call as it was heard: what was sent of the person and what was played of the voice, at 24 kHz.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moment {
    pub you: Vec<i16>,
    pub voice: Vec<i16>,
}

/// Where the call's sound comes from and goes to.
#[derive(Debug)]
pub struct Sound {
    pub mic: mpsc::Receiver<Vec<f32>>,
    pub format: Format,
    pub mix: Arc<Mutex<OutputMix>>,
    /// Whoever records the call. One that falls behind loses a moment; the call does not wait for it.
    pub tape: Option<std::sync::mpsc::SyncSender<Moment>>,
}

impl Sound {
    fn mix(&self) -> MutexGuard<'_, OutputMix> {
        self.mix.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the person says, from the microphone to the service.
struct Speech {
    capture: Capture,
    gate: Gate,
    waiting: VecDeque<Vec<i16>>,
    /// What arrives now is the rest of a reply the person has spoken over.
    old_reply: Option<Instant>,
    last_level: Instant,
}

impl Speech {
    fn new(format: Format) -> Speech {
        Speech {
            capture: Capture::new(format.rate, format.channels),
            gate: Gate::new(),
            waiting: VecDeque::new(),
            old_reply: None,
            last_level: Instant::now(),
        }
    }

    /// Takes in what the microphone heard. Gives the level to show, if it is time for one.
    fn hear(&mut self, samples: &[f32], sound: &Sound) -> Option<LiveEvent> {
        let mut shown = None;
        for block in self.capture.blocks(samples, BLOCK) {
            let (playing, speaker, loud) = {
                let mix = sound.mix();
                (mix.playing(), mix.level(), mix.rms())
            };
            if self.last_level.elapsed() >= LEVEL_EVERY {
                self.last_level = Instant::now();
                let level = if playing { speaker } else { level(&block) };
                shown = Some(LiveEvent::Level {
                    level,
                    voice: playing,
                });
            }
            let heard = self.gate.hear(block, playing.then_some(loud));
            match heard.edge {
                Some(Edge::Started) => sound.mix().duck(true),
                Some(Edge::Took) => {
                    let mut mix = sound.mix();
                    mix.flush();
                    mix.duck(false);
                    self.old_reply = Some(Instant::now());
                }
                Some(Edge::Stopped) => {
                    sound.mix().duck(false);
                    self.old_reply = None;
                }
                None => {}
            }
            self.waiting.extend(heard.send);
        }
        shown
    }

    /// Before the service is ready: keeps the newest of what was said.
    fn keep_early(&mut self) {
        while self.waiting.len() > EARLY_BLOCKS {
            self.waiting.pop_front();
        }
    }

    /// The service is ready: what was said meanwhile goes first, without the silence before it.
    fn begin(&mut self) {
        let first = self.waiting.iter().position(|block| rms(block) > SPEECH);
        match first {
            Some(at) => drop(self.waiting.drain(..at.saturating_sub(BEFORE_BLOCKS))),
            None => self.waiting.clear(),
        }
    }

    fn takes_reply(&mut self) -> bool {
        if self
            .old_reply
            .is_some_and(|since| since.elapsed() > OLD_REPLY)
        {
            self.old_reply = None;
        }
        self.old_reply.is_none()
    }

    /// Sends what is due. `count` blocks were heard just now; somewhat more go out while any wait.
    async fn send(&mut self, link: &Link, sound: &Sound, count: usize) -> bool {
        for _ in 0..count.max(1) * CATCH_UP {
            let Some(block) = self.waiting.pop_front() else {
                break;
            };
            let event = live::append_audio(&pcm::encode(&block));
            if let Some(tape) = &sound.tape {
                let voice = sound.mix().take_played(usize::MAX);
                let _ = tape.try_send(Moment { you: block, voice });
            }
            if link.send.send(event).await.is_err() {
                return false;
            }
        }
        true
    }
}

/// Run a live conversation until the microphone closes or the service ends it. The person speaking over the voice
/// lowers it, and takes the turn if they go on.
pub async fn converse(
    mut link: Link,
    mut sound: Sound,
    settings: live::Settings,
    mut told: mpsc::Receiver<Told>,
    mut out: impl FnMut(LiveEvent) + Send,
) {
    let mut state = Live::new();
    let mut speech = Speech::new(sound.format);
    let mut started = false;
    // Why the service last refused something: what to say if it then hangs up.
    let mut refused = None;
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
            samples = sound.mic.recv() => {
                let Some(samples) = samples else {
                    let _ = link.send.send(live::close()).await;
                    out(LiveEvent::Closed("stopped".into()));
                    return;
                };
                let before = speech.waiting.len();
                let level = speech.hear(&samples, &sound);
                if !started {
                    speech.keep_early();
                    continue;
                }
                if let Some(level) = level {
                    out(level);
                }
                let heard = speech.waiting.len().saturating_sub(before);
                if !speech.send(&link, &sound, heard).await {
                    out(LiveEvent::Closed("the connection closed".into()));
                    return;
                }
            },
            text = link.heard.recv() => {
                let Some(text) = text else {
                    out(match refused {
                        Some(why) => LiveEvent::Failed(why),
                        None => LiveEvent::Closed("the connection ended".into()),
                    });
                    return;
                };
                let Ok(heard) = live::parse(&text) else { continue };
                match &heard {
                    live::Heard::Started { .. } => {
                        started = true;
                        speech.begin();
                        let _ = link.send.send(live::tune()).await;
                        out(LiveEvent::Started);
                    }
                    live::Heard::You { text } => out(LiveEvent::You(text.clone())),
                    live::Heard::Said { text } => out(LiveEvent::Said(text.clone())),
                    live::Heard::Audio { samples } => {
                        if speech.takes_reply() {
                            sound.mix().push(samples);
                        }
                    }
                    live::Heard::Usage { seconds } => out(LiveEvent::Usage(*seconds)),
                    live::Heard::Closed { reason } => {
                        out(LiveEvent::Closed(reason.clone()));
                        return;
                    }
                    live::Heard::Failed { message, .. } => {
                        if !started {
                            out(LiveEvent::Failed(message.clone()));
                            return;
                        }
                        refused = Some(message.clone());
                        out(LiveEvent::Warned(message.clone()));
                    }
                    live::Heard::Call { .. } | live::Heard::Other => {}
                }
                for action in state.hear(&heard) {
                    match action {
                        Action::Send(event) => {
                            let _ = link.send.send(event).await;
                        }
                        Action::Run { call_id, name, args } => out(LiveEvent::Call { call_id, name, args }),
                    }
                }
            },
            Some(told) = told.recv() => {
                let events = match told {
                    Told::Answer { call_id, text } => state.answer(&call_id, &text),
                    Told::Report(text) if started => state.report(&text),
                    Told::Report(_) => Vec::new(),
                };
                for event in events {
                    let _ = link.send.send(event).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    use crate::testing::{kinds, serve};

    /// A call against the stand-in service.
    struct Call {
        mic: mpsc::Sender<Vec<f32>>,
        told: mpsc::Sender<Told>,
        push: mpsc::Sender<Value>,
        mix: Arc<Mutex<OutputMix>>,
        seen: Arc<Mutex<Vec<LiveEvent>>>,
        run: tokio::task::JoinHandle<()>,
        server: tokio::task::JoinHandle<Vec<Value>>,
    }

    async fn call() -> Call {
        let (url, server, push) = serve().await;
        let link = crate::socket::open(&url, "k").await.expect("opens");
        let (mic, mic_rx) = mpsc::channel(1_024);
        let (told, told_rx) = mpsc::channel(4);
        let mix = Arc::new(Mutex::new(OutputMix::new(24_000)));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let sound = Sound {
            mic: mic_rx,
            format: Format {
                rate: 24_000,
                channels: 1,
            },
            mix: mix.clone(),
            tape: None,
        };
        let run = tokio::spawn(converse(
            link,
            sound,
            live::Settings::default(),
            told_rx,
            move |e| sink.lock().expect("lock").push(e),
        ));
        Call {
            mic,
            told,
            push,
            mix,
            seen,
            run,
            server,
        }
    }

    impl Call {
        async fn serves(&self, event: Value) {
            self.push.send(event).await.expect("push");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        async fn starts(&self) {
            self.serves(json!({"type": "session.started", "session": {"id": "s"}}))
                .await;
        }

        async fn plays(&self, samples: usize) {
            self.serves(json!({"type": "session.output_audio.delta", "delta": pcm::encode(&vec![500; samples])}))
                .await;
        }

        async fn says(&self, level: f32, blocks: usize) {
            for _ in 0..blocks {
                self.mic.send(vec![level; BLOCK]).await.expect("mic");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        /// Lets `blocks` of 20 ms go by: the speaker plays them and the microphone hears `level`.
        async fn passes(&self, level: f32, blocks: usize) {
            let mut out = vec![0.0; BLOCK];
            for _ in 0..blocks {
                self.mix.lock().expect("lock").fill(&mut out, 1);
                self.mic.send(vec![level; BLOCK]).await.expect("mic");
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        }

        fn playing(&self) -> bool {
            self.mix.lock().expect("lock").playing()
        }

        fn saw(&self, event: &LiveEvent) -> bool {
            self.seen.lock().expect("lock").contains(event)
        }

        async fn ends(self) -> (Vec<LiveEvent>, Vec<Value>) {
            drop(self.mic);
            tokio::time::timeout(Duration::from_secs(5), self.run)
                .await
                .expect("finishes")
                .expect("task");
            drop(self.push);
            let got = tokio::time::timeout(Duration::from_secs(5), self.server)
                .await
                .expect("server done")
                .expect("server");
            let seen = self.seen.lock().expect("lock").clone();
            (seen, got)
        }
    }

    /// How loud each block was that the service got.
    fn loudness(got: &[Value]) -> Vec<f64> {
        got.iter()
            .filter(|e| e["type"] == "session.input_audio.append")
            .map(|e| rms(&pcm::decode(e["audio"].as_str().expect("audio")).expect("pcm")))
            .collect()
    }

    #[tokio::test]
    async fn it_plays_speech_hands_a_call_over_and_returns_the_answer() {
        let call = call().await;
        call.starts().await;
        call.plays(480).await;
        call.serves(json!({"type": "response.event", "event": {"type": "response.output_item.done", "item": {"type": "function_call", "call_id": "c1", "name": "ask_vivianne", "arguments": "{\"task\":\"list files\"}"}}})).await;
        assert!(call.playing(), "the speech is waiting to play");
        assert!(call.saw(&LiveEvent::Started));
        assert!(call.saw(&LiveEvent::Call {
            call_id: "c1".into(),
            name: "ask_vivianne".into(),
            args: json!({"task": "list files"})
        }));
        let answer = Told::Answer {
            call_id: "c1".into(),
            text: "started".into(),
        };
        call.told.send(answer).await.expect("told");
        tokio::time::sleep(Duration::from_millis(100)).await;
        call.told
            .send(Told::Report("three files".into()))
            .await
            .expect("told");
        tokio::time::sleep(Duration::from_millis(100)).await;
        let (seen, got) = call.ends().await;
        assert_eq!(seen.last(), Some(&LiveEvent::Closed("stopped".into())));
        assert_eq!(
            kinds(&got),
            [
                "session.start",
                "session.update",
                "response.item.create",
                "response.create",
                "session.thinking.append",
                "session.instructions.append",
                "session.close"
            ]
        );
        assert_eq!(got[2]["item"]["output"], "started");
        assert_eq!(got[4]["content"], "three files");
    }

    #[tokio::test]
    async fn what_is_said_while_it_connects_is_sent_once_it_is_ready() {
        let call = call().await;
        // A second of quiet, then 800 ms of speech, all before the service has started.
        call.says(0.0, 50).await;
        call.says(0.3, 40).await;
        call.starts().await;
        call.says(0.0, 60).await;
        let (_, got) = call.ends().await;
        let sent = loudness(&got);
        assert_eq!(sent.iter().filter(|l| **l > 5_000.0).count(), 40);
        let quiet = sent.iter().position(|l| *l > 5_000.0);
        assert_eq!(
            quiet,
            Some(BEFORE_BLOCKS),
            "only a little of the quiet before it"
        );
    }

    #[tokio::test]
    async fn speaking_over_the_voice_lowers_it_first_and_takes_the_turn_if_it_goes_on() {
        let call = call().await;
        call.starts().await;
        call.plays(96_000).await;
        call.passes(0.0, 40).await;
        call.passes(0.5, 12).await;
        assert!(call.playing(), "a short sound does not cut the reply off");
        let mut out = vec![0.0; BLOCK];
        call.mix.lock().expect("lock").fill(&mut out, 1);
        assert!(
            out.iter().all(|s| *s < 0.01),
            "it is lowered: {:?}",
            out.first()
        );
        call.passes(0.5, 20).await;
        assert!(!call.playing(), "the turn is the person's");
        // The rest of the old reply comes in late: it is not played.
        call.plays(480).await;
        assert!(!call.playing());
        call.passes(0.0, 30).await;
        call.plays(480).await;
        assert!(call.playing(), "the next reply is");
        call.ends().await;
    }

    #[tokio::test]
    async fn a_refusal_before_the_start_ends_it_and_one_after_does_not() {
        let refusal = json!({"type": "error", "error": {"code": "x", "message": "no such field"}});
        let early = call().await;
        early.serves(refusal.clone()).await;
        assert!(early.saw(&LiveEvent::Failed("no such field".into())));

        let late = call().await;
        late.starts().await;
        late.serves(refusal).await;
        assert!(late.saw(&LiveEvent::Warned("no such field".into())));
        assert!(!late.run.is_finished());
        let (seen, _) = late.ends().await;
        assert_eq!(seen.last(), Some(&LiveEvent::Closed("stopped".into())));
    }
}
