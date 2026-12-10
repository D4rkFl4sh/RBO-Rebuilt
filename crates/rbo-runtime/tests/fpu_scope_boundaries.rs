//! Independent native environment fixture around real Machine slice exits.
//! No game image, external program, window or device is executed.
#![cfg(target_arch = "x86_64")]
use rbo_runtime::machine::Suspension;
use rbo_runtime::{Flow, Machine, Memory, Result};
const ENTRY: u32 = 0x401000;
const STOP: u32 = 0xfffffffe;
const SERVICE: u32 = 0x22000000;
fn dispatch(m: &mut Machine) -> Result<Flow> {
    assert_eq!(m.pc, ENTRY);
    m.tick(ENTRY)?;
    m.fpu.fld32(1.25f32.to_bits())?;
    m.fpu.multiply32(0.6f32.to_bits())?;
    m.fpu.fild32(3)?;
    m.fpu
        .binary_register(1, 0, rbo_runtime::x87::Binary::Add, false, true)?;
    m.fpu.fstp32()?;
    match m.regs[0] {
        0 => Ok(Flow::Return(0)),
        1 => Ok(Flow::Jump(SERVICE)),
        2 => Err("intentional compiled error".into()),
        3 => panic!("intentional compiled panic"),
        4 => Ok(Flow::Jump(ENTRY + 16)),
        _ => {
            m.memory.read32(0xdeadbeef)?;
            unreachable!()
        }
    }
}
fn host_environment(run: impl FnOnce(), panic_expected: bool) {
    #[repr(C, align(16))]
    struct Env([u8; 128]);
    let mut original = Env([0; 128]);
    let mut before = Env([0; 128]);
    let mut after = Env([0; 128]);
    let cw = 0x077fu16;
    let mut mx_before = 0u32;
    let mut mx_after = 0u32;
    // SAFETY: aligned live buffers; test-only balanced native host fixture.
    unsafe {
        core::arch::asm!("fnsave [{original}]","fldcw [{control}]","fldpi","fld1","fnsave [{before}]","frstor [{before}]","stmxcsr [{mx}]",
        original=in(reg)original.0.as_mut_ptr(),control=in(reg)&cw,before=in(reg)before.0.as_mut_ptr(),mx=in(reg)&mut mx_before,options(nostack,preserves_flags));
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    // Restore the real caller even when the fixture intentionally panics.
    unsafe {
        core::arch::asm!("fnsave [{after}]","frstor [{original}]","stmxcsr [{mx}]",
        after=in(reg)after.0.as_mut_ptr(),original=in(reg)original.0.as_ptr(),mx=in(reg)&mut mx_after,options(nostack,preserves_flags));
    }
    assert_eq!(result.is_err(), panic_expected);
    assert_eq!(&before.0[..108], &after.0[..108]);
    assert_eq!(mx_before, mx_after);
}
#[test]
fn machine_restores_host_x87_before_return_service_yield_error_fault_and_panic() {
    for mode in 0..6 {
        let import = rbo_runtime::image::Import {
            stub: SERVICE,
            slot: 0,
            library: "KERNEL32.dll".into(),
            name: Some("GetTickCount".into()),
            ordinal: None,
        };
        let mut m = Machine::from_image(Memory::default(), vec![import], b"", false).unwrap();
        m.pc = ENTRY;
        m.regs[0] = mode;
        m.fpu.control = 0x027f;
        host_environment(
            || {
                let result = m.advance_slice(dispatch, STOP, if mode == 4 { 1 } else { 16 });
                match mode {
                    0 => assert!(matches!(result, Ok(Suspension::Stopped))),
                    1 => assert!(matches!(result, Ok(Suspension::Service(_)))),
                    4 => assert!(matches!(result, Ok(Suspension::Yielded))),
                    _ => assert!(result.is_err()),
                }
            },
            mode == 3,
        );
    }
}
