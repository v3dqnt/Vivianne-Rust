//! Talking over the model. GPT-Live sends no event for it, so the app listens for it. The microphone also hears the
//! speakers, so loudness alone cannot say who is speaking: [`Gate`] learns how much of what is played comes back, counts
//! only what is clearly louder as the person, and keeps the echo from being sent, where the model would take it for an
//! interruption. A short sound only lowers the voice; speech that goes on takes the turn.

use std::collections::VecDeque;

/// The quietest sound that counts as the person over playing speech, and the room's own noise (root mean square).
const OVER_LEVEL: f64 = 1_200.0;
const ROOM_LEVEL: f64 = 1_000.0;
/// How much louder than the expected echo the person has to be, and a little more on top.
const OVER_ECHO: f64 = 1.8;
const ECHO_SLACK: f64 = 300.0;
/// An echo quieter than this does no harm, so the microphone is left alone (headphones).
const ECHO_MATTERS: f64 = 250.0;
/// Speech played more quietly than this says nothing about the echo.
const LEARN_FROM: f64 = 500.0;
/// At 24 kHz: loud this long is somebody speaking (160 ms), this long takes the turn (480 ms), quiet this long is the
/// end of it (400 ms).
const START_SAMPLES: usize = 3_840;
const TAKE_SAMPLES: usize = 11_520;
const STOP_SAMPLES: usize = 9_600;
/// The first speech played in a call only teaches how loud the echo is (400 ms of it).
const TEACH_SAMPLES: usize = 9_600;
/// How far back loudness is compared, which covers the way from speaker to microphone (300 ms), and how much held
/// speech is sent once it turns out to be the person (320 ms).
const WINDOW_SAMPLES: usize = 7_200;
const HELD_SAMPLES: usize = 7_680;

/// The speech waiting to be played.
#[derive(Debug, Default)]
pub struct Playback {
    queue: VecDeque<i16>,
}

impl Playback {
    #[must_use]
    pub fn new() -> Playback {
        Playback::default()
    }

    pub fn push(&mut self, samples: &[i16]) {
        self.queue.extend(samples);
    }

    /// The next `n` samples for the speaker; silence fills what is not there.
    pub fn take(&mut self, n: usize) -> Vec<i16> {
        let mut out: Vec<i16> = self.queue.drain(..n.min(self.queue.len())).collect();
        out.resize(n, 0);
        out
    }

    /// Drop everything queued. How many samples were dropped.
    pub fn flush(&mut self) -> usize {
        let dropped = self.queue.len();
        self.queue.clear();
        dropped
    }

    #[must_use]
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Somebody began to speak over the model: lower its voice.
    Started,
    /// They kept on: the turn is theirs, so drop what is left to play.
    Took,
    /// They stopped.
    Stopped,
}

/// What to do with one microphone block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// What to send in its place, in order: the block, silence where it was only echo, or what was held and the block.
    pub send: Vec<Vec<i16>>,
    pub edge: Option<Edge>,
}

#[must_use]
pub fn rms(block: &[i16]) -> f64 {
    if block.is_empty() {
        return 0.0;
    }
    let sum: f64 = block.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    #[allow(clippy::cast_precision_loss)]
    let count = block.len() as f64;
    (sum / count).sqrt()
}

/// The loudest block of the last while.
#[derive(Debug, Default)]
struct Recent {
    blocks: VecDeque<(f64, usize)>,
    samples: usize,
}

impl Recent {
    fn push(&mut self, level: f64, samples: usize) {
        self.blocks.push_back((level, samples));
        self.samples += samples;
        while self.samples > WINDOW_SAMPLES {
            let Some((_, gone)) = self.blocks.pop_front() else {
                break;
            };
            self.samples -= gone;
        }
    }

    fn peak(&self) -> f64 {
        self.blocks
            .iter()
            .map(|(level, _)| *level)
            .fold(0.0, f64::max)
    }
}

