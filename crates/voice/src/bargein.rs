//! Talking over the model. GPT-Live sends no event for it, so the app listens for it: when the person's voice rises
//! over the microphone while speech is playing, what is queued to play is dropped at once. The microphone also hears
//! the speakers, so while playing the bar is higher (headphones remove the problem).

use std::collections::VecDeque;

/// Mean-square level a block must pass to count as the person's voice: in a quiet room, and while speech is playing
/// (the microphone also hears the speakers, so the bar is higher).
const IDLE_LEVEL: f64 = 1_000.0;
const PLAYING_LEVEL: f64 = 5_000.0;
/// Loud samples in a row before it is speech, and quiet samples in a row before it has stopped (24 kHz: 40 ms, 80 ms).
const START_SAMPLES: usize = 960;
const STOP_SAMPLES: usize = 1_920;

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
    Started,
    Stopped,
}

/// Decides, block by block, when a person starts and stops speaking.
#[derive(Debug, Default)]
pub struct Voice {
    speaking: bool,
    loud: usize,
    quiet: usize,
}

impl Voice {
    #[must_use]
    pub fn new() -> Voice {
        Voice::default()
    }

    /// One block of microphone samples (`playing`: speech is coming out of the speakers).
    pub fn hear(&mut self, block: &[i16], playing: bool) -> Option<Edge> {
        if block.is_empty() {
            return None;
        }
        let sum: f64 = block.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        #[allow(clippy::cast_precision_loss)]
        let mean_square = sum / block.len() as f64;
        let level = if playing { PLAYING_LEVEL } else { IDLE_LEVEL };
        let is_loud = mean_square > level * level;
        if self.speaking {
            self.quiet = if is_loud { 0 } else { self.quiet + block.len() };
            if self.quiet >= STOP_SAMPLES {
                *self = Voice::default();
                return Some(Edge::Stopped);
            }
        } else {
            self.loud = if is_loud { self.loud + block.len() } else { 0 };
            if self.loud >= START_SAMPLES {
                self.speaking = true;
                self.loud = 0;
                self.quiet = 0;
                return Some(Edge::Started);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(level: i16) -> Vec<i16> {
        (0..480)
            .map(|i| if i % 2 == 0 { level } else { -level })
            .collect()
    }

    #[test]
    fn playback_gives_samples_in_order_and_silence_after_the_end() {
        let mut p = Playback::new();
        p.push(&[1, 2, 3]);
        p.push(&[4]);
        assert_eq!(p.queued(), 4);
        assert_eq!(p.take(3), vec![1, 2, 3]);
        assert_eq!(p.take(3), vec![4, 0, 0]);
        assert_eq!(p.queued(), 0);
    }

    #[test]
    fn flushing_drops_what_is_queued() {
        let mut p = Playback::new();
        p.push(&[1; 100]);
        p.take(10);
        assert_eq!(p.flush(), 90);
        assert_eq!(p.take(2), vec![0, 0]);
    }

    #[test]
    fn speech_starts_after_two_loud_blocks_and_stops_after_a_quiet_stretch() {
        let mut v = Voice::new();
        assert_eq!(v.hear(&tone(100), false), None);
        assert_eq!(
            v.hear(&tone(4000), false),
            None,
            "one loud block is not speech yet"
        );
        assert_eq!(v.hear(&tone(4000), false), Some(Edge::Started));
        assert_eq!(
            v.hear(&tone(4000), false),
            None,
            "still speaking, no new edge"
        );
        assert_eq!(v.hear(&tone(100), false), None);
        assert_eq!(v.hear(&tone(100), false), None);
        assert_eq!(v.hear(&tone(100), false), None);
        assert_eq!(v.hear(&tone(100), false), Some(Edge::Stopped));
    }

    #[test]
    fn the_models_own_voice_in_the_microphone_does_not_count_as_the_person() {
        let mut v = Voice::new();
        // A level that is speech in a quiet room is only echo while speech is playing.
        for _ in 0..6 {
            assert_eq!(v.hear(&tone(1500), true), None);
        }
        let mut quiet = Voice::new();
        assert_eq!(quiet.hear(&tone(1500), false), None);
        assert_eq!(quiet.hear(&tone(1500), false), Some(Edge::Started));
    }

    #[test]
    fn a_person_talking_over_the_model_is_heard() {
        let mut v = Voice::new();
        assert_eq!(v.hear(&tone(9000), true), None);
        assert_eq!(v.hear(&tone(9000), true), Some(Edge::Started));
    }

    #[test]
    fn an_empty_block_changes_nothing() {
        let mut v = Voice::new();
        assert_eq!(v.hear(&[], false), None);
    }
}
