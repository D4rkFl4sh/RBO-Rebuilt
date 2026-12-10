//! Read-only streaming of the prepared RGB24/PCM AVI, not a game-code decoder.
//! RIFF/AVIX chunks are indexed by checked offsets; payloads stay on disk.
use crate::Result;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};
#[derive(Clone, Copy, Debug)]
struct Chunk {
    offset: u64,
    len: u32,
}
fn u32le(b: &[u8], n: usize) -> u32 {
    u32::from_le_bytes(b[n..n + 4].try_into().unwrap())
}
fn u16le(b: &[u8], n: usize) -> u16 {
    u16::from_le_bytes(b[n..n + 2].try_into().unwrap())
}
fn at(file: &mut (impl Read + Seek), offset: u64, len: usize) -> Result<Vec<u8>> {
    if len > 4 * 1024 * 1024 {
        return Err("Movie payload exceeds bounded read".into());
    }
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    let mut b = vec![0; len];
    file.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}
#[derive(Default)]
struct Index {
    frames: Vec<Chunk>,
    audio: Vec<Chunk>,
    streams: usize,
    rate: u32,
    scale: u32,
    top_down: bool,
    chunks: usize,
}
impl Index {
    fn scan(
        &mut self,
        file: &mut (impl Read + Seek),
        mut offset: u64,
        end: u64,
        depth: u32,
        movi: bool,
    ) -> Result<()> {
        if depth > 8 {
            return Err("Movie RIFF nesting exceeds limit".into());
        }
        while offset < end {
            self.chunks += 1;
            if self.chunks > 200000 {
                return Err("Movie chunk index exceeds bounds".into());
            }
            if end - offset < 8 {
                return Err("Truncated movie chunk".into());
            }
            let h = at(file, offset, 8)?;
            let len = u32le(&h, 4);
            let data = offset + 8;
            let stop = data
                .checked_add(u64::from(len))
                .ok_or("Movie offset overflow")?;
            let next = stop
                .checked_add(u64::from(len & 1))
                .ok_or("Movie alignment overflow")?;
            if next > end {
                return Err("Movie chunk crosses container".into());
            }
            match &h[..4] {
                b"RIFF" | b"LIST" => {
                    if len < 4 {
                        return Err("Movie list too short".into());
                    }
                    let kind = at(file, data, 4)?;
                    if &h[..4] == b"RIFF" && kind != b"AVI " && kind != b"AVIX" {
                        return Err("Unsupported movie RIFF form".into());
                    }
                    if kind == b"strl" {
                        self.stream(file, data + 4, stop)?;
                    } else {
                        self.scan(file, data + 4, stop, depth + 1, movi || kind == b"movi")?;
                    }
                }
                b"00dc" | b"00db" if movi => {
                    if len != 640 * 480 * 3 || self.frames.len() >= 18000 {
                        return Err("Prepared movie requires bounded640x480 RGB24 frames".into());
                    }
                    self.frames.push(Chunk { offset: data, len });
                }
                b"01wb" if movi => {
                    if len > 1024 * 1024 || len % 4 != 0 || self.audio.len() >= 100000 {
                        return Err("Invalid prepared PCM chunk".into());
                    }
                    if len != 0 {
                        self.audio.push(Chunk { offset: data, len });
                    }
                }
                _ => {}
            }
            offset = next;
        }
        Ok(())
    }
    fn stream(&mut self, file: &mut (impl Read + Seek), mut offset: u64, end: u64) -> Result<()> {
        let mut header = None;
        let mut format = None;
        while offset < end {
            if end - offset < 8 {
                return Err("Truncated stream header".into());
            }
            let h = at(file, offset, 8)?;
            let len = u32le(&h, 4);
            let next = offset + 8 + u64::from(len) + u64::from(len & 1);
            if next > end {
                return Err("Stream crosses list".into());
            }
            if &h[..4] == b"strh" || &h[..4] == b"strf" {
                if len > 4096 {
                    return Err("Movie stream header too large".into());
                }
                let data = at(file, offset + 8, len as usize)?;
                if &h[..4] == b"strh" {
                    header = Some(data)
                } else {
                    format = Some(data)
                }
            }
            offset = next;
        }
        let h = header.ok_or("Movie stream header missing")?;
        let f = format.ok_or("Movie stream format missing")?;
        match self.streams {
            0 => {
                if h.len() < 56
                    || &h[..4] != b"vids"
                    || f.len() < 40
                    || u32le(&f, 4) != 640
                    || !matches!(u32le(&f, 8) as i32, 480 | -480)
                    || u16le(&f, 12) != 1
                    || u16le(&f, 14) != 24
                    || u32le(&f, 16) != 0
                {
                    return Err("Prepared AVI must contain uncompressed640x480 RGB24 video".into());
                }
                self.scale = u32le(&h, 20);
                self.rate = u32le(&h, 24);
                self.top_down = (u32le(&f, 8) as i32) < 0;
                if self.scale == 0
                    || self.rate == 0
                    || u64::from(self.rate) > u64::from(self.scale) * 120
                {
                    return Err("Invalid prepared video rate".into());
                }
            }
            1 => {
                if h.len() < 56
                    || &h[..4] != b"auds"
                    || f.len() < 16
                    || u16le(&f, 0) != 1
                    || u16le(&f, 2) != 2
                    || u32le(&f, 4) != 44100
                    || u32le(&f, 8) != 176400
                    || u16le(&f, 12) != 4
                    || u16le(&f, 14) != 16
                {
                    return Err("Prepared AVI requires stereo44100Hz PCM16 audio".into());
                }
            }
            _ => return Err("Unexpected extra movie stream".into()),
        }
        self.streams += 1;
        Ok(())
    }
}
pub struct PreparedMovie {
    file: File,
    index: Index,
    audio_index: usize,
    audio_offset: u32,
    pub audio_frames: u64,
    raw: Vec<u8>,
}
impl PreparedMovie {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        if !(12..=6 * 1024 * 1024 * 1024).contains(&len) {
            return Err("Prepared movie file size outside bounds".into());
        }
        if at(&mut file, 0, 4)? != b"RIFF" {
            return Err("Prepared movie is not RIFF AVI".into());
        }
        let mut index = Index::default();
        index.scan(&mut file, 0, len, 0, false)?;
        if index.streams != 2 || index.frames.is_empty() || index.audio.is_empty() {
            return Err("Prepared movie streams/data incomplete".into());
        }
        let audio_frames = index.audio.iter().map(|c| u64::from(c.len) / 4).sum();
        let video_us =
            index.frames.len() as u64 * u64::from(index.scale) * 1000000 / u64::from(index.rate);
        let audio_us = audio_frames * 1000000 / 44100;
        if video_us > 600000000 || video_us.abs_diff(audio_us) > 100000 {
            return Err("Prepared audio/video duration mismatch".into());
        }
        Ok(Self {
            file,
            index,
            audio_index: 0,
            audio_offset: 0,
            audio_frames,
            raw: vec![0; 640 * 480 * 3],
        })
    }
    pub fn frames(&self) -> usize {
        self.index.frames.len()
    }
    pub fn rate(&self) -> [u32; 2] {
        [self.index.rate, self.index.scale]
    }
    pub fn frame_at_samples(&self, samples: u64) -> usize {
        frame_at_samples(samples, self.index.rate, self.index.scale, self.frames())
    }
    pub fn video(&mut self, index: usize, out: &mut Vec<u8>) -> Result<()> {
        let c = self
            .index
            .frames
            .get(index)
            .ok_or("Movie frame index outside data")?;
        self.file
            .seek(SeekFrom::Start(c.offset))
            .map_err(|e| e.to_string())?;
        self.file
            .read_exact(&mut self.raw)
            .map_err(|e| e.to_string())?;
        out.resize(640 * 480 * 4, 0);
        rgb24(&self.raw, out, 640, 480, self.index.top_down);
        Ok(())
    }
    pub fn pcm(&mut self, out: &mut [u8], volume: u8) -> Result<usize> {
        if out.len() % 4 != 0 || volume > 100 {
            return Err("Invalid PCM output/volume".into());
        }
        let mut written = 0;
        while written < out.len() {
            let Some(c) = self.index.audio.get(self.audio_index) else {
                break;
            };
            let n = (c.len - self.audio_offset).min((out.len() - written) as u32) as usize;
            self.file
                .seek(SeekFrom::Start(c.offset + u64::from(self.audio_offset)))
                .map_err(|e| e.to_string())?;
            self.file
                .read_exact(&mut out[written..written + n])
                .map_err(|e| e.to_string())?;
            written += n;
            self.audio_offset += n as u32;
            if self.audio_offset == c.len {
                self.audio_offset = 0;
                self.audio_index += 1;
            }
        }
        for sample in out[..written].chunks_exact_mut(2) {
            let value = i16::from_le_bytes(sample.try_into().unwrap());
            let value = (i32::from(value) * i32::from(volume) / 100) as i16;
            sample.copy_from_slice(&value.to_le_bytes());
        }
        Ok(written)
    }
}
pub fn frame_at_samples(samples: u64, rate: u32, scale: u32, frames: usize) -> usize {
    ((u128::from(samples) * u128::from(rate) / (44100 * u128::from(scale))) as usize)
        .min(frames.saturating_sub(1))
}
fn rgb24(source: &[u8], out: &mut [u8], width: usize, height: usize, top_down: bool) {
    let stride = (width * 3 + 3) & !3;
    for y in 0..height {
        let row = if top_down { y } else { height - 1 - y };
        for x in 0..width {
            let i = row * stride + x * 3;
            let o = (y * width + x) * 4;
            out[o..o + 4].copy_from_slice(&[source[i + 2], source[i + 1], source[i], 255]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_riff_cannot_cross_payload_or_recurse_without_bound() {
        for bytes in [
            b"LIST\x04\x00\x00\x00movi\x00".to_vec(),
            b"RIFF\xff\xff\xff\xffAVI ".to_vec(),
            b"RIFF\x04\x00\x00\x00WAVE".to_vec(),
        ] {
            let end = bytes.len() as u64;
            let mut cursor = std::io::Cursor::new(bytes);
            assert!(Index::default()
                .scan(&mut cursor, 0, end, 0, false)
                .is_err());
        }
        assert!(Index::default()
            .scan(&mut std::io::Cursor::new(vec![]), 0, 0, 9, false)
            .is_err());
    }
    #[test]
    fn movie_clock_uses_rational_rate_and_actual_audio_samples() {
        assert_eq!(frame_at_samples(44100, 30000, 1001, 2878), 29);
        assert_eq!(frame_at_samples(44100 * 60, 30000, 1001, 2878), 1798);
        assert_eq!(frame_at_samples(44100 * 120, 30000, 1001, 2878), 2877);
    }
    #[test]
    fn prepared_rgb_rows_and_channels_match_both_bitmap_orientations() {
        let raw = [1, 2, 3, 4, 5, 6, 0, 0, 7, 8, 9, 10, 11, 12, 0, 0];
        let mut out = [0; 16];
        rgb24(&raw, &mut out, 2, 2, false);
        assert_eq!(
            out,
            [9, 8, 7, 255, 12, 11, 10, 255, 3, 2, 1, 255, 6, 5, 4, 255]
        );
        rgb24(&raw, &mut out, 2, 2, true);
        assert_eq!(out[..4], [3, 2, 1, 255]);
    }
}
