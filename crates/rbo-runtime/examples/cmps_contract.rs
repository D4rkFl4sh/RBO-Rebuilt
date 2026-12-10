//! Own CMPSD/REPE CPU contract: zero count, mismatch positions, DF and flags.
use rbo_runtime::{Machine, Memory, Permission};
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut memory = Memory::default();
    memory.map(
        0x500000,
        64,
        Permission::ReadWrite,
        "own compare fixture",
        &[],
    )?;
    let mut m = Machine::from_image(memory, vec![], b"", false)?;
    let mut out = io::stdout().lock();
    for repeat in [false, true] {
        for reverse in [false, true] {
            for flags in [0x202, 0xad7] {
                for count in 0..9 {
                    for mismatch in 0..9 {
                        let a = [
                            0u32,
                            1,
                            u32::MAX,
                            0x80000000,
                            0x7fffffff,
                            0x1010,
                            0x55555555,
                            0xaaaaaaaa,
                        ];
                        let mut b = a;
                        if mismatch < 8 {
                            b[mismatch] ^= 0x80000001;
                        }
                        for i in 0..8 {
                            m.memory.write32(0x500000 + i * 4, a[i as usize])?;
                            m.memory.write32(0x500020 + i * 4, b[i as usize])?;
                        }
                        let index = if reverse { 7 } else { 0 };
                        let source = 0x500000 + index * 4;
                        let dest = 0x500020 + index * 4;
                        m.regs[6] = source;
                        m.regs[7] = dest;
                        m.regs[1] = count;
                        m.flags = (flags & !0x400) | if reverse { 0x400 } else { 0 };
                        m.cmps32(repeat)?;
                        for v in [
                            m.regs[6].wrapping_sub(source),
                            m.regs[7].wrapping_sub(dest),
                            m.regs[1],
                            m.flags & 0xcd5,
                        ] {
                            out.write_all(&v.to_le_bytes())?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
