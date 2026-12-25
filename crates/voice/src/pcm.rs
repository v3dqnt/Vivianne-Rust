//! Audio in the one shape both services take: mono, signed 16-bit little-endian, 24 kHz, sent in base64 frames of
//! 100 ms. The device gives whatever it likes (any rate, any number of channels, floats); `Capture` turns that into
//! frames, and `decode` turns what comes back into samples to play.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

/// The rate both services take.
pub const RATE: u32 = 24_000;
/// 100 ms of audio at `RATE`: the frame the live examples send.
pub const FRAME_SAMPLES: usize = 2_400;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PcmError {
    #[error("not base64")]
    NotBase64,
    #[error("an odd number of bytes cannot be 16-bit audio")]
    OddLength,
}

/// Average interleaved channels into one.
#[must_use]
pub fn downmix(samples: &[f32], channels: usize) -> Vec<f32> {
    let channels = channels.max(1);
    #[allow(clippy::cast_precision_loss)]
    let count = channels as f32;
    samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / count)
        .collect()
}

/// Floats in -1..=1 to 16-bit; louder than that is clipped, never wrapped.
#[must_use]
pub fn to_pcm16(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|s| {
            let scaled = (s.clamp(-1.0, 1.0) * 32_768.0).floor();
            #[allow(clippy::cast_possible_truncation)]
            let sample = scaled.clamp(-32_768.0, 32_767.0) as i16;
            sample
        })
        .collect()
}

/// Linear resampling that keeps its place between calls, so a stream cut into pieces comes out the same as one piece.
#[derive(Debug)]
pub struct Resampler {
    step: f64,
    position: f64,
    held: Vec<f32>,
}

impl Resampler {
    #[must_use]
    pub fn new(from: u32, to: u32) -> Resampler {
        Resampler {
            step: f64::from(from) / f64::from(to.max(1)),
            position: 0.0,
            held: Vec::new(),
        }
    }

    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        self.held.extend_from_slice(input);
        let mut out = Vec::new();
        loop {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let at = self.position.floor() as usize;
            if at + 1 >= self.held.len() {
                break;
            }
            #[allow(clippy::cast_possible_truncation)]
            let fraction = (self.position - self.position.floor()) as f32;
            out.push(self.held[at] + (self.held[at + 1] - self.held[at]) * fraction);
            self.position += self.step;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let used = (self.position.floor() as usize).min(self.held.len());
        self.held.drain(..used);
        #[allow(clippy::cast_precision_loss)]
        {
            self.position -= used as f64;
        }
        out
    }
}

/// 16-bit samples as little-endian bytes in base64.
#[must_use]
pub fn encode(samples: &[i16]) -> String {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    BASE64.encode(bytes)
}

pub fn decode(base64: &str) -> Result<Vec<i16>, PcmError> {
    let bytes = BASE64.decode(base64).map_err(|_| PcmError::NotBase64)?;
    if bytes.len() % 2 != 0 {
        return Err(PcmError::OddLength);
    }
    Ok(bytes
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect())
}

/// From a device's callbacks to base64 frames.
#[derive(Debug)]
pub struct Capture {
    channels: usize,
    resampler: Resampler,
    pending: Vec<i16>,
}

impl Capture {
    #[must_use]
    pub fn new(rate: u32, channels: usize) -> Capture {
        Capture {
            channels,
            resampler: Resampler::new(rate, RATE),
            pending: Vec::new(),
        }
    }

    /// Interleaved device samples in; every whole 100 ms frame that is now ready out.
    pub fn push(&mut self, interleaved: &[f32]) -> Vec<String> {
        self.blocks(interleaved, FRAME_SAMPLES)
            .iter()
            .map(|block| encode(block))
            .collect()
    }

    /// Interleaved device samples in; every whole block of `size` samples that is now ready out.
    pub fn blocks(&mut self, interleaved: &[f32], size: usize) -> Vec<Vec<i16>> {
        let mono = downmix(interleaved, self.channels);
        let at_rate = self.resampler.process(&mono);
        self.pending.extend(to_pcm16(&at_rate));
        let mut blocks = Vec::new();
        while size > 0 && self.pending.len() >= size {
            let rest = self.pending.split_off(size);
            blocks.push(std::mem::replace(&mut self.pending, rest));
        }
        blocks
    }

    /// What is left when the person stops, if anything.
    pub fn finish(&mut self) -> Option<String> {
        if self.pending.is_empty() {
            return None;
        }
        let rest = std::mem::take(&mut self.pending);
        Some(encode(&rest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_is_averaged_into_mono() {
        assert_eq!(downmix(&[0.5, -0.5, 1.0, 1.0], 2), vec![0.0, 1.0]);
        assert_eq!(downmix(&[0.25, 0.75], 1), vec![0.25, 0.75]);
    }

    #[test]
    fn loud_samples_are_clipped_not_wrapped() {
        assert_eq!(
            to_pcm16(&[0.0, 0.5, -0.5, 1.0, 2.0, -2.0]),
            vec![0, 16_384, -16_384, 32_767, 32_767, -32_768]
        );
    }

    #[test]
    fn a_resampled_constant_stays_constant_and_changes_length_by_the_ratio() {
        let out = Resampler::new(48_000, 24_000).process(&[0.5; 480]);
        assert!((239..=240).contains(&out.len()), "{}", out.len());
        assert!(out.iter().all(|s| (s - 0.5).abs() < 1e-6));
        let up = Resampler::new(16_000, 24_000).process(&[0.25; 160]);
        assert!((239..=240).contains(&up.len()), "{}", up.len());
    }

    #[test]
    fn a_stream_cut_in_pieces_resamples_like_one_piece() {
        let wave: Vec<f32> = (0..1000u16).map(|i| (f32::from(i) / 50.0).sin()).collect();
        let whole = Resampler::new(44_100, 24_000).process(&wave);
        let mut cut = Resampler::new(44_100, 24_000);
        let mut pieces = Vec::new();
        for part in wave.chunks(137) {
            pieces.extend(cut.process(part));
        }
        assert!(whole.len() > 500, "{}", whole.len());
        assert_eq!(whole.len(), pieces.len());
        assert!(whole.iter().zip(&pieces).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    #[test]
    fn samples_are_little_endian_base64_and_come_back() {
        // Bytes 01 00 FE FF, worked out by hand.
        assert_eq!(encode(&[1, -2]), "AQD+/w==");
        assert_eq!(encode(&[0, 16_383, -16_384, 32_767]), "AAD/PwDA/38=");
        assert_eq!(decode("AQD+/w==").expect("decodes"), vec![1, -2]);
    }

    #[test]
    fn bad_audio_is_refused() {
        assert_eq!(decode("!!!"), Err(PcmError::NotBase64));
        // Three bytes: base64 of 01 02 03.
        assert_eq!(decode("AQID"), Err(PcmError::OddLength));
    }

    #[test]
    fn a_device_stream_becomes_whole_100ms_frames_and_a_remainder() {
        // 10,000 stereo frames at 48 kHz is about 5,000 samples at 24 kHz: two whole frames and a piece.
        let mut capture = Capture::new(48_000, 2);
        let frames = capture.push(&vec![0.1; 20_000]);
        assert_eq!(frames.len(), 2);
        assert!(
            frames
                .iter()
                .all(|f| decode(f).expect("decodes").len() == FRAME_SAMPLES)
        );
        let rest = decode(&capture.finish().expect("a remainder")).expect("decodes");
        assert!(!rest.is_empty() && rest.len() < FRAME_SAMPLES);
        assert_eq!(capture.finish(), None);
    }
}
