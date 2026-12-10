//! Own UV memory arithmetic fixture, no game code.
use rbo_runtime::x87::X87State;
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::stdout().lock();
    for pc in [0, 2, 3] {
        for rc in 0..4 {
            for a in [
                0, 0x80000000, 0x3f800000, 0xbf800000, 0x3f800001, 0x3f7fffff, 0x43800000,
                0x3b800000, 0x33800000, 0x00800000, 0x3eaaaaab, 0xbeaaaaab,
            ] {
                for b in [0x3f000000, 0x3eaaaaab, 0xbf800000, 0x33800000, 0x00800000] {
                    let mut f = X87State::default();
                    f.control = 0x7f | (pc << 8) | (rc << 10);
                    f.fld32(a)?;
                    f.add32(b)?;
                    let sum = f.fst32()?;
                    let s1 = f.status;
                    f.fld32(b)?;
                    f.duplicate_register(1)?;
                    let copy = f.fstp32()?;
                    f.compare32_pop(a)?;
                    let s2 = f.status;
                    f.divide32(b)?;
                    let div = f.fstp32()?;
                    let s3 = f.status;
                    for v in [sum, copy, div, s1 as u32, s2 as u32, s3 as u32] {
                        out.write_all(&v.to_le_bytes())?;
                    }
                }
            }
        }
    }
    Ok(())
}
