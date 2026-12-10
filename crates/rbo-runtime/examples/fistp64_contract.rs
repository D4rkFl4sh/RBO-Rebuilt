//! Own conversion/status proof, including masked overflow and all PC/RC pairs.
use rbo_runtime::x87::X87State;
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let values = [
        0, 0x80000000, 0x3fc00000, 0xbfc00000, 0x3f000000, 0xbf000000, 0x5f000000, 0xdf000000,
        0x7f7fffff, 0x5e800000, 0xde800000, 0x5effffff,
    ];
    let mut out = io::stdout().lock();
    for pc in [0, 2, 3] {
        for rc in 0..4 {
            for a in values {
                let mut f = X87State::default();
                f.control = 0x7f | (pc << 8) | (rc << 10);
                f.fld32(a)?;
                out.write_all(&f.fistp64()?.to_le_bytes())?;
                out.write_all(&f.status.to_le_bytes())?;
            }
        }
    }
    Ok(())
}
