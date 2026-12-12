//! Reviewed 16-bit texture table loops at 00414590.
use super::Machine;

// Source PC of each final JL and the following block.
const END: [(u32, u32); 4] = [
    (0x414628, 0x41462a),
    (0x4146a8, 0x4146aa),
    (0x41472a, 0x41472c),
    (0x4147bc, 0x4147be),
];

// Read the current guest tables every row. Never cache converted colors
// across palette changes. The caller reserves the last pixel for scalar code.
pub(super) fn pack_row(
    out: &mut [u8],
    input: &[u8],
    table: &[u8],
    palette: Option<&[u8]>,
    swap: bool,
) {
    let table: &[u8; 2048] = table.try_into().unwrap();
    let pack = |a: u8, b: u8, c: u8, d: u8| {
        let read = |i: usize| u16::from_le_bytes([table[i], table[i + 1]]);
        (read(2 * a as usize)
            | read(512 + 2 * b as usize)
            | read(1024 + 2 * c as usize)
            | read(1536 + 2 * d as usize))
        .to_le_bytes()
    };
    if let Some(bytes) = palette {
        let palette: &[u8; 1024] = bytes.try_into().unwrap();
        for (dst, &index) in out.chunks_exact_mut(2).zip(input) {
            let p = 4 * index as usize;
            dst.copy_from_slice(&pack(
                palette[p],
                palette[p + 1],
                palette[p + 2],
                if index == 0 { 0 } else { 255 },
            ));
        }
    } else {
        let (a, c) = if swap { (2, 0) } else { (0, 2) };
        for (dst, p) in out.chunks_exact_mut(2).zip(input.chunks_exact(4)) {
            dst.copy_from_slice(&pack(p[a], p[1], p[c], p[3]));
        }
    }
}

// 0041230B and 00412347 use an explicit alpha plane. Palette slot zero
// has no special transparency rule in either of these two formats.
pub(super) fn pack_alpha_row(
    out: &mut [u8], colors: &[u8], indices: Option<&[u8]>, alpha: &[u8], table: &[u8],
) {
    let table: &[u8; 2048] = table.try_into().unwrap();
    let channel = |base: usize, value: u8| {
        let i = base + 2 * usize::from(value);
        u16::from_le_bytes([table[i], table[i + 1]])
    };
    let rgb = |offset: usize| {
        channel(0, colors[offset]) | channel(512, colors[offset + 1])
            | channel(1024, colors[offset + 2])
    };
    let constant = rgb(0);
    for (i, dst) in out.chunks_exact_mut(2).enumerate() {
        let color = match indices {
            Some(row) => rgb(usize::from(row[i]) * 4),
            None => constant,
        };
        dst.copy_from_slice(&(color | channel(1536, alpha[i])).to_le_bytes());
    }
}

impl Machine {
    /// 00412531..00412568: set up the scalar pixel call after row batching.
    /// The four source fields lie above SP, disjoint from all eleven pushes.
    /// Dispatch still performs the original CALL and pushes its return address.
    #[inline]
    pub fn try_blit_pixel_args(&mut self) -> bool {
        let sp = self.regs[4];
        let Some(dst) = sp.checked_sub(44) else { return false; };
        let Some(args) = sp.checked_add(0x8cc) else { return false; };
        let Some(steps) = self.steps.checked_add(20) else { return false; };
        if steps > self.budget { return false; }
        let Ok(data) = self.memory.read(args, 28) else { return false; };
        let field = |i: usize| u32::from_le_bytes(data[i..i+4].try_into().unwrap());
        let (source, stride, palette, format) = (field(0), field(16), field(20), field(24));
        let words = [format, source, palette, self.regs[6], self.regs[5], self.regs[3],
                     stride, sp + 20, sp + 28, sp + 36, sp + 24];
        let Ok(stack) = self.memory.writable_bytes(dst, 44) else { return false; };
        for (out, value) in stack.chunks_exact_mut(4).zip(words) {
            out.copy_from_slice(&value.to_le_bytes());
        }
        self.regs[0] = palette;
        self.regs[1] = source;
        self.regs[2] = format;
        self.regs[4] = dst;
        self.pc = 0x412568;
        self.steps = steps;
        true
    }

