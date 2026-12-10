//! Opening uses the game's existing native graphics surface. No MCI/DirectShow window
//! is created. Raw prepared AVI frames follow the PCM device playback clock.
use rbo_runtime::{movie::PreparedMovie, Result};
use std::{mem::size_of, path::Path};
use windows_sys::Win32::Media::{Audio::*, MMTIME, TIME_BYTES, TIME_MS, TIME_SAMPLES};
#[repr(align(8))]
struct Header(WAVEHDR);
struct Buffer {
    bytes: Box<[u8]>,
    header: Box<Header>,
    prepared: bool,
    queued: bool,
}
impl Buffer {
    fn new() -> Self {
        Self {
            bytes: vec![0; 8192 * 4].into_boxed_slice(),
            header: Box::new(Header(WAVEHDR::default())),
            prepared: false,
            queued: false,
        }
    }
}
fn mm(code: u32, operation: &str) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("Opening PCM {operation} failed:{code}"))
    }
}
struct Playback {
    file: PreparedMovie,
    device: HWAVEOUT,
    buffers: Vec<Buffer>,
    volume: u8,
    pub pixels: Vec<u8>,
    frame: usize,
    eof: bool,
    started: bool,
    last_samples: u64,
    next_buffer: usize,
    completed: bool,
}
impl Playback {
    fn new(path: &Path, volume: u8) -> Result<Self> {
        if volume > 100 {
            return Err("Invalid opening volume".into());
        }
        let file = PreparedMovie::open(path)?;
        let format = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 2,
            nSamplesPerSec: 44100,
            nAvgBytesPerSec: 176400,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device = std::ptr::null_mut();
        // Owned PCM device; no callback, original DLL or source pointer crosses here.
        mm(
            unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, 0) },
            "open",
        )?;
        let mut p = Self {
            file,
            device,
            buffers: (0..8).map(|_| Buffer::new()).collect(),
            volume,
            pixels: vec![],
            frame: 0,
            eof: false,
            started: false,
            last_samples: 0,
            next_buffer: 0,
            completed: false,
        };
        mm(unsafe { waveOutPause(p.device) }, "pause")?;
        p.file.video(0, &mut p.pixels)?;
        p.fill()?;
        let rate = p.file.rate();
        eprintln!("Opening native PCM-clock: frames={} rate={}/{} audio_frames={} volume={volume}% video_windows=0",p.file.frames(),rate[0],rate[1],p.file.audio_frames);
        Ok(p)
    }
    fn fill(&mut self) -> Result<()> {
        for _ in 0..self.buffers.len() {
            let index = self.next_buffer;
            let b = &mut self.buffers[index];
            if b.queued {
                // Header has explicit8-byte alignment; dwFlags is at offset24 onx64.
                // The driver only updates flags while queued. Payload is untouched until DONE.
                let flags =
                    unsafe { std::ptr::read_volatile(std::ptr::addr_of!(b.header.0.dwFlags)) };
                if flags & WHDR_DONE == 0 {
                    break;
                }
                b.queued = false;
            }
            self.next_buffer = (index + 1) % 8;
            if self.eof {
                continue;
            }
            let n = self.file.pcm(&mut b.bytes, self.volume)?;
            if n == 0 {
                self.eof = true;
                continue;
            }
            b.header.0.lpData = b.bytes.as_mut_ptr();
            b.header.0.dwBufferLength = n as u32;
            if !b.prepared {
                mm(
                    unsafe {
                        waveOutPrepareHeader(
                            self.device,
                            &mut b.header.0,
                            size_of::<WAVEHDR>() as u32,
                        )
                    },
                    "prepare",
                )?;
                b.prepared = true;
            }
            mm(
                unsafe { waveOutWrite(self.device, &mut b.header.0, size_of::<WAVEHDR>() as u32) },
                "write",
            )?;
            b.queued = true;
        }
        Ok(())
    }
    fn play(&mut self) -> Result<()> {
        mm(unsafe { waveOutRestart(self.device) }, "restart")?;
        self.started = true;
        Ok(())
    }
    fn update(&mut self) -> Result<(bool, bool)> {
        if !self.started {
            return Err("Opening polled before audio start".into());
        }
        self.fill()?;
        let mut time = MMTIME {
            wType: TIME_SAMPLES,
            ..Default::default()
        };
        mm(
            unsafe { waveOutGetPosition(self.device, &mut time, size_of::<MMTIME>() as u32) },
            "position",
        )?;
        let samples = unsafe {
            match time.wType {
                TIME_SAMPLES => u64::from(time.u.sample),
                TIME_BYTES => u64::from(time.u.cb) / 4,
                TIME_MS => u64::from(time.u.ms) * 44100 / 1000,
                _ => return Err("Unsupported opening PCM clock".into()),
            }
        };
        if samples < self.last_samples {
            return Err("Opening PCM clock moved backwards".into());
        }
        self.last_samples = samples;
        let finished = self.eof && self.buffers.iter().all(|b| !b.queued);
        let frame = if finished {
            self.file.frames() - 1
        } else {
            self.file.frame_at_samples(samples)
        };
        if finished && !self.completed {
            eprintln!("Opening completed on native graphics surface: played_samples={samples} audio_frames={} frames={} duration_ms={:.3}",self.file.audio_frames,self.file.frames(),samples as f64*1000./44100.);
            self.completed = true;
        }
        let dirty = frame != self.frame;
        if dirty {
            self.file.video(frame, &mut self.pixels)?;
            self.frame = frame;
        }
        Ok((finished, dirty))
    }
    fn close(&mut self) -> Result<()> {
        if self.device.is_null() {
            return Ok(());
        }
        eprintln!(
            "Opening closed: played_samples={} completed={} video_windows=0",
            self.last_samples, self.completed
        );
        mm(unsafe { waveOutReset(self.device) }, "reset")?;
        for b in &mut self.buffers {
            b.queued = false;
            if b.prepared {
                mm(
                    unsafe {
                        waveOutUnprepareHeader(
                            self.device,
                            &mut b.header.0,
                            size_of::<WAVEHDR>() as u32,
                        )
                    },
                    "unprepare",
                )?;
                b.prepared = false;
            }
        }
        mm(unsafe { waveOutClose(self.device) }, "close")?;
        self.device = std::ptr::null_mut();
        Ok(())
    }
}
impl Drop for Playback {
    fn drop(&mut self) {
        if self.close().is_err() {
            // A driver that refuses RESET must retain its pinned buffers; never free leased data.
            for b in self.buffers.drain(..) {
                let _ = Box::leak(b.header);
                let _ = Box::leak(b.bytes);
            }
        }
    }
}
#[derive(Default)]
pub(super) struct Movie {
    playback: Option<Playback>,
}
impl Movie {
    pub fn start(&mut self, path: &Path, volume: u8) -> Result<()> {
        self.close()?;
        self.playback = Some(Playback::new(path, volume)?);
        Ok(())
    }
    pub fn pixels(&self) -> Result<&[u8]> {
        Ok(&self.playback.as_ref().ok_or("Movie missing")?.pixels)
    }
    pub fn play(&mut self) -> Result<()> {
        self.playback.as_mut().ok_or("Movie missing")?.play()
    }
    pub fn update(&mut self) -> Result<(bool, bool)> {
        self.playback.as_mut().ok_or("Movie missing")?.update()
    }
    pub fn close(&mut self) -> Result<()> {
        if let Some(mut p) = self.playback.take() {
            p.close()?;
        }
        Ok(())
    }
}
