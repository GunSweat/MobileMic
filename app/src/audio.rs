//! What happens to the samples on their way through: volume and level.

/// Applies the volume to s16le audio and returns its peak, 0.0..=1.0.
/// A trailing half sample is dropped.
pub fn process(pcm: &mut Vec<u8>, percent: u32) -> f32 {
    pcm.truncate(pcm.len() & !1);
    let mut peak = 0;
    for sample in pcm.as_chunks_mut::<2>().0 {
        let value = i64::from(i16::from_le_bytes(*sample)) * i64::from(percent) / 100;
        let value = value.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
        *sample = value.to_le_bytes();
        peak = peak.max(value.unsigned_abs());
    }
    f32::from(peak) / 32768.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(samples: &[i16]) -> Vec<u8> {
        samples.iter().flat_map(|s| s.to_le_bytes()).collect()
    }

    #[test]
    fn level_silence_is_0_full_scale_is_1() {
        assert_eq!(process(&mut pcm(&[0, 0]), 100), 0.0);
        assert_eq!(process(&mut pcm(&[i16::MIN]), 100), 1.0);
        assert_eq!(process(&mut Vec::new(), 100), 0.0);
    }

    #[test]
    fn volume_scales_and_clips_instead_of_wrapping() {
        let mut audio = pcm(&[1000, -1000, 30000]);
        process(&mut audio, 200);
        assert_eq!(audio, pcm(&[2000, -2000, i16::MAX]));
    }

    #[test]
    fn half_a_sample_is_dropped() {
        let mut audio = vec![1, 0, 7];
        process(&mut audio, 100);
        assert_eq!(audio, [1, 0]);
    }
}