    /// 0041256D..004125C0: the final CMP replaces the arithmetic flags.
    /// All source bytes are read before the single store, including on alias.
    #[inline]
    pub fn try_blit_pixel_store(&mut self) -> Option<u32> {
        let steps = self.steps.checked_add(18)?;
        if steps > self.budget { return None; }
        let sp = self.regs[4].checked_add(44)?;
        let data = self.memory.read(sp, 0xc2 + 2048).ok()?;
        let lookup = |offset: usize, channel: usize| {
            let i = 0xc2 + channel * 512 + usize::from(data[offset]) * 2;
            u16::from_le_bytes([data[i], data[i + 1]])
        };
        let color = lookup(20, 0) | lookup(28, 1) | lookup(36, 2) | lookup(24, 3);
        let (a, c) = (u32::from(data[36]), u32::from(data[24]));
        let dst = self.regs[7];
        self.memory.write16(dst, color).ok()?;
        self.regs[0] = a;
        self.regs[1] = c;
        self.regs[2] = (self.regs[2] & 0xffff0000) | u32::from(color);
        self.regs[4] = sp;
        self.regs[7] = dst.wrapping_add(2);
        self.regs[6] = self.regs[6].wrapping_add(1);
        self.sub(self.regs[6], self.regs[3], 32);
        self.pc = 0x4125c0;
        self.steps = steps;
        Some(if self.flags & 1 != 0 { 0x412531 } else { 0x4125c6 })
    }

    pub fn try_channel_table(&mut self, channel: usize) -> Option<u32> {
        let &(last, next) = END.get(channel)?;
        // Only enter on the first iteration. The third loop compares ESI to EBX.
        if self.regs[6] != 0 || (channel == 2 && self.regs[3] != 0) {
            return None;
        }
        let base = self.regs[0];
        let shifts = self.memory.read(base.checked_add(5)?, 8).ok()?;
        let c = [2, 1, 0, 3][channel];
        let right = u32::from(shifts[c]) & 31;
        let left = u32::from(shifts[c + 4]);
        let alpha = channel == 3;
        // Zero takes a short branch. Positive alpha that quantizes to zero
        // executes one extra MOV before the final shift.
        let extra = if alpha {
            2 * 255 + ((1u64 << right) - 1).min(255)
        } else {
            0
        };
        let steps = self.steps.checked_add(10 + 255 * 11 + extra)?;
        if steps > self.budget {
            return None;
        }
        let dst = base.checked_add(0x1a + 512 * channel as u32)?;
        let out = self.memory.writable_bytes(dst, 512).ok()?;
        let convert = |i: u32| {
            let value = i >> right;
            let v = if alpha && i != 0 { value.max(1) } else { value };
            v.wrapping_shl(left)
        };
        for (i, word) in out.chunks_exact_mut(2).enumerate() {
            word.copy_from_slice(&(convert(i as u32) as u16).to_le_bytes());
        }
        self.regs[1] = (self.regs[1] & !255) | left;
        self.regs[2] = convert(255);
        self.regs[6] = 256;
        self.sub(256, 256, 32);
        self.steps = steps;
        self.pc = last;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Memory, Permission};

    fn fixture() -> Machine {
        let mut mem = Memory::default();
        mem.map(
            0x1000,
            0x840,
            Permission::ReadWrite,
            "lookup",
            &[0xa5; 0x840],
        )
        .unwrap();
        let mut m = Machine::from_image(mem, vec![], b"", false).unwrap();
        m.regs[0] = 0x1000;
        m.regs[3] = 0;
        m.regs[6] = 0;
        m.budget = u64::MAX;
        m
    }

