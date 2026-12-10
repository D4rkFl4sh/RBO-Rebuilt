//! Group: checked PCM descriptor marshaling for source constructor 0x418080.
//! Only the observed secondary-buffer flags are accepted; no codec or playback.
use crate::Result;

/// Bounded temporary guest shadow; no native audio pointer is exposed.
pub const LOCK_SHADOW: u32 = 0x7b000000;
pub const MAX_BUFFER_BYTES: u32 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct PcmBuffer {
    pub bytes: u32,
    pub format: [u8; 18],
}
impl PcmBuffer {
    /// PCM has a 16-byte PCMWAVEFORMAT header. Its absent/ignored cbSize must
    /// not be read from adjacent guest storage (source effect loader 0x417240).
    /// Native WAVEFORMATEX receives a canonical zero extension, per Windows ABI.
    pub fn from_pcm_header(bytes: u32, header: [u8; 16]) -> Result<Self> {
        let mut format = [0; 18];
        format[..16].copy_from_slice(&header);
        Self::checked(bytes, format)
    }

    /// Validate relationships before allocating native memory or calling COM.
    pub fn checked(bytes: u32, format: [u8; 18]) -> Result<Self> {
        let word = |i| u16::from_le_bytes([format[i], format[i + 1]]);
        let dword = |i| u32::from_le_bytes(format[i..i + 4].try_into().unwrap());
        let channels = u32::from(word(2));
        let rate = dword(4);
        let bits = u32::from(word(14));
        let align = channels * bits / 8;
        if word(0) != 1
            || ![1, 2].contains(&channels)
            || !(8000..=192000).contains(&rate)
            || ![8, 16].contains(&bits)
            || u32::from(word(12)) != align
            || dword(8) != rate * align
            || word(16) != 0
            || bytes == 0
            || bytes > MAX_BUFFER_BYTES
            || bytes % align != 0
        {
            return Err(format!(
                "Unsupported or inconsistent PCM secondary buffer: bytes={bytes}, tag={}, channels={channels}, rate={rate}, average_bytes_per_second={}, block_align={}, bits={bits}, extra_bytes={}",
                word(0), dword(8), word(12), word(16)
            ));
        }
        Ok(Self { bytes, format })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stereo() -> [u8; 18] {
        [
            1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0, 0, 0,
        ]
    }
    #[test]
    fn malformed_pcm_rejected_before_native_allocation() {
        assert!(PcmBuffer::checked(58800, stereo()).is_ok());
        for bytes in [0, 1, 58801, 2 * 1024 * 1024 + 4] {
            assert!(PcmBuffer::checked(bytes, stereo()).is_err());
        }
        for i in [0, 2, 4, 8, 12, 14, 16] {
            let mut f = stereo();
            f[i] ^= 0xff;
            assert!(PcmBuffer::checked(58800, f).is_err(), "field {i}");
        }
        for channels in [1u16, 2] {
            for bits in [8u16, 16] {
                let mut f = stereo();
                let align = channels * bits / 8;
                f[2..4].copy_from_slice(&channels.to_le_bytes());
                f[12..14].copy_from_slice(&align.to_le_bytes());
                f[14..16].copy_from_slice(&bits.to_le_bytes());
                f[8..12].copy_from_slice(&(44100u32 * u32::from(align)).to_le_bytes());
                assert!(PcmBuffer::checked(58800, f).is_ok());
            }
        }
    }

    #[test]
    fn pcm_header_has_no_extension_field() {
        let header = stereo()[..16].try_into().unwrap();
        let pcm = PcmBuffer::from_pcm_header(58800, header).unwrap();
        assert_eq!(pcm.format, stereo());
        let mut invalid = header;
        invalid[0] = 2;
        assert!(PcmBuffer::from_pcm_header(58800, invalid).is_err());
    }
}
