//! What the speaker callback does, without a speaker: speech at 24 kHz in, the device's rate and channels out.

use vivianne_voice::bargein::Playback;
use vivianne_voice::pcm::{self, Resampler};

/// Speech waiting to play, already turned to the device's rate.
#[derive(Debug)]
pub struct OutputMix {
    playback: Playback,
    resampler: Resampler,
    ready: std::collections::VecDeque<f32>,
    /// Mean square of the block last handed to the speaker.
    power: f32,
    /// How loud speech is played: lowered while the person says something over it.
    gain: f32,
    /// Speech to have in hand before a reply starts, so a late packet is not a gap in a word; and for how long a short
    /// reply has waited for more.
    lead: usize,
    waited: usize,
    flowing: bool,
    /// What went to the speaker lately, at 24 kHz, for the recording.
    played: std::collections::VecDeque<i16>,
}

impl OutputMix {
    #[must_use]
    pub fn new(device_rate: u32) -> OutputMix {
        OutputMix {
            playback: Playback::new(),
            resampler: Resampler::new(vivianne_voice::pcm::RATE, device_rate),
            ready: std::collections::VecDeque::new(),
            power: 0.0,
            gain: 1.0,
            lead: 0,
            waited: 0,
            flowing: false,
            played: std::collections::VecDeque::new(),
        }
    }

    /// Holds a reply until `samples` (at 24 kHz) of it are there, or no more has come for as long.
    #[must_use]
    pub fn with_lead(self, samples: usize) -> OutputMix {
        OutputMix {
            lead: samples,
            ..self
        }
    }

    /// Lowers the voice, or puts it back.
    pub fn duck(&mut self, low: bool) {
        self.gain = if low { DUCKED } else { 1.0 };
    }

    /// Up to `count` samples of what was played since the last call, oldest first.
    pub fn take_played(&mut self, count: usize) -> Vec<i16> {
        let count = count.min(self.played.len());
        self.played.drain(..count).collect()
    }

    /// How loud the speaker is at this moment, on the scale of 16-bit samples.
    #[must_use]
    pub fn rms(&self) -> f64 {
        f64::from(self.power.sqrt()) * 32_768.0
    }

    /// Whether a reply may play yet. `frames` is the length of the block about to be filled.
    fn flows(&mut self, frames: usize) -> bool {
        let queued = self.playback.queued();
        if queued == 0 {
            self.flowing = self.flowing && !self.ready.is_empty();
            self.waited = 0;
        } else if !self.flowing {
            self.waited += frames;
            self.flowing = queued >= self.lead || self.waited >= self.lead * 2;
        }
        self.flowing
    }

    pub fn push(&mut self, samples: &[i16]) {
        self.playback.push(samples);
    }

    /// Drop everything waiting, queued or already converted.
    pub fn flush(&mut self) -> usize {
        let dropped = self.playback.flush() + self.ready.len();
        self.ready.clear();
        dropped
    }

    /// Speech is coming out (or about to).
    #[must_use]
    pub fn playing(&self) -> bool {
        self.playback.queued() > 0 || !self.ready.is_empty()
    }

    /// How loud the speaker is at this moment, 0 to 100. Speech arrives faster than it plays, so this is taken from
    /// what is handed to the speaker and not from what comes in.
    #[must_use]
    pub fn level(&self) -> u8 {
        crate::session::scale(self.power.sqrt())
    }

    /// Fill interleaved output; silence where there is no speech.
    pub fn fill(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        let frames = out.len() / channels;
        let flows = self.flows(frames);
        while flows && self.ready.len() < frames && self.playback.queued() > 0 {
            let chunk = self.playback.take(self.playback.queued().min(CHUNK));
            let floats: Vec<f32> = chunk
                .iter()
                .map(|&s| f32::from(s) / 32_768.0 * self.gain)
                .collect();
            self.played.extend(pcm::to_pcm16(&floats));
            while self.played.len() > KEPT {
                self.played.pop_front();
            }
            self.ready.extend(self.resampler.process(&floats));
        }
        let (mut sum, mut count) = (0.0_f32, 0.0_f32);
        for frame in out.chunks_mut(channels) {
            let value = self.ready.pop_front().unwrap_or(0.0);
            sum += value * value;
            count += 1.0;
            frame.fill(value);
        }
        self.power = if count > 0.0 { sum / count } else { 0.0 };
    }
}