/// Tells the person from the echo, block by block.
#[derive(Debug)]
pub struct Gate {
    /// How loud the echo is for what is played. It may be above 1: a microphone that turns itself up hears the
    /// speakers louder than they were told to play. Nobody is taken to speak over the model until it is known.
    echo: f64,
    mic: Recent,
    speaker: Recent,
    /// How long speech has been playing without a break.
    played: usize,
    /// How much speech the echo has been learned from, and the loudest it has been so far while that goes on.
    taught: usize,
    loudest: f64,
    held: VecDeque<Vec<i16>>,
    speaking: bool,
    took: bool,
    loud: usize,
    quiet: usize,
}

impl Default for Gate {
    fn default() -> Gate {
        Gate {
            echo: 1.0,
            mic: Recent::default(),
            speaker: Recent::default(),
            played: 0,
            taught: 0,
            loudest: 0.0,
            held: VecDeque::new(),
            speaking: false,
            took: false,
            loud: 0,
            quiet: 0,
        }
    }
}

impl Gate {
    #[must_use]
    pub fn new() -> Gate {
        Gate::default()
    }

    /// One block from the microphone, and how loud the speaker is now (root mean square; `None` when nothing plays).
    pub fn hear(&mut self, block: Vec<i16>, speaker: Option<f64>) -> Verdict {
        let level = rms(&block);
        let size = block.len();
        self.mic.push(level, size);
        self.speaker.push(speaker.unwrap_or(0.0), size);
        self.played = if speaker.is_some() {
            self.played + size
        } else {
            0
        };
        let expected = self.echo * self.speaker.peak();
        let over = speaker.is_some() || expected > ECHO_MATTERS;
        let bar = if over {
            OVER_LEVEL.max(expected * OVER_ECHO + ECHO_SLACK)
        } else {
            ROOM_LEVEL
        };
        let edge = if self.speaking {
            self.go_on(level > bar, size)
        } else if over {
            self.begin(level > bar && self.taught >= TEACH_SAMPLES, size)
        } else {
            self.loud = 0;
            None
        };
        if !self.speaking {
            self.learn(size);
        }
        Verdict {
            send: self.pass(block, !self.speaking && over && expected > ECHO_MATTERS),
            edge,
        }
    }

    fn begin(&mut self, loud: bool, size: usize) -> Option<Edge> {
        self.loud = if loud { self.loud + size } else { 0 };
        if self.loud < START_SAMPLES {
            return None;
        }
        self.speaking = true;
        self.quiet = 0;
        Some(Edge::Started)
    }

    fn go_on(&mut self, loud: bool, size: usize) -> Option<Edge> {
        if loud {
            self.loud += size;
            self.quiet = 0;
        } else {
            self.quiet += size;
        }
        if self.quiet >= STOP_SAMPLES {
            (self.speaking, self.took, self.loud, self.quiet) = (false, false, 0, 0);
            return Some(Edge::Stopped);
        }
        if !self.took && self.loud >= TAKE_SAMPLES {
            self.took = true;
            return Some(Edge::Took);
        }
        None
    }

    /// Down quickly and up slowly: a person talking over the voice looks like a louder echo.
    fn learn(&mut self, size: usize) {
        let speaker = self.speaker.peak();
        if self.played == 0 || speaker < LEARN_FROM {
            return;
        }
        let seen = self.mic.peak() / speaker;
        if self.taught < TEACH_SAMPLES {
            self.taught += size;
            self.loudest = self.loudest.max(seen);
            if self.taught >= TEACH_SAMPLES {
                self.echo = self.loudest;
            }
            return;
        }
        if self.played < WINDOW_SAMPLES {
            return;
        }
        let step = if seen < self.echo { 0.2 } else { 0.02 };
        self.echo += (seen - self.echo) * step;
    }

