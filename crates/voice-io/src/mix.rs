//! What the speaker callback does, without a speaker: speech at 24 kHz in, the device's rate and channels out.

use vivianne_voice::bargein::Playback;
use vivianne_voice::pcm::Resampler;

/// Speech waiting to play, already turned to the device's rate.
#[derive(Debug)]
pub struct OutputMix {
    playback: Playback,
    resampler: Resampler,
    ready: std::collections::VecDeque<f32>,
}

impl OutputMix {
    #[must_use]
    pub fn new(device_rate: u32) -> OutputMix {
        OutputMix {
            playback: Playback::new(),
            resampler: Resampler::new(vivianne_voice::pcm::RATE, device_rate),
            ready: std::collections::VecDeque::new(),
        }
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

    /// Fill interleaved output; silence where there is no speech.
    pub fn fill(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        let frames = out.len() / channels;
        while self.ready.len() < frames && self.playback.queued() > 0 {
            let chunk = self.playback.take(self.playback.queued().min(CHUNK));
            let floats: Vec<f32> = chunk.iter().map(|&s| f32::from(s) / 32_768.0).collect();
            self.ready.extend(self.resampler.process(&floats));
        }
        for frame in out.chunks_mut(channels) {
            let value = self.ready.pop_front().unwrap_or(0.0);
            frame.fill(value);
        }
    }
}

/// Samples converted at a time: 20 ms of speech.
const CHUNK: usize = 480;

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
