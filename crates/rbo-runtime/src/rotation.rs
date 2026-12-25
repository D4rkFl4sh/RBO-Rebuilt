//! Checked setup of three rotation matrices at guest 004108CD.
use super::{Machine, Result, STACK_BASE, STACK_SIZE};

const SIN: u32 = 0xa3bcb0;
const COS: u32 = 0xa3cb60;
const BASE: u32 = 0x809598;

// 004109E0: pure angle results only. Never cache a guest address or skip
// the writes to the shared matrices. All keys compare exact bit patterns.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Angles {
    xyz: [u32; 3],
    scale: u32,
    control: u16,
}

#[derive(Clone, Copy)]
struct Rotation {
    key: Angles,
    values: [[u32; 4]; 3],
    rounded_y: u32,
    status: u16,
}

#[derive(Default)]
pub(super) struct RotationCache(Box<[Option<Rotation>; 32]>);

impl RotationCache {
    fn resolve(&mut self, key: Angles) -> Result<Rotation> {
        let [x, y, z] = key.xyz;
        let hash = x ^ y.rotate_left(11) ^ z.rotate_left(21);
        let slot = &mut self.0[(hash.wrapping_mul(0x9e3779b9) >> 27) as usize];
        if let Some(hit) = *slot {
            if hit.key == key { return Ok(hit); }
        }
        // Run the same virtual operations on a scratch stack. Y alone is
        // narrowed before the trigonometric operations. X and Z keep 80 bits.
        // All exceptions are masked. Record only flags produced here, so
        // different incoming sticky flags and TOP reuse the same angles.
        let mut f = crate::x87::X87State::default();
        f.control = key.control;
        f.fld32(x)?;
        f.multiply32(key.scale)?;
        f.fld32(y)?;
        f.multiply32(key.scale)?;
        let rounded_y = f.fstp32()?;
        f.fld32(z)?;
        f.multiply32(key.scale)?;
        let mut values = [[0; 4]; 3];
        for (i, row) in values.iter_mut().enumerate() {
            if i == 2 { f.fld32(rounded_y)?; } else { f.duplicate_register(0)?; }
            f.sin()?;
            let sine = f.fstp32()?;
            if i == 2 { f.fld32(rounded_y)?; }
            f.cos()?;
            let cosine = f.fst32()?;
            let repeated = f.fstp32()?;
            f.fld32(sine)?;
            f.change_sign()?;
            *row = [sine, cosine, repeated, f.fstp32()?];
        }
        let result = Rotation { key, values, rounded_y, status: f.status };
        *slot = Some(result);
        Ok(result)
    }
}

impl Machine {
    // 0040F680. Keep both PUSH writes after restoring ESI and EDI.
    pub fn try_identity_copy(&mut self) -> bool {
        let sp = self.regs[4];
        if self.flags & 0x400 != 0 || !(STACK_BASE+8..=STACK_BASE+STACK_SIZE-8).contains(&sp)
            || self.steps.checked_add(25).is_none_or(|n| n > self.budget) {
            return false;
        }
        let Ok(dst) = self.memory.read32(sp+4) else { return false; };
        if dst.abs_diff(0x809e58) < 64 { return false; }
        let Ok(template) = self.memory.read(0x809e58, 64) else { return false; };
        let copy: [u8; 64] = template.try_into().unwrap();
        let Some((out, saved)) = self.memory.distinct_write_spans((dst,64),(sp-8,8)) else {
            return false;
        };
        saved[..4].copy_from_slice(&self.regs[7].to_le_bytes());
        saved[4..].copy_from_slice(&self.regs[6].to_le_bytes());
        out.copy_from_slice(&copy);
        self.regs[1] = 0;
        self.steps += 25;
        self.pc = 0x40f694;
        true
    }

