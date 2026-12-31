//! Wire format: `HEADER` once, then raw 48 kHz mono s16le PCM.

pub const HEADER: &[u8] = b"MMIC\x01";
pub const SERVICE_UUID: u128 = 0x7f3a9c2e_5b1d_4e8a_9f60_2c4d8b1a6e35;

pub fn check_header(bytes: &[u8]) -> bool {
    bytes == HEADER
}

/// Keeps 16-bit samples whole when a read ends in the middle of one.
#[derive(Default)]
pub struct Aligner(Option<u8>);

impl Aligner {
    pub fn push(&mut self, data: &[u8]) -> Vec<u8> {
        let mut out: Vec<u8> = self
            .0
            .take()
            .into_iter()
            .chain(data.iter().copied())
            .collect();
        if out.len() % 2 == 1 {
            self.0 = out.pop();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_accepts_only_v1() {
        assert!(check_header(b"MMIC\x01"));
        assert!(!check_header(b"MMIC\x02"));
        assert!(!check_header(b"MMIC"));
        assert!(!check_header(b"hello"));
    }

    #[test]
    fn aligner_carries_odd_byte() {
        let mut a = Aligner::default();
        assert_eq!(a.push(&[1, 2, 3]), [1, 2]);
        assert_eq!(a.push(&[4]), [3, 4]);
        assert!(a.push(&[5]).is_empty());
    }
}
