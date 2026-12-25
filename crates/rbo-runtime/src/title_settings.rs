//! Native title extension. Only the verified title AOT blocks call these hooks.
use super::{Machine, Result};

const CURSOR: u32 = 0x26aae3c;
const ALPHA: u32 = 0x26aae10;
const FONT_WIDTH: u32 = 0x26aae18;
const FONT_HEIGHT: u32 = 0x26aae1c;
const SETTINGS: u32 = 3;
const LABELS: [&[u8]; 4] = [b"Online", b"Host Game", b"Join Game", b"Back to Title"];
pub(super) const HOST_PROBE: u32 = 0xffffffd0;
pub(super) const JOIN_PROBE: u32 = 0xffffffd4;
// Shift-JIS for the Japanese Online label,
// followed by a full-width space. The English text uses the same font atlas.
const SETTINGS_PREFIX: &[u8] = &[0x83, 0x49, 0x83, 0x93, 0x83, 0x89, 0x83, 0x43, 0x83, 0x93, 0x81, 0x40];
const RASTER_STACK: u32 = 256;

#[derive(Clone, Default)]
pub(super) struct State {
    enabled: bool,
    page: bool,
    extra_quad: usize,
    online_cursor: usize,
    rasterizing_labels: bool,
}

fn append_full_width(text: &mut Vec<u8>, label: &[u8]) {
    for &letter in label {
        let code: u16 = match letter {
            b'A'..=b'Z' => 0x8260 + u16::from(letter - b'A'),
            b'a'..=b'z' => 0x8281 + u16::from(letter - b'a'),
            _ => 0x8140,
        };
        text.extend_from_slice(&code.to_be_bytes());
    }
}

