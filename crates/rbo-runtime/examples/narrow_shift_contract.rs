//! Own bounded pixel-conversion shift contract; no game bytes.
use rbo_runtime::{Machine, Memory};
use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut m = Machine::from_image(Memory::default(), vec![], b"", false)?;
    let mut out = io::stdout().lock();
    for width in [8, 16] {
        for left in [false, true] {
            for flags in [0x202, 0xad7] {
                let values: Vec<u32> = if width == 8 {
                    (0..256).collect()
                } else {
                    vec![
                        0, 1, 2, 3, 255, 256, 257, 0x7fff, 0x8000, 0x8001, 0xff00, 0xfffe, 0xffff,
                        0x1234, 0xaaaa, 0x5555,
                    ]
                };
                for value in values {
                    for count in 0..64 {
                        m.flags = flags;
                        let result = m.shift_narrow(value, count, width, left)?;
                        out.write_all(&result.to_le_bytes())?;
                        out.write_all(&m.flags.to_le_bytes())?;
                    }
                }
            }
        }
    }
    Ok(())
}
