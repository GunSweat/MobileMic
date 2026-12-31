//! Windows cannot create a microphone without a driver, so we play into VB-CABLE:
//! what goes into "CABLE Input" is recorded from "CABLE Output".

use crate::queue::AudioQueue;
use crate::state::{Shared, Status};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

/// 100 ms at 48 kHz.
const QUEUE_SAMPLES: usize = 4800;
const MISSING: &str =
    "VB-CABLE not found. Install it from vb-audio.com/Cable and restart MobileMic.";

pub struct VirtualMic {
    queue: Arc<Mutex<AudioQueue>>,
    _stream: cpal::Stream,
}

impl VirtualMic {
    pub fn create(state: Shared) -> Result<Self, String> {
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
                    state.lock().unwrap().status = Status::Error(format!("Audio: {e}"));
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

    pub fn queue(&self) -> Arc<Mutex<AudioQueue>> {
        self.queue.clone()
    }
}
