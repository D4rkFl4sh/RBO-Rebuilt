//! Own synthetic string-instruction effects, with no game input or generated code.
use rbo_runtime::{Machine, Memory, Permission, Result};
use std::io::Read;
fn main() {
    if let Err(e) = run() {
        eprintln!("String contract failed: {e}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let cases: serde_json::Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    let mut output = vec![];
    for case in cases.as_array().ok_or("Expected case array")? {
        let mut machine = Machine::from_image(Memory::default(), vec![], b"", false)?;
        machine.memory.map(
            0x72000000,
            256,
            Permission::ReadWrite,
            "synthetic string data",
            &[0xa5; 256],
        )?;
        machine.regs[0] = case["value"].as_u64().ok_or("Missing value")? as u32;
        machine.regs[1] = case["count"].as_u64().ok_or("Missing count")? as u32;
        machine.regs[7] = 0x72000080;
        machine.flags = case["flags"].as_u64().ok_or("Missing flags")? as u32;
        let repeat = case["repeat"].as_bool().ok_or("Missing repeat")?;
        match case["width"].as_u64() {
            Some(1) => machine.stosb(repeat)?,
            Some(4) => machine.stosd(repeat)?,
            _ => return Err("Unsupported store width".into()),
        }
        output.push(serde_json::json!({"registers":machine.regs,"flags":machine.flags,"bytes":machine.memory.read(0x72000000,256)?}));
    }
    println!(
        "{}",
        serde_json::to_string(&output).map_err(|e| e.to_string())?
    );
    Ok(())
}
