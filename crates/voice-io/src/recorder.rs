//! Records a live call as an MP3: what the person said and what the voice said, mixed into one mono track.
//!
//! The call loop hands over each moment it heard (`talk::Moment`) and never waits: a recorder that falls behind loses
//! a moment, not the call. The encoder runs on its own thread, behind `catch_unwind`, so a fault in it ends the
//! recording and nothing else. What it makes is bytes in memory, because the encoder writes its header last; the
//! caller decides where they go.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::{self, JoinHandle};

use rusty_mp3::{Error, Mp3Encoder, Mp3EncoderConfig};

use crate::talk::Moment;

/// The sample rate of the call's sound, and of the recording.
pub const RATE: u32 = 24_000;
/// Speech is clear at this rate (MPEG-2 layer III, mono): about 21 MB an hour.
const BITRATE_KBPS: u32 = 48;
/// A call is recorded up to this long; a longer one keeps its first part (R3.7).
pub const MAX_SECONDS: usize = 90 * 60;
/// Moments that may wait for the encoder: over a minute of the call.
const WAITING: usize = 4_096;
/// Samples handed to the encoder at once.
const CHUNK: usize = 4_800;

/// A finished recording.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub mp3: Vec<u8>,
    pub seconds: f32,
}

/// The two tracks of a call, summed as they arrive. The person's sound and the voice's are separate streams that each
/// run in real time, so they are lined up by how much of each has come, not moment by moment.
#[derive(Debug, Default)]
struct Mixer {
    you: VecDeque<i16>,
    voice: VecDeque<i16>,
}

impl Mixer {
    fn push(&mut self, moment: Moment) {
        self.you.extend(moment.you);
        self.voice.extend(moment.voice);
    }

    /// What both tracks have reached, mixed. With `all`, the longer track's tail too, against silence.
    fn take(&mut self, all: bool) -> Vec<i16> {
        let count = if all {
            self.you.len().max(self.voice.len())
        } else {
            self.you.len().min(self.voice.len())
        };
        (0..count)
            .map(|_| {
                let a = self.you.pop_front().unwrap_or(0);
                let b = self.voice.pop_front().unwrap_or(0);
                a.saturating_add(b)
            })
            .collect()
    }
}

/// Encodes the call as it comes. `None` once it has failed.
struct Encoding {
    encoder: Mp3Encoder,
    mp3: Vec<u8>,
    samples: usize,
}

impl Encoding {
    fn new() -> Self {
        Self {
            encoder: Mp3Encoder::new(Mp3EncoderConfig {
                bitrate_kbps: BITRATE_KBPS,
                vbr_quality: None,
            }),
            mp3: Vec::new(),
            samples: 0,
        }
    }

    fn push(&mut self, pcm: &[i16]) -> Result<(), String> {
        let room = (MAX_SECONDS * RATE as usize).saturating_sub(self.samples);
        let pcm = &pcm[..pcm.len().min(room)];
        for part in pcm.chunks(CHUNK) {
            guarded(|| self.encoder.push_pcm_s16(part, 1, RATE))?;
            self.samples += part.len();
            self.drain()?;
        }
        Ok(())
    }

    fn drain(&mut self) -> Result<(), String> {
        loop {
            match guarded(|| Ok(self.encoder.next_packet()))? {
                Ok(packet) => self.mp3.extend_from_slice(&packet),
                Err(Error::Again | Error::Eof) => return Ok(()),
                Err(other) => return Err(other.to_string()),
            }
        }
    }

    fn finish(mut self) -> Result<Recording, String> {
        guarded(|| {
            self.encoder.finish();
            Ok(())
        })?;
        self.drain()?;
        if self.samples == 0 {
            return Err("nothing was said".into());
        }
        // A call is at most `MAX_SECONDS` of samples, far inside what an `f32` holds exactly enough for a clock.
        #[allow(clippy::cast_precision_loss)]
        let seconds = self.samples as f32 / RATE as f32;
        Ok(Recording {
            mp3: self.mp3,
            seconds,
        })
    }
}

/// Runs the encoder, turning a panic inside it into an error.
fn guarded<T>(work: impl FnOnce() -> Result<T, Error>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(done) => done.map_err(|error| error.to_string()),
        Err(_) => Err("the MP3 encoder stopped unexpectedly".into()),
    }
}

fn record(tape: &Receiver<Moment>) -> Result<Recording, String> {
    let mut mixer = Mixer::default();
    let mut encoding = Encoding::new();
    let mut failed = None;
    while let Ok(moment) = tape.recv() {
        // After a failure the tape is still read, so the call never waits on it.
        if failed.is_some() {
            continue;
        }
        mixer.push(moment);
        if mixer.you.len().min(mixer.voice.len()) >= CHUNK
            && let Err(error) = encoding.push(&mixer.take(false))
        {
            failed = Some(error);
        }
    }
    if let Some(error) = failed {
        return Err(error);
    }
    encoding.push(&mixer.take(true))?;
    encoding.finish()
}