    fn pass(&mut self, block: Vec<i16>, hold: bool) -> Vec<Vec<i16>> {
        if hold {
            let silence = vec![0; block.len()];
            self.held.push_back(block);
            while self.held.iter().map(Vec::len).sum::<usize>() > HELD_SAMPLES {
                self.held.pop_front();
            }
            return vec![silence];
        }
        let mut send: Vec<Vec<i16>> = if self.speaking {
            self.held.drain(..).collect()
        } else {
            self.held.clear();
            Vec::new()
        };
        send.push(block);
        send
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 480;

    fn tone(level: i16) -> Vec<i16> {
        (0..BLOCK)
            .map(|i| if i % 2 == 0 { level } else { -level })
            .collect()
    }

    /// Feeds `blocks` of 20 ms and gives back the edges.
    fn feed(gate: &mut Gate, blocks: usize, mic: i16, speaker: Option<f64>) -> Vec<Edge> {
        (0..blocks)
            .filter_map(|_| gate.hear(tone(mic), speaker).edge)
            .collect()
    }

    #[test]
    fn its_own_echo_never_interrupts_it_however_loud_the_speakers_are() {
        for share in [0.05, 0.3, 0.9, 1.5, 2.5, 4.0] {
            let mut gate = Gate::new();
            // The echo arrives 100 ms late, and speech rises and falls.
            let spoken: Vec<f64> = (0..400)
                .map(|i| 3_000.0 + 2_500.0 * (f64::from(i) * 0.31).sin())
                .collect();
            for (i, speaker) in spoken.iter().enumerate() {
                let back = if i < 5 { 0.0 } else { spoken[i - 5] * share };
                #[allow(clippy::cast_possible_truncation)]
                let heard = gate.hear(tone(back as i16), Some(*speaker));
                assert_eq!(heard.edge, None, "share {share}, block {i}");
            }
        }
    }

    #[test]
    fn an_echo_is_not_sent_but_the_length_is_kept() {
        let mut gate = Gate::new();
        feed(&mut gate, 50, 1_200, Some(4_000.0));
        let heard = gate.hear(tone(1_200), Some(4_000.0));
        assert_eq!(heard.send, vec![vec![0; BLOCK]]);
    }

    #[test]
    fn with_headphones_everything_is_sent_even_a_quiet_word() {
        let mut gate = Gate::new();
        feed(&mut gate, 60, 10, Some(4_000.0));
        assert_eq!(gate.hear(tone(400), Some(4_000.0)).send, vec![tone(400)]);
    }

    #[test]
    fn a_short_sound_lowers_the_voice_and_does_not_take_the_turn() {
        let mut gate = Gate::new();
        feed(&mut gate, 60, 400, Some(4_000.0));
        let mut edges = feed(&mut gate, 12, 9_000, Some(4_000.0));
        edges.extend(feed(&mut gate, 30, 400, Some(4_000.0)));
        assert_eq!(edges, [Edge::Started, Edge::Stopped]);
    }

    #[test]
    fn a_click_does_nothing() {
        let mut gate = Gate::new();
        feed(&mut gate, 60, 400, Some(4_000.0));
        assert!(feed(&mut gate, 5, 20_000, Some(4_000.0)).is_empty());
    }

    #[test]
    fn speech_that_goes_on_takes_the_turn_once() {
        let mut gate = Gate::new();
        feed(&mut gate, 60, 400, Some(4_000.0));
        assert_eq!(
            feed(&mut gate, 60, 9_000, Some(4_000.0)),
            [Edge::Started, Edge::Took]
        );
    }

    #[test]
    fn the_first_syllable_held_as_a_possible_echo_is_sent_once_it_is_the_person() {
        let mut gate = Gate::new();
        feed(&mut gate, 60, 1_200, Some(4_000.0));
        let mut sent = Vec::new();
        for _ in 0..8 {
            sent = gate.hear(tone(12_000), Some(4_000.0)).send;
        }
        let loud = sent.iter().filter(|b| rms(b) > 10_000.0).count();
        assert_eq!(loud, 8, "all eight loud blocks, in one go");
    }

    #[test]
    fn with_nothing_playing_the_microphone_is_passed_on_untouched() {
        let mut gate = Gate::new();
        for level in [0, 300, 9_000] {
            let heard = gate.hear(tone(level), None);
            assert_eq!((heard.send, heard.edge), (vec![tone(level)], None));
        }
    }

    #[test]
    fn flushing_drops_what_is_queued_and_says_how_much() {
        let mut playback = Playback::new();
        playback.push(&[1, 2, 3]);
        assert_eq!(playback.take(2), [1, 2]);
        playback.push(&[4]);
        assert_eq!(playback.flush(), 2);
        assert_eq!(playback.take(2), [0, 0]);
    }
}