    fn scalar(m: &mut Machine, ch: usize) {
        let c = [7, 6, 5, 8][ch];
        for i in 0..256u32 {
            let mut d = 0;
            m.steps += 2;
            if i == 0 {
                m.steps += 2;
            } else {
                let r = m.memory.read8(0x1000 + c).unwrap();
                d = m.sar32(i, r as u32);
                m.steps += 3;
                if ch == 3 {
                    m.steps += 2;
                    if d as u16 == 0 {
                        d = 1;
                        m.steps += 1;
                    }
                }
            }
            let left = m.memory.read8(0x1004 + c).unwrap() as u32;
            m.regs[1] = (m.regs[1] & !255) | left;
            m.regs[2] = m.shl(d, left);
            m.regs[6] = m.inc(i, 32);
            m.sub(i + 1, 256, 32);
            m.memory
                .write16(0x1018 + 512 * ch as u32 + 2 * (i + 1), m.regs[2] as u16)
                .unwrap();
            m.steps += 6;
        }
        m.pc = END[ch].0;
    }

    #[test]
    fn table_loops_match_scalar() {
        let (mut a, mut b) = (fixture(), fixture());
        for ch in 0..4 {
            for right in [0, 1, 3, 7, 8, 31, 32, 255] {
                for left in [0, 5, 11, 15, 31, 32, 255] {
                    for m in [&mut a, &mut b] {
                        m.regs[6] = 0;
                        m.memory.write(0x1005, &[right; 4]).unwrap();
                        m.memory.write(0x1009, &[left; 4]).unwrap();
                    }
                    scalar(&mut a, ch);
                    b.budget = a.steps;
                    assert_eq!(b.try_channel_table(ch), Some(END[ch].1));
                    assert_eq!(
                        (a.regs, a.flags, a.steps, a.pc),
                        (b.regs, b.flags, b.steps, b.pc)
                    );
                    assert_eq!(
                        a.memory.read(0x1000, 0x840).unwrap(),
                        b.memory.read(0x1000, 0x840).unwrap()
                    );
                }
            }
        }
    }

    #[test]
    fn rejected_tables_have_no_partial_effects() {
        for case in 0..5 {
            let mut m = fixture();
            match case {
                0 => m.regs[6] = 1,
                1 => m.budget = 2814,
                2 => m.regs[3] = 1,
                3 => m.regs[0] = u32::MAX,
                _ => m.memory.release_range(0x15ff, 1).unwrap(),
            }
            let state = |m: &Machine| {
                (
                    m.regs,
                    m.flags,
                    m.steps,
                    m.pc,
                    m.memory.read(0x141a, 400).unwrap().to_vec(),
                )
            };
            let before = state(&m);
            assert_eq!(m.try_channel_table(2), None);
            assert_eq!(state(&m), before);
        }
    }

    #[test]
    #[ignore = "isolated CPU timing of four texture tables"]
    fn bench_channel_tables() {
        let mut m = fixture();
        m.memory.write(0x1005, &[3, 2, 3, 7, 11, 5, 0, 15]).unwrap();
        let mut times = [Vec::new(), Vec::new()];
        for trial in 0..12 {
            for pass in 0..2 {
                let path = (trial + pass) % 2;
                let start = std::time::Instant::now();
                for _ in 0..1000 {
                    for ch in 0..4 {
                        m.regs[6] = 0;
                        if path == 0 {
                            scalar(&mut m, ch);
                        } else {
                            m.try_channel_table(ch).unwrap();
                        }
                        std::hint::black_box(&m);
                    }
                }
                if trial > 0 {
                    times[path].push(start.elapsed().as_nanos() / 1000);
                }
            }
        }
        for t in &mut times {
            t.sort_unstable();
        }
        println!(
            "4 channel tables ns scalar={} grouped={}",
            times[0][5], times[1][5]
        );
    }
}

#[cfg(test)]
mod row_tests {
    use super::*;
    use crate::{machine::INITIAL_SP, Memory, Permission};