/// A recording under way.
#[derive(Debug)]
pub struct Recorder {
    tape: SyncSender<Moment>,
    thread: JoinHandle<Result<Recording, String>>,
}

impl Recorder {
    /// Starts the encoder's thread.
    pub fn start() -> std::io::Result<Self> {
        let (tape, moments) = mpsc::sync_channel(WAITING);
        let thread = thread::Builder::new()
            .name("viv-record".into())
            .spawn(move || record(&moments))?;
        Ok(Self { tape, thread })
    }

    /// Where the call puts what it hears.
    #[must_use]
    pub fn tape(&self) -> SyncSender<Moment> {
        self.tape.clone()
    }

    /// Ends the recording once every other holder of the tape has let go, and returns what was made.
    pub fn finish(self) -> Result<Recording, String> {
        drop(self.tape);
        self.thread
            .join()
            .map_err(|_| "the recording thread stopped unexpectedly".to_string())?
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    fn tone(count: usize, at: usize, volume: f32) -> Vec<i16> {
        (0..count)
            .map(|i| {
                let t = (at + i) as f32 / RATE as f32;
                (volume * 32_000.0 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()) as i16
            })
            .collect()
    }

    fn decode(mp3: &[u8]) -> (Vec<f32>, u32) {
        let mut decoder = rusty_mp3::Mp3Decoder::new();
        decoder.push(mp3);
        decoder.flush();
        let (mut pcm, mut rate) = (Vec::new(), 0);
        while let Ok(frame) = decoder.next_frame() {
            rate = frame.sample_rate;
            pcm.extend_from_slice(&frame.samples);
        }
        (pcm, rate)
    }

    fn rms(pcm: &[f32]) -> f32 {
        (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len().max(1) as f32).sqrt()
    }

    #[test]
    fn the_tracks_are_summed_where_both_have_reached_and_the_rest_waits() {
        let mut mixer = Mixer::default();
        mixer.push(Moment {
            you: vec![100, 200, 300],
            voice: vec![1, 2],
        });
        assert_eq!(mixer.take(false), vec![101, 202]);
        assert_eq!(
            mixer.take(true),
            vec![300],
            "the tail comes out against silence"
        );
    }

    #[test]
    fn a_loud_overlap_clips_instead_of_wrapping() {
        let mut mixer = Mixer::default();
        mixer.push(Moment {
            you: vec![30_000, -30_000],
            voice: vec![30_000, -30_000],
        });
        assert_eq!(mixer.take(false), vec![i16::MAX, i16::MIN]);
    }

    #[test]
    fn a_call_comes_back_out_of_the_mp3_as_the_same_length_of_the_same_sound() {
        let recorder = Recorder::start().unwrap();
        let tape = recorder.tape();
        // Two seconds: the person for the first, the voice for the second, as in a call.
        for at in (0..2 * RATE as usize).step_by(480) {
            let moment = if at < RATE as usize {
                Moment {
                    you: tone(480, at, 0.5),
                    voice: vec![0; 480],
                }
            } else {
                Moment {
                    you: vec![0; 480],
                    voice: tone(480, at, 0.5),
                }
            };
            tape.send(moment).unwrap();
        }
        drop(tape);
        let recording = recorder.finish().unwrap();
        assert!(
            (recording.seconds - 2.0).abs() < 0.01,
            "{}",
            recording.seconds
        );
        let (pcm, rate) = decode(&recording.mp3);
        assert_eq!(rate, RATE);
        let seconds = pcm.len() as f32 / RATE as f32;
        assert!((seconds - 2.0).abs() < 0.1, "decoded {seconds} s");
        let half = pcm.len() / 2;
        assert!(
            rms(&pcm[half / 4..half / 2]) > 0.1,
            "the person's half has sound"
        );
        assert!(
            rms(&pcm[half + half / 4..half + half / 2]) > 0.1,
            "the voice's half has sound"
        );
    }

    #[test]
    fn a_call_where_nothing_was_heard_makes_no_recording() {
        let recorder = Recorder::start().unwrap();
        assert!(recorder.finish().is_err());
    }

    #[test]
    fn a_recorder_that_is_not_read_never_holds_up_the_call() {
        let (tape, _moments) = mpsc::sync_channel::<Moment>(1);
        assert!(tape.try_send(Moment::default()).is_ok());
        assert!(
            tape.try_send(Moment::default()).is_err(),
            "full: the call drops the moment"
        );
    }
}
