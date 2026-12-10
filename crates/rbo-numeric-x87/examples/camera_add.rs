//! Own finite arithmetic probe; input is data, never executable guest code.
use std::io::{self, BufRead};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for line in io::stdin().lock().lines() {
        let line = line?;
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 3 {
            return Err("expected left right control".into());
        }
        let (value, status) = rbo_numeric_x87::add80(
            u128::from_str_radix(fields[0], 16)?,
            u128::from_str_radix(fields[1], 16)?,
            u16::from_str_radix(fields[2], 16)?,
        )?;
        println!("{value:020x} {status:04x}");
    }
    Ok(())
}