/// Samples converted at a time: 20 ms of speech.
const CHUNK: usize = 480;
/// How loud the voice goes on while the person says something over it.
const DUCKED: f32 = 0.25;
/// The most played speech kept for whoever records: 5 s.
const KEPT: usize = 120_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_speech_is_copied_to_every_channel() {
        let mut mix = OutputMix::new(24_000);
        mix.push(&[16_384; 1000]);
        let mut out = vec![9.0; 200];
        mix.fill(&mut out, 2);
        assert!(
            out.iter().all(|s| (s - 0.5).abs() < 1e-6),
            "{:?}",
            &out[..4]
        );
        assert!(mix.playing());
    }

    #[test]
    fn a_faster_device_gets_proportionally_more_frames() {
        let mut mix = OutputMix::new(48_000);
        mix.push(&[16_384; 2400]);
        let mut out = vec![0.0; 20_000];
        mix.fill(&mut out, 1);
        let spoken = out.iter().filter(|s| **s != 0.0).count();
        assert!((4_790..=4_800).contains(&spoken), "{spoken}");
        assert!(!mix.playing());
    }

    #[test]
    fn the_level_is_of_what_plays_now_not_of_what_waits() {
        let mut mix = OutputMix::new(24_000);
        mix.push(&[0; 480]);
        mix.push(&[16_384; 480]);
        assert_eq!(mix.level(), 0, "nothing has played");
        let mut out = vec![0.0; 480];
        mix.fill(&mut out, 1);
        assert_eq!(mix.level(), 0, "the silence at the front");
        mix.fill(&mut out, 1);
        assert_eq!(mix.level(), 100);
        mix.fill(&mut out, 1);
        assert_eq!(mix.level(), 0, "it ran out");
    }

    #[test]
    fn a_reply_waits_for_its_lead_and_a_short_one_is_not_held_for_ever() {
        let mut mix = OutputMix::new(24_000).with_lead(960);
        let mut out = vec![0.0; 480];
        mix.push(&[16_384; 480]);
        mix.fill(&mut out, 1);
        assert!(out.iter().all(|s| *s == 0.0), "still waiting");
        mix.push(&[16_384; 480]);
        mix.fill(&mut out, 1);
        assert!(out.iter().all(|s| *s > 0.4), "enough is there");

        let mut short = OutputMix::new(24_000).with_lead(960);
        short.push(&[16_384; 240]);
        let heard = (0..6).any(|_| {
            short.fill(&mut out, 1);
            out.iter().any(|s| *s > 0.4)
        });
        assert!(heard, "a word shorter than the lead still plays");
    }

    #[test]
    fn a_ducked_voice_is_quieter_and_what_was_played_can_be_taken_once() {
        let mut mix = OutputMix::new(24_000);
        mix.duck(true);
        mix.push(&[16_384; 960]);
        let mut out = vec![0.0; 480];
        mix.fill(&mut out, 1);
        assert!(out.iter().all(|s| (s - 0.125).abs() < 1e-3));
        assert!(mix.take_played(1_000).len() >= 480);
        assert!(mix.take_played(1_000).is_empty());
    }

    #[test]
    fn nothing_queued_is_silence() {
        let mut mix = OutputMix::new(24_000);
        let mut out = vec![9.0; 64];
        mix.fill(&mut out, 2);
        assert!(out.iter().all(|s| *s == 0.0));
        assert!(!mix.playing());
    }

    #[test]
    fn flushing_stops_speech_at_once() {
        let mut mix = OutputMix::new(24_000);
        mix.push(&[16_384; 1000]);
        let mut out = vec![0.0; 20];
        mix.fill(&mut out, 1);
        assert!(mix.flush() > 900);
        let mut after = vec![9.0; 20];
        mix.fill(&mut after, 1);
        assert!(after.iter().all(|s| *s == 0.0));
        assert!(!mix.playing());
    }
}
