//! Windows cannot create a microphone without a driver, so we play into VB-CABLE:
//! what goes into "CABLE Input" is recorded from "CABLE Output".

use crate::app::Shared;
use crate::queue::AudioQueue;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

/// 100 ms at 48 kHz.
const QUEUE_SAMPLES: usize = 4800;
const MISSING: &str =
    "VB-CABLE not found. Install it from vb-audio.com/Cable and restart MobileMic.";

/// Writes into the microphone from another thread.
pub struct Sink(Arc<Mutex<AudioQueue>>);

impl Sink {
    pub fn write(&self, pcm: &[u8]) {
        self.0.lock().unwrap().push(pcm);
    }
}

pub struct VirtualMic {
    queue: Arc<Mutex<AudioQueue>>,
    _stream: cpal::Stream,
}

impl VirtualMic {
    pub fn create(app: &Shared) -> Result<Self, String> {
        let app = app.clone();
        let device = cpal::default_host()
            .output_devices()
            .map_err(|e| format!("Audio: {e}"))?
            .find(|d| {
                d.description()
                    .is_ok_and(|info| info.to_string().contains("CABLE Input"))
            })
            .ok_or(MISSING)?;
        let queue = Arc::new(Mutex::new(AudioQueue::new(QUEUE_SAMPLES)));
        let source = queue.clone();
        // Windows converts this format to whatever the device runs at.
        let config = cpal::StreamConfig {
            channels: 2,
            sample_rate: 48_000,
            buffer_size: cpal::BufferSize::Default,
        };
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    source.lock().unwrap().fill(out, 2);
                },
                move |e| {
                    *app.audio_error.lock().unwrap() = Some(format!("Audio: {e}"));
                },
                None,
            )
            .map_err(|e| format!("Audio: {e}"))?;
        stream.play().map_err(|e| format!("Audio: {e}"))?;
        Ok(Self {
            queue,
            _stream: stream,
        })
    }

    pub fn sink(&self) -> Sink {
        Sink(self.queue.clone())
    }

    /// Windows has no way for an app to do this.
    pub fn set_default(&mut self, _: bool) -> Result<(), String> {
        Ok(())
    }
}
