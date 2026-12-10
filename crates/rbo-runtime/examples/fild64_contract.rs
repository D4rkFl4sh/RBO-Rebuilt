//! Own finite integer load contract; compare against the independent C fixture.
use rbo_runtime::x87::X87State;
fn main() {
    let values = [
        0,
        1,
        -1,
        i64::MIN,
        i64::MAX,
        9007199254740993,
        -9007199254740993,
        2147483648,
        -2147483649,
    ];
    print!("[");
    let mut first = true;
    for pc in [0, 2, 3] {
        for rc in 0..4 {
            for value in values {
                let control = 0x7f | (pc << 8) | (rc << 10);
                let mut f = X87State::default();
                f.control = control;
                f.fild64(value).unwrap();
                print!(
                    "{}{{\"control\":{},\"value\":{},\"bits\":\"{:020x}\",\"status\":{}}}",
                    if first { "" } else { "," },
                    control,
                    value,
                    f.top_bits().unwrap(),
                    f.status
                );
                first = false;
            }
        }
    }
    println!("]");
}
