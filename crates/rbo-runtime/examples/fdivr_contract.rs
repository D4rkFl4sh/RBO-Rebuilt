//! Own reverse division contract against independent C SDK fixtures.
use rbo_runtime::x87::X87State;
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let values = [
        0, 0x80000000, 0x3f800000, 0xbf800000, 0x3f800001, 0x33800000, 0x44800000,
    ];
    let mut out = io::stdout().lock();
    for pc in [0, 2, 3] {
        for rc in 0..4 {
            for a in values.into_iter().skip(2) {
                for b in values {
                    let mut f = X87State::default();
                    f.control = 0x7f | (pc << 8) | (rc << 10);
                    f.fld32(a)?;
                    f.reverse_divide32(b)?;
                    out.write_all(&f.top_bits()?.to_le_bytes()[..10])?;
                    out.write_all(&f.status.to_le_bytes())?;
                }
            }
        }
    }
    Ok(())
}
