//! Native title extension. Only the verified title AOT blocks call these hooks.
use super::{Machine, Result};

const CURSOR: u32 = 0x26aae3c;
const ALPHA: u32 = 0x26aae10;
const FONT_WIDTH: u32 = 0x26aae18;
const FONT_HEIGHT: u32 = 0x26aae1c;
const SETTINGS: u32 = 3;
const LABELS: [&[u8]; 2] = [b"Settings", b"Back to Title"];
// Shift-JIS for the two full-width characters in the Japanese Settings label,
// followed by a full-width space. The English text uses the same font atlas.
const SETTINGS_PREFIX: &[u8] = &[0x90, 0xdd, 0x92, 0xe8, 0x81, 0x40];
const RASTER_STACK: u32 = 144;

#[derive(Default)]
pub(super) struct State {
    enabled: bool,
    compact_settings: bool,
    page: bool,
    extra_quad: bool,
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
                self.regs[3] *= 4;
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
            0x46bd29 if self.title_settings.extra_quad => self.position_settings_quad()?,
            0x46bd4a => {
                self.title_settings.extra_quad = !self.title_settings.extra_quad;
                if self.title_settings.extra_quad {
                    // The footer cleanup also pops two arguments from the background command.
                    self.regs[4] = self.regs[4].checked_sub(8)
                        .ok_or("Title label stack underflow")?;
                    return Ok(Some(0x46bc84));
                }
            }
            0x46becb if self.title_settings.page => return Ok(Some(0x46c021)),
            0x46bf47 if self.regs[6] == 2 => {
                // The original third row is Exit. Make room for Settings.
                self.regs[0] += self.memory.read32(0x49273c)? + 8;
            }
            0x46c046 => {
                let current = self.memory.read32(CURSOR)?;
                let direction = self.memory.read32(self.regs[4] + 8)? as i32;
                let order = [0, 1, SETTINGS, 2];
                if let Some(index) = order.iter().position(|&entry| entry == current) {
                    self.regs[2] = if self.title_settings.page {
                        SETTINGS
                    } else {
                        order[(index as i32 + direction).rem_euclid(4) as usize]
                    };
                    return Ok(Some(0x46c074));
                }
            }
            0x46c0a5 if self.memory.read32(CURSOR)? == SETTINGS => {
                self.title_settings.page = !self.title_settings.page;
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
            || height * 3 > texture_height || pitch < texture_width * (format as usize / 8)
            || pitch > 8192
        {
            return Ok(());
        }
        let bytes_per_pixel = format as usize / 8;
        for (row, cells) in [(1, LABELS[0].len() + SETTINGS_PREFIX.len() / 2), (2, LABELS[1].len())] {
            let address = address + (row * height * pitch) as u32;
            let mut pixels = self.memory.read(address, height * pitch)?.to_vec();
            // Use the spare two rows below Back to Title on the 12px atlas.
            if row == 1 && width == 156 && height == 12 && texture_height >= 60 {
                let sprite = settings_sprite(&pixels, pitch, bytes_per_pixel, masks);
                self.memory.write(address + (24 * pitch) as u32, &sprite)?;
                self.title_settings.compact_settings = true;
                continue;
            }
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
            (2.0, 288.0, LABELS[1].len())
        } else {
            (1.0, 328.0, LABELS[0].len() + SETTINGS_PREFIX.len() / 2)
        };
        let width_fraction = cells as f32 / 13.0;
        let width = self.memory.read32(FONT_WIDTH)? as f32 * width_fraction * 0.76;
        let height = self.memory.read32(FONT_HEIGHT)? as f32 * 1.30;
        let (row, rows, width_fraction, width, height, y) = if !page && self.title_settings.compact_settings {
            (3.0, 2.0, 142.0 / 156.0, 97.0, 19.0, y - 1.0)
        } else {
            (row, 1.0, width_fraction, width, height, y)
        };
        let u0 = f32::from_bits(self.memory.read32(vertices + 0x18)?);
        let u1 = f32::from_bits(self.memory.read32(vertices + 0x38)?);
        let v0 = f32::from_bits(self.memory.read32(vertices + 0x1c)?);
        let v1 = f32::from_bits(self.memory.read32(vertices + 0x5c)?);
        let selected = self.memory.read32(CURSOR)? == SETTINGS;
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

// Source cell, ink offset and width, destination offset and width.
// Skip the full-width space and keep the descender of the lowercase g.
const SETTINGS_LAYOUT: [(usize, usize, usize, usize, usize); 10] = [
    (0, 0, 12, 2, 22),
    (1, 0, 12, 25, 22),
    (3, 2, 8, 54, 11),
    (4, 2, 8, 67, 10),
    (5, 3, 6, 79, 8),
    (6, 3, 6, 89, 8),
    (7, 5, 2, 99, 3),
    (8, 2, 8, 104, 11),
    (9, 2, 7, 117, 10),
    (10, 3, 7, 129, 10),
];

fn settings_sprite(source: &[u8], pitch: usize, bpp: usize, masks: [u32; 4]) -> Vec<u8> {
    let mut sprite = vec![0; 24 * pitch];
    let alpha = masks[3];
    for (cell, left, span, start, width) in SETTINGS_LAYOUT {
        let (top, height) = if cell < 2 { (2, 20) } else { (6, 16) };
        for y in 0..height {
            let sy = (2 * y + 1) * 12 / (2 * height);
            for x in 0..width {
                let sx = cell * 12 + left + (2 * x + 1) * span / (2 * width);
                let src = sy * pitch + sx * bpp;
                let mut word = [0; 4];
                word[..bpp].copy_from_slice(&source[src..src + bpp]);
                // Reject faint antialiasing before expanding the outline.
                // The final s has a half-covered counter below its middle stroke.
                let divisor = if cell == 10 && (7..=8).contains(&sy) { 2 } else { 3 };
                if (u32::from_le_bytes(word) & alpha) >= alpha.div_ceil(divisor) {
                    let dst = (top + y) * pitch + (start + x) * bpp;
                    sprite[dst..dst + bpp].copy_from_slice(&word[..bpp]);
                }
            }
        }
    }
    bake_label_outline(&mut sprite, 142, 24, pitch, bpp, masks);
    sprite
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
        assert_eq!(machine.regs[3], 64);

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
        assert_eq!(machine.title_settings_hook(0x46c046)?, Some(0x46c074));
        assert_eq!(machine.regs[2], SETTINGS);
        assert_eq!(machine.title_settings_hook(0x46c0a5)?, Some(0x46c13b));
        assert_eq!(machine.title_settings_hook(0x46becb)?, None);
        Ok(())
    }
}
