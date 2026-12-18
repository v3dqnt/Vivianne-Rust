//! The real microphone and speaker (`cpal`). A device stream is not `Send`, so each lives on a thread of its own that
//! stays until the handle is dropped. What the microphone hears goes out on a channel as interleaved `f32`; the
//! speaker pulls from an [`OutputMix`]. Nothing here can be tested without hardware; the live tests are `#[ignore]`.

use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use tokio::sync::mpsc;

use crate::mix::OutputMix;
use crate::session::Format;

/// How many blocks may wait to be read: about ten seconds, so nothing said while the call connects is lost.
const HEARD: usize = 1_024;

/// A running device. Dropping it stops the stream and ends its thread.
#[derive(Debug)]
pub struct Running {
    stop: Option<std_mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn spawn_device<F>(build: F) -> Result<(Running, Format), String>
where
    F: FnOnce() -> Result<(Box<dyn StreamTrait>, Format), String> + Send + 'static,
{
    let (ready_tx, ready_rx) = std_mpsc::channel();
    let (stop_tx, stop_rx) = std_mpsc::channel::<()>();
    let thread = std::thread::spawn(move || match build() {
        Ok((stream, format)) => {
            let _ = ready_tx.send(Ok(format));
            // Blocks until the handle drops its sender.
            let _ = stop_rx.recv();
            drop(stream);
        }
        Err(why) => {
            let _ = ready_tx.send(Err(why));
        }
    });
    match ready_rx.recv() {
        Ok(Ok(format)) => Ok((
            Running {
                stop: Some(stop_tx),
                thread: Some(thread),
            },
            format,
        )),
        Ok(Err(why)) => Err(why),
        Err(_) => Err("the audio thread stopped".to_owned()),
    }
}

fn input_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    tx: mpsc::Sender<Vec<f32>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                let block: Vec<f32> = data.iter().map(|s| s.to_sample::<f32>()).collect();
                // A full channel drops a block rather than stall the audio thread.
                let _ = tx.try_send(block);
            },
            |_| {},
            None,
        )
        .map_err(|e| format!("could not open the microphone: {e}"))
}

/// Opens the default microphone. Its blocks arrive on the receiver until the handle is dropped.
///
/// # Errors
/// There is no microphone, it is in use or blocked, or its format is not one this reads.
pub fn microphone() -> Result<(Running, Format, mpsc::Receiver<Vec<f32>>), String> {
    let (tx, rx) = mpsc::channel(HEARD);
    let (running, format) = spawn_device(move || {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("There is no microphone.")?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("the microphone has no usable format: {e}"))?;
        let format = Format {
            rate: supported.sample_rate(),
            channels: usize::from(supported.channels()),
        };
        let kind = supported.sample_format();
        let config: StreamConfig = supported.into();
        let stream = match kind {
            SampleFormat::F32 => input_stream::<f32>(&device, config, tx)?,
            SampleFormat::I16 => input_stream::<i16>(&device, config, tx)?,
            SampleFormat::U16 => input_stream::<u16>(&device, config, tx)?,
            other => {
                return Err(format!(
                    "the microphone's sample format ({other:?}) is not supported"
                ));
            }
        };
        stream
            .play()
            .map_err(|e| format!("could not start the microphone: {e}"))?;
        Ok((Box::new(stream) as Box<dyn StreamTrait>, format))
    })?;
    Ok((running, format, rx))
}

fn output_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mix: Arc<Mutex<OutputMix>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    let mut scratch: Vec<f32> = Vec::new();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                scratch.resize(data.len(), 0.0);
                mix.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .fill(&mut scratch, channels);
                for (out, value) in data.iter_mut().zip(&scratch) {
                    *out = T::from_sample(*value);
                }
            },
            |_| {},
            None,
        )
        .map_err(|e| format!("could not open the speaker: {e}"))
}

/// The default speaker's sample rate, and a stream that plays whatever the mix holds.
///
/// # Errors
/// There is no speaker or its format is not one this writes.
pub fn speaker(
    build_mix: impl FnOnce(u32) -> Arc<Mutex<OutputMix>> + Send + 'static,
) -> Result<(Running, Arc<Mutex<OutputMix>>), String> {
    let (mix_tx, mix_rx) = std_mpsc::channel();
    let (running, _) = spawn_device(move || {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("There is no speaker.")?;
        let supported = device
            .default_output_config()
            .map_err(|e| format!("the speaker has no usable format: {e}"))?;
        let rate = supported.sample_rate();
        let mix = build_mix(rate);
        let _ = mix_tx.send(mix.clone());
        let format = Format {
            rate,
            channels: usize::from(supported.channels()),
        };
        let kind = supported.sample_format();
        let config: StreamConfig = supported.into();
        let stream = match kind {
            SampleFormat::F32 => output_stream::<f32>(&device, config, mix)?,
            SampleFormat::I16 => output_stream::<i16>(&device, config, mix)?,
            SampleFormat::U16 => output_stream::<u16>(&device, config, mix)?,
            other => {
                return Err(format!(
                    "the speaker's sample format ({other:?}) is not supported"
                ));
            }
        };
        stream
            .play()
            .map_err(|e| format!("could not start the speaker: {e}"))?;
        Ok((Box::new(stream) as Box<dyn StreamTrait>, format))
    })?;
    let mix = mix_rx
        .recv()
        .map_err(|_| "the speaker did not start".to_owned())?;
    Ok((running, mix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a microphone: it listens for half a second"]
    fn the_microphone_delivers_blocks() {
        let (running, format, mut rx) = microphone().expect("a microphone");
        assert!(format.rate >= 8_000 && format.channels >= 1);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let mut samples = 0;
        while let Ok(block) = rx.try_recv() {
            samples += block.len();
        }
        drop(running);
        assert!(samples > 1_000, "only {samples} samples arrived");
    }

    #[test]
    #[ignore = "needs a speaker: it plays a quiet tone for half a second"]
    fn the_speaker_plays_what_the_mix_holds() {
        let (running, mix) =
            speaker(|rate| Arc::new(Mutex::new(OutputMix::new(rate)))).expect("a speaker");
        let tone: Vec<i16> = (0..12_000)
            .map(|i| if (i / 60) % 2 == 0 { 800 } else { -800 })
            .collect();
        mix.lock().expect("lock").push(&tone);
        std::thread::sleep(std::time::Duration::from_millis(700));
        let left = !mix.lock().expect("lock").playing();
        drop(running);
        assert!(left, "the speaker drained the mix");
    }
}
