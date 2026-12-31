//! Mono samples waiting for the sound card. Old audio is dropped so delay cannot grow.

use std::collections::VecDeque;

pub struct AudioQueue {
    samples: VecDeque<i16>,
    limit: usize,
}

impl AudioQueue {
    pub fn new(limit: usize) -> Self {
        Self {
            samples: VecDeque::new(),
            limit,
        }
    }

    pub fn push(&mut self, pcm: &[u8]) {
        self.samples.extend(
            pcm.as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes(*s)),
        );
        let excess = self.samples.len().saturating_sub(self.limit);
        self.samples.drain(..excess);
    }

    pub fn fill(&mut self, out: &mut [i16], channels: usize) {
        for frame in out.chunks_mut(channels) {
            frame.fill(self.samples.pop_front().unwrap_or(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_newest_audio() {
        let mut q = AudioQueue::new(2);
        q.push(&[1, 0, 2, 0, 3, 0]);
        let mut out = [9i16; 2];
        q.fill(&mut out, 1);
        assert_eq!(out, [2, 3]);
    }

    #[test]
    fn copies_to_every_channel_and_pads_with_silence() {
        let mut q = AudioQueue::new(8);
        q.push(&[5, 0]);
        let mut out = [9i16; 4];
        q.fill(&mut out, 2);
        assert_eq!(out, [5, 5, 0, 0]);
    }
}
