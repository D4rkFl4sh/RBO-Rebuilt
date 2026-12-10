//! Own graphics table sequence for comparison with independently compiled C.
use rbo_runtime::x87::X87State;
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let coefficient: u32 = std::env::args()
        .nth(1)
        .ok_or("Expected coefficient bits")?
        .parse()?;
    let mut out = io::stdout().lock();
    for pc in [0u16, 2, 3] {
        for rc in 0..4 {
            let mut f = X87State::default();
            f.control = 0x7f | pc << 8 | rc << 10;
            for index in 0..360 {
                f.fild32(index)?;
                f.multiply32(coefficient)?;
                f.duplicate_top()?;
                f.sin()?;
                out.write_all(&f.fstp32()?.to_le_bytes())?;
                f.duplicate_top()?;
                f.cos()?;
                out.write_all(&f.fstp32()?.to_le_bytes())?;
                f.tan()?;
                f.discard_top()?;
                out.write_all(&f.fstp32()?.to_le_bytes())?;
            }
            out.write_all(&f.control.to_le_bytes())?;
            out.write_all(&f.status.to_le_bytes())?;
            assert!(f.is_empty());
        }
    }
    Ok(())
}