    fn image(n: u32, format: u32) -> Machine {
        let mut mem = Memory::default();
        mem.map(
            0x1000,
            0x8000,
            Permission::ReadWrite,
            "pixels",
            &[0xa5; 0x8000],
        )
        .unwrap();
        mem.map(0x808d32, 2048, Permission::ReadWrite, "global tables", &[])
            .unwrap();
        let mut m = Machine::from_image(mem, vec![], b"", false).unwrap();
        let sp = INITIAL_SP - 4096;
        m.regs = [0x1000, 0x6000, 0, n, sp, 0, 0, 0x6000];
        m.budget = u64::MAX;
        for (off, v) in [
            (0x8cc, 0x1000),
            (0x8d0, 0x1000),
            (0x8dc, n),
            (0x8e0, 0x5000),
            (0x8e4, format),
            (0x8f4, 2),
        ] {
            m.memory.write32(sp + off, v).unwrap();
        }
        for i in 0..n * 4 {
            m.memory.write8(0x1000 + i, (i * 37) as u8).unwrap();
        }
        for i in 0..1024 {
            let table = if format == 3 {
                0x808d32
            } else if format == 2 {
                sp + 0xc6
            } else {
                sp + 0xc2
            };
            m.memory
                .write16(table + i * 2, (i as u16 % 256).rotate_left((i / 256) * 4))
                .unwrap();
            m.memory.write8(0x5000 + i, (i * 17) as u8).unwrap();
        }
        m
    }

    #[test]
    fn pixel_call_and_store_keep_stack_registers_and_branch() {
        for format in [0, 1] {
            for index in [2u32, 3] {
                let mut m = image(4, format);
                let sp = m.regs[4];
                m.regs[6] = index;
                m.regs[5] = 7;
                m.steps = 0;
                m.budget = 19;
                assert!(!m.try_blit_pixel_args());
                assert_eq!((m.regs[4], m.steps), (sp, 0));
                m.budget = 20;
                assert!(m.try_blit_pixel_args());
                assert_eq!(&m.regs[..3], &[0x5000, 0x1000, format]);
                let expected = [format, 0x1000, 0x5000, index, 7, 4, 4,
                                sp + 20, sp + 28, sp + 36, sp + 24];
                for (i, value) in expected.into_iter().enumerate() {
                    assert_eq!(m.memory.read32(sp - 44 + i as u32 * 4).unwrap(), value);
                }
                for (off, value) in [(20, 1), (28, 2), (36, 3), (24, 4)] {
                    m.memory.write32(sp + off, 0xffffff00 | value).unwrap();
                }
                m.regs[2] = 0xabcd1234;
                m.budget = 37;
                assert_eq!(m.try_blit_pixel_store(), None);
                assert_eq!(m.memory.read16(0x6000).unwrap(), 0xa5a5);
                m.budget = 38;
                assert_eq!(m.try_blit_pixel_store(), Some(if index == 2 { 0x412531 } else { 0x4125c6 }));
                assert_eq!(m.regs, [3, 4, 0xabcd4321, 4, sp, 7, index + 1, 0x6002]);
                assert_eq!(m.memory.read16(0x6000).unwrap(), 0x4321);
                assert_eq!((m.pc, m.steps), (0x4125c0, 38));
            }
        }
    }

    fn run(m: &mut Machine, n: u32, f: u32) {
        m.regs[0] = 0x1000;
        m.regs[1] = 0x6000;
        m.regs[7] = 0x6000;
        m.regs[6] = if f == 3 { n } else { 0 };
        assert!(match f {
            3 => m.try_direct_pack_row16(),
            2 => m.try_upload_row16(),
            _ => m.try_blit_row16(),
        });
    }

