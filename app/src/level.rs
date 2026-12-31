/// Peak of s16le samples, 0.0..=1.0.
pub fn level(pcm: &[u8]) -> f32 {
    let peak = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|s| i16::from_le_bytes(*s).unsigned_abs())
        .max()
        .unwrap_or(0);
    f32::from(peak) / 32768.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_silence_is_0_full_scale_is_1() {
        assert_eq!(level(&[0, 0, 0, 0]), 0.0);
        assert_eq!(level(&i16::MIN.to_le_bytes()), 1.0);
        assert_eq!(level(&[]), 0.0);
    }
}
