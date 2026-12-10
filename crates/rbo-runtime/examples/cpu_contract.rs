//! Synthetic integer effects for independent x86 differential checks. No game data.
use rbo_runtime::{Machine, Memory};
use serde::{Deserialize, Serialize};
use std::io::Read;

#[derive(Deserialize)]
struct Case {
    op: String,
    a: u32,
    b: u32,
    width: u32,
    flags: u32,
    #[serde(default)]
    high: u32,
}
#[derive(Serialize)]
struct Observation {
    value: u32,
    flags: u32,
    high: u32,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let cases: Vec<Case> = serde_json::from_str(&input)?;
    let mut machine = Machine::from_image(Memory::default(), vec![], b"", false)?;
    let mut observations = Vec::with_capacity(cases.len());
    for c in cases {
        machine.flags = c.flags;
        machine.regs[0] = c.a;
        machine.regs[2] = c.high;
        let value = match c.op.as_str() {
            "sbb" => machine.sbb(c.a, c.b, c.width),
            "adc" => machine.adc(c.a, c.b, c.width),
            "rcr" => machine.rcr32(c.a, c.b),
            "mul32" => {
                machine.mul32(c.b);
                machine.regs[0]
            }
            "imul32" => machine.imul32(c.a, c.b),
            "div32" | "idiv32" => {
                machine.div32(c.b, c.op == "idiv32")?;
                machine.regs[0]
            }
            "shl" => machine.shl(c.a, c.b),
            "shr" => machine.shr(c.a, c.b)?,
            "sar" => machine.sar32(c.a, c.b),
            "imul8" => {
                machine.imul8(c.b);
                machine.regs[0]
            }
            _ => return Err("Unknown synthetic operation".into()),
        };
        observations.push(Observation {
            value,
            flags: machine.flags,
            high: machine.regs[2],
        });
    }
    println!("{}", serde_json::to_string(&observations)?);
    Ok(())
}