impl Machine {
    /// Consume a synchronized lobby's start authorization at the suspended
    /// Host/Join confirmation. Enter the original Start Game case, including
    /// its fade, state changes and subsequent scene dispatcher. No synthetic
    /// scene number or direct tavern initialization is written here.
    #[cfg(feature = "online-experiment")]
    pub fn complete_online_tavern(&mut self, pending: super::PendingService,
        _permit: crate::online::connection::TavernStartPermit) -> Result<()> {
        if !matches!(&pending.request, crate::Request::OnlineProbe { .. })
            || !matches!(self.pc, HOST_PROBE | JOIN_PROBE)
            || self.memory.read32(self.regs[4])? != 0x46c13b
            || !self.title_settings.page {
            return Err("Online Start is outside the suspended title confirmation".into());
        }
        self.complete_service(pending, crate::services::Reply::value(1))?;
        self.title_settings.page = false;
        self.pc = 0x46c0c1;
        Ok(())
    }
    /// Reset only the reviewed original initialization and title selection
    /// values, before entering the original Start Game branch.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn initialize_online_title_seed(&mut self, clock: crate::threads::rollback::ClockOrigin, startup_time: u32) -> Result<()> {
        if !matches!(self.pc, HOST_PROBE | JOIN_PROBE) || !self.title_settings.page {
            return Err("Online seed reset requires the suspended title confirmation".into());
        }
        // 0045F540: clock-mixed seed; 00438894..004388B0 initializes
        // three streams using two calls and 0045F590 stores both copies.
        let seed = clock.milliseconds;
        let mut value = 0u32;
        let mut next_seed = || {
            let mixed = value.wrapping_mul(273).wrapping_sub(seed.wrapping_mul(273));
            let high = ((u64::from(mixed) * 0xa41a41a5) >> 32) as u32;
            value = (((mixed - high) >> 1).wrapping_add(high) >> 5) & 0xffff;
            value
        };
        let mut streams = [0; 3];
        for stream in &mut streams {
            *stream = (next_seed() << 16) | next_seed();
        }
        for (address, word) in [(0x269ea78, value), (0x269ea7c, 0), (0x269eab8, 0),
            (CURSOR, 0), (0x26aae68, 0),
            // 0046B470 resets the independent title scroll counters.
            // 0046B490(120) then selects its two-tick divisor.
            (0x26aae08, 0), (0x26aae0c, 0), (0x26aae2c, 0), (0x26aae6c, 2)] {
            self.memory.write32(address, word)?;
        }
        for (slot, word) in streams.into_iter().enumerate() {
            self.memory.write32(0x269ea84 + slot as u32 * 4, word)?;
            self.memory.write32(0x269ea90 + slot as u32 * 4, word)?;
        }
        // 00410F90 and 00411030 record the most recent 180 renderer
        // counts, ring positions and peaks. Start a new statistics epoch
        // instead of retaining samples from an independently drawn title.
        // 0040D320 toggles the vertex-array selector at 00808CC0 once
        // per completed render array. Start with the same parity on both peers.
        self.memory.write(0x80c398, &[0; 180 * 4])?;
        self.memory.write(0x80c894, &[0; 180 * 4])?;
        for address in [0x809e50, 0xa334dc, 0xa334e0, 0xa334e4, 0xa3457c, 0x808cc0] {
            self.memory.write32(address, 0)?;
        }
        // 0046DBB0 stores a wall-clock CRT startup timestamp at 00493070.
        // 0046C460 stores the last GetLocalTime result in a SYSTEMTIME.
        self.memory.write32(0x493070, startup_time)?;
        let local: Vec<u8> = clock.local_calendar.into_iter().flat_map(u16::to_le_bytes).collect();
        self.memory.write(0x26aafd8, &local)?;
        // 0046DAC0 consumes the last MSG (28 bytes) only when PeekMessage
        // succeeds. The synchronized service has no pending local messages.
        self.memory.write(0x26ab020, &[0; 28])?;
        // 0046DF56--0046E0A9 store local mouse coordinates and button events.
        // The original controller masks are supplied separately each tick.
        self.memory.write(0x26ad118, &[0; 11])?;
        // 0045E920 initializes each physical-controller history using
        // 0045E8E0 (448 zero bytes) and a -1 terminal sentinel. The three
        // local binding headers stay intact; source_input_poll supplies the
        // synchronized masks, so old physical samples must not survive.
        for slot in 0..3 {
            let record = 0xae30a0 + slot * 0x1d4;
            self.memory.write(record + 0x10, &[0; 448])?;
            self.memory.write32(record + 0x1d0, u32::MAX)?;
        }
        self.reset_online_physical_input_samples()?;
        // Remove pre-session released bytes before the original transition
        // can reuse the storage for a new allocation.
        self.memory.clear_released_at_online_start()?;
        self.clear_online_heap_padding()?;
        // The completed intro owns 00494048..004940A3, including its
        // three 24-byte fade objects (00401DD0) and countdown. All direct
        // references are inside the original intro routines 00401DD0..00402C47.
        // It will be initialized again if the intro is ever entered.
        self.memory.write(0x494048, &[0; 0x5c])?;
        // 004387A0 caches desktop coordinates.
        self.memory.write(0x4940b8, &[0; 8])?;
        // 00412F9D and 0045FC60 capture QPC origins. The 60-Hz auxiliary
        // timer is initialized with its own original period and a zero
        // fractional carry (0045F770); keep those settings.
        self.memory.write(0xa3c2b8, &clock.counter.to_le_bytes())?;
        // Last physical presentation timestamp (00413CC9 / 00413D8D).
        // Rebase both original timing paths to the agreed virtual epoch.
        self.memory.write(0xa3c290, &clock.counter.to_le_bytes())?;
        self.memory.write32(0xa3cb4c, clock.media_milliseconds)?;
        // 0045FC60 writes the auxiliary elapsed sample at timer + 8,
        // independently of the periodic origin at timer + 24.
        if self.memory.read32(0x2686ca8)? == 1 {
            self.memory.write(0x2686cb0, &clock.counter.to_le_bytes())?;
            self.memory.write(0x2686cc0, &clock.counter.to_le_bytes())?;
            self.memory.write32(0x2686cdc, 0)?;
        } else {
            self.memory.write32(0x2686cb0, clock.media_milliseconds)?;
        }
        // 0045F700 and 0045F930 retain transient QPC samples.
        self.memory.write(0x269ea70, &clock.counter.to_le_bytes())?;
        self.memory.write(0x269eaa0, &clock.counter.to_le_bytes())?;
        // 00471426 caches a timezone result keyed by UTC calendar fields.
        // Adopt the host's reviewed CRT daylight result and full key so
        // stale local cache entries cannot affect the shared time lookup.
        let utc: Vec<u8> = clock.utc_calendar.into_iter().flat_map(u16::to_le_bytes).collect();
        self.memory.write32(0x26ad190, clock.timezone_status as u32)?;
        self.memory.write(0x26ad198, &utc)?;
        Ok(())
    }

    /// Physical wrappers are bypassed by synchronized source polling.
    /// Preserve their handles, vtables, buffer pointers and sizes.
    #[cfg(feature = "online-experiment")]
    fn reset_online_physical_input_samples(&mut self) -> Result<()> {
        // 00416600 allocates 257 keyboard bytes; 00416360 retains its
        // pointer at +20 in the keyboard wrapper. 00416740/00416770 retain
        // accumulated mouse coordinates and client/desktop positions.
        // Neither physical device is polled by synchronized source ticks.
        let keyboard = self.memory.read32(0xd7c00c)?;
        if keyboard != 0 {
            if self.memory.read32(keyboard)? != 0x47a2c8 {
                return Err("Unexpected physical keyboard wrapper".into());
            }
            let keys = self.memory.read32(keyboard + 0x20)?;
            if self.active_allocations.get(&keys) != Some(&257) {
                return Err("Unexpected physical keyboard buffer".into());
            }
            self.memory.write(keys, &[0; 257])?;
            // 004162B0 initializes the two local acquisition/mouse-mode
            // fields; 00416420 updates acquisition in response to local focus.
            self.memory.write(keyboard + 0x28, &[0; 8])?;
        }
        let mouse = self.memory.read32(0xd7c010)?;
        if mouse != 0 {
            if self.active_allocations.get(&mouse) != Some(&80) || self.memory.read32(mouse)? != 0x47a2d0 {
                return Err("Unexpected physical mouse wrapper".into());
            }
            self.memory.write(mouse + 0x28, &[0; 16])?;
            self.memory.write(mouse + 0x40, &[0; 16])?;
            let sample = self.memory.read32(mouse + 0x20)?;
            if sample != 0 && self.active_allocations.get(&sample) == Some(&20) {
                self.memory.write(sample, &[0; 20])?;
            }
        }
        Ok(())
    }

    /// Adopt the reviewed source SystemData words for the shared session.
    /// The native profile remains separate. This is allowed only while the
    /// title continuation is suspended, before the tavern is initialized.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn apply_online_character_system(&mut self, words: [u32; 12]) -> Result<()> {
        if !matches!(self.pc, HOST_PROBE | JOIN_PROBE) || !self.title_settings.page {
            return Err("Online character system requires the suspended title".into());
        }
        if words[..3].iter().any(|&slot| slot >= 15) {
            return Err("Invalid agreed character system configuration".into());
        }
        for (index, word) in words.into_iter().enumerate() {
            self.memory.write32(0xae2ed8 + index as u32 * 4, word)?;
        }
        Ok(())
    }

    /// The title background filename is generated by 00430290 and consumed
    /// by 0046B510 when the title is initialized. At the tavern boundary the
    /// old background is gone; clear its scratch path and local input samples.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn clear_online_title_local_state(&mut self) -> Result<()> {
        if self.title_settings.enabled {
            self.memory.write(0xae36e4, &[0; 260])?;
            // The last departing title draw must not retain local device samples.
            self.reset_online_physical_input_samples()?;
        }
        Ok(())
    }

    #[doc(hidden)]
    pub fn title_settings_hook(&mut self, pc: u32) -> Result<Option<u32>> {
        if !self.live_diagnostics {
            return Ok(None);
        }
        if pc == 0x46ba09 {
            let width = self.memory.read32(FONT_WIDTH)?;
            let height = self.memory.read32(FONT_HEIGHT)?;
            let enabled = (13..=1024).contains(&width)
                && width % 13 == 0 && (1..=64).contains(&height)
                && self.regs[3] == height.next_power_of_two();
            self.title_settings = State { enabled, ..State::default() };
            if enabled {
                // Keep the first row and its original screen dimensions.
                self.regs[3] *= 8;
            }
        }
        if !self.title_settings.enabled {
            return Ok(None);
        }

        match pc {
            0x46ba89 => {
                let sp = self.regs[4];
                let text_address = self.memory.read32(sp + 20)?;
                let length = self.memory.read32(sp + 24)? as usize;
                if length != 26 {
                    return Err("Unexpected original title version string size".into());
                }
                let mut text = self.memory.read(text_address, length)?.to_vec();
                for (index, label) in LABELS.into_iter().enumerate() {
                    text.extend_from_slice(b"\r\n");
                    if index == 0 {
                        text.extend_from_slice(SETTINGS_PREFIX);
                    }
                    append_full_width(&mut text, label);
                }
                if text.len() + 52 > RASTER_STACK as usize { return Err("Title labels exceed reserved stack".into()); }
                let new_sp = sp.checked_sub(RASTER_STACK).ok_or("Title raster stack underflow")?;
                let args = self.memory.read(sp, 52)?.to_vec();
                self.memory.write(new_sp, &args)?;
                self.memory.write(new_sp + 52, &text)?;
                self.memory.write32(new_sp + 20, new_sp + 52)?;
                self.memory.write32(new_sp + 24, text.len() as u32)?;
                self.regs[4] = new_sp;
                self.title_settings.rasterizing_labels = true;
            }
            0x40ec1b if self.title_settings.rasterizing_labels => self.bake_label_sprites()?,
            0x46ba8e => {
                self.title_settings.rasterizing_labels = false;
                self.regs[4] += RASTER_STACK;
            }
            0x46bd29 if self.title_settings.extra_quad != 0 => self.position_settings_quad()?,
            0x46bd4a => {
                let count = if self.title_settings.page { 3 } else { 1 };
                if self.title_settings.extra_quad < count {
                    self.title_settings.extra_quad += 1;
                    // The footer cleanup also pops two arguments from the background command.
                    self.regs[4] = self.regs[4].checked_sub(8)
                        .ok_or("Title label stack underflow")?;
                    return Ok(Some(0x46bc84));
                }
                self.title_settings.extra_quad = 0;
            }
            0x46becb if self.title_settings.page => return Ok(Some(0x46c021)),
            0x46bf47 if self.regs[6] == 2 => {
                // The original third row is Exit. Make room for Online.
                self.regs[0] += self.memory.read32(0x49273c)? + 8;
            }
            0x46c046 => {
                let current = self.memory.read32(CURSOR)?;
                let direction = self.memory.read32(self.regs[4] + 8)? as i32;
                let order = [0, 1, SETTINGS, 2];
                if let Some(index) = order.iter().position(|&entry| entry == current) {
                    self.regs[2] = if self.title_settings.page {
                        self.title_settings.online_cursor = (self.title_settings.online_cursor as i32 + direction).rem_euclid(3) as usize;
                        SETTINGS
                    } else {
                        order[(index as i32 + direction).rem_euclid(4) as usize]
                    };
                    return Ok(Some(0x46c074));
                }
            }
            0x46c0a5 if self.memory.read32(CURSOR)? == SETTINGS => {
                if !self.title_settings.page {
                    self.title_settings.online_cursor = 0;
                    self.title_settings.page = true;
                } else {
                    match self.title_settings.online_cursor {
                        0 | 1 => {
                            // Synthetic host service returns to the original
                            // title confirmation epilogue with a balanced stack.
                            self.push32(0x46c13b)?;
                            return Ok(Some(if self.title_settings.online_cursor == 0 { HOST_PROBE } else { JOIN_PROBE }));
                        }
                        _ => self.title_settings.page = false,
                    }
                }
                return Ok(Some(0x46c13b));
            }
            0x46c175 if self.title_settings.page => return Ok(Some(0x46c179)),
            _ => {}
        }
        Ok(None)
    }

    // The game's font routine leaves DDSURFACEDESC2 at SP+0xa4 until Unlock.
    // Bake the outline into the writable texture so each menu label is one sprite.
    fn bake_label_sprites(&mut self) -> Result<()> {
        let stack = self.regs[4];
        if self.memory.read32(stack + 0x940)? != self.memory.read32(0x26aae24)? {
            return Ok(());
        }
        let desc = stack + 0xa4;
        let height = self.memory.read32(FONT_HEIGHT)? as usize;
        let width = self.memory.read32(FONT_WIDTH)? as usize;
        let texture_width = self.memory.read32(desc + 12)? as usize;
        let texture_height = self.memory.read32(desc + 8)? as usize;
        let pitch = self.memory.read32(desc + 16)? as usize;
        let address = self.memory.read32(desc + 36)?;
        let format = self.memory.read32(desc + 84)?;
        let masks = [88, 92, 96, 100].map(|offset| self.memory.read32(desc + offset));
        let [red, green, blue, alpha] = masks;
        let masks = [red?, green?, blue?, alpha?];
        if !matches!(format, 16 | 32) || masks.contains(&0) || width > texture_width
            || height * (LABELS.len() + 1) > texture_height || pitch < texture_width * (format as usize / 8)
            || pitch > 8192
        {
            return Ok(());
        }
        let bytes_per_pixel = format as usize / 8;
        for (index, label) in LABELS.iter().enumerate() {
            let row = index + 1;
            let cells = label.len() + if index == 0 { SETTINGS_PREFIX.len() / 2 } else { 0 };
            let address = address + (row * height * pitch) as u32;
            let mut pixels = self.memory.read(address, height * pitch)?.to_vec();
            let label_width = width * cells / 13;
            let english_start = if row == 1 { width * (SETTINGS_PREFIX.len() / 2) / 13 } else { 0 };
            align_english_baseline(&mut pixels, english_start, label_width, height, pitch, bytes_per_pixel);
            bake_label_outline(&mut pixels, label_width, height, pitch, bytes_per_pixel, masks);
            self.memory.write(address, &pixels)?;
        }
        Ok(())
    }

    fn position_settings_quad(&mut self) -> Result<()> {
        let vertices = self.regs[6];
        let page = self.title_settings.page;
        let (row, y, cells) = if page {
            let item = self.title_settings.extra_quad;
            ((item + 1) as f32, 248.0 + (item - 1) as f32 * 40.0, LABELS[item].len())
        } else {
            (1.0, 328.0, LABELS[0].len() + SETTINGS_PREFIX.len() / 2)
        };
        let width_fraction = cells as f32 / 13.0;
        let width = self.memory.read32(FONT_WIDTH)? as f32 * width_fraction * 0.76;
        let height = self.memory.read32(FONT_HEIGHT)? as f32 * 1.30;
        let rows = 1.0;
        let u0 = f32::from_bits(self.memory.read32(vertices + 0x18)?);
        let u1 = f32::from_bits(self.memory.read32(vertices + 0x38)?);
        let v0 = f32::from_bits(self.memory.read32(vertices + 0x1c)?);
        let v1 = f32::from_bits(self.memory.read32(vertices + 0x5c)?);
        let selected = if page { self.title_settings.online_cursor + 1 == self.title_settings.extra_quad } else { self.memory.read32(CURSOR)? == SETTINGS };
        let alpha = self.memory.read32(ALPHA)?;
        let diffuse = if selected { (alpha << 24) | 0xffffff }
            else { ((alpha * 4 / 5) << 24) | 0x989898 };
        for vertex in 0..4 {
            let right = vertex & 1 != 0;
            let bottom = vertex & 2 != 0;
            let edge = if right { width / 2.0 } else { -width / 2.0 };
            // The menu lettering leans right by roughly a quarter of its height.
            let slant = if bottom { -height * 0.13 } else { height * 0.13 };
            let x = 320.0 + edge + slant;
            let y = y + if bottom { height } else { 0.0 };
            let u = if right { u0 + (u1 - u0) * width_fraction } else { u0 };
            let v = v0 + (v1 - v0) * if bottom { row + rows } else { row };
            let base = vertices + vertex * 0x20;
            self.memory.write32(base, x.to_bits())?;
            self.memory.write32(base + 4, y.to_bits())?;
            self.memory.write32(base + 0x10, diffuse)?;
            self.memory.write32(base + 0x18, u.to_bits())?;
            self.memory.write32(base + 0x1c, v.to_bits())?;
        }
        Ok(())
    }
}

