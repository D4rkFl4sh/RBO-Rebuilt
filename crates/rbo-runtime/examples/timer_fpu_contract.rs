//! Synthetic timer FPU sequence, no game instructions or data.
use rbo_runtime::x87::X87State;
use std::io::Read;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let cases: Vec<[i64; 3]> = serde_json::from_str(&input)?;
    let mut results = vec![];
    for [numerator, denominator, control] in cases {
        let mut f = X87State::default();
        f.control = u16::try_from(control)?;
        f.fild32(i32::try_from(numerator)?)?;
        f.fidiv32(i32::try_from(denominator)?)?;
        let extended = format!("{:020x}", f.top_bits()?);
        let middle_status = f.status;
        let value = f.fstp32()?;
        results.push(serde_json::json!({"extended":extended,"middle_status":middle_status,"value":value,"status":f.status,"control":f.control}));
    }
    println!("{}", serde_json::to_string(&results)?);
    Ok(())
}
