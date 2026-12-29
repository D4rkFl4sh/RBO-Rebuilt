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
    label_widths: [usize; LABELS.len()],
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
        if pc == 0x40ec1b { self.style_player_bubble(); }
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
        if pc == 0x40ec1b && !self.title_settings.rasterizing_labels {
            // Opt-in font identification. Never record names or dialogue content.
            static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *TRACE.get_or_init(|| std::env::var("RBO_PROFILE_FONTS").as_deref() == Ok("1")) {
                let sp = self.regs[4];
                let read = |offset| self.memory.read32(sp + offset).ok();
                if let (Some(font), Some(caller), Some(table)) =
                    (read(0x96c), read(0x93c), self.memory.read32(0xd7bb64).ok())
                {
                    let names = ["MS_G24", "MS_G12", "DF_SOUW5_12", "DF_SOUW5_22W1200", "MS_G10"];
                    if let Some(slot) = (0..5).find(|i| self.memory.read32(table + i * 8).ok() == Some(font)) {
                        rbo_diagnostics::line(format_args!(
                            "RBO_FONT caller={caller:08x} slot={slot} font={} surface={:08x} x={} y={}",
                            names[slot as usize], read(0x940).unwrap_or_default(),
                            read(0x94c).unwrap_or_default(), read(0x950).unwrap_or_default()));
                    }
                }
            }
            self.localize_name_command()?;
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
                // Leave the third row for the bilingual Online label.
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
    fn localize_name_command(&mut self) -> Result<()> {
        let stack = self.regs[4];
        let text = self.memory.read32(stack + 0x954)?;
        let (original, label): (&[u8], &[u8]) = match text {
            0x4802a4 => (&[0x90, 0x69, 0x82, 0xde], b"Next"),
            0x4802b2 => (&[0x96, 0xdf, 0x82, 0xe9], b"Back"),
            0x4802c0 => (&[0x8d, 0xed, 0x8f, 0x9c], b"Del"),
            0x4802ea => (&[0x8f, 0x89, 0x8a, 0xfa, 0x89, 0xbb], b"Reset"),
            0x4802f8 => (&[0x8f, 0x49, 0x97, 0xb9], b"End"),
            _ => return Ok(()),
        };
        if std::env::var_os("RBO_GAME_LANGUAGE").as_deref() != Some(std::ffi::OsStr::new("english-wip"))
            || self.memory.read(text, original.len())? != original
        {
            return Ok(());
        }
        let desc = stack + 0xa4;
        let x = self.memory.read32(stack + 0x94c)? as usize;
        let y = self.memory.read32(stack + 0x950)? as usize;
        let width = self.memory.read32(desc + 12)? as usize;
        let height = self.memory.read32(desc + 8)? as usize;
        let pitch = self.memory.read32(desc + 16)? as usize;
        let pixels = self.memory.read32(desc + 36)?;
        let bits = self.memory.read32(desc + 84)?;
        // 004043A0 has already rasterized A-Z and a-z on this same surface.
        // Copy native pixels as-is so the keyboard draw applies BS's outline once.
        let bytes = bits as usize / 8;
        const SLOT: usize = 52; // every command owns two 26px columns
        if !matches!(bits, 16 | 32) || y != 26 * 12 || width < 364 || x + SLOT > width
            || y + 12 > height || pitch < width * bytes || pitch > 8192 {
            return Ok(());
        }
        let alpha = self.memory.read32(desc + 100)?;
        if alpha == 0 { return Ok(()) }
        let mut rows = [[0u8; SLOT * 4]; 12];
        let mut pen = 0;
        for &letter in label {
            let index = usize::from(letter.to_ascii_uppercase() - b'A');
            let sx = index % 14 * 26;
            let sy = (index / 14 + if letter.is_ascii_lowercase() { 2 } else { 0 }) * 12;
            let glyph = self.memory.read(pixels + (sy * pitch) as u32, 12 * pitch)?;
            let mut columns = (0..12).filter(|col| {
                let start = (sx + col) * bytes;
                (0..12).any(|dy| {
                    let offset = dy * pitch + start;
                    let mut raw = [0; 4];
                    raw[..bytes].copy_from_slice(&glyph[offset..offset + bytes]);
                    u32::from_le_bytes(raw) & alpha != 0
                })
            });
            let Some(left) = columns.next() else { return Ok(()) };
            let count = columns.next_back().unwrap_or(left) + 1 - left;
            if pen + count > SLOT { return Ok(()) }
            for (dy, row) in rows.iter_mut().enumerate() {
                let start = dy * pitch + (sx + left) * bytes;
                row[pen * bytes..(pen + count) * bytes].copy_from_slice(&glyph[start..start + count * bytes]);
            }
            pen += count + 1;
        }
        for (dy, row) in rows.iter().enumerate() {
            self.memory.write(pixels + ((y + dy) * pitch + x * bytes) as u32, &row[..SLOT * bytes])?;
        }
        Ok(())
    }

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
            let prefix = if index == 0 { SETTINGS_PREFIX.len() / 2 } else { 0 };
            if prefix + label.len() > 13 {
                return Err("Title label exceeds the 13-cell source row".into());
            }
            let address = address + (row * height * pitch) as u32;
            let mut pixels = self.memory.read(address, height * pitch)?.to_vec();
            self.title_settings.label_widths[index] = bake_online_label(
                &mut pixels, width / 13, height, pitch, bytes_per_pixel, masks, prefix, label,
            );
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
        let index = if page { self.title_settings.extra_quad } else { 0 };
        let used = self.title_settings.label_widths[index];
        let width_fraction = if used > 0 {
            used as f32 / self.memory.read32(FONT_WIDTH)? as f32
        } else {
            cells as f32 / 13.0
        };
        let width = self.memory.read32(FONT_WIDTH)? as f32 * width_fraction * 1.04;
        let height = self.memory.read32(FONT_HEIGHT)? as f32 * 1.36;
        let rows = 1.0;
        let u0 = f32::from_bits(self.memory.read32(vertices + 0x18)?);
        let u1 = f32::from_bits(self.memory.read32(vertices + 0x38)?);
        let v0 = f32::from_bits(self.memory.read32(vertices + 0x1c)?);
        let v1 = f32::from_bits(self.memory.read32(vertices + 0x5c)?);
        let selected = if page { self.title_settings.online_cursor + 1 == self.title_settings.extra_quad } else { self.memory.read32(CURSOR)? == SETTINGS };
        let alpha = self.memory.read32(ALPHA)?;
        let diffuse = if selected { (alpha << 24) | 0xffffff }
            else { ((alpha * 4 / 5) << 24) | 0x808080 };
        for vertex in 0..4 {
            let right = vertex & 1 != 0;
            let bottom = vertex & 2 != 0;
            let edge = if right { width / 2.0 } else { -width / 2.0 };
            // The menu lettering leans right by roughly a quarter of its height.
            let lean = height * 0.113;
            let slant = if bottom { -lean } else { lean };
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

// Compose the bilingual title once, retaining fractional coverage until
// the final conversion to the game's 16- or 32-bit texture format.
fn bake_online_label(pixels: &mut [u8], cell: usize, height: usize, pitch: usize,
                     bytes: usize, masks: [u32; 4], prefix: usize, label: &[u8]) -> usize {
    let stride = (prefix + label.len()) * cell;
    let start = prefix.saturating_sub(1) * cell;
    let alpha_shift = masks[3].trailing_zeros();
    let alpha_max = (masks[3] >> alpha_shift) as f32;
    let mut source = Vec::with_capacity(height * stride);
    for row in pixels.chunks_exact(pitch) {
        for pixel in row[..stride * bytes].chunks_exact(bytes) {
            let mut raw = [0; 4];
            raw[..bytes].copy_from_slice(pixel);
            let alpha = (u32::from_le_bytes(raw) & masks[3]) >> alpha_shift;
            source.push(alpha as f32 / alpha_max);
        }
    }
    let mut ink = vec![0.0f32; source.len()];
    for y in 0..height {
        let offset = y * stride;
        ink[offset..offset + start].copy_from_slice(&source[offset..offset + start]);
    }
    let mut pen = if prefix == 0 { 2.min(stride) } else { start + cell * 2 / 3 };
    let target = ((height * 3 + 2) / 5).max(1);
    for (i, &letter) in label.iter().enumerate() {
        if letter == b' ' {
            pen = (pen + cell / 2).min(stride);
            continue;
        }
        let index = prefix + i;
        let mut columns = (index * cell..(index + 1) * cell)
            .filter(|&x| (0..height).any(|y| source[y * stride + x] > 0.0));
        let Some(left) = columns.next() else { continue };
        let width = columns.next_back().unwrap_or(left) + 1 - left;
        let scaled = (width * 4 / 5).max(1).min(stride - pen);
        if scaled == 0 { break; }
        // Average the exact source area of each destination pixel so thin
        // strokes survive reduction even on textures with one alpha bit.
        for y in 0..target {
            let y0 = y * height;
            let y1 = y0 + height;
            for x in 0..scaled {
                let x0 = x * width;
                let x1 = x0 + width;
                let mut sum = 0.0;
                for sy in y0 / target..y1.div_ceil(target) {
                    let dy = y1.min((sy + 1) * target) - y0.max(sy * target);
                    for sx in x0 / scaled..x1.div_ceil(scaled) {
                        let dx = x1.min((sx + 1) * scaled) - x0.max(sx * scaled);
                        sum += source[sy * stride + left + sx] * (dx * dy) as f32;
                    }
                }
                ink[(height - target + y) * stride + pen + x] = sum / (width * height) as f32;
            }
        }
        pen = (pen + scaled + 2).min(stride);
    }
    let used = (pen + 1).min(stride);
    // Reserve a continuous rim inside the row. The original title art
    // leaves space above and below the white lettering for its navy border.
    if height >= 10 {
        let original = ink.clone();
        ink.fill(0.0);
        let inner = height - 2;
        for y in 0..inner {
            let first = y * height;
            let last = first + height;
            let dst = (y + 1) * stride;
            for sy in first / inner..last.div_ceil(inner) {
                let overlap = last.min((sy + 1) * inner) - first.max(sy * inner);
                let weight = overlap as f32 / height as f32;
                for x in 0..used {
                    ink[dst + x] += original[sy * stride + x] * weight;
                }
            }
        }
    }
    for sample in &mut ink {
        *sample = (*sample * 1.45).min(1.0);
    }
    for y in 0..height {
        for x in 0..used {
            let coverage = ink[y * stride + x];
            let mut opacity = 0.0f32;
            for sy in y.saturating_sub(2)..=(y + 2).min(height - 1) {
                for sx in x.saturating_sub(2)..=(x + 2).min(used - 1) {
                    // Round the outline with a soft outer edge at two texels.
                    let distance_sq = x.abs_diff(sx).pow(2) + y.abs_diff(sy).pow(2);
                    let neighbor = ink[sy * stride + sx];
                    let weight = match distance_sq {
                        0 | 1 | 2 => 1.0,
                        4 => 1.0,
                        5 => 0.75,
                        _ => 0.0,
                    };
                    opacity = opacity.max((neighbor * 2.0).min(1.0) * weight);
                }
            }
            let mut packed = ((opacity * alpha_max).round() as u32) << alpha_shift;
            if coverage > 0.0 { packed = masks[3]; }
            if packed != 0 {
                for (mask, dark) in [(masks[0], 0.), (masks[1], 0.), (masks[2], 85.)] {
                    let value = dark + (255.0 - dark) * coverage;
                    let shift = mask.trailing_zeros();
                    let channel = value * (mask >> shift) as f32 / 255.0;
                    packed |= (channel.round() as u32) << shift;
                }
            }
            let offset = y * pitch + x * bytes;
            pixels[offset..offset + bytes].copy_from_slice(&packed.to_le_bytes()[..bytes]);
        }
    }
    used
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{Memory, Permission};

    #[test]
    fn sprite_outline_preserves_transparency_and_pitch_padding() {
        let mut pixels = vec![0; 12 * 52];
        let center = 6 * 52 + 6 * 4;
        pixels[center..center + 4].copy_from_slice(&[255; 4]);
        let used = bake_online_label(&mut pixels, 12, 12, 52, 4,
            [0xff0000, 0xff00, 0xff, 0xff000000], 0, b"A");
        assert_eq!(used, 6);
        assert!(pixels.chunks_exact(4).any(|pixel| pixel[3] != 0));
        assert_eq!(&pixels[..4], &[0; 4]);
        assert!(pixels.chunks_exact(52).all(|row| row[48..] == [0; 4]));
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