    #[test]
    fn explicit_alpha_rows_keep_palette_zero_and_scalar_tail() {
        for format in [2, 3] {
            for (width, start) in [(4, 0), (65, 3), (257, 1)] {
                let mut m = image(width, 0);
                let sp = m.regs[4];
                m.memory.write32(sp + 0x8e4, format).unwrap();
                m.memory.write32(sp + 0x8dc, 2).unwrap();
                m.regs[5] = 1;
                m.regs[6] = start;
                let src = 0x1000 + width + start;
                m.memory.write8(src, 0).unwrap();
                m.memory.write8(src + 2 * width, 255).unwrap();
                let skipped = width - start - 1;
                let before = m.steps;
                assert!(m.try_blit_row16());
                assert_eq!(m.steps - before, u64::from(skipped) * if format == 2 { 63 } else { 78 });
                assert_eq!(m.regs[6], width - 1);
                assert_eq!(m.regs[7], 0x6000 + 2 * skipped);
                for i in 0..skipped {
                    let value = m.memory.read8(src + i).unwrap();
                    let (color, alpha) = if format == 2 {
                        (0x5000, value)
                    } else {
                        (0x5000 + 4 * u32::from(value), m.memory.read8(src + 2 * width + i).unwrap())
                    };
                    let rgb = m.memory.read(color, 3).unwrap();
                    let expected = [rgb[0], rgb[1], rgb[2], alpha].iter().enumerate()
                        .fold(0u16, |v, (j, &c)| v | (c as u16).rotate_left(j as u32 * 4));
                    assert_eq!(m.memory.read16(0x6000 + i * 2).unwrap(), expected);
                }
                assert_eq!(m.memory.read16(m.regs[7]).unwrap(), 0xa5a5);
            }
        }
    }

    #[test]
    fn indexed_alpha_falls_back_before_writing() {
        for (height, budget) in [(2, 77 * 8), (0xa00, u64::MAX), (u32::MAX, u64::MAX)] {
            let mut m = image(8, 0);
            let sp = m.regs[4];
            m.memory.write32(sp + 0x8e4, 3).unwrap();
            m.memory.write32(sp + 0x8dc, height).unwrap();
            m.budget = budget;
            let before = (m.regs, m.steps, m.pc);
            assert!(!m.try_blit_row16());
            assert_eq!((m.regs, m.steps, m.pc), before);
            assert_eq!(m.memory.read(0x6000, 16).unwrap(), &[0xa5; 16]);
        }
    }

    #[test]
    fn texture_rows_preserve_channels_and_scalar_tail() {
        for n in [4, 129, 4096] {
            for f in 0..4 {
                let mut m = image(n, f);
                run(&mut m, n, f);
                for i in 0..n - 1 {
                    let pixel = m.memory.read(0x1000 + i * 4, 4).unwrap();
                    let index = m.memory.read8(0x1000 + i).unwrap() as u32;
                    let p = m.memory.read(0x5000 + index * 4, 4).unwrap();
                    let channels = match f {
                        0 | 3 => [pixel[2], pixel[1], pixel[0], pixel[3]],
                        1 => [p[0], p[1], p[2], if index == 0 { 0 } else { 255 }],
                        _ => [pixel[0], pixel[1], pixel[2], pixel[3]],
                    };
                    let expected = channels
                        .iter()
                        .enumerate()
                        .fold(0u16, |v, (j, &c)| v | (c as u16).rotate_left(j as u32 * 4));
                    assert_eq!(m.memory.read16(0x6000 + i * 2).unwrap(), expected);
                }
                assert_eq!(m.memory.read16(0x6000 + (n - 1) * 2).unwrap(), 0xa5a5);
            }
        }
    }

    #[test]
    #[ignore = "isolated CPU timing of texture rows"]
    fn bench_texture_rows() {
        for f in 0..4 {
            let mut m = image(256, f);
            let mut times = Vec::new();
            for _ in 0..11 {
                let start = std::time::Instant::now();
                for _ in 0..10000 {
                    run(std::hint::black_box(&mut m), 256, f);
                }
                times.push(start.elapsed().as_nanos() / 10000);
            }
            times.sort_unstable();
            println!("row {f} ns={}", times[5]);
        }
    }
}
