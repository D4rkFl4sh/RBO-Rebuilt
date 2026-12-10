//! Group: native clock ABI. Synthetic guest blocks, no game instructions.
#![cfg(windows)]
use rbo_host_win32::NativeHost;
use rbo_runtime::{image::Import, machine::INITIAL_SP, Flow, Machine, Memory, Result};

const FREQUENCY: u32 = 0x20000000;
const COUNTER: u32 = FREQUENCY + 16;
const MILLIS: u32 = FREQUENCY + 32;
const STOP: u32 = 0xfffffff0;
const DEST: u32 = 0x70000100;

fn machine() -> Machine {
    let imports = [
        (FREQUENCY, "KERNEL32.dll", "QueryPerformanceFrequency"),
        (COUNTER, "KERNEL32.dll", "QueryPerformanceCounter"),
        (MILLIS, "WINMM.dll", "timeGetTime"),
    ]
    .into_iter()
    .map(|(stub, library, name)| Import {
        stub,
        slot: 0,
        library: library.into(),
        name: Some(name.into()),
        ordinal: None,
    })
    .collect();
    Machine::from_image(Memory::default(), imports, b"", false).unwrap()
}
fn unexpected(_: &mut Machine) -> Result<Flow> {
    Err("Clock test unexpectedly dispatched guest code".into())
}
fn invoke(m: &mut Machine, host: &mut NativeHost, service: u32, destination: u32) -> u32 {
    m.regs[4] = INITIAL_SP;
    m.memory.write32(INITIAL_SP, STOP).unwrap();
    m.memory.write32(INITIAL_SP + 4, destination).unwrap();
    m.pc = service;
    let before = m.regs;
    let flags = m.flags;
    m.run(unexpected, STOP, host).unwrap();
    assert_eq!(&m.regs[1..4], &before[1..4]);
    assert_eq!(&m.regs[5..], &before[5..]);
    assert_eq!(m.flags, flags);
    assert_eq!(
        m.regs[4],
        INITIAL_SP + if service == MILLIS { 4 } else { 8 }
    );
    m.regs[0]
}
fn i64_at(m: &Machine) -> i64 {
    i64::from_le_bytes(m.memory.read(DEST, 8).unwrap().try_into().unwrap())
}

#[test]
fn clocks_preserve_guest_abi_and_write_full_i64_with_guards() {
    let mut m = machine();
    let mut host = NativeHost::new(None).unwrap();
    m.memory.write(DEST - 4, &[0xa5; 16]).unwrap();
    assert_eq!(invoke(&mut m, &mut host, FREQUENCY, DEST), 1);
    let frequency = i64_at(&m);
    assert!(frequency > 0);
    assert_eq!(m.memory.read(DEST - 4, 4).unwrap(), &[0xa5; 4]);
    assert_eq!(m.memory.read(DEST + 8, 4).unwrap(), &[0xa5; 4]);
    invoke(&mut m, &mut host, FREQUENCY, DEST);
    assert_eq!(i64_at(&m), frequency);
    invoke(&mut m, &mut host, COUNTER, DEST);
    let start = i64_at(&m);
    let millis = invoke(&mut m, &mut host, MILLIS, 0);
    let wall = std::time::Instant::now();
    for _ in 0..64 {
        invoke(&mut m, &mut host, COUNTER, DEST);
        assert!(i64_at(&m) >= start);
    }
    let elapsed = invoke(&mut m, &mut host, MILLIS, 0).wrapping_sub(millis);
    // Only bound the observations by wall time plus scheduling slack; no invented
    // relation to game tick frequency or assumption that timeGetTime advances per call.
    assert!(u128::from(elapsed) <= wall.elapsed().as_millis() + 2000);
}

#[test]
fn invalid_clock_destination_is_rejected_before_host_side_effects() {
    let mut m = machine();
    let mut host = NativeHost::new(None).unwrap();
    m.pc = COUNTER;
    m.memory.write32(INITIAL_SP, STOP).unwrap();
    m.memory.write32(INITIAL_SP + 4, 0x1234).unwrap();
    assert!(m
        .run(unexpected, STOP, &mut host)
        .unwrap_err()
        .contains("Unmapped"));
    assert!(m.services.is_empty());
    assert_eq!(m.regs[4], INITIAL_SP);
}
