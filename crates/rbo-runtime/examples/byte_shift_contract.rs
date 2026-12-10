//! Own exhaustive SHR8 arithmetic contract, no source game code.
use rbo_runtime::{Machine, Memory};
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut m = Machine::from_image(Memory::default(), vec![], b"", false)?;
    let mut out = io::stdout().lock();
    for flags in [0x202u32, 0xad7] {
        for value in 0..256 {
            for count in 0..32 {
                m.flags = flags;
                let result = m.shr8(value, count);
                out.write_all(&result.to_le_bytes())?;
                out.write_all(&m.flags.to_le_bytes())?;
            }
        }
    }
    Ok(())
}