    // 004109A6. Overlap with either POP slot requires scalar execution.
    pub fn try_rotation_finish(&mut self) -> bool {
        let sp = self.regs[4];
        let dst = self.regs[6];
        if self.steps.checked_add(15).is_none_or(|n| n > self.budget)
            || sp > u32::MAX - 116 || dst > u32::MAX - 64
            || (dst + 12 < sp + 32 && sp + 24 < dst + 64) {
            return false;
        }
        let Ok(frame) = self.memory.read(sp + 24, 92) else { return false; };
        let word = |i: usize| u32::from_le_bytes(frame[i..i+4].try_into().unwrap());
        let saved = [word(4), word(0)];
        let xyz = [word(80), word(84), word(88)];
        let Ok(out) = self.memory.writable_bytes(dst + 12, 52) else { return false; };
        for i in [0,16,32] { out[i..i+4].fill(0); }
        out[36..48].copy_from_slice(xyz.map(u32::to_le_bytes).as_flattened());
        out[48..].copy_from_slice(&1.0f32.to_le_bytes());
        self.regs[..3].copy_from_slice(&xyz);
        self.regs[6..8].copy_from_slice(&saved);
        // The last ADD replaces all arithmetic flags of ADD ESP,24.
        self.regs[4] = self.add(sp + 32, 64, 32);
        self.steps += 15;
        self.pc = 0x4109df;
        true
    }
    /// 004109E0..00410A8A, before the original affine CALL. Retain
    /// the original blocks for short budgets, special values and faults.
    pub fn try_angle_matrices(&mut self) -> bool {
        let sp = self.regs[4];
        let Some(steps) = self.steps.checked_add(41) else { return false; };
        if steps > self.budget || !self.fpu.is_empty() || self.fpu.control & 63 != 63
            || !(STACK_BASE + 16..=STACK_BASE + STACK_SIZE - 32).contains(&sp)
        { return false; }
        let Ok(args) = self.memory.read(sp + 4, 28) else { return false; };
        let word = |i: usize| u32::from_le_bytes(args[i..i+4].try_into().unwrap());
        let destination = word(0);
        let xyz = [word(16), word(20), word(24)];
        let Ok(scale) = self.memory.read32(0x47a2b8) else { return false; };
        if xyz.into_iter().chain([scale]).any(|v| {
            let exponent = (v >> 23) & 255;
            exponent == 255 || (exponent == 0 && v & 0x7fffff != 0)
        }) { return false; }
        let key = Angles { xyz, scale, control: self.fpu.control };
        let Ok(result) = self.rotations.resolve(key) else { return false; };
        let Some((out, stack)) = self.memory.distinct_write_spans((BASE, 0xb0), (sp - 16, 44))
            else { return false; };
        for (offsets, values) in [
            [0x9c, 0x98, 0xac, 0xa8], [0x18, 0x14, 0x28, 0x24], [0x60, 0x58, 0x80, 0x78],
        ].into_iter().zip(result.values) {
            for (offset, value) in offsets.into_iter().zip(values) {
                out[offset..offset+4].copy_from_slice(&value.to_le_bytes());
            }
        }
        for (dst, value) in stack[..16].chunks_exact_mut(4)
            .zip([destination, BASE, 0x809630, self.regs[6]]) {
            dst.copy_from_slice(&value.to_le_bytes());
        }
        stack[40..44].copy_from_slice(&result.rounded_y.to_le_bytes());
        // Balanced stack. Sin/cos replace C2, the last store replaces C1.
        self.fpu.status = (self.fpu.status & !0x600) | result.status;
        self.regs[6] = destination;
        self.regs[4] = sp - 16;
        self.steps = steps;
        self.pc = 0x410a8a;
        true
    }
}

impl Machine {
    #[inline]
    pub fn try_rotation_tables(&mut self) -> Result<bool> {
        self.rotation_setup::<false>()
    }

    pub fn try_rotation_call(&mut self) -> Result<bool> {
        self.rotation_setup::<true>()
    }

