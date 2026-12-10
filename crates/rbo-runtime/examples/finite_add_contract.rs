//! Own extended addition contract, compared with independent SDK builds.
use rbo_runtime::x87::X87State;
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let integers = [0, 1, -1, 1025, -1025, 2147483647, -2147483648, i64::MAX, i64::MIN];
    let floats = [0, 0x80000000, 0x3f800000, 0xbf800000, 0x44802000, 0xc4802000,
        0x4b800001, 0xcb800001, 0x7f7fffff, 0xff7fffff, 0x00800000, 0x80800000];
    let mut out = io::stdout().lock();
    for pc in [0, 2, 3] {
        for rc in 0..4 {
            for a in integers {
                for b in floats {
                    let mut f = X87State::default();
                    f.control = 0x7f | (pc << 8) | (rc << 10);
                    f.fild64(a)?;
                    f.add32(b)?;
                    out.write_all(&f.top_bits()?.to_le_bytes()[..10])?;
                    out.write_all(&f.status.to_le_bytes())?;
                }
            }
        }
    }
    Ok(())
}