// Title artwork pairs full-height Japanese glyphs with shorter English text
// along the same baseline. Keep the Japanese pixels in the source row intact.
fn align_english_baseline(pixels: &mut [u8], start: usize, end: usize, height: usize,
                          pitch: usize, bytes_per_pixel: usize) {
    let source = pixels.to_vec();
    let ink_height = (height * 3 / 4).max(1);
    let inset = height - ink_height;
    let columns = start * bytes_per_pixel..end * bytes_per_pixel;
    for y in 0..height {
        let row = &mut pixels[y * pitch..(y + 1) * pitch];
        if y < inset {
            row[columns.clone()].fill(0);
        } else {
            let source_y = ((2 * (y - inset) + 1) * height) / (2 * ink_height);
            let source_y = source_y.min(height - 1);
            let source_row = &source[source_y * pitch..(source_y + 1) * pitch];
            row[columns.clone()].copy_from_slice(&source_row[columns.clone()]);
        }
    }
}

fn bake_label_outline(pixels: &mut [u8], width: usize, height: usize, pitch: usize,
                      bytes_per_pixel: usize, masks: [u32; 4]) {
    let alpha = masks[3];
    let coverage: Vec<bool> = (0..height).flat_map(|y| {
        pixels[y * pitch..y * pitch + width * bytes_per_pixel]
            .chunks_exact(bytes_per_pixel)
            .map(|bytes| {
                let mut word = [0; 4];
                word[..bytes_per_pixel].copy_from_slice(bytes);
                u32::from_le_bytes(word) & alpha != 0
            })
    }).collect();
    let encode = |rgb: [u32; 3]| -> [u8; 4] {
        let mut packed = alpha;
        for (component, mask) in rgb.into_iter().zip(masks) {
            let shift = mask.trailing_zeros();
            let channel = (u64::from(mask >> shift) * u64::from(component) + 127) / 255;
            packed |= (channel as u32) << shift;
        }
        packed.to_le_bytes()
    };
    let fill = encode([232, 236, 255]);
    let outline = encode([14, 18, 60]);
    for y in 0..height {
        for x in 0..width {
            let color = if coverage[y * width + x] {
                fill
            } else if (y.saturating_sub(2)..=(y + 2).min(height - 1)).any(|row|
                (x.saturating_sub(2)..=(x + 2).min(width - 1)).any(|column|
                    row.abs_diff(y).pow(2) + column.abs_diff(x).pow(2) <= 4
                    && coverage[row * width + column]))
            {
                outline
            } else {
                continue;
            };
            let offset = y * pitch + x * bytes_per_pixel;
            pixels[offset..offset + bytes_per_pixel].copy_from_slice(&color[..bytes_per_pixel]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{Memory, Permission};

    #[test]
    fn sprite_outline_preserves_transparency_and_pitch_padding() {
        let mut pixels = vec![0; 7 * 32];
        let center = 3 * 32 + 3 * 4;
        pixels[center..center + 4].copy_from_slice(&[255; 4]);
        bake_label_outline(&mut pixels, 7, 7, 32, 4, [0xff0000, 0xff00, 0xff, 0xff000000]);
        assert_eq!(&pixels[center..center + 4], &[255, 236, 232, 255]);
        assert_eq!(&pixels[center - 8..center - 4], &[60, 18, 14, 255]);
        assert_eq!(&pixels[..4], &[0; 4]);
        assert!(pixels.chunks_exact(32).all(|row| row[28..] == [0; 4]));
    }

    #[cfg(feature = "online-experiment")]
    #[test]
    fn agreed_online_start_enters_original_start_case_with_balanced_stack() -> Result<()> {
        use crate::machine::{Flow, Suspension};
        fn dispatch(machine: &mut Machine) -> Result<Flow> {
            Ok(Flow::Jump(machine.title_settings_hook(machine.pc)?.ok_or("Expected online confirmation")?))
        }
        let mut memory = Memory::default();
        memory.map(ALPHA - 8, 0x88, Permission::ReadWrite, "title state", &[])?;
        let mut machine = Machine::from_image(memory, vec![], b"", false)?;
        machine.enable_live_diagnostics();
        machine.memory.write32(FONT_WIDTH, 13 * 16)?;
        machine.memory.write32(FONT_HEIGHT, 16)?;
        machine.regs[3] = 16;
        machine.title_settings_hook(0x46ba09)?;
        machine.memory.write32(CURSOR, SETTINGS)?;
        machine.title_settings_hook(0x46c0a5)?;
        let stack = machine.regs[4];
        machine.pc = 0x46c0a5;
        let Suspension::Service(pending) = machine.advance(dispatch, 0x46c13b)? else {
            return Err("Online confirmation did not suspend".into());
        };
        machine.memory.map(0x269ea70, 0x4c, Permission::ReadWrite, "reviewed RNG and QPC scratch", &[])?;
        let seed = 1234u32;
        for address in [0x80c398, 0x80c894] {
            machine.memory.map(address, 720, Permission::ReadWrite, "render history", &[0xff; 720])?;
        }
        for address in [0x809e50, 0xa334dc, 0xa334e0, 0xa334e4, 0xa3457c, 0x808cc0] {
            machine.memory.map(address, 4, Permission::ReadWrite, "render history counter", &[0xff; 4])?;
        }
        let calendar = [2026, 12, 1, 21, 0, 0, 12, 345];
        machine.memory.map(0x493070, 4, Permission::ReadWrite, "startup timestamp", &[0xff; 4])?;
        machine.memory.map(0x26aafd8, 16, Permission::ReadWrite, "local time", &[0xff; 16])?;
        machine.memory.map(0x26ab020, 28, Permission::ReadWrite, "window message", &[0xff; 28])?;
        machine.memory.map(0x26ad118, 11, Permission::ReadWrite, "mouse", &[0xff; 11])?;
        let mut cached: Vec<u8> = calendar.into_iter().flat_map(u16::to_le_bytes).collect();
        cached[12..].fill(0);
        machine.memory.map(0x26ad198, 16, Permission::ReadWrite, "timezone cache", &cached)?;
        for (address, size) in [(0xae30a0, 3 * 0x1d4), (0x494048, 0x5c), (0x4940b8, 8),
            (0xa3c2b8, 8), (0xa3c290, 8), (0xa3cb4c, 4), (0x2686ca8, 56), (0x26ad190, 4)] {
            machine.memory.map(address, size, Permission::ReadWrite, "online handoff", &[0xff; 1404][..size as usize])?;
        }
        machine.memory.map(0xd7c00c, 8, Permission::ReadWrite, "physical device pointers", &[])?;
        machine.memory.map(0xae36e4, 260, Permission::ReadWrite, "title background path", &[0xff; 260])?;
        let keyboard = machine.allocate(64)?;
        let keys = machine.allocate(257)?;
        let mouse = machine.allocate(80)?;
        let mouse_sample = machine.allocate(20)?;
        machine.memory.write32(0xd7c00c, keyboard)?;
        machine.memory.write32(0xd7c010, mouse)?;
        machine.memory.write32(keyboard, 0x47a2c8)?;
        machine.memory.write32(keyboard + 0x20, keys)?;
        machine.memory.write(keyboard + 0x28, &[0x55; 8])?;
        machine.memory.write(keys, &[0x80; 257])?;
        machine.memory.write32(mouse, 0x47a2d0)?;
        machine.memory.write32(mouse + 0x20, mouse_sample)?;
        machine.memory.write(mouse + 0x28, &[0x55; 40])?;
        machine.memory.write(mouse_sample, &[0x55; 20])?;
        machine.memory.write32(0x2686ca8, 1)?;
        let clock = crate::threads::rollback::ClockOrigin {
            milliseconds: seed, media_milliseconds: 9012, counter: 5678, local_calendar: calendar, utc_calendar: calendar,
            timezone_status: 1, ..Default::default()
        };
        machine.initialize_online_title_seed(clock, 123)?;
        machine.memory.map(0xae2ed8, 48, Permission::ReadWrite, "system data", &[0xff;48])?;
        let agreed_system = [14, 4, 0, 1, 0, 1, 0, 1, 1, 0, 1, 0];
        machine.apply_online_character_system(agreed_system)?;
        for (index, word) in agreed_system.into_iter().enumerate() {
            assert_eq!(machine.memory.read32(0xae2ed8 + index as u32 * 4)?, word);
        }
        assert!(machine.apply_online_character_system([15;12]).is_err());
        assert_eq!(machine.memory.read(keys, 257)?, &[0; 257]);
        assert_eq!(machine.memory.read(keyboard + 0x28, 8)?, &[0; 8]);
        assert_eq!(machine.memory.read(mouse + 0x28, 16)?, &[0; 16]);
        assert_eq!(machine.memory.read(mouse + 0x38, 8)?, &[0x55; 8]);
        assert_eq!(machine.memory.read(mouse + 0x40, 16)?, &[0; 16]);
        assert_eq!(machine.memory.read(mouse_sample, 20)?, &[0; 20]);
        machine.memory.write(keyboard + 0x28, &[0x55;8])?;
        machine.memory.write(mouse_sample, &[0x55;20])?;
        machine.clear_online_title_local_state()?;
        assert_eq!(machine.memory.read(keyboard + 0x28, 8)?, &[0;8]);
        assert_eq!(machine.memory.read(mouse_sample, 20)?, &[0;20]);
        assert_eq!(machine.memory.read(0xae36e4, 260)?, &[0; 260]);
        assert_eq!(machine.memory.read32(0xae30a0)?, u32::MAX);
        assert_eq!(machine.memory.read(0xae30b0, 448)?, &[0; 448]);
        assert_eq!(machine.memory.read32(0xae30a0 + 0x1d0)?, u32::MAX);
        assert_eq!(machine.memory.read(0x494048, 0x5c)?, &[0; 0x5c]);
        assert_eq!(machine.memory.read32(0xa3c290)?, 5678);
        assert_eq!(machine.memory.read32(0xa3cb4c)?, 9012);
        assert_eq!(machine.memory.read32(0x2686cb0)?, 5678);
        assert_eq!(machine.memory.read32(0x2686cc0)?, 5678);
        assert_eq!(machine.memory.read32(0x269ea70)?, 5678);
        assert_eq!(machine.memory.read32(0x269eaa0)?, 5678);
        assert_eq!(machine.memory.read32(0x26ad190)?, 1);
        assert_eq!(machine.memory.read32(0x493070)?, 123);
        assert_eq!(machine.memory.read(0x80c398, 720)?, &[0; 720]);
        assert_eq!(machine.memory.read(0x80c894, 720)?, &[0; 720]);
        assert_eq!(machine.memory.read32(0xa3457c)?, 0);
        assert_eq!(machine.memory.read32(0x808cc0)?, 0);
        assert_eq!(machine.memory.read(0x26ab020, 28)?, &[0; 28]);
        assert_eq!(machine.memory.read(0x26ad118, 11)?, &[0; 11]);
        assert_eq!(machine.memory.read32(0x26ad1a4)?, (345 << 16) | 12);
        for address in [0x26aae08, 0x26aae0c, 0x26aae2c] {
            assert_eq!(machine.memory.read32(address)?, 0);
        }
        assert_eq!(machine.memory.read32(0x26aae6c)?, 2);
        let mut expected = 0u32;
        for slot in 0..3u32 {
            expected = (expected.wrapping_mul(273).wrapping_sub(seed.wrapping_mul(273)) / 39) & 0xffff;
            let high = expected;
            expected = (expected.wrapping_mul(273).wrapping_sub(seed.wrapping_mul(273)) / 39) & 0xffff;
            let value = high << 16 | expected;
            assert_eq!(machine.memory.read32(0x269ea84 + slot * 4)?, value);
            assert_eq!(machine.memory.read32(0x269ea90 + slot * 4)?, value);
        }
        assert_eq!(machine.memory.read32(0x269ea78)?, expected);
        machine.complete_online_tavern(pending, crate::online::connection::TavernStartPermit::fixture())?;
        assert_eq!((machine.pc, machine.regs[4]), (0x46c0c1, stack));
        assert!(!machine.title_settings.page);
        Ok(())
    }

    #[test]
    fn online_confirmation_suspends_and_resumes_original_title_frame() -> Result<()> {
        use crate::machine::{Flow, Suspension};
        fn dispatch(machine: &mut Machine) -> Result<Flow> {
            let target = machine.title_settings_hook(machine.pc)?.ok_or("Expected online confirmation")?;
            Ok(Flow::Jump(target))
        }
        let mut memory = Memory::default();
        memory.map(ALPHA, 0x40, Permission::ReadWrite, "title state", &[])?;
        let mut machine = Machine::from_image(memory, vec![], b"", false)?;
        machine.enable_live_diagnostics();
        machine.memory.write32(FONT_WIDTH, 13 * 16)?;
        machine.memory.write32(FONT_HEIGHT, 16)?;
        machine.regs[3] = 16;
        machine.title_settings_hook(0x46ba09)?;
        machine.memory.write32(CURSOR, SETTINGS)?;
        machine.title_settings_hook(0x46c0a5)?;
        let stack = machine.regs[4];
        machine.pc = 0x46c0a5;
        let Suspension::Service(pending) = machine.advance(dispatch, 0x46c13b)? else {
            return Err("Online confirmation did not yield a host service".into());
        };
        assert!(matches!(&pending.request, crate::Request::OnlineProbe { hosting: true }));
        machine.complete_service(pending, crate::services::Reply::value(1))?;
        assert_eq!((machine.pc, machine.regs[4]), (0x46c13b, stack));
        Ok(())
    }

    #[test]
    fn settings_between_ranking_and_exit_and_confirm_returns_to_title() -> Result<()> {
        let mut memory = Memory::default();
        memory.map(ALPHA, 0x40, Permission::ReadWrite, "title state", &[])?;
        let mut machine = Machine::from_image(memory, vec![], b"", false)?;
        machine.enable_live_diagnostics();
        machine.memory.write32(FONT_WIDTH, 13 * 16)?;
        machine.memory.write32(FONT_HEIGHT, 16)?;
        machine.regs[3] = 16;
        machine.title_settings_hook(0x46ba09)?;
        assert_eq!(machine.regs[3], 128);

        // 0046BD47 has just performed the original 0x40-byte cleanup.
        let original_stack = machine.regs[4];
        assert_eq!(machine.title_settings_hook(0x46bd4a)?, Some(0x46bc84));
        assert_eq!(machine.regs[4], original_stack - 8);
        machine.regs[4] = machine.regs[4] - 0x38 + 0x40;
        assert_eq!(machine.title_settings_hook(0x46bd4a)?, None);
        assert_eq!(machine.regs[4], original_stack);

        let direction_arg = machine.regs[4] + 8;
        for (from, direction, to) in [(0, 1, 1), (1, 1, 3), (3, 1, 2), (2, 1, 0), (2, -1, 3)] {
            machine.memory.write32(CURSOR, from)?;
            machine.memory.write32(direction_arg, direction as u32)?;
            assert_eq!(machine.title_settings_hook(0x46c046)?, Some(0x46c074));
            assert_eq!(machine.regs[2], to);
        }

        machine.memory.write32(CURSOR, SETTINGS)?;
        assert_eq!(machine.title_settings_hook(0x46c0a5)?, Some(0x46c13b));
        assert_eq!(machine.title_settings_hook(0x46becb)?, Some(0x46c021));
        // Host Game is the default selection. Its return address is balanced.
        let stack = machine.regs[4];
        assert_eq!(machine.title_settings_hook(0x46c0a5)?, Some(HOST_PROBE));
        assert_eq!(machine.pop32()?, 0x46c13b);
        assert_eq!(machine.regs[4], stack);
        machine.memory.write32(direction_arg, 1)?;
        assert_eq!(machine.title_settings_hook(0x46c046)?, Some(0x46c074));
        assert_eq!(machine.regs[2], SETTINGS);
        assert_eq!(machine.title_settings_hook(0x46c0a5)?, Some(JOIN_PROBE));
        assert_eq!(machine.pop32()?, 0x46c13b);
        assert_eq!(machine.title_settings_hook(0x46c046)?, Some(0x46c074));
        // Page renders three additional quads and restores the stack.
        for _ in 0..3 {
            assert_eq!(machine.title_settings_hook(0x46bd4a)?, Some(0x46bc84));
            machine.regs[4] = machine.regs[4] - 0x38 + 0x40;
        }
        assert_eq!(machine.title_settings_hook(0x46bd4a)?, None);
        assert_eq!(machine.regs[4], stack);
        assert_eq!(machine.title_settings_hook(0x46c0a5)?, Some(0x46c13b));
        assert_eq!(machine.title_settings_hook(0x46becb)?, None);
        Ok(())
    }
}