    #[inline]
    fn rotation_setup<const COMPLETE: bool>(&mut self) -> Result<bool> {
        let sp = self.regs[4];
        // Only the known guest stack can receive the two pushes. It cannot
        // alias the lookup tables or the three partially written matrices.
        if !(STACK_BASE + 8..=STACK_BASE + STACK_SIZE).contains(&sp)
            || self.steps.checked_add(if COMPLETE { 58 } else { 35 }).is_none_or(|n| n > self.budget)
            || !self.fpu.is_empty()
            || self.fpu.wait().is_err()
        {
            return Ok(false);
        }
        // Borrow both adjacent tables once per setup, without copying or
        // caching across guest writes. Split mappings retain scalar execution.
        const STRIDE: usize = (COS - SIN) as usize;
        let Ok(tables) = self.memory.read(SIN, 2 * STRIDE) else {
            return Ok(false);
        };
        let word =
            |offset: usize| u32::from_le_bytes(tables[offset..offset + 4].try_into().unwrap());
        let pair = |index: u32| {
            if index >= (COS - SIN) / 4 {
                return None;
            }
            let offset = index as usize * 4;
            let s = word(offset);
            // FLD/FCHS/FSTP is an exact sign flip for normals and both
            // zeros. Leave denormals, infinities and NaNs to scalar x87.
            if s & 0x7fffffff != 0 && matches!((s >> 23) & 255, 0 | 255) {
                return None;
            }
            Some((s, word(STRIDE + offset)))
        };
        let Some((sz, cz)) = pair(self.regs[2]) else {
            return Ok(false);
        };
        let Some((sx, cx)) = pair(self.regs[6]) else {
            return Ok(false);
        };
        let Some((sy, cy)) = pair(self.regs[7]) else {
            return Ok(false);
        };
        // Forward REP MOVSD copies sixteen words to SP+8. Snapshot first,
        // before committing the disjoint matrix and stack stores.
        let template = if COMPLETE {
            if self.flags & 0x400 != 0 || sp < STACK_BASE + 12 || sp > STACK_BASE + STACK_SIZE - 72 {
                return Ok(false);
            }
            let Ok(data) = self.memory.read(0x809e58, 64) else { return Ok(false); };
            let mut copy = [0u8; 64];
            copy.copy_from_slice(data);
            copy
        } else { [0; 64] };
        let span = if COMPLETE { (sp - 12, 84) } else { (sp - 8, 8) };
        let Some((out, stack)) = self.memory.distinct_write_spans((BASE, 0xb0), span) else {
            return Ok(false);
        };
        // The third sine remains on ST(0) across the following REP MOVSD.
        if !COMPLETE { self.fpu.fld32(sy)?; }
        for (offset, value) in [
            (0x98, cz),
            (0xac, cz),
            (0xa8, sz ^ 0x80000000),
            (0x14, cx),
            (0x28, cx),
            (0x9c, sz),
            (0x24, sx ^ 0x80000000),
            (0x58, cy),
            (0x18, sx),
            (0x60, sy),
        ] {
            out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        // The prevalidated stack span is disjoint from the matrix output.
        let args = if COMPLETE { &mut stack[4..12] } else { &mut stack[..8] };
        args[..4].copy_from_slice(&BASE.to_le_bytes());
        args[4..].copy_from_slice(&0x809630_u32.to_le_bytes());
        self.regs[4] = sp - 8;
        self.regs[0] = cy;
        self.regs[1] = 16;
        self.regs[2] = sy;
        self.regs[6] = 0x809e58;
        self.regs[7] = sp + 8;
        if COMPLETE {
            // The validated sine is normal or signed zero. FLD/FCHS/FSTP
            // flips the sign exactly, balances TOP and clears C1.
            self.fpu.status &= !0x200;
            out[0x78..0x7c].copy_from_slice(&(sy ^ 0x80000000).to_le_bytes());
            out[0x80..0x84].copy_from_slice(&cy.to_le_bytes());
            stack[20..84].copy_from_slice(&template);
            stack[..4].copy_from_slice(&(sp + 8).to_le_bytes());
            self.regs[1] = sp + 8;
            self.regs[4] = sp - 12;
            self.regs[6] += 64;
            self.regs[7] += 64;
            self.steps += 58;
            self.pc = 0x41098d;
        } else {
            self.steps += 35;
            self.pc = 0x410973;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{machine::INITIAL_SP, Memory, Permission};

    #[test]
    fn copy_and_finish_preserve_matrix_stack_flags_and_guards() {
        let mut m = fixture();
        let sp = INITIAL_SP;
        let template = std::array::from_fn::<_,64,_>(|i| i as u8);
        m.memory.map(0x809e58,64,Permission::ReadOnly,"template",&template).unwrap();
        m.regs[4] = sp;
        m.regs[6] = BASE;
        m.regs[7] = 99;
        m.flags = 0x247;
        m.memory.write32(sp+4,BASE).unwrap();
        m.budget = 24;
        assert!(!m.try_identity_copy());
        m.budget = 25;
        m.flags |= 0x400;
        assert!(!m.try_identity_copy());
        m.flags &= !0x400;
        assert!(m.try_identity_copy());
        assert_eq!(m.memory.read(BASE,64).unwrap(), template);
        assert_eq!(m.memory.read32(sp-8).unwrap(),99);
        assert_eq!(m.memory.read32(sp-4).unwrap(),BASE);
        assert_eq!((m.steps,m.pc,m.flags,m.regs[1],m.regs[4]),(25,0x40f694,0x247,0,sp));
        m.memory.write32(sp+24,17).unwrap();
        m.memory.write32(sp+28,31).unwrap();
        let xyz = [0x80000000,0x7fc00001,0x3f800000];
        for (i,x) in xyz.into_iter().enumerate() {
            m.memory.write32(sp+104+i as u32*4,x).unwrap();
        }
        m.budget = 39;
        assert!(!m.try_rotation_finish());
        m.budget = 40;
        m.regs[6] = sp;
        assert!(!m.try_rotation_finish());
        m.regs[6] = BASE;
        let mut reference = fixture();
        reference.flags = m.flags;
        reference.add(sp,24,32);
        reference.add(sp+32,64,32);
        assert!(m.try_rotation_finish());
        assert_eq!((m.steps,m.pc,m.flags,m.regs[4]),(40,0x4109df,reference.flags,sp+96));
        assert_eq!(&m.regs[..3],&xyz);
        assert_eq!(&m.regs[6..],&[31,17]);
        let mut expected = template;
        for i in [12,28,44] { expected[i..i+4].fill(0); }
        expected[48..60].copy_from_slice(xyz.map(u32::to_le_bytes).as_flattened());
        expected[60..].copy_from_slice(&1f32.to_le_bytes());
        assert_eq!(m.memory.read(BASE,64).unwrap(),expected);
    }

    #[test]
    fn matrix_return_reads_once_and_rejects_return_slot_aliases() {
        for affine in [true,false] {
            let mut m = fixture();
            let sp = INITIAL_SP;
            m.regs[4] = sp;
            for (i,x) in [0x4109a6,sp,BASE,BASE].into_iter().enumerate() {
                m.memory.write32(sp+4*i as u32,x).unwrap();
            }
            for i in 0..16 { m.memory.write32(BASE+4*i,1f32.to_bits()).unwrap(); }
            let run = |m: &mut Machine| if affine {
                m.try_affine3x3_return(&[0x410676;85],&[[[0,16];3];9]).unwrap()
            } else {
                m.try_matrix4x4_return(&[0x4103e3;196],&[[[0,16];4];16]).unwrap()
            };
            assert_eq!(run(&mut m),None);
            assert_eq!((m.regs[4],m.steps),(sp,0));
            m.memory.write32(sp+4,BASE+64).unwrap();
            assert_eq!(run(&mut m),Some(0x4109a6));
            assert_eq!(m.regs[4],sp+4);
            assert_eq!(m.memory.read32(BASE+64).unwrap(),if affine {3f32} else {4f32}.to_bits());
        }
    }
    fn fixture() -> Machine {
        let mut mem = Memory::default();
        mem.map(BASE, 176, Permission::ReadWrite, "matrices", &[0xa5; 176])
            .unwrap();
        mem.map(SIN, 7520, Permission::ReadWrite, "tables", &[])
            .unwrap();
        for i in 0..940 {
            let s = match i % 5 {
                0 => 0,
                1 => 0x80000000,
                2 => 0x00800000,
                3 => 0x7f7fffff,
                _ => 0xbf000000 + i,
            };
            mem.write32(SIN + i * 4, s).unwrap();
            mem.write32(COS + i * 4, 0x3f800000 - i).unwrap();
        }
        let mut m = Machine::from_image(mem, vec![], b"", false).unwrap();
        m.budget = u64::MAX;
        m
    }

    #[test]
    fn angle_cache_restores_output_without_reusing_stack_or_destination() {
        let mut m = fixture();
        m.memory.map(0x47a2b8, 4, Permission::ReadWrite, "scale", &1f32.to_le_bytes()).unwrap();
        for round in 0..4u16 {
            for pass in 0..2u32 {
                let sp = INITIAL_SP - 64 * pass;
                m.regs[4] = sp;
                m.regs[6] = 123 + pass;
                m.fpu.status = 0x4700 | (pass as u16 * 0x1820);
                m.fpu.control = 0x37f | round << 10;
                m.memory.write32(sp + 4, 777 + pass).unwrap();
                m.memory.write32(sp + 20, 0).unwrap();
                m.memory.write32(sp + 24, 0x80000000).unwrap();
                m.memory.write32(sp + 28, 0).unwrap();
                m.memory.write(BASE, &[0xa5; 176]).unwrap();
                let steps = m.steps;
                assert!(m.try_angle_matrices());
                assert_eq!(m.fpu.status, 0x4100 | (pass as u16 * 0x1820));
                assert_eq!((m.steps, m.pc, m.regs[4], m.regs[6]), (steps+41, 0x410a8a, sp-16, 777+pass));
                assert_eq!(m.memory.read32(sp-4).unwrap(), 123 + pass);
                assert_eq!(m.memory.read32(sp-16).unwrap(), 777 + pass);
                assert_eq!(m.memory.read32(sp+24).unwrap(), 0x80000000);
                for offset in [0x98,0xac,0x14,0x28,0x58,0x80] {
                    assert_eq!(m.memory.read32(BASE+offset).unwrap(), 1f32.to_bits());
                }
                assert_eq!(m.memory.read32(BASE+0x60).unwrap(), 0x80000000);
                assert_eq!(m.memory.read32(BASE+0x78).unwrap(), 0);
                assert_eq!(m.memory.read32(BASE).unwrap(), 0xa5a5a5a5);
                assert!(m.fpu.is_empty());
            }
        }
        m.budget = m.steps + 40;
        let before = (m.pc, m.regs, m.steps, m.fpu.status);
        assert!(!m.try_angle_matrices());
        assert_eq!(before, (m.pc, m.regs, m.steps, m.fpu.status));
    }

    #[test]
    fn rotation_call_preserves_rep_copy_and_stack() {
        let mut m = fixture();
        let template = std::array::from_fn::<_,64,_>(|i| i as u8);
        m.memory.map(0x809e58, 64, Permission::ReadWrite, "template", &template).unwrap();
        pose(&mut m, 0);
        m.flags &= !0x400;
        m.budget = 57;
        assert!(!m.try_rotation_call().unwrap());
        m.budget = 58;
        m.flags |= 0x400;
        assert!(!m.try_rotation_call().unwrap());
        m.flags &= !0x400;
        assert!(m.try_rotation_call().unwrap());
        assert_eq!((m.steps, m.pc, m.regs[4]), (58, 0x41098d, INITIAL_SP-12));
        assert_eq!(m.memory.read(INITIAL_SP+8, 64).unwrap(), &template);
        assert_eq!(m.memory.read32(INITIAL_SP-12).unwrap(), INITIAL_SP+8);
        assert_eq!((m.regs[1],m.regs[6],m.regs[7]), (INITIAL_SP+8,0x809e98,INITIAL_SP+72));
        assert_eq!(m.memory.read32(BASE+0x78).unwrap(), m.regs[2] ^ 0x80000000);
        assert!(m.fpu.is_empty());
    }

    fn pose(m: &mut Machine, i: u32) {
        m.regs[2] = i % 940;
        m.regs[6] = (i + 11) % 940;
        m.regs[7] = (i + 37) % 940;
        m.regs[4] = INITIAL_SP;
    }

    // Independent scalar reference. Retain duplicate loads and both x87
    // round trips, but omit individual tick checks for a conservative baseline.
    fn scalar(m: &mut Machine) -> Result<()> {
        let (z, x, y) = (4 * m.regs[2], 4 * m.regs[6], 4 * m.regs[7]);
        let c = m.memory.read32(COS + z)?;
        m.fpu.fld32(m.memory.read32(SIN + z)?)?;
        let a = m.memory.read32(COS + z)?;
        m.memory.write32(0x809630, c)?;
        m.memory.write32(0x809644, a)?;
        m.push32(0x809630)?;
        let d = m.memory.read32(SIN + z)?;
        m.push32(0x809598)?;
        let c = m.memory.read32(COS + x)?;
        let a = m.memory.read32(COS + x)?;
        m.fpu.change_sign()?;
        m.fstp32(0x809640)?;
        m.fpu.fld32(m.memory.read32(SIN + x)?)?;
        m.memory.write32(0x8095ac, c)?;
        m.memory.write32(0x8095c0, a)?;
        m.memory.write32(0x809634, d)?;
        let d = m.memory.read32(SIN + x)?;
        let c = m.memory.read32(COS + y)?;
        m.regs[0] = m.memory.read32(COS + y)?;
        m.fpu.change_sign()?;
        m.fstp32(0x8095bc)?;
        m.fpu.fld32(m.memory.read32(SIN + y)?)?;
        m.memory.write32(0x8095f0, c)?;
        m.memory.write32(0x8095b0, d)?;
        m.regs[6] = 0x809e58;
        m.regs[2] = m.memory.read32(SIN + y)?;
        m.regs[1] = 16;
        m.regs[7] = m.regs[4] + 16;
        m.memory.write32(0x8095f8, m.regs[2])?;
        m.steps += 35;
        m.pc = 0x410973;
        Ok(())
    }

    #[test]
    fn rotation_matches_scalar() {
        let (mut a, mut b) = (fixture(), fixture());
        for i in 0..940 {
            for m in [&mut a, &mut b] {
                pose(m, i);
                m.fpu.status = 0x4720;
                m.fpu.control = 0x37f | ((i as u16 % 4) << 10);
                m.budget = m.steps + 35;
            }
            scalar(&mut a).unwrap();
            assert!(b.try_rotation_tables().unwrap());
            assert_eq!(
                (a.regs, a.pc, a.steps, a.flags, a.fpu.status, a.fpu.control),
                (b.regs, b.pc, b.steps, b.flags, b.fpu.status, b.fpu.control)
            );
            assert_eq!(a.fpu.top_bits().unwrap(), b.fpu.top_bits().unwrap());
            for (addr, len) in [(BASE, 176), (INITIAL_SP - 8, 16)] {
                assert_eq!(
                    a.memory.read(addr, len).unwrap(),
                    b.memory.read(addr, len).unwrap()
                );
            }
            a.fpu.fstp32().unwrap();
            b.fpu.fstp32().unwrap();
        }
    }

    #[test]
    fn rotation_declines_without_partial_writes() {
        for case in 0..7 {
            let mut m = fixture();
            pose(&mut m, 0);
            match case {
                0 => m.budget = m.steps + 34,
                1 => m.regs[4] = BASE + 8,
                2 => m.regs[6] = 940,
                3 => m.fpu.fld32(0).unwrap(),
                4 => m.memory.write32(SIN, 1).unwrap(),
                5 => m.memory.write32(SIN, 0x7fc00000).unwrap(),
                _ => {
                    m.fpu.control &= !1;
                    m.fpu.status |= 1;
                }
            }
            let state = |m: &Machine| {
                (
                    m.regs,
                    m.steps,
                    m.pc,
                    m.flags,
                    m.fpu.status,
                    m.fpu.top_bits().ok(),
                    m.memory.read(BASE, 176).unwrap().to_vec(),
                    m.memory.read(INITIAL_SP - 8, 8).unwrap().to_vec(),
                )
            };
            let before = state(&m);
            assert!(!m.try_rotation_tables().unwrap());
            assert_eq!(before, state(&m));
        }
    }

    // Deterministic animation-only stress scene. Each actor advances its own
    // phase and produces eight independent rotation setups per simulation tick.
    fn crowd_tick(m: &mut Machine, actors: &mut [(u32, u32); 512], reference: bool) -> u64 {
        let mut check = 0u64;
        for (phase, speed) in actors {
            check = check.rotate_left(56) ^ animate_actor(m, phase, *speed, reference);
        }
        check
    }

    fn animate_actor(m: &mut Machine, phase: &mut u32, speed: u32, reference: bool) -> u64 {
        let mut check = 0u64;
        *phase = (*phase + speed) % 940;
        for part in 0..8 {
            pose(m, *phase + part * 31);
            if reference {
                scalar(m).unwrap();
            } else {
                assert!(m.try_rotation_tables().unwrap());
            }
            let sine = m.fpu.fstp32().unwrap();
            check = check.rotate_left(7) ^ ((m.regs[0] as u64) << 32 | sine as u64);
            std::hint::black_box(&*m);
        }
        check
    }

    const SLOT_COUNT: u32 = 0x200000;
    const SLOT_DATA: u32 = SLOT_COUNT + 8;

    fn configure_slots(m: &mut Machine, active: usize, scattered: bool) {
        m.memory.write32(SLOT_COUNT, 512).unwrap();
        m.memory.write32(SLOT_COUNT + 4, SLOT_DATA).unwrap();
        for i in 0..512 {
            let rank = if scattered { (i * 193 + 71) % 512 } else { i };
            let value = if rank < active { i as u32 } else { u32::MAX };
            m.memory.write32(SLOT_DATA + i as u32 * 4, value).unwrap();
        }
    }

    // Drive the same empty-slot scan as block 0045CAC9. Inventory only
    // active IDs here; the timed animation phase consumes that exact list.
    fn collect_active(m: &mut Machine, ids: &mut [usize; 512]) -> usize {
        let mut used = 0;
        m.regs[7] = 0;
        while m.regs[7] < 512 {
            if m.scan_empty_i32_slots(
                SLOT_COUNT,
                SLOT_COUNT + 4,
                7,
                0,
                2,
                0x45cb7b,
                0x45cac9,
                0x45cb81,
            )
            .is_some()
            {
                continue;
            }
            let slot = m.memory.read32(SLOT_DATA + 4 * m.regs[7]).unwrap();
            if slot != u32::MAX {
                ids[used] = slot as usize;
                used += 1;
            }
            m.regs[7] += 1;
        }
        used
    }

    #[test]
    fn mixed_slots_preserve_actor_order_and_inactive_phases() {
        let mut m = fixture();
        m.memory
            .map(SLOT_COUNT, 8 + 512 * 4, Permission::ReadWrite, "slots", &[])
            .unwrap();
        let mut ids = [0; 512];
        for scattered in [false, true] {
            for active in [0, 1, 128, 256, 384, 511, 512] {
                configure_slots(&mut m, active, scattered);
                let used = collect_active(&mut m, &mut ids);
                assert_eq!(used, active);
                let expected: Vec<_> = (0..512usize)
                    .filter(|&i| m.memory.read32(SLOT_DATA + 4 * i as u32).unwrap() != u32::MAX)
                    .collect();
                assert_eq!(&ids[..used], expected.as_slice());
                let initial = crowd();
                let mut actors = initial;
                for &id in &ids[..used] {
                    let (phase, speed) = &mut actors[id];
                    animate_actor(&mut m, phase, *speed, false);
                }
                for (i, &(phase, speed)) in initial.iter().enumerate() {
                    let next = if expected.binary_search(&i).is_ok() {
                        (phase + speed) % 940
                    } else {
                        phase
                    };
                    assert_eq!(actors[i], (next, speed));
                }
            }
        }
    }

    #[test]
    #[ignore = "isolated traversal and animation timing"]
    fn bench_mixed_crowd() {
        use std::time::Instant;
        let mut m = fixture();
        m.memory
            .map(
                SLOT_COUNT,
                8 + 512 * 4,
                Permission::ReadWrite,
                "crowd slots",
                &[],
            )
            .unwrap();
        fill_angles(&mut m);
        let mut ids = [0; 512];
        for scattered in [false, true] {
            for active in [0, 128, 256, 384, 512] {
                configure_slots(&mut m, active, scattered);
                let mut actors = crowd();
                let mut digest = 0u64;
                let mut samples = [Vec::new(), Vec::new()];
                for tick in 0..544 {
                    let start = Instant::now();
                    let used = collect_active(&mut m, &mut ids);
                    let scan = start.elapsed().as_nanos();
                    assert_eq!(used, active);
                    let start = Instant::now();
                    for &id in &ids[..used] {
                        let (phase, speed) = &mut actors[id];
                        digest =
                            digest.rotate_left(1) ^ animate_actor(&mut m, phase, *speed, false);
                    }
                    let animate = start.elapsed().as_nanos();
                    if tick >= 32 {
                        samples[0].push(scan);
                        samples[1].push(animate);
                    }
                }
                for times in &mut samples {
                    times.sort_unstable();
                }
                println!("scattered={scattered} active={active} scan_ns={} animate_ns={} digest={digest:016x}",samples[0][256],samples[1][256]);
            }
        }
    }
    fn crowd() -> [(u32, u32); 512] {
        std::array::from_fn(|i| ((i as u32 * 73) % 940, 1 + i as u32 % 9))
    }

    #[test]
    fn crowd_512_matches_scalar() {
        let (mut a, mut b) = (fixture(), fixture());
        let (mut x, mut y) = (crowd(), crowd());
        for _ in 0..4 {
            assert_eq!(
                crowd_tick(&mut a, &mut x, true),
                crowd_tick(&mut b, &mut y, false)
            );
            assert_eq!(a.steps, b.steps);
            assert_eq!(a.regs, b.regs);
            assert_eq!(
                a.memory.read(BASE, 176).unwrap(),
                b.memory.read(BASE, 176).unwrap()
            );
        }
    }

    #[test]
    #[ignore = "synthetic animation stress test, run optimized"]
    fn bench_crowd_512() {
        use std::time::Instant;
        let mut m = fixture();
        fill_angles(&mut m);
        let mut actors = crowd();
        let mut samples = Vec::with_capacity(2048);
        let mut digest = 0u64;
        for tick in 0..2176 {
            let start = Instant::now();
            let result = crowd_tick(&mut m, &mut actors, false);
            let elapsed = start.elapsed().as_nanos();
            if tick >= 128 {
                samples.push(elapsed);
            }
            digest = digest.rotate_left(3) ^ result;
        }
        samples.sort_unstable();
        println!(
            "512 actors x 8 rotations, ns/tick median={} p99={} digest={digest:016x}",
            samples[1024], samples[2027]
        );
    }

    fn fill_angles(m: &mut Machine) {
        for i in 0..940 {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 940.0).sin_cos();
            m.memory.write32(SIN + i * 4, s.to_bits()).unwrap();
            m.memory.write32(COS + i * 4, c.to_bits()).unwrap();
        }
    }

    #[test]
    #[ignore = "isolated timing only, run in release mode"]
    fn bench_rotation_crowds() {
        use std::{hint::black_box, time::Instant};
        let mut m = fixture();
        fill_angles(&mut m);
        for count in [8u32, 32, 128] {
            let mut trials = [Vec::new(), Vec::new()];
            for trial in 0..10 {
                for pass in 0..2 {
                    let path = (trial + pass) % 2;
                    let start = Instant::now();
                    for frame in 0..(32768 / count) {
                        for actor in 0..count {
                            pose(&mut m, black_box(frame + actor * 7));
                            if path == 0 {
                                scalar(&mut m).unwrap();
                            } else {
                                assert!(m.try_rotation_tables().unwrap());
                            }
                            black_box(m.fpu.fstp32().unwrap());
                            black_box(&m);
                        }
                    }
                    let ns = start.elapsed().as_nanos() / 32768;
                    if trial > 0 {
                        trials[path].push(ns);
                    }
                }
            }
            for t in &mut trials {
                t.sort_unstable();
            }
            println!(
                "{count} actors, median ns/rotation scalar={} fused={}",
                trials[0][4], trials[1][4]
            );
        }
    }
}
